//! The tweakcn themes the app does not ship (`themes.rs`).

use tauri::State;

use crate::error::AppResult;
use crate::state::AppState;
use crate::themes::{self, CatalogTheme, InstalledTheme};

/// The official tweakcn registry.
#[tauri::command]
pub async fn themes_catalog(state: State<'_, AppState>) -> AppResult<Vec<CatalogTheme>> {
    themes::catalog(&state.external).await
}

/// Any theme by its id or link, to see it before installing it.
#[tauri::command]
pub async fn theme_fetch(state: State<'_, AppState>, id: String) -> AppResult<CatalogTheme> {
    themes::fetch_remote(&state.external, &id).await
}

/// Downloads it with its fonts and saves it.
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

/// Opens the tweakcn community gallery in the browser (to copy the
/// link of a theme).
#[tauri::command]
pub fn themes_open_community(app: tauri::AppHandle) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(themes::COMMUNITY, None::<&str>)
        .map_err(|e| crate::error::AppError::new(crate::error::ErrorCode::Io).with("detalle", e))
}
