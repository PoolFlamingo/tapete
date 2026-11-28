//! **Sharing what is exported** (Android): "Share" next to "Save".
//! The file is first written to the cache (the template's `FileProvider`
//! only sees there) and our own plugin opens the system app chooser.

use tauri::AppHandle;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::file_access;

/// A cache path to export something to in order to share it (`name` with its
/// extension). It stays until the cache sweep deletes it.
#[tauri::command]
pub fn file_temp(app: AppHandle, name: String) -> AppResult<String> {
    Ok(file_access::temporary(&app, &name)?
        .keep()
        .to_string_lossy()
        .into_owned())
}

/// Shares a file (a path or a `content://`) with another app on the phone.
#[tauri::command]
pub async fn file_share(app: AppHandle, path: String) -> AppResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let (file_path, kind) = file_access::for_sharing(&app, &path)?;
        crate::android::share(&app, &file_path, kind)
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?
}
