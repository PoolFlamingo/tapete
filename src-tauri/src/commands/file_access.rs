//! **Compartir lo que se exporta** (Android): «Compartir» junto a «Guardar».
//! El fichero se escribe antes en la caché (el `FileProvider` de la plantilla
//! solo ve ahí) y el plugin propio abre el selector de apps del sistema.

use tauri::AppHandle;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::file_access;

/// Un camino de la caché donde exportar algo para compartirlo (`nombre` con su
/// extensión). Se queda hasta que el barrido de la caché lo borra.
#[tauri::command]
pub fn file_temp(app: AppHandle, name: String) -> AppResult<String> {
    Ok(file_access::temporary(&app, &name)?
        .keep()
        .to_string_lossy()
        .into_owned())
}

/// Comparte un fichero (una ruta o un `content://`) con otra app del móvil.
#[tauri::command]
pub async fn file_share(app: AppHandle, path: String) -> AppResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let (file_path, kind) = file_access::for_sharing(&app, &path)?;
        crate::android::share(&app, &file_path, kind)
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?
}
