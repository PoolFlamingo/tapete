//! Actualizaciones de la app (ver `actualizar.rs`): buscar, bajar e instalar.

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

/// Baja la versión encontrada; avisa por `update://progress`.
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

/// Instala la versión bajada y reinicia (en Android, abre el instalador del
/// sistema: ver `actualizar::instalar`). No con un trabajo largo en marcha
/// (un PDF a medias se perdería) ni con la mesa abierta: la actualización
/// espera a que se acabe la partida o se salga de ella (`motivo: partida`).
#[tauri::command]
pub async fn update_install(
    app: AppHandle,
    app_state: State<'_, AppUpdater>,
    state: State<'_, AppState>,
    version: String,
) -> AppResult<()> {
    if state.has_game() {
        return Err(AppError::new(ErrorCode::Busy).with("motivo", "partida"));
    }
    if state.is_busy() {
        return Err(AppError::new(ErrorCode::Busy));
    }
    updater::install(&app, &app_state, &version).await
}

/// La página de la última release en el navegador: «Bajar desde GitHub», por si
/// la actualización dentro de la app no funciona (sobre todo en Android).
#[tauri::command]
pub fn update_open_release(app: AppHandle) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(updater::RELEASES_PAGE, None::<&str>)
        .map_err(|e| AppError::new(ErrorCode::Io).with("detalle", e))
}
