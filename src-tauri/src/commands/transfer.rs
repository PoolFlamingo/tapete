//! Pasar decks a otro equipo (`pasar/`), compartir y abrir el `.pbdeck` con
//! las mismas opciones: optimizado, en calidad original o sin proxies, y qué
//! hacer si el deck ya existe aquí. Los comandos solo lanzan y consultan; lo que pasa lo cuenta el
//! estado (`pasar://receptor`, `pasar://emisor`, `pasar://cerca`).

use std::path::PathBuf;

use proxy_core::model::Deck;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::file_access;
use crate::package::{self, ImportOptions, Mode};
use crate::state::AppState;
use crate::store::decks;
use crate::transfer::discover::Search;
use crate::transfer::types::{
    Choice, Decision, ImagesDone, ImagesProgress, ImportedPackage, NearbyDevice, OfferedDeck,
    PackageInfo, ReadPackage, ReceiverState, Resolution, SendTarget, SenderState,
};
use crate::transfer::{self, lock, TransferEnv};

// ── Recibir ─────────────────────────────────────────────────────────────

/// Abre «Recibir»: el código, su QR y, si se puede, el anuncio en la red
/// local durante 15 minutos. Da `Cancelled` si se cierra antes de terminar.
#[tauri::command]
pub async fn transfer_receive_open(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<ReceiverState> {
    let ep = state.net.node().await?;
    let nickname = transfer::device_name(&app);
    let with_relay = crate::net::node::relay_from_env() != crate::net::node::Relay::None;
    transfer::receive::open(&app, ep, &nickname, with_relay).await
}

/// El nombre con el que este equipo se presenta a los demás. `async`: en
/// Android pregunta al Kotlin, que no puede esperar en el hilo principal.
#[tauri::command]
pub async fn transfer_name(app: AppHandle) -> String {
    transfer::device_name(&app)
}

/// Lo cambia (vacío: el de fábrica) y devuelve el que queda. Si «Recibir» está
/// abierto, los demás lo ven enseguida.
#[tauri::command]
pub async fn transfer_name_set(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> AppResult<String> {
    crate::net::identity::save_nickname(&state.db, &name)?;
    let stored = transfer::device_name(&app);
    transfer::receive::rename(&app, &stored);
    // Es también el nombre para los amigos: el siguiente `sync` se presenta con él (`hello`) y el
    // servidor se lo cuenta a todos al momento.
    state.amigos.now_please();
    Ok(stored)
}

#[tauri::command]
pub fn transfer_receive_state(app: AppHandle) -> Option<ReceiverState> {
    transfer::receive::state(&app)
}

/// Cierra «Recibir» (y corta lo que hubiera en curso). `async`: en Android suelta
/// el `MulticastLock` preguntando al Kotlin, que no puede esperar en el hilo
/// principal; lo mismo vale para `pasar_recibir_cancelar` y `pasar_cerca_parar`.
#[tauri::command]
pub async fn transfer_receive_close(app: AppHandle) {
    transfer::receive::close(&app);
}

/// Acepta o rechaza al equipo de la red local que quiere enviar (el código
/// de 8 cifras).
#[tauri::command]
pub fn transfer_answer_request(app: AppHandle, accept: bool) {
    transfer::answer_request(&app, accept);
}

/// Lo que se elige de cada deck de la oferta.
#[tauri::command]
pub fn transfer_respond(app: AppHandle, decisions: Vec<Decision>) -> AppResult<()> {
    transfer::respond(&app, decisions)
}

/// Cancela lo que se esté recibiendo (se ve el resultado) o, si no había nada
/// en curso, cierra «Recibir».
#[tauri::command]
pub async fn transfer_receive_cancel(app: AppHandle) {
    transfer::receive::cancel(&app);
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
    let ep = state.net.node().await?;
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
        app.multicast(crate::android::MulticastUse::Search, true);
    }
    app.emit_nearby(&list);
    Ok(list)
}

fn stop_search(app: &AppHandle) {
    let existed = lock(&app.state::<AppState>().pasar.search).take().is_some();
    if existed {
        app.multicast(crate::android::MulticastUse::Search, false);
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
    crate::net::code::Code::from_deck_text(&text)?;
    crate::android::share_text(&app, &text)
}

/// Comprueba un código pegado o leído de un QR antes de enviar: uno de una
/// partida (`PB1-`) da su error.
#[tauri::command]
pub fn transfer_code_check(text: String) -> AppResult<()> {
    crate::net::code::Code::from_deck_text(&text).map(|_| ())
}

/// Envía estos decks. Vuelve al momento; el avance llega por `pasar://emisor`.
#[tauri::command]
pub async fn transfer_send(
    app: AppHandle,
    state: State<'_, AppState>,
    destination: SendTarget,
    decks: Vec<String>,
    mode: Mode,
) -> AppResult<()> {
    let ep = state.net.node().await?;
    transfer::send::send(&app, ep, destination, decks, mode).await
}

/// Cancela el envío en marcha.
#[tauri::command]
pub fn transfer_send_cancel(app: AppHandle) {
    transfer::send::cancel(&app);
}

#[tauri::command]
pub fn transfer_sender_state(app: AppHandle) -> Option<SenderState> {
    transfer::send::state(&app)
}

/// Olvida un envío terminado (al empezar otro o cerrar la pantalla).
#[tauri::command]
pub fn transfer_sender_forget(app: AppHandle) {
    transfer::send::forget(&app);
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
    let (job_id, cancelled) = state.jobs.register();
    tauri::async_runtime::spawn(async move {
        let current_state = app.state::<AppState>();
        let _job_guard = current_state.start_job();
        let emitter = app.clone();
        let r = transfer::images::complete(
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
        current_state.jobs.unregister(job_id);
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
    file_access::safe_name(&format!("{}.pbdeck", d.name))
}

/// Lo que pesa el paquete de un deck en cada modo y si lleva proxies (para
/// elegir al compartirlo).
#[tauri::command]
pub async fn deck_package_info(state: State<'_, AppState>, id: String) -> AppResult<PackageInfo> {
    let deck = decks::open(&state.db, &id)?;
    Ok(PackageInfo {
        proxies: proxy_core::share::proxy_summary(&deck).has(),
        size: package::estimated_size(&deck, &state.blobs, &state.db, Mode::Original),
        optimized_size: package::estimated_size(&deck, &state.blobs, &state.db, Mode::Optimized),
        originals_size: package::estimated_size(
            &deck,
            &state.blobs,
            &state.db,
            Mode::WithoutProxies,
        ),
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
    mode: Mode,
) -> AppResult<u64> {
    let deck = decks::open(&state.db, &id)?;
    if file_access::is_uri(&path) {
        let tmp = file_access::temporary(&app, &package_name(&deck))?;
        let bytes = transfer::blocking(|| {
            package::export_with(&deck, tmp.path(), &state.blobs, &state.db, mode)
        })?;
        file_access::copy_to(&app, &path, tmp.path())?;
        return Ok(bytes);
    }
    transfer::blocking(|| {
        package::export_with(&deck, &PathBuf::from(&path), &state.blobs, &state.db, mode)
    })
}

/// Comparte el deck con otra app del móvil (el selector del sistema), en el
/// modo elegido: se escribe en la caché y se ofrece desde allí.
#[tauri::command]
pub async fn deck_package_share(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    mode: Mode,
) -> AppResult<()> {
    let deck = decks::open(&state.db, &id)?;
    let tmp = file_access::temporary(&app, &package_name(&deck))?;
    transfer::blocking(|| package::export_with(&deck, tmp.path(), &state.blobs, &state.db, mode))?;
    let path = tmp.keep();
    crate::commands::file_access::file_share(app, path.to_string_lossy().into_owned()).await
}

/// Lee un `.pbdeck` sin importarlo: qué trae y si ya hay uno igual aquí.
#[tauri::command]
pub async fn package_read(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<ReadPackage> {
    use base64::Engine;
    let copy = file_access::read(&app, &path, None)?;
    let size = std::fs::metadata(copy.path())?.len();
    let f = std::fs::File::open(copy.path())?;
    let r = package::read_summary(std::io::BufReader::new(f))?;
    let deck = OfferedDeck {
        name: r.name,
        cards: r.cards,
        proxies: r.proxies,
        size,
        originals_size: r.originals_size.min(size),
        lineage: r.lineage,
        updated_at: r.updated_at,
        cover: r
            .cover
            .map(|p| base64::engine::general_purpose::STANDARD.encode(p)),
        optimized: r.optimized,
    };
    let conflict = transfer::receive::conflict_in(&state.db, &deck);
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
    let copy = file_access::read(&app, &path, None)?;
    // El deck de aquí con el que coincide, mirado ahora y no fiado a la pantalla.
    let summary = {
        let f = std::fs::File::open(copy.path())?;
        package::read_summary(std::io::BufReader::new(f))?
    };
    let offered = OfferedDeck {
        name: summary.name,
        cards: summary.cards,
        proxies: summary.proxies,
        size: 0,
        originals_size: 0,
        lineage: summary.lineage,
        updated_at: summary.updated_at,
        cover: None,
        optimized: summary.optimized,
    };
    let destination = match (
        transfer::receive::conflict_in(&state.db, &offered),
        resolution,
    ) {
        (Some(c), Some(Resolution::Replace)) => package::ImportTarget::Replace(c.deck_id),
        (Some(_), Some(Resolution::KeepBoth)) => package::ImportTarget::KeepBoth,
        (Some(_), None) => {
            return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "falta_resolucion"))
        }
        (None, _) => package::ImportTarget::NewDeck,
    };
    let replaced = matches!(destination, package::ImportTarget::Replace(_));
    let options = ImportOptions {
        only_originals: choice == Choice::OriginalsOnly,
        destination,
    };
    let f = std::fs::File::open(copy.path())?;
    let deck = transfer::blocking(|| {
        package::import_with(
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
