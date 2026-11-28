//! El selector de iconos de Iconify (`iconos.rs`).

use std::collections::BTreeMap;

use tauri::State;

use crate::error::AppResult;
use crate::icons::{self, IconCollection, IconData};
use crate::state::AppState;

#[tauri::command]
pub async fn icons_collections(state: State<'_, AppState>) -> AppResult<Vec<IconCollection>> {
    icons::collections(&state.external, &state.paths.cache).await
}

#[tauri::command]
pub async fn icons_names(state: State<'_, AppState>, prefix: String) -> AppResult<Vec<String>> {
    icons::names(&state.external, &state.paths.cache, &prefix).await
}

#[tauri::command]
pub async fn icons_search(state: State<'_, AppState>, text: String) -> AppResult<Vec<String>> {
    icons::search(&state.external, &text).await
}

#[tauri::command]
pub async fn icons_data(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<BTreeMap<String, IconData>> {
    icons::data_of(&state.external, &state.paths.data, &ids).await
}

/// Guarda el icono elegido en `app_data_dir/iconos/` para verlo sin red.
#[tauri::command]
pub async fn icons_choose(state: State<'_, AppState>, id: String) -> AppResult<IconData> {
    icons::choose(&state.external, &state.paths.data, &id).await
}
