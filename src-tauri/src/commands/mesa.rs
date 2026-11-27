//! Los comandos de la mesa de juego: empezar o seguir una partida, mandarle
//! acciones, suscribirse a su vista y el tapete.

use mesa::action::Action;
use mesa::format::Format;
use mesa::list::{check, DeckRules, GameList, ListCard, ListWarning};
use mesa::model::{CardOrigin, ImageRef};
use mesa::setup::{table_sections, TableSection};
use mesa::summary::GameSummary;
use mesa::view::TableView;
use mesa::{CardId, PlayerId};
use proxy_core::model::Deck;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::mesa::dados::{self, AspectoDados, VistaAspectoDados};
use crate::mesa::encuentro::{VistaBanquillo, VistaEncuentro};
use crate::mesa::guardada::{self, ResumenGuardada};
use crate::mesa::imagenes;
use crate::mesa::preparar::{cartas_de_lista, deck_de_mesa};
use crate::mesa::repeticion::VistaRepeticion;
use crate::mesa::sesion::{ConfigMesa, MensajeMesa, RedSesion, Sesion};
use crate::mesa::tapete::{self, OrigenTapete, Tapete};
use crate::red::mirada::Mirada;
use crate::red::protocolo::AlHost;
use crate::scryfall::client::CardApi;
use crate::state::AppState;
use crate::store::listas;
use crate::store::partidas::{self, HistorialDeck, HistorialGeneral};

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MesaProgressEvent {
    pub job_id: u32,
    /// Qué deck se prepara (de `mazos`).
    pub mazo: u32,
    pub mazos: u32,
    /// Cartas preparadas de ese deck.
    pub hechas: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MesaDoneEvent {
    pub job_id: u32,
    pub error: Option<AppError>,
}

/// Si hay una partida abierta y, si no, si hay una guardada para seguir.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EstadoMesa {
    pub abierta: bool,
    /// Los decks de la partida abierta (para «Editar este deck»).
    pub deck_ids: Vec<String>,
    pub guardada: Option<ResumenGuardada>,
}

/// El texto de reglas de una carta de la mesa («Inspeccionar»).
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReglasCarta {
    pub nombre: String,
    pub caras: Vec<CaraReglas>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CaraReglas {
    pub nombre: String,
    pub coste: Option<String>,
    pub tipo: Option<String>,
    pub texto: Option<String>,
    pub fuerza: Option<String>,
    pub resistencia: Option<String>,
    pub lealtad: Option<String>,
}

fn sin_partida() -> AppError {
    AppError::new(ErrorCode::NotFound).with("motivo", "sin_partida")
}

fn con_sesion<T>(state: &AppState, f: impl FnOnce(&mut Sesion) -> AppResult<T>) -> AppResult<T> {
    let mut m = state
        .mesa
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    let s = m.as_mut().ok_or_else(sin_partida)?;
    f(s)
}

/// Guarda la partida en su fichero (sin bloquear por un fallo de disco).
pub(crate) fn guardar_si_toca(state: &AppState, forzar: bool) {
    let Ok(mut m) = state.mesa.lock() else { return };
    let Some(s) = m.as_mut() else { return };
    // La partida de un invitado la guarda su anfitrión.
    if !s.guardable() {
        return;
    }
    let ahora = crate::mesa::sesion::ahora_ms();
    let viejo = s.sin_guardar > 0 && ahora.saturating_sub(s.guardada_ms) >= guardada::CADA_MS;
    if forzar || viejo || s.sin_guardar >= guardada::CADA {
        match guardada::guardar(&state.paths.data, s) {
            Ok(()) => {
                s.sin_guardar = 0;
                s.guardada_ms = ahora;
            }
            Err(e) => tracing::warn!(codigo = ?e.code, "no se pudo guardar la partida"),
        }
    }
}

/// La lista para jugar de un jugador, comprobada. Sin lista, el deck entero,
/// salvo que tenga más cartas de las que caben en el formato: entonces hay que
/// elegir una (`motivo: falta_lista`). Una lista que no vale para el formato
/// no deja empezar (`motivo: lista`).
async fn lista_para_jugar(
    state: &AppState,
    deck: &Deck,
    id: Option<&str>,
    formato: Format,
) -> AppResult<Option<GameList>> {
    let mal = |motivo: &str| AppError::new(ErrorCode::InvalidInput).with("motivo", motivo);
    let Some(id) = id else {
        let cuentan = table_sections(deck, None)
            .iter()
            .filter(|(_, s)| {
                matches!(
                    s,
                    TableSection::Deck | TableSection::Commander | TableSection::Companion
                )
            })
            .count() as u32;
        if DeckRules::from(formato).is_some_and(|c| c.requires_list(cuentan)) {
            return Err(mal("falta_lista"));
        }
        return Ok(None);
    };
    let lista = listas::una(&state.db, &deck.id, id)?.ok_or_else(|| mal("lista"))?;
    let cartas = cartas_de_lista(state, state.scryfall.as_ref(), deck).await?;
    if check(&cartas, &lista, formato)
        .iter()
        .any(ListWarning::prevents)
    {
        return Err(mal("lista"));
    }
    Ok(Some(lista))
}

/// De qué trabajo y de qué deck es el progreso que se emite.
#[derive(Debug, Clone, Copy)]
pub struct Progreso {
    pub job_id: u32,
    pub mazo: u32,
    pub mazos: u32,
}

/// Prepara un deck para la mesa (con su lista y su tapete), emitiendo
/// `mesa://progress`.
pub async fn preparar_mazo(
    app: &AppHandle,
    state: &AppState,
    p: Progreso,
    deck_id: &str,
    lista: Option<&str>,
    formato: Format,
) -> AppResult<mesa::setup::TableDeck> {
    let deck = crate::store::decks::open(&state.db, deck_id)?;
    let app2 = app.clone();
    let progreso = move |hechas: u32, total: u32| {
        let _ = app2.emit(
            "mesa://progress",
            MesaProgressEvent {
                job_id: p.job_id,
                mazo: p.mazo,
                mazos: p.mazos,
                hechas,
                total,
            },
        );
    };
    let lista = lista_para_jugar(state, &deck, lista, formato).await?;
    let mut m = deck_de_mesa(
        state,
        state.scryfall.as_ref(),
        &deck,
        lista.as_ref(),
        &progreso,
    )
    .await?;
    if let Some(t) = tapete::de_deck(state, deck_id)? {
        m.playmat = tapete::para_mesa(state, &t.blob).ok();
    }
    Ok(m)
}

/// Prepara los decks y abre la partida (un trabajo largo con progreso:
/// pintar las cartas diseñadas puede tardar la primera vez).
async fn abrir(
    app: &AppHandle,
    state: &AppState,
    job_id: u32,
    config: ConfigMesa,
) -> AppResult<()> {
    let mut mazos = Vec::new();
    let n = config.jugadores.len() as u32;
    for (i, j) in config.jugadores.iter().enumerate() {
        let progreso = Progreso {
            job_id,
            mazo: i as u32,
            mazos: n,
        };
        mazos.push(
            preparar_mazo(
                app,
                state,
                progreso,
                &j.deck_id,
                j.lista.as_deref(),
                config.formato,
            )
            .await?,
        );
    }
    let s = Sesion::nueva(config, mazos)?;
    guardada::guardar(&state.paths.data, &s)?;
    let mut m = state
        .mesa
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    *m = Some(s);
    Ok(())
}

/// Lanza un trabajo largo de la mesa (preparar decks, unirse, empezar).
///
/// 🛑 Si la tarea entra en pánico, el aviso de que terminó (`mesa://done`) no
/// llegaría nunca y la pantalla se quedaría en «Preparando la mesa…» para
/// siempre. Una segunda tarea la espera y, si acabó mal, avisa ella.
pub(crate) fn lanzar_trabajo<F>(app: AppHandle, job_id: u32, trabajo: F)
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    let interior = tauri::async_runtime::spawn(trabajo);
    tauri::async_runtime::spawn(async move {
        if let Err(e) = interior.await {
            tracing::error!(job_id, error = %e, "el trabajo de la mesa terminó sin avisar");
            app.state::<AppState>().jobs.baja(job_id);
            let _ = app.emit(
                "mesa://done",
                MesaDoneEvent {
                    job_id,
                    error: Some(AppError::new(ErrorCode::Internal)),
                },
            );
        }
    });
}

/// Empieza una partida. Devuelve el id del trabajo (`mesa://progress`,
/// `mesa://done`).
#[tauri::command]
pub fn mesa_empezar(app: AppHandle, state: State<'_, AppState>, config: ConfigMesa) -> u32 {
    let (job_id, _) = state.jobs.alta();
    lanzar_trabajo(app.clone(), job_id, async move {
        let estado = app.state::<AppState>();
        let r = {
            let _marca = estado.trabajo();
            abrir(&app, &estado, job_id, config).await
        };
        estado.jobs.baja(job_id);
        let _ = app.emit(
            "mesa://done",
            MesaDoneEvent {
                job_id,
                error: r.err(),
            },
        );
    });
    job_id
}

/// Las imágenes de una partida guardada que ya no están en la caché.
fn faltan_imagenes(state: &AppState, g: &guardada::PartidaGuardada) -> bool {
    let falta = |r: &ImageRef| match r {
        ImageRef::Custom { sha256, .. } => !imagenes::ruta_propia(state, sha256).exists(),
        ImageRef::Scryfall { id, face: cara, .. } => {
            !imagenes::ruta_scryfall(state, id, *cara).exists()
        }
        ImageRef::Generic => false,
    };
    g.mazos.iter().any(|m| {
        falta(&m.back)
            || m.cards
                .iter()
                .any(|c| c.origin.faces.iter().any(falta) || falta(&c.origin.back))
    })
}

async fn retomar(app: &AppHandle, state: &AppState, job_id: u32) -> AppResult<()> {
    let g = guardada::leer(&state.paths.data)?.ok_or_else(sin_partida)?;
    // Si se borró la caché, se vuelven a preparar (salen las mismas).
    if faltan_imagenes(state, &g) {
        let n = g.config.jugadores.len() as u32;
        for (i, j) in g.config.jugadores.iter().enumerate() {
            let Ok(deck) = crate::store::decks::open(&state.db, &j.deck_id) else {
                continue;
            };
            let app2 = app.clone();
            let progreso = move |hechas: u32, total: u32| {
                let _ = app2.emit(
                    "mesa://progress",
                    MesaProgressEvent {
                        job_id,
                        mazo: i as u32,
                        mazos: n,
                        hechas,
                        total,
                    },
                );
            };
            // La lista pudo borrarse después: solo cambia qué imágenes se preparan.
            let lista = match &j.lista {
                Some(id) => listas::una(&state.db, &j.deck_id, id)?,
                None => None,
            };
            deck_de_mesa(
                state,
                state.scryfall.as_ref(),
                &deck,
                lista.as_ref(),
                &progreso,
            )
            .await?;
        }
    }
    let s = guardada::sesion(g)?;
    let mut m = state
        .mesa
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    *m = Some(s);
    Ok(())
}

/// Sigue la partida guardada (un trabajo, por si hay que volver a preparar
/// las imágenes).
#[tauri::command]
pub fn mesa_retomar(app: AppHandle, state: State<'_, AppState>) -> u32 {
    let (job_id, _) = state.jobs.alta();
    lanzar_trabajo(app.clone(), job_id, async move {
        let estado = app.state::<AppState>();
        let r = {
            let _marca = estado.trabajo();
            retomar(&app, &estado, job_id).await
        };
        estado.jobs.baja(job_id);
        let _ = app.emit(
            "mesa://done",
            MesaDoneEvent {
                job_id,
                error: r.err(),
            },
        );
    });
    job_id
}

#[tauri::command]
pub fn mesa_estado(state: State<'_, AppState>) -> AppResult<EstadoMesa> {
    let abierta = state.hay_partida() || state.hay_mirada();
    let deck_ids = state
        .mesa
        .lock()
        .ok()
        .and_then(|m| {
            m.as_ref().map(|s| {
                s.config
                    .jugadores
                    .iter()
                    .map(|j| j.deck_id.clone())
                    .collect()
            })
        })
        .unwrap_or_default();
    let guardada = if abierta {
        None
    } else {
        match guardada::leer(&state.paths.data) {
            Ok(Some(g)) => guardada::resumen(&g).ok(),
            Ok(None) => None,
            // Una guardada que no se entiende no impide empezar otra.
            Err(e) => {
                tracing::warn!(codigo = ?e.code, "partida guardada ilegible");
                None
            }
        }
    };
    Ok(EstadoMesa {
        abierta,
        deck_ids,
        guardada,
    })
}

/// La pantalla se suscribe a la mesa: recibe la vista y luego los parches.
/// Con lo que ve un espectador, si lo es (`None`: no hay mirada).
fn con_mirada<T>(state: &AppState, f: impl FnOnce(&mut Mirada) -> T) -> Option<T> {
    let mut m = state.mirada.lock().ok()?;
    m.as_mut().map(f)
}

/// Que la pantalla del móvil no se apague mientras haya una mesa abierta (y
/// que vuelva a hacerlo al salir). Un fallo solo se apunta: no impide jugar.
fn pantalla_encendida(app: &AppHandle, si: bool) {
    if let Err(e) = crate::android::pantalla_encendida(app, crate::android::UsoPantalla::Mesa, si) {
        tracing::warn!("pantalla encendida ({si}): {e:?}");
    }
}

#[tauri::command]
pub fn mesa_suscribir(
    app: AppHandle,
    state: State<'_, AppState>,
    canal: Channel<MensajeMesa>,
) -> AppResult<()> {
    // Cualquier mesa que se mira (local, en red, de espectador o repetición).
    pantalla_encendida(&app, true);
    if !state.hay_partida() {
        if let Some(()) = con_mirada(&state, |v| v.suscribir(canal.clone())) {
            return Ok(());
        }
    }
    con_sesion(&state, |s| {
        s.suscribir(canal);
        Ok(())
    })
}

#[tauri::command]
pub fn mesa_vista(state: State<'_, AppState>) -> AppResult<TableView> {
    if !state.hay_partida() {
        if let Some(v) = con_mirada(&state, |v| v.vista.clone()) {
            return Ok(v);
        }
    }
    con_sesion(&state, |s| Ok(s.vista()))
}

/// Pasa a mirar (y a jugar) como otro jugador de la partida local. En red,
/// `Rejected { motivo: "red" }`.
#[tauri::command]
pub fn mesa_mirar_como(state: State<'_, AppState>, jugador: PlayerId) -> AppResult<()> {
    con_sesion(&state, |s| s.cambiar_yo(jugador))
}

#[tauri::command]
pub fn mesa_accion(
    state: State<'_, AppState>,
    accion: Action,
    como: Option<PlayerId>,
) -> AppResult<()> {
    if !state.hay_partida() && state.hay_mirada() {
        return Err(AppError::new(ErrorCode::Rejected).with("motivo", "espectador"));
    }
    con_sesion(&state, |s| s.accion(accion, como))?;
    guardar_si_toca(&state, false);
    Ok(())
}

/// Cómo va el encuentro (al mejor de varias) y quién empieza la partida.
#[tauri::command]
pub fn mesa_encuentro(state: State<'_, AppState>) -> AppResult<VistaEncuentro> {
    con_sesion(&state, |s| Ok(s.estado_encuentro()))
}

/// En qué puesto acabó cada uno, cuándo y por quién cayó (H1).
#[tauri::command]
pub fn mesa_resumen(state: State<'_, AppState>) -> AppResult<GameSummary> {
    con_sesion(&state, |s| Ok(mesa::summarize(&s.registro)))
}

/// Las partidas terminadas de un deck y cómo le ha ido (H2). Aparte de los
/// detalles de la biblioteca: jugar no cambia la fecha del deck.
#[tauri::command]
pub fn partidas_de_deck(state: State<'_, AppState>, deck: String) -> AppResult<HistorialDeck> {
    partidas::de_deck(&state.db, &deck)
}

/// Todas las partidas terminadas, de todos los decks: una página, de la más
/// reciente a la más antigua (J1).
#[tauri::command]
pub fn partidas_todas(
    state: State<'_, AppState>,
    limite: u32,
    desde: u32,
) -> AppResult<HistorialGeneral> {
    partidas::todas(&state.db, limite, desde)
}

/// Borra una partida del historial.
#[tauri::command]
pub fn partida_borrar(state: State<'_, AppState>, id: String) -> AppResult<()> {
    for sha in partidas::borrar(&state.db, &id)? {
        crate::mesa::imagenes::olvidar_de_historial(&state, &sha);
    }
    Ok(())
}

/// Si esta app es un invitado, le pide al anfitrión lo del banquillo (el
/// anfitrión es quien tiene los mazos) y devuelve por dónde llega la
/// respuesta; si no, `None`.
fn pedir_al_anfitrion(
    state: &AppState,
    pregunta: AlHost,
) -> AppResult<Option<tokio::sync::oneshot::Receiver<Result<VistaBanquillo, String>>>> {
    let mut m = state
        .mesa
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    match m.as_mut().map(|s| &mut s.red) {
        Some(Some(RedSesion::Invitado(i))) => i.pedir_banquillo(pregunta).map(Some),
        _ => Ok(None),
    }
}

/// Lo que contesta el anfitrión, con un tope de espera.
async fn respuesta_del_anfitrion(
    rx: tokio::sync::oneshot::Receiver<Result<VistaBanquillo, String>>,
) -> AppResult<VistaBanquillo> {
    match tokio::time::timeout(std::time::Duration::from_secs(10), rx).await {
        Ok(Ok(Ok(v))) => Ok(v),
        Ok(Ok(Err(motivo))) => Err(AppError::new(ErrorCode::Rejected).with("motivo", motivo)),
        _ => Err(AppError::new(ErrorCode::Network).with("motivo", "sin_respuesta")),
    }
}

/// El mazo y el banquillo de un jugador, entre una partida y la siguiente.
/// Un invitado en red pide el suyo al anfitrión.
#[tauri::command]
pub async fn mesa_banquillo(
    state: State<'_, AppState>,
    jugador: PlayerId,
) -> AppResult<VistaBanquillo> {
    match pedir_al_anfitrion(&state, AlHost::PideBanquillo)? {
        Some(rx) => respuesta_del_anfitrion(rx).await,
        None => con_sesion(&state, |s| s.banquillo(jugador)),
    }
}

/// Cambia cartas entre el mazo y el banquillo de un jugador. En red cada uno
/// cambia el suyo: el invitado se lo manda al anfitrión.
#[tauri::command]
pub async fn mesa_banquillo_cambiar(
    state: State<'_, AppState>,
    jugador: PlayerId,
    sale: Vec<String>,
    entra: Vec<String>,
) -> AppResult<()> {
    match pedir_al_anfitrion(
        &state,
        AlHost::CambiaBanquillo {
            sale: sale.clone(),
            entra: entra.clone(),
        },
    )? {
        Some(rx) => respuesta_del_anfitrion(rx).await.map(|_| ()),
        None => con_sesion(&state, |s| s.cambiar_banquillo(jugador, sale, entra)),
    }
}

/// Cierra la partida terminada y abre la siguiente del encuentro.
#[tauri::command]
pub fn mesa_siguiente_partida(state: State<'_, AppState>) -> AppResult<()> {
    con_sesion(&state, |s| s.siguiente_partida())?;
    guardar_si_toca(&state, true);
    Ok(())
}

/// Guarda la partida ahora (al cerrar la app o salir de la pestaña).
#[tauri::command]
pub fn mesa_guardar(state: State<'_, AppState>) -> AppResult<()> {
    guardar_si_toca(&state, true);
    Ok(())
}

/// Sale de la mesa. Con `guardar`, la partida se queda guardada para
/// seguirla luego; sin él, se termina y se olvida.
#[tauri::command]
pub fn mesa_salir(app: AppHandle, state: State<'_, AppState>, guardar: bool) -> AppResult<()> {
    pantalla_encendida(&app, false);
    if guardar {
        guardar_si_toca(&state, true);
    }
    let mut m = state
        .mesa
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    // Una repetición del historial no es la partida guardada: salir de ella
    // no toca el fichero de la partida a medias.
    let era_repeticion = m
        .as_ref()
        .and_then(|s| s.repeticion.as_ref())
        .is_some_and(|r| r.desde_historial);
    if let Some(s) = m.as_mut() {
        s.cerrar();
    }
    *m = None;
    drop(m);
    if let Ok(mut v) = state.mirada.lock() {
        if let Some(v) = v.as_mut() {
            v.cerrar();
        }
        *v = None;
    }
    // En red, salir de la mesa es salir de la partida.
    // Un invitado que se va estando conectado ya no quiere volver; con la
    // conexión perdida, sí puede (`red/vuelta.rs`).
    let conectado = state.red.con_sala(|s| match s {
        Some(crate::red::Sala::Invitado { conexion, .. }) => {
            conexion.actual.lock().map(|c| c.is_some()).unwrap_or(false)
        }
        _ => false,
    });
    if conectado {
        crate::red::vuelta::olvidar(&state.db)?;
    }
    if let Some(sala) = state.red.quitar_sala() {
        tauri::async_runtime::spawn(sala.cerrar());
    }
    if !guardar && !era_repeticion {
        guardada::borrar(&state.paths.data);
    }
    Ok(())
}

/// Abre una partida del historial para verla (H3). Hace falta que no haya
/// otra partida abierta; la pantalla se suscribe después, como a cualquier
/// mesa.
#[tauri::command]
pub fn repeticion_abrir(state: State<'_, AppState>, id: String) -> AppResult<VistaRepeticion> {
    let rechazo = |m: &str| AppError::new(ErrorCode::Rejected).with("motivo", m);
    if state.hay_partida() {
        return Err(rechazo("partida_abierta"));
    }
    let bytes = partidas::registro(&state.db, &id)?.ok_or_else(|| rechazo("sin_registro"))?;
    let s = Sesion::desde_guardada(guardada::decodificar(&bytes)?)?;
    let v = s.vista_repeticion()?;
    let mut m = state
        .mesa
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    if m.is_some() {
        return Err(rechazo("partida_abierta"));
    }
    *m = Some(s);
    Ok(v)
}

/// Las impresiones de Scryfall de las cartas de la repetición sin imagen
/// propia (no llegó a esta app antes de guardarse la partida): la pantalla
/// las pinta con su original (`mesa_originales`). Con una sala abierta no hace
/// falta: lo que falte se pide por la red.
#[tauri::command]
pub fn repeticion_sin_imagen(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    if state.red.con_sala(|s| s.is_some()) {
        return Ok(Vec::new());
    }
    con_sesion(&state, |s| {
        Ok(crate::mesa::imagenes::sin_imagen(
            &state,
            &[&s.registro.initial, s.partida()],
        ))
    })
}

/// Repite la partida que acaba de terminar, en su sitio.
#[tauri::command]
pub fn repeticion_actual(state: State<'_, AppState>) -> AppResult<VistaRepeticion> {
    con_sesion(&state, |s| {
        if s.partida().end.is_none() {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "sin_terminar"));
        }
        s.entrar_repeticion(false)
    })
}

/// Va a un punto de la repetición (eventos aplicados) viendo la partida como
/// `como` (`None`: todo a la vista).
#[tauri::command]
pub fn repeticion_ir(
    state: State<'_, AppState>,
    pos: u32,
    como: Option<PlayerId>,
) -> AppResult<VistaRepeticion> {
    con_sesion(&state, |s| s.repeticion_ir(pos, como))
}

/// Deja la repetición: vuelve a la partida terminada o, si se abrió del
/// historial, cierra la mesa.
#[tauri::command]
pub fn repeticion_salir(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let del_historial = con_sesion(&state, |s| {
        Ok(s.repeticion.as_ref().is_some_and(|r| r.desde_historial))
    })?;
    if del_historial {
        return mesa_salir(app, state, false);
    }
    con_sesion(&state, |s| {
        s.salir_de_repeticion();
        Ok(())
    })
}

#[tauri::command]
pub async fn mesa_info_carta(state: State<'_, AppState>, carta: CardId) -> AppResult<ReglasCarta> {
    let origen = con_sesion(&state, |s| {
        let p = s.en_pantalla();
        let c = p.cards.get(&carta).ok_or_else(sin_partida)?;
        let (z, i) = p.location(carta).ok_or_else(sin_partida)?;
        if !mesa::visibility::sees(p, c, &z, i, s.mirador()) {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "SinPermiso"));
        }
        Ok(c.origin.clone())
    })?;
    let datos = match &origen.scryfall_id {
        Some(id) => crate::scryfall::cache::leer(&state.db, id)?.map(|(c, _)| c),
        None => None,
    };
    let caras = match &datos {
        Some(d) if !d.card_faces.is_empty() => d
            .card_faces
            .iter()
            .map(|f| CaraReglas {
                nombre: f.name.clone(),
                coste: f.mana_cost.clone(),
                tipo: f.type_line.clone(),
                texto: f.oracle_text.clone(),
                fuerza: f.power.clone(),
                resistencia: f.toughness.clone(),
                lealtad: None,
            })
            .collect(),
        Some(d) => vec![CaraReglas {
            nombre: d.name.clone(),
            coste: d.coste(),
            tipo: d.type_line.clone(),
            texto: d.oracle_text.clone(),
            fuerza: d.power.clone(),
            resistencia: d.toughness.clone(),
            lealtad: d.loyalty.clone(),
        }],
        None => vec![CaraReglas {
            nombre: origen.name.clone(),
            coste: origen.info.cost.clone(),
            tipo: origen.info.kind.clone(),
            texto: None,
            fuerza: origen.info.power.clone(),
            resistencia: origen.info.toughness.clone(),
            lealtad: origen.info.loyalty.clone(),
        }],
    };
    Ok(ReglasCarta {
        nombre: origen.name,
        caras,
    })
}

/// Una carta o ficha de Scryfall lista para crearla en la mesa (fichas que
/// no están en el deck, copiar cartas reales).
#[tauri::command]
pub async fn mesa_origen_scryfall(
    state: State<'_, AppState>,
    scryfall_id: String,
) -> AppResult<CardOrigin> {
    origen_de_scryfall(&state, scryfall_id).await
}

/// Cuántas cartas se aceptan en una petición de originales.
const MAX_ORIGINALES: usize = 1000;

/// **Originales en mi idioma** (E9): resuelve, por orden y a su ritmo, la
/// impresión en `idioma` (o la inglesa) de cada carta de Scryfall de `ids`
/// y avisa de cada una por `mesa://originales` (`OriginalMesa`). Vuelve en
/// seguida; lo ya resuelto se reenvía sin repetir peticiones. Es solo de
/// esta pantalla: no se manda a nadie.
#[tauri::command]
pub fn mesa_originales(app: AppHandle, ids: Vec<String>, idioma: String) -> AppResult<()> {
    use crate::mesa::originales::{idioma_de_cartas, localizar, reclamar, terminar, Toca};
    let idioma = idioma_de_cartas(&idioma)
        .ok_or_else(|| AppError::new(ErrorCode::InvalidInput))?
        .to_string();
    let mut vistos = std::collections::BTreeSet::new();
    let ids: Vec<String> = ids
        .into_iter()
        .filter(|i| imagenes::es_id_scryfall(i) && vistos.insert(i.clone()))
        .take(MAX_ORIGINALES)
        .collect();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        for id in ids {
            match reclamar(&id, &idioma) {
                Toca::Esperar => continue,
                Toca::Reenviar(o) => {
                    let _ = app.emit("mesa://originales", o);
                    continue;
                }
                Toca::Resolver => {}
            }
            let hecho = async {
                let carta = match crate::scryfall::cache::leer(&state.db, &id)? {
                    Some((c, _)) => c,
                    None => {
                        let c = state
                            .scryfall
                            .card(&id)
                            .await?
                            .ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
                        crate::scryfall::cache::guardar(&state.db, &c)?;
                        c
                    }
                };
                localizar(
                    state.scryfall.as_ref(),
                    &imagenes::carpeta(&state),
                    &carta,
                    &idioma,
                )
                .await
            }
            .await;
            match hecho {
                // Sin otra impresión: se queda como está (y se anota, para no
                // preguntar otra vez).
                Ok(caras) => {
                    let caras = caras.unwrap_or_default();
                    terminar(&id, &idioma, Some(caras.clone()));
                    let _ = app.emit(
                        "mesa://originales",
                        crate::mesa::originales::OriginalMesa {
                            scryfall_id: id,
                            idioma: idioma.clone(),
                            caras,
                        },
                    );
                }
                Err(e) => {
                    tracing::warn!("originales de {id}: {e:?}");
                    terminar(&id, &idioma, None);
                }
            }
        }
    });
    Ok(())
}

/// La carta con la que reacciona el fantasma del sparring. Las cartas del
/// fantasma van por nombre (`mesa/assets/sparring/cartas.json`): la primera
/// vez se busca en Scryfall y su id se recuerda en `app_settings`
/// (`mesa.sparring.<nombre>`).
#[tauri::command]
pub async fn mesa_sparring_carta(
    state: State<'_, AppState>,
    nombre: String,
) -> AppResult<CardOrigin> {
    if mesa::sparring::cards::by_name(&nombre).is_none() {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    let clave = format!("mesa.sparring.{nombre}");
    let id = match crate::store::settings::get(&state.db, &clave)? {
        Some(id) if imagenes::es_id_scryfall(&id) => id,
        _ => {
            let col = state
                .scryfall
                .collection(&[crate::scryfall::models::Identifier::Name {
                    name: nombre.clone(),
                }])
                .await?;
            let c = col
                .data
                .into_iter()
                .next()
                .ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
            crate::scryfall::cache::guardar(&state.db, &c)?;
            crate::store::settings::set(&state.db, &clave, &c.id)?;
            c.id
        }
    };
    origen_de_scryfall(&state, id).await
}

/// Una carta de Scryfall como origen de la mesa, con sus imágenes preparadas.
async fn origen_de_scryfall(state: &AppState, scryfall_id: String) -> AppResult<CardOrigin> {
    if !imagenes::es_id_scryfall(&scryfall_id) {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    let api = state.scryfall.as_ref();
    let carta = match crate::scryfall::cache::leer(&state.db, &scryfall_id)? {
        Some((c, _)) => c,
        None => {
            let c = api
                .card(&scryfall_id)
                .await?
                .ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
            crate::scryfall::cache::guardar(&state.db, &c)?;
            c
        }
    };
    let mut caras = Vec::new();
    let n = if carta.is_dfc() { 2 } else { 1 };
    for i in 0..n {
        let Some((url, _)) = carta.print_url(i) else {
            continue;
        };
        let cara = i as u8;
        let ruta = imagenes::ruta_scryfall(state, &scryfall_id, cara);
        if !ruta.exists() {
            let bytes = api.download(&url).await?;
            let img = proxy_core::imaging::decode::decode(&bytes)?;
            imagenes::guardar_scryfall(state, &scryfall_id, cara, &img)?;
        }
        caras.push(ImageRef::Scryfall {
            id: scryfall_id.clone(),
            face: cara,
            url,
        });
    }
    if caras.is_empty() {
        caras.push(ImageRef::Generic);
    }
    let card = proxy_core::model::DeckCard {
        id: String::new(),
        source: proxy_core::model::CardSource::Token {
            scryfall_id: scryfall_id.clone(),
        },
        front: None,
        back: proxy_core::model::BackSpec::DeckDefault,
        edits: Default::default(),
        locked: false,
        meta: Default::default(),
        design: None,
        marca: None,
    };
    Ok(CardOrigin {
        deck_card: String::new(),
        name: carta.name.clone(),
        faces: caras,
        back: ImageRef::Generic,
        scryfall_id: Some(scryfall_id),
        info: crate::mesa::preparar::info_de(&card, Some(&carta)),
    })
}

/// El tapete propio de un deck (`deck: null`: el general).
#[tauri::command]
pub fn mesa_tapete_get(
    state: State<'_, AppState>,
    deck: Option<String>,
) -> AppResult<Option<Tapete>> {
    tapete::propio(&state, deck.as_deref())
}

/// Pone (o quita, con `origen: null`) el tapete de un deck o el general.
#[tauri::command]
pub async fn mesa_tapete_set(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    deck: Option<String>,
    origen: Option<OrigenTapete>,
    velo: u8,
    desenfoque: u8,
) -> AppResult<Option<Tapete>> {
    // Una imagen de Android llega como `content://`: se lee por el sistema y
    // entra al almacén como cualquier otra.
    let origen = match origen {
        Some(OrigenTapete::Fichero { ruta }) if crate::fichero::es_uri(&ruta) => {
            let bytes = crate::fichero::leer_bytes(&app, &ruta, dados::TOPE_IMAGEN)?;
            let img =
                state
                    .blobs
                    .put_bytes(&state.db, &bytes, proxy_core::model::ImageOrigin::Upload)?;
            Some(OrigenTapete::Blob { blob: img.blob })
        }
        otro => otro,
    };
    let t = match origen {
        Some(o) => Some(Tapete {
            blob: tapete::importar(&state, state.scryfall.as_ref(), &o).await?,
            velo: velo.min(90),
            desenfoque: desenfoque.min(20),
        }),
        None => None,
    };
    tapete::guardar(&state, deck.as_deref(), t.as_ref())?;
    Ok(t)
}

/// Cambia solo el velo y el desenfoque del tapete que ya hay.
#[tauri::command]
pub fn mesa_tapete_ajustes(
    state: State<'_, AppState>,
    deck: Option<String>,
    velo: u8,
    desenfoque: u8,
) -> AppResult<()> {
    if let Some(mut t) = tapete::propio(&state, deck.as_deref())? {
        t.velo = velo.min(90);
        t.desenfoque = desenfoque.min(20);
        tapete::guardar(&state, deck.as_deref(), Some(&t))?;
    }
    Ok(())
}

/// Lleva a la partida abierta el tapete que tiene ahora este deck (el suyo o,
/// sin él, el general) para que los demás lo vean: un `CambiarTapete` más.
/// Sin partida o si no ha cambiado, no hace nada. El velo y el desenfoque son
/// de cada pantalla y no viajan.
#[tauri::command]
pub async fn mesa_tapete_partida(state: State<'_, AppState>, deck: String) -> AppResult<()> {
    if !state.hay_partida() {
        return Ok(());
    }
    let nuevo = match tapete::de_deck(&state, &deck)? {
        Some(t) => Some(tapete::para_mesa(&state, &t.blob)?),
        None => None,
    };
    let igual = con_sesion(&state, |s| Ok(s.mi_tapete() == nuevo.as_ref()))?;
    if igual {
        return Ok(());
    }
    con_sesion(&state, |s| {
        s.accion(Action::ChangePlaymat { playmat: nuevo }, None)
    })?;
    guardar_si_toca(&state, false);
    Ok(())
}

/// El aspecto de los dados y la moneda de quien juega.
#[tauri::command]
pub fn mesa_dados_get(state: State<'_, AppState>) -> AppResult<VistaAspectoDados> {
    dados::vista(&state)
}

/// Guarda el aspecto de los dados (la imagen, la que ya tenía o ninguna).
#[tauri::command]
pub fn mesa_dados_set(
    state: State<'_, AppState>,
    aspecto: AspectoDados,
) -> AppResult<VistaAspectoDados> {
    dados::guardar(&state, &aspecto)?;
    dados::vista(&state)
}

/// Pone una imagen del equipo en los dados (o la quita, con `ruta: null`).
#[tauri::command]
pub fn mesa_dados_imagen(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    ruta: Option<String>,
) -> AppResult<VistaAspectoDados> {
    let imagen = match ruta {
        Some(r) => {
            let bytes = crate::fichero::leer_bytes(&app, &r, dados::TOPE_IMAGEN)?;
            Some(dados::importar_imagen_bytes(&state, &bytes)?)
        }
        None => None,
    };
    let aspecto = AspectoDados {
        imagen,
        ..dados::leer(&state)?
    };
    dados::guardar(&state, &aspecto)?;
    dados::vista(&state)
}

/// Las listas para jugar de un deck y cuántas cartas suyas cuentan (para
/// saber si hace falta elegir una: más de las que caben en el formato).
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ListasDeDeck {
    pub listas: Vec<GameList>,
    pub cuentan: u32,
}

#[tauri::command]
pub fn mesa_listas(state: State<'_, AppState>, deck: String) -> AppResult<ListasDeDeck> {
    let d = crate::store::decks::open(&state.db, &deck)?;
    let cuentan = table_sections(&d, None)
        .iter()
        .filter(|(_, s)| {
            matches!(
                s,
                TableSection::Deck | TableSection::Commander | TableSection::Companion
            )
        })
        .count() as u32;
    Ok(ListasDeDeck {
        listas: listas::de_deck(&state.db, &deck)?,
        cuentan,
    })
}

/// Las copias elegibles de un deck con sus datos (de Scryfall o del diseño),
/// para el editor de listas.
#[tauri::command]
pub async fn mesa_lista_cartas(
    state: State<'_, AppState>,
    deck: String,
) -> AppResult<Vec<ListCard>> {
    let d = crate::store::decks::open(&state.db, &deck)?;
    cartas_de_lista(&state, state.scryfall.as_ref(), &d).await
}

/// Lo que está mal (o solo avisa) de una lista para un formato.
#[tauri::command]
pub async fn mesa_lista_comprobar(
    state: State<'_, AppState>,
    deck: String,
    formato: Format,
    lista: GameList,
) -> AppResult<Vec<ListWarning>> {
    let d = crate::store::decks::open(&state.db, &deck)?;
    let cartas = cartas_de_lista(&state, state.scryfall.as_ref(), &d).await?;
    Ok(check(&cartas, &lista, formato))
}

/// Guarda (crea o reemplaza) una lista; devuelve la guardada, con su id.
#[tauri::command]
pub fn mesa_lista_guardar(
    state: State<'_, AppState>,
    deck: String,
    lista: GameList,
) -> AppResult<GameList> {
    listas::guardar(&state.db, &deck, &lista)
}

#[tauri::command]
pub fn mesa_lista_borrar(state: State<'_, AppState>, deck: String, id: String) -> AppResult<()> {
    listas::borrar(&state.db, &deck, &id)
}
