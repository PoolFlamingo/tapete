//! Page geometry: the `PagePlan` painted by the preview and the PDF.

use tapete_core::layout::{self, PagePlan};
use tapete_core::model::{Deck, DeckCard};

use crate::error::AppResult;

/// Computes where each card goes on each side of each sheet.
#[tauri::command]
pub fn compute_page_plan(deck: Deck) -> AppResult<PagePlan> {
    Ok(layout::plan(&deck)?)
}

/// "Auto arrange": the new order of the cards (ids). Unpinned slots
/// disappear; pinned ones stay where they are.
#[tauri::command]
pub fn arrange_cards(cards: Vec<DeckCard>) -> Vec<String> {
    layout::arrange(&cards)
}
