//! **Identificar por foto**: los comandos (la lógica, en `crate::reconocer`;
//! el escáner en vivo, en `crate::reconocer::vivo`).

use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::android::ScreenUse;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::recognize::live::ScannerState;
use crate::recognize::{self, RecognizedCard};
use crate::state::AppState;

/// Lo más que se lee de una foto que llega por una URI de Android (una foto
/// de móvil de 200 MP en PNG anda por los 60 MB).
const PHOTO_CAP: u64 = 80 * 1024 * 1024;

/// Identifica la carta de una foto elegida o soltada (`ruta`: un fichero o,
/// en Android, una URI `content://`).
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

/// Abre el escáner en vivo (solo Android): baja los modelos del OCR si
/// faltan, pone a trabajar `reconocer::vivo` y abre la cámara (que pide el
/// permiso si hace falta). Lo que se ve y se reconoce llega por `canal`.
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
        tracing::warn!(codigo = ?e.code, "escáner: la pantalla puede apagarse");
    }
    Ok(())
}

/// Cierra el escáner en vivo (también si no estaba abierto).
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

/// Enciende o apaga la linterna; `false` si no hay.
#[tauri::command]
pub async fn recognize_live_torch(app: AppHandle, enabled: bool) -> AppResult<bool> {
    tauri::async_runtime::spawn_blocking(move || crate::android::scanner_torch(&app, enabled))
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e.to_string()))?
}
