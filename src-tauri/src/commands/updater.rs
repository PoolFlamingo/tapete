//! App updates (see `updater.rs`): checking, downloading and installing.

use tauri::{AppHandle, Emitter, State};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::updater::{self, AppUpdater, UpdateInfo, UpdateProgressEvent, UpdateStatus};

#[tauri::command]
pub fn update_status(app: AppHandle) -> UpdateStatus {
    updater::current_state(&app)
}

#[tauri::command]
pub async fn update_check(
    app: AppHandle,
    app_state: State<'_, AppUpdater>,
    state: State<'_, AppState>,
) -> AppResult<Option<UpdateInfo>> {
    updater::search(&app, &app_state, &state.paths.cache).await
}

/// Downloads the version found; reports through `update://progress`.
#[tauri::command]
pub async fn update_download(
    app: AppHandle,
    app_state: State<'_, AppUpdater>,
    state: State<'_, AppState>,
    version: String,
) -> AppResult<()> {
    updater::download(
        &app_state,
        &state.paths.cache,
        &version,
        move |done, total| {
            let _ = app.emit("update://progress", UpdateProgressEvent { done, total });
        },
    )
    .await
}

/// Installs the downloaded version and restarts (on Android, opens the system
/// installer: see `updater::install`). Not with a long job running
/// (a half-written PDF would be lost) or with the table open: the update
/// waits until the game ends or is left (`reason: game_open`).
#[tauri::command]
pub async fn update_install(
    app: AppHandle,
    app_state: State<'_, AppUpdater>,
    state: State<'_, AppState>,
    version: String,
) -> AppResult<()> {
    if state.has_game() {
        return Err(AppError::new(ErrorCode::Busy).with("reason", "game_open"));
    }
    if state.is_busy() {
        return Err(AppError::new(ErrorCode::Busy));
    }
    updater::install(&app, &app_state, &version).await
}

/// The page of the latest release in the browser: "Download from GitHub", in case
/// the in-app update does not work (especially on Android).
#[tauri::command]
pub fn update_open_release(app: AppHandle) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(updater::RELEASES_PAGE, None::<&str>)
        .map_err(|e| AppError::new(ErrorCode::Io).with("detail", e))
}
