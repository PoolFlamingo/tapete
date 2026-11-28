//! Los temas de tweakcn que no trae la app (`temas.rs`).

use tauri::State;

use crate::error::AppResult;
use crate::state::AppState;
use crate::themes::{self, CatalogTheme, InstalledTheme};

/// El registro oficial de tweakcn.
#[tauri::command]
pub async fn themes_catalog(state: State<'_, AppState>) -> AppResult<Vec<CatalogTheme>> {
    themes::catalog(&state.external).await
}

/// Un tema cualquiera por su id o su enlace, para verlo antes de instalarlo.
#[tauri::command]
pub async fn theme_fetch(state: State<'_, AppState>, id: String) -> AppResult<CatalogTheme> {
    themes::fetch_remote(&state.external, &id).await
}

/// Lo baja con sus letras y lo guarda.
#[tauri::command]
pub async fn theme_install(state: State<'_, AppState>, id: String) -> AppResult<InstalledTheme> {
    themes::install(&state.external, &state.paths.data, &id).await
}

#[tauri::command]
pub fn themes_installed(state: State<'_, AppState>) -> Vec<InstalledTheme> {
    themes::installed(&state.paths.data)
}

#[tauri::command]
pub fn theme_remove(state: State<'_, AppState>, id: String) -> AppResult<()> {
    themes::remove(&state.paths.data, &id)
}

/// Abre la galería de la comunidad de tweakcn en el navegador (para copiar el
/// enlace de un tema).
#[tauri::command]
pub fn themes_open_community(app: tauri::AppHandle) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(themes::COMMUNITY, None::<&str>)
        .map_err(|e| crate::error::AppError::new(crate::error::ErrorCode::Io).with("detalle", e))
}
