//! Pasar decks a otro equipo (`pasar/`), compartir y abrir el `.pbdeck` con
//! las mismas opciones: optimizado, en calidad original o sin proxies, y qué
//! hacer si el deck ya existe aquí. Los comandos solo lanzan y consultan; lo que pasa lo cuenta el
//! estado (`pasar://receptor`, `pasar://emisor`, `pasar://cerca`).

use std::path::PathBuf;

use proxy_core::model::Deck;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::fichero;
use crate::package::{self, Modo, Opciones};
use crate::pasar::discover::Search;
use crate::pasar::types::{
    Choice, Decision, ImagesDone, ImagesProgress, ImportedPackage, NearbyDevice, OfferedDeck,
    PackageInfo, ReadPackage, ReceiverState, Resolution, SendTarget, SenderState,
};
use crate::pasar::{self, lock, TransferEnv};
use crate::state::AppState;
use crate::store::decks;

// ── Recibir ─────────────────────────────────────────────────────────────

/// Abre «Recibir»: el código, su QR y, si se puede, el anuncio en la red
/// local durante 15 minutos. Da `Cancelled` si se cierra antes de terminar.
#[tauri::command]
pub async fn transfer_receive_open(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<ReceiverState> {
    let ep = state.red.node().await?;
    let nickname = pasar::device_name(&app);
    let with_relay = crate::red::node::relay_from_env() != crate::red::node::Relay::None;
    pasar::receive::open(&app, ep, &nickname, with_relay).await
}

/// El nombre con el que este equipo se presenta a los demás. `async`: en
/// Android pregunta al Kotlin, que no puede esperar en el hilo principal.
#[tauri::command]
pub async fn transfer_name(app: AppHandle) -> String {
    pasar::device_name(&app)
}

/// Lo cambia (vacío: el de fábrica) y devuelve el que queda. Si «Recibir» está
/// abierto, los demás lo ven enseguida.
#[tauri::command]
pub async fn transfer_name_set(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> AppResult<String> {
    crate::red::identity::save_nickname(&state.db, &name)?;
    let stored = pasar::device_name(&app);
    pasar::receive::rename(&app, &stored);
    // Es también el nombre para los amigos: el siguiente `sync` se presenta con él (`hello`) y el
    // servidor se lo cuenta a todos al momento.
    state.amigos.now_please();
    Ok(stored)
}

#[tauri::command]
pub fn transfer_receive_state(app: AppHandle) -> Option<ReceiverState> {
    pasar::receive::state(&app)
}

/// Cierra «Recibir» (y corta lo que hubiera en curso). `async`: en Android suelta
/// el `MulticastLock` preguntando al Kotlin, que no puede esperar en el hilo
/// principal; lo mismo vale para `pasar_recibir_cancelar` y `pasar_cerca_parar`.
#[tauri::command]
pub async fn transfer_receive_close(app: AppHandle) {
    pasar::receive::close(&app);
}

/// Acepta o rechaza al equipo de la red local que quiere enviar (el código
/// de 8 cifras).
#[tauri::command]
pub fn transfer_answer_request(app: AppHandle, accept: bool) {
    pasar::answer_request(&app, accept);
}

/// Lo que se elige de cada deck de la oferta.
#[tauri::command]
pub fn transfer_respond(app: AppHandle, decisions: Vec<Decision>) -> AppResult<()> {
    pasar::respond(&app, decisions)
}

/// Cancela lo que se esté recibiendo (se ve el resultado) o, si no había nada
/// en curso, cierra «Recibir».
#[tauri::command]
pub async fn transfer_receive_cancel(app: AppHandle) {
    pasar::receive::cancel(&app);
}

// ── Enviar ──────────────────────────────────────────────────────────────

/// Empieza a buscar equipos cerca (los que tienen «Recibir» abierto en la
/// misma red). La lista llega por `pasar://cerca`.
#[tauri::command]
pub async fn transfer_nearby_search(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Vec<NearbyDevice>> {
    let ticket = state.pasar.new_search_request();
    stop_search(&app);
    let ep = state.red.node().await?;
    let emitter = app.clone();
    let b = Search::create(&ep, move |l| emitter.emit_nearby(&l)).await?;
    let list = b.list();
    let first_one = {
        let mut g = lock(&state.pasar.search);
        // Si mientras tanto se paró o se volvió a buscar, esta ya sobra (al
        // soltarla se para sola).
        if state.pasar.search_request() != ticket {
            return Ok(list);
        }
        g.replace(b).is_none()
    };
    if first_one {
        app.multicast(crate::android::UsoMulticast::Buscar, true);
    }
    app.emit_nearby(&list);
    Ok(list)
}

fn stop_search(app: &AppHandle) {
    let existed = lock(&app.state::<AppState>().pasar.search).take().is_some();
    if existed {
        app.multicast(crate::android::UsoMulticast::Buscar, false);
    }
}

#[tauri::command]
pub async fn transfer_nearby_stop(app: AppHandle) {
    app.state::<AppState>().pasar.new_search_request();
    stop_search(&app);
}

/// Manda el código de «Recibir» por otra app (WhatsApp, Telegram…), con el
/// selector del sistema. Solo en Android; en el escritorio se copia.
#[tauri::command]
pub async fn transfer_share_code(app: AppHandle, text: String) -> AppResult<()> {
    crate::red::code::Code::from_deck_text(&text)?;
    crate::android::compartir_texto(&app, &text)
}

/// Comprueba un código pegado o leído de un QR antes de enviar: uno de una
/// partida (`PB1-`) da su error.
#[tauri::command]
pub fn transfer_code_check(text: String) -> AppResult<()> {
    crate::red::code::Code::from_deck_text(&text).map(|_| ())
}

/// Envía estos decks. Vuelve al momento; el avance llega por `pasar://emisor`.
#[tauri::command]
pub async fn transfer_send(
    app: AppHandle,
    state: State<'_, AppState>,
    destination: SendTarget,
    decks: Vec<String>,
    mode: Modo,
) -> AppResult<()> {
    let ep = state.red.node().await?;
    pasar::send::send(&app, ep, destination, decks, mode).await
}

/// Cancela el envío en marcha.
#[tauri::command]
pub fn transfer_send_cancel(app: AppHandle) {
    pasar::send::cancel(&app);
}

#[tauri::command]
pub fn transfer_sender_state(app: AppHandle) -> Option<SenderState> {
    pasar::send::state(&app)
}

/// Olvida un envío terminado (al empezar otro o cerrar la pantalla).
#[tauri::command]
pub fn transfer_sender_forget(app: AppHandle) {
    pasar::send::forget(&app);
}

// ── Las imágenes que faltan ─────────────────────────────────────────────

/// Baja las imágenes que le faltan a un deck recibido «solo con las cartas
/// originales». Devuelve el id del trabajo; el avance llega por
/// `pasar://imagenes-progress` y el final por `pasar://imagenes-done`.
#[tauri::command]
pub fn transfer_complete(
    app: AppHandle,
    state: State<'_, AppState>,
    deck_id: String,
) -> AppResult<u32> {
    // El deck tiene que existir.
    decks::open(&state.db, &deck_id)?;
    let (job_id, cancelled) = state.jobs.alta();
    tauri::async_runtime::spawn(async move {
        let current_state = app.state::<AppState>();
        let _job_guard = current_state.trabajo();
        let emitter = app.clone();
        let r = pasar::images::complete(
            current_state.scryfall.as_ref(),
            &current_state,
            &deck_id,
            &cancelled,
            |done_count, total| {
                let _ = emitter.emit(
                    "pasar://imagenes-progress",
                    ImagesProgress {
                        job_id,
                        done_count,
                        total,
                    },
                );
            },
        )
        .await;
        current_state.jobs.baja(job_id);
        let end = match r {
            Ok(b) => ImagesDone {
                job_id,
                downloaded: b.downloaded,
                failed: b.failed,
                cancelled: b.cancelled,
                error: None,
            },
            Err(e) => ImagesDone {
                job_id,
                downloaded: 0,
                failed: 0,
                cancelled: e.code == ErrorCode::Cancelled,
                error: Some(e),
            },
        };
        let _ = app.emit("pasar://imagenes-done", end);
    });
    Ok(job_id)
}

// ── El fichero `.pbdeck` ────────────────────────────────────────────────

fn package_name(d: &Deck) -> String {
    fichero::nombre_seguro(&format!("{}.pbdeck", d.name))
}

/// Lo que pesa el paquete de un deck en cada modo y si lleva proxies (para
/// elegir al compartirlo).
#[tauri::command]
pub async fn deck_package_info(state: State<'_, AppState>, id: String) -> AppResult<PackageInfo> {
    let deck = decks::open(&state.db, &id)?;
    Ok(PackageInfo {
        proxies: proxy_core::share::proxy_summary(&deck).has(),
        size: package::tamano_estimado(&deck, &state.blobs, &state.db, Modo::Original),
        optimized_size: package::tamano_estimado(&deck, &state.blobs, &state.db, Modo::Optimizado),
        originals_size: package::tamano_estimado(&deck, &state.blobs, &state.db, Modo::SinProxies),
    })
}

/// Guarda el deck en un `.pbdeck` (una ruta o un `content://`), en el modo
/// elegido.
#[tauri::command]
pub async fn deck_package_save(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    path: String,
    mode: Modo,
) -> AppResult<u64> {
    let deck = decks::open(&state.db, &id)?;
    if fichero::es_uri(&path) {
        let tmp = fichero::temporal(&app, &package_name(&deck))?;
        let bytes = pasar::blocking(|| {
            package::export_con(&deck, tmp.ruta(), &state.blobs, &state.db, mode)
        })?;
        fichero::copiar_a(&app, &path, tmp.ruta())?;
        return Ok(bytes);
    }
    pasar::blocking(|| {
        package::export_con(&deck, &PathBuf::from(&path), &state.blobs, &state.db, mode)
    })
}

/// Comparte el deck con otra app del móvil (el selector del sistema), en el
/// modo elegido: se escribe en la caché y se ofrece desde allí.
#[tauri::command]
pub async fn deck_package_share(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    mode: Modo,
) -> AppResult<()> {
    let deck = decks::open(&state.db, &id)?;
    let tmp = fichero::temporal(&app, &package_name(&deck))?;
    pasar::blocking(|| package::export_con(&deck, tmp.ruta(), &state.blobs, &state.db, mode))?;
    let path = tmp.conservar();
    crate::commands::fichero::compartir_fichero(app, path.to_string_lossy().into_owned()).await
}

/// Lee un `.pbdeck` sin importarlo: qué trae y si ya hay uno igual aquí.
#[tauri::command]
pub async fn package_read(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<ReadPackage> {
    use base64::Engine;
    let copy = fichero::leer(&app, &path, None)?;
    let size = std::fs::metadata(copy.ruta())?.len();
    let f = std::fs::File::open(copy.ruta())?;
    let r = package::resumen(std::io::BufReader::new(f))?;
    let deck = OfferedDeck {
        name: r.nombre,
        cards: r.cartas,
        proxies: r.proxies,
        size,
        originals_size: r.tamano_originales.min(size),
        lineage: r.linaje,
        updated_at: r.actualizado,
        cover: r
            .portada
            .map(|p| base64::engine::general_purpose::STANDARD.encode(p)),
        optimized: r.optimizado,
    };
    let conflict = pasar::receive::conflict_in(&state.db, &deck);
    Ok(ReadPackage { deck, conflict })
}

/// Importa un `.pbdeck` con lo que eligió la persona.
#[tauri::command]
pub async fn package_import(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    choice: Choice,
    resolution: Option<Resolution>,
) -> AppResult<ImportedPackage> {
    if choice == Choice::No {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "eleccion"));
    }
    let copy = fichero::leer(&app, &path, None)?;
    // El deck de aquí con el que coincide, mirado ahora y no fiado a la pantalla.
    let summary = {
        let f = std::fs::File::open(copy.ruta())?;
        package::resumen(std::io::BufReader::new(f))?
    };
    let offered = OfferedDeck {
        name: summary.nombre,
        cards: summary.cartas,
        proxies: summary.proxies,
        size: 0,
        originals_size: 0,
        lineage: summary.linaje,
        updated_at: summary.actualizado,
        cover: None,
        optimized: summary.optimizado,
    };
    let destination = match (pasar::receive::conflict_in(&state.db, &offered), resolution) {
        (Some(c), Some(Resolution::Replace)) => package::Destino::Reemplazar(c.deck_id),
        (Some(_), Some(Resolution::KeepBoth)) => package::Destino::GuardarLosDos,
        (Some(_), None) => {
            return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "falta_resolucion"))
        }
        (None, _) => package::Destino::Nuevo,
    };
    let replaced = matches!(destination, package::Destino::Reemplazar(_));
    let options = Opciones {
        solo_originales: choice == Choice::OriginalsOnly,
        destino: destination,
    };
    let f = std::fs::File::open(copy.ruta())?;
    let deck = pasar::blocking(|| {
        package::import_con(
            std::io::BufReader::new(f),
            &state.blobs,
            &state.db,
            &options,
        )
    })?;
    Ok(ImportedPackage {
        deck_id: deck.id.clone(),
        name: deck.name.clone(),
        missing_images: proxy_core::share::pending(&deck).len() as u32,
        replaced,
    })
}
