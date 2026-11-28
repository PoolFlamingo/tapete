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
use crate::net::protocol::ToHost;
use crate::net::spectator::SpectatorView;
use crate::scryfall::client::CardApi;
use crate::state::AppState;
use crate::store::game_lists;
use crate::store::games::{self, DeckHistory, GeneralHistory};
use crate::table::dice::{self, DiceLook, DiceLookView};
use crate::table::images;
use crate::table::matches::{MatchView, SideboardView};
use crate::table::playmat::{self, Playmat, PlaymatSource};
use crate::table::replay::ReplayView;
use crate::table::saved_game::{self, SavedGameSummary};
use crate::table::session::{NetSession, Session, TableConfig, TableMessage};
use crate::table::setup::{list_cards, table_deck};

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableProgressEvent {
    pub job_id: u32,
    /// Qué deck se prepara (de `mazos`).
    #[serde(rename = "mazo")]
    pub deck: u32,
    #[serde(rename = "mazos")]
    pub decks: u32,
    /// Cartas preparadas de ese deck.
    #[serde(rename = "hechas")]
    pub done_count: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableDoneEvent {
    pub job_id: u32,
    pub error: Option<AppError>,
}

/// Si hay una partida abierta y, si no, si hay una guardada para seguir.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableState {
    #[serde(rename = "abierta")]
    pub open: bool,
    /// Los decks de la partida abierta (para «Editar este deck»).
    pub deck_ids: Vec<String>,
    #[serde(rename = "guardada")]
    pub saved_game: Option<SavedGameSummary>,
}

/// El texto de reglas de una carta de la mesa («Inspeccionar»).
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardRules {
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(rename = "caras")]
    pub faces: Vec<FaceRules>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FaceRules {
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(rename = "coste")]
    pub cost: Option<String>,
    #[serde(rename = "tipo")]
    pub kind: Option<String>,
    #[serde(rename = "texto")]
    pub text: Option<String>,
    #[serde(rename = "fuerza")]
    pub power: Option<String>,
    #[serde(rename = "resistencia")]
    pub toughness: Option<String>,
    #[serde(rename = "lealtad")]
    pub loyalty: Option<String>,
}

fn no_game() -> AppError {
    AppError::new(ErrorCode::NotFound).with("motivo", "sin_partida")
}

fn with_session<T>(state: &AppState, f: impl FnOnce(&mut Session) -> AppResult<T>) -> AppResult<T> {
    let mut m = state
        .table
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    let s = m.as_mut().ok_or_else(no_game)?;
    f(s)
}

/// Guarda la partida en su fichero (sin bloquear por un fallo de disco).
pub(crate) fn save_if_due(state: &AppState, force: bool) {
    let Ok(mut m) = state.table.lock() else {
        return;
    };
    let Some(s) = m.as_mut() else { return };
    // La partida de un invitado la guarda su anfitrión.
    if !s.savable() {
        return;
    }
    let now = crate::table::session::now_ms();
    let old = s.unsaved > 0 && now.saturating_sub(s.saved_ms) >= saved_game::EVERY_MS;
    if force || old || s.unsaved >= saved_game::EVERY {
        match saved_game::save(&state.paths.data, s) {
            Ok(()) => {
                s.unsaved = 0;
                s.saved_ms = now;
            }
            Err(e) => tracing::warn!(codigo = ?e.code, "no se pudo guardar la partida"),
        }
    }
}

/// La lista para jugar de un jugador, comprobada. Sin lista, el deck entero,
/// salvo que tenga más cartas de las que caben en el formato: entonces hay que
/// elegir una (`motivo: falta_lista`). Una lista que no vale para el formato
/// no deja empezar (`motivo: lista`).
async fn playable_list(
    state: &AppState,
    deck: &Deck,
    id: Option<&str>,
    format: Format,
) -> AppResult<Option<GameList>> {
    let bad = |reason: &str| AppError::new(ErrorCode::InvalidInput).with("motivo", reason);
    let Some(id) = id else {
        let counted = table_sections(deck, None)
            .iter()
            .filter(|(_, s)| {
                matches!(
                    s,
                    TableSection::Deck | TableSection::Commander | TableSection::Companion
                )
            })
            .count() as u32;
        if DeckRules::from(format).is_some_and(|c| c.requires_list(counted)) {
            return Err(bad("falta_lista"));
        }
        return Ok(None);
    };
    let list = game_lists::one(&state.db, &deck.id, id)?.ok_or_else(|| bad("lista"))?;
    let cards = list_cards(state, state.scryfall.as_ref(), deck).await?;
    if check(&cards, &list, format)
        .iter()
        .any(ListWarning::prevents)
    {
        return Err(bad("lista"));
    }
    Ok(Some(list))
}

/// De qué trabajo y de qué deck es el progreso que se emite.
#[derive(Debug, Clone, Copy)]
pub struct Progress {
    pub job_id: u32,
    pub deck: u32,
    pub decks: u32,
}

/// Prepara un deck para la mesa (con su lista y su tapete), emitiendo
/// `mesa://progress`.
pub async fn prepare_deck(
    app: &AppHandle,
    state: &AppState,
    p: Progress,
    deck_id: &str,
    list: Option<&str>,
    format: Format,
) -> AppResult<mesa::setup::TableDeck> {
    let deck = crate::store::decks::open(&state.db, deck_id)?;
    let app2 = app.clone();
    let progress = move |done_count: u32, total: u32| {
        let _ = app2.emit(
            "mesa://progress",
            TableProgressEvent {
                job_id: p.job_id,
                deck: p.deck,
                decks: p.decks,
                done_count,
                total,
            },
        );
    };
    let list = playable_list(state, &deck, list, format).await?;
    let mut m = table_deck(
        state,
        state.scryfall.as_ref(),
        &deck,
        list.as_ref(),
        &progress,
    )
    .await?;
    if let Some(t) = playmat::of_deck(state, deck_id)? {
        m.playmat = playmat::for_table(state, &t.blob).ok();
    }
    Ok(m)
}

/// Prepara los decks y abre la partida (un trabajo largo con progreso:
/// pintar las cartas diseñadas puede tardar la primera vez).
async fn open(
    app: &AppHandle,
    state: &AppState,
    job_id: u32,
    config: TableConfig,
) -> AppResult<()> {
    let mut decks = Vec::new();
    let n = config.players.len() as u32;
    for (i, j) in config.players.iter().enumerate() {
        let progress = Progress {
            job_id,
            deck: i as u32,
            decks: n,
        };
        decks.push(
            prepare_deck(
                app,
                state,
                progress,
                &j.deck_id,
                j.list.as_deref(),
                config.format,
            )
            .await?,
        );
    }
    let s = Session::create(config, decks)?;
    saved_game::save(&state.paths.data, &s)?;
    let mut m = state
        .table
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
pub(crate) fn spawn_job<F>(app: AppHandle, job_id: u32, job: F)
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    let inner = tauri::async_runtime::spawn(job);
    tauri::async_runtime::spawn(async move {
        if let Err(e) = inner.await {
            tracing::error!(job_id, error = %e, "el trabajo de la mesa terminó sin avisar");
            app.state::<AppState>().jobs.unregister(job_id);
            let _ = app.emit(
                "mesa://done",
                TableDoneEvent {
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
pub fn table_start(app: AppHandle, state: State<'_, AppState>, config: TableConfig) -> u32 {
    let (job_id, _) = state.jobs.register();
    spawn_job(app.clone(), job_id, async move {
        let current_state = app.state::<AppState>();
        let r = {
            let _job_guard = current_state.start_job();
            open(&app, &current_state, job_id, config).await
        };
        current_state.jobs.unregister(job_id);
        let _ = app.emit(
            "mesa://done",
            TableDoneEvent {
                job_id,
                error: r.err(),
            },
        );
    });
    job_id
}

/// Las imágenes de una partida guardada que ya no están en la caché.
fn missing_images(state: &AppState, g: &saved_game::SavedGame) -> bool {
    let is_missing = |r: &ImageRef| match r {
        ImageRef::Custom { sha256, .. } => !images::custom_path(state, sha256).exists(),
        ImageRef::Scryfall { id, face, .. } => !images::scryfall_path(state, id, *face).exists(),
        ImageRef::Generic => false,
    };
    g.decks.iter().any(|m| {
        is_missing(&m.back)
            || m.cards
                .iter()
                .any(|c| c.origin.faces.iter().any(is_missing) || is_missing(&c.origin.back))
    })
}

async fn resume(app: &AppHandle, state: &AppState, job_id: u32) -> AppResult<()> {
    let g = saved_game::read(&state.paths.data)?.ok_or_else(no_game)?;
    // Si se borró la caché, se vuelven a preparar (salen las mismas).
    if missing_images(state, &g) {
        let n = g.config.players.len() as u32;
        for (i, j) in g.config.players.iter().enumerate() {
            let Ok(deck) = crate::store::decks::open(&state.db, &j.deck_id) else {
                continue;
            };
            let app2 = app.clone();
            let progress = move |done_count: u32, total: u32| {
                let _ = app2.emit(
                    "mesa://progress",
                    TableProgressEvent {
                        job_id,
                        deck: i as u32,
                        decks: n,
                        done_count,
                        total,
                    },
                );
            };
            // La lista pudo borrarse después: solo cambia qué imágenes se preparan.
            let list = match &j.list {
                Some(id) => game_lists::one(&state.db, &j.deck_id, id)?,
                None => None,
            };
            table_deck(
                state,
                state.scryfall.as_ref(),
                &deck,
                list.as_ref(),
                &progress,
            )
            .await?;
        }
    }
    let s = saved_game::session(g)?;
    let mut m = state
        .table
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    *m = Some(s);
    Ok(())
}

/// Sigue la partida guardada (un trabajo, por si hay que volver a preparar
/// las imágenes).
#[tauri::command]
pub fn table_resume(app: AppHandle, state: State<'_, AppState>) -> u32 {
    let (job_id, _) = state.jobs.register();
    spawn_job(app.clone(), job_id, async move {
        let current_state = app.state::<AppState>();
        let r = {
            let _job_guard = current_state.start_job();
            resume(&app, &current_state, job_id).await
        };
        current_state.jobs.unregister(job_id);
        let _ = app.emit(
            "mesa://done",
            TableDoneEvent {
                job_id,
                error: r.err(),
            },
        );
    });
    job_id
}

#[tauri::command]
pub fn table_state(state: State<'_, AppState>) -> AppResult<TableState> {
    let open = state.has_game() || state.has_spectator();
    let deck_ids = state
        .table
        .lock()
        .ok()
        .and_then(|m| {
            m.as_ref()
                .map(|s| s.config.players.iter().map(|j| j.deck_id.clone()).collect())
        })
        .unwrap_or_default();
    let saved_game = if open {
        None
    } else {
        match saved_game::read(&state.paths.data) {
            Ok(Some(g)) => saved_game::summary(&g).ok(),
            Ok(None) => None,
            // Una guardada que no se entiende no impide empezar otra.
            Err(e) => {
                tracing::warn!(codigo = ?e.code, "partida guardada ilegible");
                None
            }
        }
    };
    Ok(TableState {
        open,
        deck_ids,
        saved_game,
    })
}

/// La pantalla se suscribe a la mesa: recibe la vista y luego los parches.
/// Con lo que ve un espectador, si lo es (`None`: no hay mirada).
fn with_spectator_view<T>(state: &AppState, f: impl FnOnce(&mut SpectatorView) -> T) -> Option<T> {
    let mut m = state.spectator.lock().ok()?;
    m.as_mut().map(f)
}

/// Que la pantalla del móvil no se apague mientras haya una mesa abierta (y
/// que vuelva a hacerlo al salir). Un fallo solo se apunta: no impide jugar.
fn keep_screen_on(app: &AppHandle, on: bool) {
    if let Err(e) = crate::android::keep_screen_on(app, crate::android::ScreenUse::Table, on) {
        tracing::warn!("pantalla encendida ({on}): {e:?}");
    }
}

#[tauri::command]
pub fn table_subscribe(
    app: AppHandle,
    state: State<'_, AppState>,
    channel: Channel<TableMessage>,
) -> AppResult<()> {
    // Cualquier mesa que se mira (local, en red, de espectador o repetición).
    keep_screen_on(&app, true);
    if !state.has_game() {
        if let Some(()) = with_spectator_view(&state, |v| v.subscribe(channel.clone())) {
            return Ok(());
        }
    }
    with_session(&state, |s| {
        s.subscribe(channel);
        Ok(())
    })
}

#[tauri::command]
pub fn table_view(state: State<'_, AppState>) -> AppResult<TableView> {
    if !state.has_game() {
        if let Some(v) = with_spectator_view(&state, |v| v.view.clone()) {
            return Ok(v);
        }
    }
    with_session(&state, |s| Ok(s.view()))
}

/// Pasa a mirar (y a jugar) como otro jugador de la partida local. En red,
/// `Rejected { motivo: "red" }`.
#[tauri::command]
pub fn table_view_as(state: State<'_, AppState>, player: PlayerId) -> AppResult<()> {
    with_session(&state, |s| s.switch_me(player))
}

#[tauri::command]
pub fn table_action(
    state: State<'_, AppState>,
    action: Action,
    as_player: Option<PlayerId>,
) -> AppResult<()> {
    if !state.has_game() && state.has_spectator() {
        return Err(AppError::new(ErrorCode::Rejected).with("motivo", "espectador"));
    }
    with_session(&state, |s| s.action(action, as_player))?;
    save_if_due(&state, false);
    Ok(())
}

/// Cómo va el encuentro (al mejor de varias) y quién empieza la partida.
#[tauri::command]
pub fn table_match(state: State<'_, AppState>) -> AppResult<MatchView> {
    with_session(&state, |s| Ok(s.match_view()))
}

/// En qué puesto acabó cada uno, cuándo y por quién cayó (H1).
#[tauri::command]
pub fn table_summary(state: State<'_, AppState>) -> AppResult<GameSummary> {
    with_session(&state, |s| Ok(mesa::summarize(&s.log)))
}

/// Las partidas terminadas de un deck y cómo le ha ido (H2). Aparte de los
/// detalles de la biblioteca: jugar no cambia la fecha del deck.
#[tauri::command]
pub fn deck_games(state: State<'_, AppState>, deck: String) -> AppResult<DeckHistory> {
    games::of_deck(&state.db, &deck)
}

/// Todas las partidas terminadas, de todos los decks: una página, de la más
/// reciente a la más antigua (J1).
#[tauri::command]
pub fn all_games(state: State<'_, AppState>, limit: u32, from: u32) -> AppResult<GeneralHistory> {
    games::all(&state.db, limit, from)
}

/// Borra una partida del historial.
#[tauri::command]
pub fn game_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    for sha in games::remove(&state.db, &id)? {
        crate::table::images::forget_from_history(&state, &sha);
    }
    Ok(())
}

/// Si esta app es un invitado, le pide al anfitrión lo del banquillo (el
/// anfitrión es quien tiene los mazos) y devuelve por dónde llega la
/// respuesta; si no, `None`.
fn ask_host(
    state: &AppState,
    question: ToHost,
) -> AppResult<Option<tokio::sync::oneshot::Receiver<Result<SideboardView, String>>>> {
    let mut m = state
        .table
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    match m.as_mut().map(|s| &mut s.net) {
        Some(Some(NetSession::Guest(i))) => i.ask_sideboard(question).map(Some),
        _ => Ok(None),
    }
}

/// Lo que contesta el anfitrión, con un tope de espera.
async fn host_reply(
    rx: tokio::sync::oneshot::Receiver<Result<SideboardView, String>>,
) -> AppResult<SideboardView> {
    match tokio::time::timeout(std::time::Duration::from_secs(10), rx).await {
        Ok(Ok(Ok(v))) => Ok(v),
        Ok(Ok(Err(reason))) => Err(AppError::new(ErrorCode::Rejected).with("motivo", reason)),
        _ => Err(AppError::new(ErrorCode::Network).with("motivo", "sin_respuesta")),
    }
}

/// El mazo y el banquillo de un jugador, entre una partida y la siguiente.
/// Un invitado en red pide el suyo al anfitrión.
#[tauri::command]
pub async fn table_sideboard(
    state: State<'_, AppState>,
    player: PlayerId,
) -> AppResult<SideboardView> {
    match ask_host(&state, ToHost::AskSideboard)? {
        Some(rx) => host_reply(rx).await,
        None => with_session(&state, |s| s.sideboard(player)),
    }
}

/// Cambia cartas entre el mazo y el banquillo de un jugador. En red cada uno
/// cambia el suyo: el invitado se lo manda al anfitrión.
#[tauri::command]
pub async fn table_sideboard_swap(
    state: State<'_, AppState>,
    player: PlayerId,
    leaves: Vec<String>,
    enters: Vec<String>,
) -> AppResult<()> {
    match ask_host(
        &state,
        ToHost::SwapSideboard {
            leaves: leaves.clone(),
            enters: enters.clone(),
        },
    )? {
        Some(rx) => host_reply(rx).await.map(|_| ()),
        None => with_session(&state, |s| s.swap_sideboard(player, leaves, enters)),
    }
}

/// Cierra la partida terminada y abre la siguiente del encuentro.
#[tauri::command]
pub fn table_next_game(state: State<'_, AppState>) -> AppResult<()> {
    with_session(&state, |s| s.next_game())?;
    save_if_due(&state, true);
    Ok(())
}

/// Guarda la partida ahora (al cerrar la app o salir de la pestaña).
#[tauri::command]
pub fn table_save(state: State<'_, AppState>) -> AppResult<()> {
    save_if_due(&state, true);
    Ok(())
}

/// Sale de la mesa. Con `guardar`, la partida se queda guardada para
/// seguirla luego; sin él, se termina y se olvida.
#[tauri::command]
pub fn table_leave(app: AppHandle, state: State<'_, AppState>, save: bool) -> AppResult<()> {
    keep_screen_on(&app, false);
    if save {
        save_if_due(&state, true);
    }
    let mut m = state
        .table
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    // Una repetición del historial no es la partida guardada: salir de ella
    // no toca el fichero de la partida a medias.
    let was_replay = m
        .as_ref()
        .and_then(|s| s.replay.as_ref())
        .is_some_and(|r| r.from_history);
    if let Some(s) = m.as_mut() {
        s.close();
    }
    *m = None;
    drop(m);
    if let Ok(mut v) = state.spectator.lock() {
        if let Some(v) = v.as_mut() {
            v.close();
        }
        *v = None;
    }
    // En red, salir de la mesa es salir de la partida.
    // Un invitado que se va estando conectado ya no quiere volver; con la
    // conexión perdida, sí puede (`red/vuelta.rs`).
    let connected = state.net.with_room(|s| match s {
        Some(crate::net::Room::Guest { connection, .. }) => connection
            .current
            .lock()
            .map(|c| c.is_some())
            .unwrap_or(false),
        _ => false,
    });
    if connected {
        crate::net::rejoin::forget(&state.db)?;
    }
    if let Some(room) = state.net.take_room() {
        tauri::async_runtime::spawn(room.close());
    }
    if !save && !was_replay {
        saved_game::erase(&state.paths.data);
    }
    Ok(())
}

/// Abre una partida del historial para verla (H3). Hace falta que no haya
/// otra partida abierta; la pantalla se suscribe después, como a cualquier
/// mesa.
#[tauri::command]
pub fn replay_open(state: State<'_, AppState>, id: String) -> AppResult<ReplayView> {
    let rejection = |m: &str| AppError::new(ErrorCode::Rejected).with("motivo", m);
    if state.has_game() {
        return Err(rejection("partida_abierta"));
    }
    let bytes = games::log(&state.db, &id)?.ok_or_else(|| rejection("sin_registro"))?;
    let s = Session::from_saved(saved_game::decode(&bytes)?)?;
    let v = s.replay_view()?;
    let mut m = state
        .table
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    if m.is_some() {
        return Err(rejection("partida_abierta"));
    }
    *m = Some(s);
    Ok(v)
}

/// Las impresiones de Scryfall de las cartas de la repetición sin imagen
/// propia (no llegó a esta app antes de guardarse la partida): la pantalla
/// las pinta con su original (`mesa_originales`). Con una sala abierta no hace
/// falta: lo que falte se pide por la red.
#[tauri::command]
pub fn replay_missing_images(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    if state.net.with_room(|s| s.is_some()) {
        return Ok(Vec::new());
    }
    with_session(&state, |s| {
        Ok(crate::table::images::missing_images_of(
            &state,
            &[&s.log.initial, s.game()],
        ))
    })
}

/// Repite la partida que acaba de terminar, en su sitio.
#[tauri::command]
pub fn replay_current(state: State<'_, AppState>) -> AppResult<ReplayView> {
    with_session(&state, |s| {
        if s.game().end.is_none() {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "sin_terminar"));
        }
        s.enter_replay(false)
    })
}

/// Va a un punto de la repetición (eventos aplicados) viendo la partida como
/// `como` (`None`: todo a la vista).
#[tauri::command]
pub fn replay_seek(
    state: State<'_, AppState>,
    pos: u32,
    as_player: Option<PlayerId>,
) -> AppResult<ReplayView> {
    with_session(&state, |s| s.replay_seek(pos, as_player))
}

/// Deja la repetición: vuelve a la partida terminada o, si se abrió del
/// historial, cierra la mesa.
#[tauri::command]
pub fn replay_leave(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let from_history = with_session(&state, |s| {
        Ok(s.replay.as_ref().is_some_and(|r| r.from_history))
    })?;
    if from_history {
        return table_leave(app, state, false);
    }
    with_session(&state, |s| {
        s.exit_replay();
        Ok(())
    })
}

#[tauri::command]
pub async fn table_card_info(state: State<'_, AppState>, card: CardId) -> AppResult<CardRules> {
    let origin = with_session(&state, |s| {
        let p = s.on_screen();
        let c = p.cards.get(&card).ok_or_else(no_game)?;
        let (z, i) = p.location(card).ok_or_else(no_game)?;
        if !mesa::visibility::sees(p, c, &z, i, s.viewer()) {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "SinPermiso"));
        }
        Ok(c.origin.clone())
    })?;
    let data = match &origin.scryfall_id {
        Some(id) => crate::scryfall::cache::read(&state.db, id)?.map(|(c, _)| c),
        None => None,
    };
    let faces = match &data {
        Some(d) if !d.card_faces.is_empty() => d
            .card_faces
            .iter()
            .map(|f| FaceRules {
                name: f.name.clone(),
                cost: f.mana_cost.clone(),
                kind: f.type_line.clone(),
                text: f.oracle_text.clone(),
                power: f.power.clone(),
                toughness: f.toughness.clone(),
                loyalty: None,
            })
            .collect(),
        Some(d) => vec![FaceRules {
            name: d.name.clone(),
            cost: d.cost(),
            kind: d.type_line.clone(),
            text: d.oracle_text.clone(),
            power: d.power.clone(),
            toughness: d.toughness.clone(),
            loyalty: d.loyalty.clone(),
        }],
        None => vec![FaceRules {
            name: origin.name.clone(),
            cost: origin.info.cost.clone(),
            kind: origin.info.kind.clone(),
            text: None,
            power: origin.info.power.clone(),
            toughness: origin.info.toughness.clone(),
            loyalty: origin.info.loyalty.clone(),
        }],
    };
    Ok(CardRules {
        name: origin.name,
        faces,
    })
}

/// Una carta o ficha de Scryfall lista para crearla en la mesa (fichas que
/// no están en el deck, copiar cartas reales).
#[tauri::command]
pub async fn table_scryfall_origin(
    state: State<'_, AppState>,
    scryfall_id: String,
) -> AppResult<CardOrigin> {
    scryfall_origin(&state, scryfall_id).await
}

/// Cuántas cartas se aceptan en una petición de originales.
const MAX_ORIGINALS: usize = 1000;

/// **Originales en mi idioma** (E9): resuelve, por orden y a su ritmo, la
/// impresión en `idioma` (o la inglesa) de cada carta de Scryfall de `ids`
/// y avisa de cada una por `mesa://originales` (`OriginalMesa`). Vuelve en
/// seguida; lo ya resuelto se reenvía sin repetir peticiones. Es solo de
/// esta pantalla: no se manda a nadie.
#[tauri::command]
pub fn table_originals(app: AppHandle, ids: Vec<String>, language: String) -> AppResult<()> {
    use crate::table::originals::{card_language_for, claim, finish, localize, Claim};
    let language = card_language_for(&language)
        .ok_or_else(|| AppError::new(ErrorCode::InvalidInput))?
        .to_string();
    let mut seen = std::collections::BTreeSet::new();
    let ids: Vec<String> = ids
        .into_iter()
        .filter(|i| images::is_scryfall_id(i) && seen.insert(i.clone()))
        .take(MAX_ORIGINALS)
        .collect();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        for id in ids {
            match claim(&id, &language) {
                Claim::Wait => continue,
                Claim::Resend(o) => {
                    let _ = app.emit("mesa://originales", o);
                    continue;
                }
                Claim::Resolve => {}
            }
            let done = async {
                let card = match crate::scryfall::cache::read(&state.db, &id)? {
                    Some((c, _)) => c,
                    None => {
                        let c = state
                            .scryfall
                            .card(&id)
                            .await?
                            .ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
                        crate::scryfall::cache::save(&state.db, &c)?;
                        c
                    }
                };
                localize(
                    state.scryfall.as_ref(),
                    &images::folder(&state),
                    &card,
                    &language,
                )
                .await
            }
            .await;
            match done {
                // Sin otra impresión: se queda como está (y se anota, para no
                // preguntar otra vez).
                Ok(faces) => {
                    let faces = faces.unwrap_or_default();
                    finish(&id, &language, Some(faces.clone()));
                    let _ = app.emit(
                        "mesa://originales",
                        crate::table::originals::TableOriginal {
                            scryfall_id: id,
                            language: language.clone(),
                            faces,
                        },
                    );
                }
                Err(e) => {
                    tracing::warn!("originales de {id}: {e:?}");
                    finish(&id, &language, None);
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
pub async fn table_sparring_card(
    state: State<'_, AppState>,
    name: String,
) -> AppResult<CardOrigin> {
    if mesa::sparring::cards::by_name(&name).is_none() {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    let key = format!("mesa.sparring.{name}");
    let id = match crate::store::settings::get(&state.db, &key)? {
        Some(id) if images::is_scryfall_id(&id) => id,
        _ => {
            let col = state
                .scryfall
                .collection(&[crate::scryfall::models::Identifier::Name { name: name.clone() }])
                .await?;
            let c = col
                .data
                .into_iter()
                .next()
                .ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
            crate::scryfall::cache::save(&state.db, &c)?;
            crate::store::settings::set(&state.db, &key, &c.id)?;
            c.id
        }
    };
    scryfall_origin(&state, id).await
}

/// Una carta de Scryfall como origen de la mesa, con sus imágenes preparadas.
async fn scryfall_origin(state: &AppState, scryfall_id: String) -> AppResult<CardOrigin> {
    if !images::is_scryfall_id(&scryfall_id) {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    let api = state.scryfall.as_ref();
    let card = match crate::scryfall::cache::read(&state.db, &scryfall_id)? {
        Some((c, _)) => c,
        None => {
            let c = api
                .card(&scryfall_id)
                .await?
                .ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
            crate::scryfall::cache::save(&state.db, &c)?;
            c
        }
    };
    let mut faces = Vec::new();
    let n = if card.is_dfc() { 2 } else { 1 };
    for i in 0..n {
        let Some((url, _)) = card.print_url(i) else {
            continue;
        };
        let face = i as u8;
        let path = images::scryfall_path(state, &scryfall_id, face);
        if !path.exists() {
            let bytes = api.download(&url).await?;
            let img = proxy_core::imaging::decode::decode(&bytes)?;
            images::save_scryfall(state, &scryfall_id, face, &img)?;
        }
        faces.push(ImageRef::Scryfall {
            id: scryfall_id.clone(),
            face,
            url,
        });
    }
    if faces.is_empty() {
        faces.push(ImageRef::Generic);
    }
    let deck_card = proxy_core::model::DeckCard {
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
        mark: None,
    };
    Ok(CardOrigin {
        deck_card: String::new(),
        name: card.name.clone(),
        faces,
        back: ImageRef::Generic,
        scryfall_id: Some(scryfall_id),
        info: crate::table::setup::info_of(&deck_card, Some(&card)),
    })
}

/// El tapete propio de un deck (`deck: null`: el general).
#[tauri::command]
pub fn table_playmat_get(
    state: State<'_, AppState>,
    deck: Option<String>,
) -> AppResult<Option<Playmat>> {
    playmat::own(&state, deck.as_deref())
}

/// Pone (o quita, con `origen: null`) el tapete de un deck o el general.
#[tauri::command]
pub async fn table_playmat_set(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    deck: Option<String>,
    origin: Option<PlaymatSource>,
    veil: u8,
    blur: u8,
) -> AppResult<Option<Playmat>> {
    // Una imagen de Android llega como `content://`: se lee por el sistema y
    // entra al almacén como cualquier otra.
    let origin = match origin {
        Some(PlaymatSource::File { path }) if crate::file_access::is_uri(&path) => {
            let bytes = crate::file_access::read_bytes(&app, &path, dice::IMAGE_CAP)?;
            let img =
                state
                    .blobs
                    .put_bytes(&state.db, &bytes, proxy_core::model::ImageOrigin::Upload)?;
            Some(PlaymatSource::Blob { blob: img.blob })
        }
        other => other,
    };
    let t = match origin {
        Some(o) => Some(Playmat {
            blob: playmat::import_file(&state, state.scryfall.as_ref(), &o).await?,
            veil: veil.min(90),
            blur: blur.min(20),
        }),
        None => None,
    };
    playmat::save(&state, deck.as_deref(), t.as_ref())?;
    Ok(t)
}

/// Cambia solo el velo y el desenfoque del tapete que ya hay.
#[tauri::command]
pub fn table_playmat_settings(
    state: State<'_, AppState>,
    deck: Option<String>,
    veil: u8,
    blur: u8,
) -> AppResult<()> {
    if let Some(mut t) = playmat::own(&state, deck.as_deref())? {
        t.veil = veil.min(90);
        t.blur = blur.min(20);
        playmat::save(&state, deck.as_deref(), Some(&t))?;
    }
    Ok(())
}

/// Lleva a la partida abierta el tapete que tiene ahora este deck (el suyo o,
/// sin él, el general) para que los demás lo vean: un `CambiarTapete` más.
/// Sin partida o si no ha cambiado, no hace nada. El velo y el desenfoque son
/// de cada pantalla y no viajan.
#[tauri::command]
pub async fn table_playmat_in_game(state: State<'_, AppState>, deck: String) -> AppResult<()> {
    if !state.has_game() {
        return Ok(());
    }
    let fresh = match playmat::of_deck(&state, &deck)? {
        Some(t) => Some(playmat::for_table(&state, &t.blob)?),
        None => None,
    };
    let same = with_session(&state, |s| Ok(s.my_playmat() == fresh.as_ref()))?;
    if same {
        return Ok(());
    }
    with_session(&state, |s| {
        s.action(Action::ChangePlaymat { playmat: fresh }, None)
    })?;
    save_if_due(&state, false);
    Ok(())
}

/// El aspecto de los dados y la moneda de quien juega.
#[tauri::command]
pub fn table_dice_get(state: State<'_, AppState>) -> AppResult<DiceLookView> {
    dice::view(&state)
}

/// Guarda el aspecto de los dados (la imagen, la que ya tenía o ninguna).
#[tauri::command]
pub fn table_dice_set(state: State<'_, AppState>, look: DiceLook) -> AppResult<DiceLookView> {
    dice::save(&state, &look)?;
    dice::view(&state)
}

/// Pone una imagen del equipo en los dados (o la quita, con `ruta: null`).
#[tauri::command]
pub fn table_dice_image(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
) -> AppResult<DiceLookView> {
    let image = match path {
        Some(r) => {
            let bytes = crate::file_access::read_bytes(&app, &r, dice::IMAGE_CAP)?;
            Some(dice::import_image_bytes(&state, &bytes)?)
        }
        None => None,
    };
    let look = DiceLook {
        image,
        ..dice::read(&state)?
    };
    dice::save(&state, &look)?;
    dice::view(&state)
}

/// Las listas para jugar de un deck y cuántas cartas suyas cuentan (para
/// saber si hace falta elegir una: más de las que caben en el formato).
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeckGameLists {
    #[serde(rename = "listas")]
    pub lists: Vec<GameList>,
    #[serde(rename = "cuentan")]
    pub counted: u32,
}

#[tauri::command]
pub fn table_lists(state: State<'_, AppState>, deck: String) -> AppResult<DeckGameLists> {
    let d = crate::store::decks::open(&state.db, &deck)?;
    let counted = table_sections(&d, None)
        .iter()
        .filter(|(_, s)| {
            matches!(
                s,
                TableSection::Deck | TableSection::Commander | TableSection::Companion
            )
        })
        .count() as u32;
    Ok(DeckGameLists {
        lists: game_lists::of_deck(&state.db, &deck)?,
        counted,
    })
}

/// Las copias elegibles de un deck con sus datos (de Scryfall o del diseño),
/// para el editor de listas.
#[tauri::command]
pub async fn table_list_cards(
    state: State<'_, AppState>,
    deck: String,
) -> AppResult<Vec<ListCard>> {
    let d = crate::store::decks::open(&state.db, &deck)?;
    list_cards(&state, state.scryfall.as_ref(), &d).await
}

/// Lo que está mal (o solo avisa) de una lista para un formato.
#[tauri::command]
pub async fn table_list_check(
    state: State<'_, AppState>,
    deck: String,
    format: Format,
    list: GameList,
) -> AppResult<Vec<ListWarning>> {
    let d = crate::store::decks::open(&state.db, &deck)?;
    let cards = list_cards(&state, state.scryfall.as_ref(), &d).await?;
    Ok(check(&cards, &list, format))
}

/// Guarda (crea o reemplaza) una lista; devuelve la guardada, con su id.
#[tauri::command]
pub fn table_list_save(
    state: State<'_, AppState>,
    deck: String,
    list: GameList,
) -> AppResult<GameList> {
    game_lists::save(&state.db, &deck, &list)
}

#[tauri::command]
pub fn table_list_delete(state: State<'_, AppState>, deck: String, id: String) -> AppResult<()> {
    game_lists::remove(&state.db, &deck, &id)
}
