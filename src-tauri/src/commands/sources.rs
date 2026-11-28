//! The card sources other than Scryfall that are managed from Settings: the
//! index of names in other languages (MTGJSON).

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use ts_rs::TS;

use crate::error::AppResult;
use crate::sources::mtgjson::{self, LanguageNamesInfo, NamesPhase};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NamesProgressEvent {
    #[serde(rename = "fase")]
    pub phase: NamesPhase,
    #[ts(type = "number")]
    #[serde(rename = "hecho")]
    pub done: u64,
    #[ts(type = "number")]
    pub total: u64,
}

#[tauri::command]
pub fn names_index_info(state: State<'_, AppState>) -> LanguageNamesInfo {
    mtgjson::info(&state.paths.cache)
}

/// Downloads (or renews) the index of names in other languages; reports through
/// `names://progress`.
#[tauri::command]
pub async fn names_index_download(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<LanguageNamesInfo> {
    let _running = state.start_job();
    mtgjson::download(
        &state.external,
        &state.paths.cache,
        move |phase, done, total| {
            let _ = app.emit(
                "names://progress",
                NamesProgressEvent { phase, done, total },
            );
        },
    )
    .await
}

#[tauri::command]
pub fn names_index_remove(state: State<'_, AppState>) -> AppResult<()> {
    mtgjson::remove(&state.paths.cache)
}
