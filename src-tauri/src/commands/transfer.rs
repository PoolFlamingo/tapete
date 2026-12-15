//! Transferring decks to another device (`transfer/`), sharing and opening the `.tapdeck` with
//! the same options: optimized, in original quality or without proxies, and what
//! to do if the deck already exists here. The commands only launch and query; what happens is told
//! by the state (`transfer://receiver`, `transfer://sender`, `transfer://nearby`).

use std::path::PathBuf;

use tapete_core::model::Deck;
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

// ── Receive ─────────────────────────────────────────────────────────────

/// Opens "Receive": the code, its QR and, if possible, the announcement on the local
/// network for 15 minutes. Gives `Cancelled` if closed before finishing.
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

/// The name this device introduces itself to others with. `async`: on
/// Android it asks the Kotlin side, which cannot wait on the main thread.
#[tauri::command]
pub async fn transfer_name(app: AppHandle) -> String {
    transfer::device_name(&app)
}

/// Changes it (empty: the factory one) and returns the resulting one. If "Receive" is
/// open, the others see it right away.
#[tauri::command]
pub async fn transfer_name_set(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> AppResult<String> {
    crate::net::identity::save_nickname(&state.db, &name)?;
    let stored = transfer::device_name(&app);
    transfer::receive::rename(&app, &stored);
    // It is also the name for friends: the next `sync` introduces itself with it (`hello`) and the
    // server tells everyone at once.
    state.friends.now_please();
    Ok(stored)
}

#[tauri::command]
pub fn transfer_receive_state(app: AppHandle) -> Option<ReceiverState> {
    transfer::receive::state(&app)
}

/// Closes "Receive" (and cuts whatever was in progress). `async`: on Android it releases
/// the `MulticastLock` by asking the Kotlin side, which cannot wait on the main
/// thread; the same goes for `transfer_receive_cancel` and `transfer_nearby_stop`.
#[tauri::command]
pub async fn transfer_receive_close(app: AppHandle) {
    transfer::receive::close(&app);
}

/// Accepts or rejects the local network device that wants to send (the 8-digit
/// code).
#[tauri::command]
pub fn transfer_answer_request(app: AppHandle, accept: bool) {
    transfer::answer_request(&app, accept);
}

/// What is chosen for each deck of the offer.
#[tauri::command]
pub fn transfer_respond(app: AppHandle, decisions: Vec<Decision>) -> AppResult<()> {
    transfer::respond(&app, decisions)
}

/// Cancels whatever is being received (the result is seen) or, if nothing was
/// in progress, closes "Receive".
#[tauri::command]
pub async fn transfer_receive_cancel(app: AppHandle) {
    transfer::receive::cancel(&app);
}

// ── Send ────────────────────────────────────────────────────────────────

/// Starts looking for devices nearby (those with "Receive" open on the
/// same network). The list arrives through `transfer://nearby`.
#[tauri::command]
pub async fn transfer_nearby_search(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Vec<NearbyDevice>> {
    let ticket = state.transfer.new_search_request();
    stop_search(&app);
    let ep = state.net.node().await?;
    let emitter = app.clone();
    let b = Search::create(&ep, move |l| emitter.emit_nearby(&l)).await?;
    let list = b.list();
    let first_one = {
        let mut g = lock(&state.transfer.search);
        // If meanwhile it was stopped or searched again, this one is now surplus (on
        // dropping it, it stops on its own).
        if state.transfer.search_request() != ticket {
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
    let existed = lock(&app.state::<AppState>().transfer.search)
        .take()
        .is_some();
    if existed {
        app.multicast(crate::android::MulticastUse::Search, false);
    }
}

#[tauri::command]
pub async fn transfer_nearby_stop(app: AppHandle) {
    app.state::<AppState>().transfer.new_search_request();
    stop_search(&app);
}

/// Sends the "Receive" code through another app (WhatsApp, Telegram…), with the
/// system picker. Android only; on desktop it is copied.
#[tauri::command]
pub async fn transfer_share_code(app: AppHandle, text: String) -> AppResult<()> {
    crate::net::code::Code::from_deck_text(&text)?;
    crate::android::share_text(&app, &text)
}

/// Checks a code pasted or read from a QR before sending: a game
/// one (`TP1-`) gives its error.
#[tauri::command]
pub fn transfer_code_check(text: String) -> AppResult<()> {
    crate::net::code::Code::from_deck_text(&text).map(|_| ())
}

/// Sends these decks. Returns at once; progress arrives through `transfer://sender`.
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

/// Cancels the send in progress.
#[tauri::command]
pub fn transfer_send_cancel(app: AppHandle) {
    transfer::send::cancel(&app);
}

#[tauri::command]
pub fn transfer_sender_state(app: AppHandle) -> Option<SenderState> {
    transfer::send::state(&app)
}

/// Forgets a finished send (on starting another or closing the screen).
#[tauri::command]
pub fn transfer_sender_forget(app: AppHandle) {
    transfer::send::forget(&app);
}

// ── The missing images ──────────────────────────────────────────────────

/// Downloads the images missing from a deck received "with original cards
/// only". Returns the job id; progress arrives through
/// `transfer://images-progress` and the end through `transfer://images-done`.
#[tauri::command]
pub fn transfer_complete(
    app: AppHandle,
    state: State<'_, AppState>,
    deck_id: String,
) -> AppResult<u32> {
    // The deck has to exist.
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
                    "transfer://images-progress",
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
        let _ = app.emit("transfer://images-done", end);
    });
    Ok(job_id)
}

// ── The `.tapdeck` file ──────────────────────────────────────────────────

fn package_name(d: &Deck) -> String {
    file_access::safe_name(&format!("{}.tapdeck", d.name))
}

/// What a deck package weighs in each mode and whether it has proxies (to
/// choose when sharing it).
#[tauri::command]
pub async fn deck_package_info(state: State<'_, AppState>, id: String) -> AppResult<PackageInfo> {
    let deck = decks::open(&state.db, &id)?;
    Ok(PackageInfo {
        proxies: tapete_core::share::proxy_summary(&deck).has(),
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

/// Saves the deck to a `.tapdeck` (a path or a `content://`), in the chosen
/// mode.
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

/// Shares the deck with another app on the phone (the system picker), in the
/// chosen mode: it is written to the cache and offered from there.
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

/// Reads a `.tapdeck` without importing it: what it brings and whether an identical one is here.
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

/// Imports a `.tapdeck` with what the person chose.
#[tauri::command]
pub async fn package_import(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    choice: Choice,
    resolution: Option<Resolution>,
) -> AppResult<ImportedPackage> {
    if choice == Choice::No {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "choice"));
    }
    let copy = file_access::read(&app, &path, None)?;
    // The local deck it matches, looked up now and not trusted to the screen.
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
            return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "missing_resolution"))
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
        missing_images: tapete_core::share::pending(&deck).len() as u32,
        replaced,
    })
}
