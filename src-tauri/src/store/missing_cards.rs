//! **The cards a deck's list names and nobody knows** (`deck_missing_cards`, migration 0018): new
//! or not released yet, Scryfall did not have them when the list was loaded. They are not in the
//! deck (nor on its sheets): only their name is kept, for the games created with
//! `TableConfig::unidentified` (`table::unidentified`). Apart from the deck, like the tags.

use rusqlite::params;
use serde::{Deserialize, Serialize};
use tapete_core::decklist::Section;
use tapete_core::model::{CardSource, Deck};
use ts_rs::TS;

use super::db::Db;
use crate::error::{AppError, AppResult, ErrorCode};

/// What tells the id of a missing card from that of a card of the deck, in a game list and at
/// the table.
pub const ID_PREFIX: &str = "missing:";
/// The most copies kept of a deck.
const MAX_CARDS: usize = 250;
/// The longest name (in characters).
const MAX_NAME: usize = 150;

/// One copy of a card that was not found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingCard {
    pub id: String,
    pub name: String,
    pub section: Section,
}

/// A line of the list that was not found, as the screen says it when loading.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MissingLine {
    pub name: String,
    pub qty: u32,
    pub section: Section,
}

/// Whether it is the id of a missing card.
pub fn is_missing_id(id: &str) -> bool {
    id.starts_with(ID_PREFIX)
}

/// Only what is played: the sideboard and the maybeboard are not, and tokens are asked for at
/// the table.
fn is_played(s: Section) -> bool {
    matches!(s, Section::Main | Section::Commander | Section::Companion)
}

fn section_code(s: Section) -> &'static str {
    match s {
        Section::Commander => "commander",
        Section::Companion => "companion",
        _ => "main",
    }
}

fn section_from(code: &str) -> Section {
    match code {
        "commander" => Section::Commander,
        "companion" => Section::Companion,
        _ => Section::Main,
    }
}

/// Everything noted for a deck, in the order of the list.
pub fn noted(db: &Db, deck_id: &str) -> AppResult<Vec<MissingCard>> {
    let c = db.conn()?;
    let mut st = c.prepare_cached(
        "SELECT id, name, section FROM deck_missing_cards WHERE deck_id = ?1 ORDER BY position, id",
    )?;
    let rows = st.query_map([deck_id], |r| {
        Ok(MissingCard {
            id: r.get(0)?,
            name: r.get(1)?,
            section: section_from(&r.get::<_, String>(2)?),
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The ones the deck still lacks: a card added later with that name (one's own image, usually)
/// takes the place of one of them.
pub fn of_deck(db: &Db, deck: &Deck) -> AppResult<Vec<MissingCard>> {
    let mut missing = noted(db, &deck.id)?;
    for c in &deck.cards {
        if missing.is_empty() {
            break;
        }
        if matches!(c.source, CardSource::Blank) {
            continue;
        }
        let name = c.meta.name.trim().to_lowercase();
        if let Some(i) = missing.iter().position(|m| m.name.to_lowercase() == name) {
            missing.remove(i);
        }
    }
    Ok(missing)
}

/// Notes what a load did not find: instead of what there was (`replace`) or after it.
pub fn note(db: &Db, deck_id: &str, lines: &[MissingLine], replace: bool) -> AppResult<()> {
    let mut all = if replace {
        Vec::new()
    } else {
        noted(db, deck_id)?
    };
    for l in lines.iter().filter(|l| is_played(l.section)) {
        let name: String = l.name.trim().chars().take(MAX_NAME).collect();
        if name.is_empty() {
            continue;
        }
        for _ in 0..l.qty.min(MAX_CARDS as u32) {
            all.push(MissingCard {
                id: format!("{ID_PREFIX}{}", uuid::Uuid::new_v4()),
                name: name.clone(),
                section: l.section,
            });
        }
    }
    set(db, deck_id, &all)
}

/// Leaves exactly these (also for a deck that arrives in a package). Those that make no sense are
/// skipped.
pub fn set(db: &Db, deck_id: &str, cards: &[MissingCard]) -> AppResult<()> {
    let mut c = db.conn()?;
    let tx = c.transaction()?;
    let exists: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM decks WHERE id = ?1)",
        [deck_id],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(AppError::new(ErrorCode::NotFound).with("deck", deck_id));
    }
    tx.execute(
        "DELETE FROM deck_missing_cards WHERE deck_id = ?1",
        [deck_id],
    )?;
    let valid = |m: &&MissingCard| {
        is_missing_id(&m.id)
            && m.id.len() <= 100
            && !m.name.trim().is_empty()
            && m.name.chars().count() <= MAX_NAME
            && is_played(m.section)
    };
    for (i, m) in cards.iter().filter(valid).take(MAX_CARDS).enumerate() {
        tx.execute(
            "INSERT OR IGNORE INTO deck_missing_cards (deck_id, id, name, section, position)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![deck_id, m.id, m.name, section_code(m.section), i as i64],
        )?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::decks;
    use tapete_core::model::{BackSpec, CardEdits, CardMeta, DeckCard};

    fn line(name: &str, qty: u32, section: Section) -> MissingLine {
        MissingLine {
            name: name.into(),
            qty,
            section,
        }
    }

    fn names(v: &[MissingCard]) -> Vec<&str> {
        v.iter().map(|m| m.name.as_str()).collect()
    }

    #[test]
    fn notes_adds_and_replaces_what_was_not_found() {
        let db = Db::in_memory().unwrap();
        let d = decks::create(&db, "Nuevo", None).unwrap();
        let first = [
            line("Frodo of Tomorrow", 1, Section::Commander),
            line("  New Forest ", 2, Section::Main),
            line("Not Played", 1, Section::Sideboard),
            line("Maybe", 1, Section::Maybeboard),
            line(" ", 1, Section::Main),
        ];
        note(&db, &d.id, &first, true).unwrap();
        let v = noted(&db, &d.id).unwrap();
        assert_eq!(names(&v), ["Frodo of Tomorrow", "New Forest", "New Forest"]);
        assert_eq!(v[0].section, Section::Commander);
        assert!(v.iter().all(|m| is_missing_id(&m.id)));
        note(&db, &d.id, &[line("Sam", 1, Section::Main)], false).unwrap();
        let more = noted(&db, &d.id).unwrap();
        assert_eq!(more[..3], v[..], "what there was keeps its id");
        assert_eq!(more[3].name, "Sam");
        note(&db, &d.id, &[], true).unwrap();
        assert!(noted(&db, &d.id).unwrap().is_empty());
        assert!(note(&db, "no such deck", &first, true).is_err());
    }

    #[test]
    fn a_card_added_with_that_name_takes_its_place() {
        let db = Db::in_memory().unwrap();
        let mut d = decks::create(&db, "Nuevo", None).unwrap();
        note(&db, &d.id, &[line("New Forest", 2, Section::Main)], true).unwrap();
        let card = |source, name: &str| DeckCard {
            id: name.into(),
            source,
            front: None,
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta {
                name: name.into(),
                ..CardMeta::default()
            },
            design: None,
            mark: None,
            own_data: None,
        };
        d.cards.push(card(CardSource::Blank, "New Forest"));
        assert_eq!(
            of_deck(&db, &d).unwrap().len(),
            2,
            "a blank slot is no card"
        );
        d.cards.push(card(
            CardSource::Custom {
                scryfall_id: None,
                external: None,
            },
            "new forest",
        ));
        assert_eq!(names(&of_deck(&db, &d).unwrap()), ["New Forest"]);
    }

    #[test]
    fn removed_with_the_deck() {
        let db = Db::in_memory().unwrap();
        let d = decks::create(&db, "Nuevo", None).unwrap();
        note(&db, &d.id, &[line("Sam", 1, Section::Main)], true).unwrap();
        decks::delete(&db, &d.id).unwrap();
        assert!(noted(&db, &d.id).unwrap().is_empty());
    }
}
