//! **Importar un deck desde una URL de Archidekt.** Su API pública devuelve
//! cada carta con el id exacto de Scryfall (`card.uid`), así que la impresión
//! no se adivina: se conserva la elegida en Archidekt.

use std::collections::HashMap;

use proxy_core::decklist::{self, LineKind, ParsedDecklist, ParsedLine, Section};
use serde::Deserialize;

use crate::error::{AppError, AppResult, ErrorCode};

#[derive(Debug, Deserialize)]
struct Deck {
    #[serde(default)]
    categories: Vec<Category>,
    #[serde(default)]
    cards: Vec<DeckEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Category {
    name: String,
    #[serde(default = "default_true")]
    included_in_deck: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
struct DeckEntry {
    quantity: u32,
    #[serde(default)]
    categories: Option<Vec<String>>,
    card: Card,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    uid: String,
    #[serde(default)]
    collector_number: String,
    edition: Edition,
    oracle_card: OracleCard,
}

#[derive(Debug, Deserialize)]
struct Edition {
    editioncode: String,
}

#[derive(Debug, Deserialize)]
struct OracleCard {
    name: String,
}

/// El id numérico de una URL de Archidekt (`https://archidekt.com/decks/123/nombre`).
pub fn id_from_url(url: &str) -> Option<u64> {
    let u = url.trim();
    let rest = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"))
        .unwrap_or(u);
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let rest = rest.strip_prefix("archidekt.com/")?;
    let mut parts = rest.split('/');
    match (parts.next(), parts.next()) {
        (Some("decks") | Some("api"), Some(n)) if n != "decks" => n.parse().ok(),
        (Some("api"), Some("decks")) => parts.next()?.parse().ok(),
        _ => None,
    }
}

/// Una lista importada: el texto para el cuadro y las líneas con su id de Scryfall.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedDeck {
    pub text: String,
    pub list: ParsedDecklist,
    /// Para cada línea (índice en `lista.lines`), el id exacto de Scryfall.
    pub ids: HashMap<u32, String>,
}

/// Convierte la respuesta de Archidekt en lista. Sin `con_sideboard`, la
/// sideboard queda fuera; lo que Archidekt marca fuera del deck (maybeboard)
/// no entra nunca.
pub fn from_json(json: &str, with_sideboard: bool) -> AppResult<ImportedDeck> {
    let m: Deck = serde_json::from_str(json)
        .map_err(|e| AppError::new(ErrorCode::InvalidInput).with("detalle", e))?;
    let included: HashMap<&str, bool> = m
        .categories
        .iter()
        .map(|c| (c.name.as_str(), c.included_in_deck))
        .collect();
    let mut text = String::new();
    let mut ids = HashMap::new();
    let mut lines = Vec::new();
    for e in &m.cards {
        let cats = e.categories.clone().unwrap_or_default();
        let is_sideboard = cats.iter().any(|c| c.eq_ignore_ascii_case("sideboard"));
        let is_commander = cats.iter().any(|c| c.eq_ignore_ascii_case("commander"));
        let inside = cats.is_empty()
            || cats
                .iter()
                .any(|c| *included.get(c.as_str()).unwrap_or(&true));
        if !inside || (is_sideboard && !with_sideboard) || e.quantity == 0 {
            continue;
        }
        let line = format!(
            "{} {} ({}) {}",
            e.quantity,
            e.card.oracle_card.name,
            e.card.edition.editioncode,
            e.card.collector_number
        );
        text.push_str(&line);
        text.push('\n');
        let line_no = lines.len() as u32 + 1;
        ids.insert(line_no, e.card.uid.clone());
        lines.push(ParsedLine {
            line_no,
            raw: line,
            kind: LineKind::Card,
            qty: e.quantity,
            name: e.card.oracle_card.name.clone(),
            set: Some(e.card.edition.editioncode.to_lowercase()),
            collector: Some(e.card.collector_number.clone()).filter(|s| !s.is_empty()),
            foil: false,
            section: if is_commander {
                Section::Commander
            } else if is_sideboard {
                Section::Sideboard
            } else {
                Section::Main
            },
            included: true,
            error: None,
        });
    }
    // Se vuelve a leer el texto para que lo que se ve y lo que se resuelve casen.
    let mut list = decklist::parse(&text);
    for (l, original) in list.lines.iter_mut().zip(&lines) {
        l.section = original.section;
    }
    Ok(ImportedDeck { text, list, ids })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_comes_from_several_url_forms() {
        assert_eq!(
            id_from_url("https://archidekt.com/decks/123/mi-mazo"),
            Some(123)
        );
        assert_eq!(id_from_url("archidekt.com/decks/45"), Some(45));
        assert_eq!(id_from_url("https://www.archidekt.com/decks/9/x"), Some(9));
        assert_eq!(id_from_url("https://archidekt.com/api/decks/7/"), Some(7));
        assert_eq!(id_from_url("https://moxfield.com/decks/abc"), None);
        assert_eq!(id_from_url("https://archidekt.com/decks/abc"), None);
    }

    #[test]
    fn real_archidekt_deck_becomes_a_list() {
        let json = include_str!("fixtures/archidekt-1.json");
        let i = from_json(json, false).unwrap();
        assert!(i.list.card_count > 0);
        assert_eq!(i.list.invalid_count, 0);
        let first_one = &i.list.lines[0];
        assert_eq!(first_one.name, "Thelon of Havenwood");
        assert_eq!(first_one.section, Section::Commander);
        assert!(i.ids.get(&1).is_some_and(|id| id.len() == 36));
    }

    #[test]
    fn broken_json_is_invalid_input() {
        assert_eq!(
            from_json("{", false).unwrap_err().code,
            ErrorCode::InvalidInput
        );
    }
}
