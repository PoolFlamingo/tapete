//! El selector de iconos de Iconify (`iconos.rs`).

use std::collections::BTreeMap;

use tauri::State;

use crate::error::AppResult;
use crate::iconos::{self, IconCollection, IconData};
use crate::state::AppState;

#[tauri::command]
pub async fn iconos_colecciones(state: State<'_, AppState>) -> AppResult<Vec<IconCollection>> {
    iconos::collections(&state.externo, &state.paths.cache).await
}

#[tauri::command]
pub async fn iconos_nombres(state: State<'_, AppState>, prefijo: String) -> AppResult<Vec<String>> {
    iconos::names(&state.externo, &state.paths.cache, &prefijo).await
}

#[tauri::command]
pub async fn iconos_buscar(state: State<'_, AppState>, texto: String) -> AppResult<Vec<String>> {
    iconos::search(&state.externo, &texto).await
}

#[tauri::command]
pub async fn iconos_datos(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<BTreeMap<String, IconData>> {
    iconos::data_of(&state.externo, &state.paths.data, &ids).await
}

/// Guarda el icono elegido en `app_data_dir/iconos/` para verlo sin red.
#[tauri::command]
pub async fn iconos_elegir(state: State<'_, AppState>, id: String) -> AppResult<IconData> {
    iconos::choose(&state.externo, &state.paths.data, &id).await
}
