//! Reading the card list the user pastes and getting it out of the deck as text.

use std::path::PathBuf;

use tapete_core::decklist::{self, ListFormat, ParsedDecklist};
use tapete_core::model::Deck;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::file_access;
use crate::store::blobs::write_atomic;

/// Reads a whole list and says what each line is. Synchronous and cheap: it is called
/// while typing (with a small delay on the screen).
#[tauri::command]
pub fn parse_decklist(text: String) -> ParsedDecklist {
    decklist::parse(&text)
}

/// The deck list in one format (to copy it).
#[tauri::command]
pub fn deck_list_text(deck: Deck, format: ListFormat) -> String {
    decklist::export_list(&deck, format)
}

/// Saves the deck list to a `.txt` (the one chosen in the dialog). On
/// Android the dialog gives a `content://` with no path or extension: it is written
/// as is (the person named it when choosing it).
#[tauri::command]
pub fn deck_list_save(
    app: tauri::AppHandle,
    deck: Deck,
    format: ListFormat,
    path: String,
) -> AppResult<()> {
    if file_access::is_uri(&path) {
        return file_access::write_bytes(
            &app,
            &path,
            decklist::export_list(&deck, format).as_bytes(),
        );
    }
    let p = PathBuf::from(&path);
    let is_txt = p
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("txt"));
    if !p.is_absolute() || !is_txt {
        return Err(AppError::new(ErrorCode::InvalidInput).with("detail", path));
    }
    write_atomic(&p, decklist::export_list(&deck, format).as_bytes())
}
