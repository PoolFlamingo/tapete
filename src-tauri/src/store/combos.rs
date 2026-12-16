//! The combos already asked for and the ones the person does not mean (migration 0017).

use std::collections::BTreeSet;

use rusqlite::{params, OptionalExtension};
use tapete_core::stats::combos::DeckCombo;

use super::db::Db;
use crate::error::{AppError, AppResult, ErrorCode};

/// Saved combos that nobody has asked for again in this time are deleted.
const KEEP_MS: i64 = 60 * 24 * 60 * 60 * 1000;
/// A package from outside does not bring more than these, nor longer.
const MAX_DISMISSED: usize = 500;
const MAX_ID: usize = 200;

/// What is saved for a list of cards.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub combos: Vec<DeckCombo>,
    /// When the data was made (as whoever gave it says it), if known.
    pub as_of: Option<String>,
    pub fetched_at: i64,
}

pub fn read(db: &Db, fingerprint: &str) -> AppResult<Option<Saved>> {
    let row: Option<(String, Option<String>, i64)> = db
        .conn()?
        .query_row(
            "SELECT combos, as_of, fetched_at FROM deck_combos WHERE fingerprint = ?1",
            [fingerprint],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    // One that cannot be read (from another version) is asked for again.
    Ok(row.and_then(|(json, as_of, fetched_at)| {
        serde_json::from_str(&json).ok().map(|combos| Saved {
            combos,
            as_of,
            fetched_at,
        })
    }))
}

pub fn save(db: &Db, fingerprint: &str, saved: &Saved) -> AppResult<()> {
    let json = serde_json::to_string(&saved.combos)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    let c = db.conn()?;
    c.execute(
        "INSERT INTO deck_combos (fingerprint, combos, as_of, fetched_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (fingerprint) DO UPDATE SET combos = ?2, as_of = ?3, fetched_at = ?4",
        params![fingerprint, json, saved.as_of, saved.fetched_at],
    )?;
    c.execute(
        "DELETE FROM deck_combos WHERE fetched_at < ?1",
        [saved.fetched_at - KEEP_MS],
    )?;
    Ok(())
}

/// The combos that are not meant in a deck.
pub fn dismissed(db: &Db, deck: &str) -> AppResult<BTreeSet<String>> {
    let c = db.conn()?;
    let mut st =
        c.prepare_cached("SELECT combo_id FROM deck_dismissed_combos WHERE deck_id = ?1")?;
    let rows = st.query_map([deck], |r| r.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn set_dismissed(db: &Db, deck: &str, combo: &str, dismissed: bool) -> AppResult<()> {
    if combo.is_empty() || combo.len() > MAX_ID {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "combo"));
    }
    let sql = if dismissed {
        "INSERT OR IGNORE INTO deck_dismissed_combos (deck_id, combo_id) VALUES (?1, ?2)"
    } else {
        "DELETE FROM deck_dismissed_combos WHERE deck_id = ?1 AND combo_id = ?2"
    };
    db.conn()?.execute(sql, [deck, combo])?;
    Ok(())
}

/// Leaves exactly these (a deck that arrives in a package). Those that make no sense are skipped.
pub fn replace_dismissed(db: &Db, deck: &str, combos: &BTreeSet<String>) -> AppResult<()> {
    let mut c = db.conn()?;
    let tx = c.transaction()?;
    tx.execute(
        "DELETE FROM deck_dismissed_combos WHERE deck_id = ?1",
        [deck],
    )?;
    for id in combos
        .iter()
        .filter(|i| !i.is_empty() && i.len() <= MAX_ID)
        .take(MAX_DISMISSED)
    {
        tx.execute(
            "INSERT INTO deck_dismissed_combos (deck_id, combo_id) VALUES (?1, ?2)",
            [deck, id],
        )?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(id: &str, fetched_at: i64) -> Saved {
        Saved {
            combos: vec![DeckCombo {
                id: id.into(),
                ..DeckCombo::default()
            }],
            as_of: Some("2026-12-16T20:11:21Z".into()),
            fetched_at,
        }
    }

    #[test]
    fn saves_and_forgets_the_old_ones() {
        let db = Db::in_memory().unwrap();
        assert_eq!(read(&db, "a").unwrap(), None);
        save(&db, "a", &saved("1-2", 5)).unwrap();
        save(&db, "a", &saved("3-4", 10)).unwrap();
        assert_eq!(read(&db, "a").unwrap(), Some(saved("3-4", 10)));
        save(&db, "b", &saved("5", KEEP_MS + 11)).unwrap();
        assert_eq!(read(&db, "a").unwrap(), None);
        // Something that cannot be read counts as not there.
        db.conn()
            .unwrap()
            .execute("UPDATE deck_combos SET combos = '{'", [])
            .unwrap();
        assert_eq!(read(&db, "b").unwrap(), None);
    }
}
