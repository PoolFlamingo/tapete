//! Leer la lista de cartas que pega el usuario y sacarla del deck en texto.

use std::path::PathBuf;

use proxy_core::decklist::{self, ListFormat, ParsedDecklist};
use proxy_core::model::Deck;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::file_access;
use crate::store::blobs::write_atomic;

/// Lee una lista entera y dice qué es cada línea. Síncrono y barato: se llama
/// mientras se escribe (con un pequeño retardo en la pantalla).
#[tauri::command]
pub fn parse_decklist(text: String) -> ParsedDecklist {
    decklist::parse(&text)
}

/// La lista del deck en un formato (para copiarla).
#[tauri::command]
pub fn deck_list_text(deck: Deck, format: ListFormat) -> String {
    decklist::export_list(&deck, format)
}

/// Guarda la lista del deck en un `.txt` (el que se elige en el diálogo). En
/// Android el diálogo da un `content://` sin ruta ni extensión: se escribe tal
/// cual (el nombre lo puso la persona al elegirlo).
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
        return Err(AppError::new(ErrorCode::InvalidInput).with("detalle", path));
    }
    write_atomic(&p, decklist::export_list(&deck, format).as_bytes())
}
