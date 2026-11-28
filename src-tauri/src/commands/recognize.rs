//! **Identify by photo**: the commands (the logic, in `crate::recognize`;
//! the live scanner, in `crate::recognize::live`).

use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::android::ScreenUse;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::recognize::live::ScannerState;
use crate::recognize::{self, RecognizedCard};
use crate::state::AppState;

/// The most that is read from a photo arriving through an Android URI (a 200 MP
/// phone photo in PNG is around 60 MB).
const PHOTO_CAP: u64 = 80 * 1024 * 1024;

/// Identifies the card in a chosen or dropped photo (`path`: a file or,
/// on Android, a `content://` URI).
#[tauri::command]
pub async fn recognize_photo(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<RecognizedCard> {
    let bytes = crate::file_access::read_bytes(&app, &path, PHOTO_CAP)?;
    let img =
        tauri::async_runtime::spawn_blocking(move || proxy_core::imaging::decode::decode(&bytes))
            .await
            .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e.to_string()))??;
    recognize::recognize(&state, img).await
}

/// Opens the live scanner (Android only): downloads the OCR models if
/// missing, puts `recognize::live` to work and opens the camera (which asks for the
/// permission if needed). What is seen and recognized arrives through `channel`.
#[tauri::command]
pub async fn recognize_live_open(
    app: AppHandle,
    state: State<'_, AppState>,
    channel: Channel<ScannerState>,
) -> AppResult<()> {
    if !cfg!(target_os = "android") {
        return Err(AppError::new(ErrorCode::Unsupported).with("motivo", "camara"));
    }
    let data = state.paths.data.clone();
    if !crate::ocr::models_ready(&data) {
        crate::ocr::download_models(&data).await?;
    }
    recognize::live::start(&app, channel)?;
    let a = app.clone();
    let open = tauri::async_runtime::spawn_blocking(move || crate::android::scanner_open(&a))
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e.to_string()))?;
    if let Err(e) = open {
        recognize::live::stop();
        return Err(e);
    }
    if let Err(e) = crate::android::keep_screen_on(&app, ScreenUse::Scanner, true) {
        tracing::warn!(codigo = ?e.code, "scanner: the screen may turn off");
    }
    Ok(())
}

/// Closes the live scanner (also if it was not open).
#[tauri::command]
pub async fn recognize_live_close(app: AppHandle) -> AppResult<()> {
    recognize::live::stop();
    let a = app.clone();
    let closed = tauri::async_runtime::spawn_blocking(move || crate::android::scanner_close(&a))
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e.to_string()))?;
    let _ = crate::android::keep_screen_on(&app, ScreenUse::Scanner, false);
    closed
}

/// Turns the torch on or off; `false` if there is none.
#[tauri::command]
pub async fn recognize_live_torch(app: AppHandle, enabled: bool) -> AppResult<bool> {
    tauri::async_runtime::spawn_blocking(move || crate::android::scanner_torch(&app, enabled))
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e.to_string()))?
}
