//! **The lineage of each deck** (`deck_lineage`, migration 0009): which decks on different devices
//! are the same, so that transferring a deck asks whether it is already there instead of
//! duplicating it. Apart from the deck, like the tags: it does not change `updated_at` and is
//! deleted with it.
//!
//! - A new deck takes its own id (`decks::save` does it).
//! - A duplicate is another deck: another lineage (also `decks::save`).
//! - An imported or received one keeps the lineage of the one it came from (`set`).
//! - A deck without a row (from before the migration, or inserted by hand in a test) counts with
//!   its id as lineage.

use rusqlite::OptionalExtension;

use super::db::Db;
use crate::error::AppResult;

/// The lineage of a copy and when its content was last changed (ms, on the device where it was
/// changed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lineage {
    pub lineage: String,
    pub updated_at: i64,
}

/// The lineage of a deck (its own if it has no row).
pub fn of(db: &Db, deck_id: &str) -> AppResult<Lineage> {
    let c = db.conn()?;
    let row: Option<Lineage> = c
        .query_row(
            "SELECT lineage, updated_at FROM deck_lineage WHERE deck_id = ?1",
            [deck_id],
            |r| {
                Ok(Lineage {
                    lineage: r.get(0)?,
                    updated_at: r.get(1)?,
                })
            },
        )
        .optional()?;
    if let Some(l) = row {
        return Ok(l);
    }
    let updated: Option<i64> = c
        .query_row(
            "SELECT updated_at FROM decks WHERE id = ?1",
            [deck_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(Lineage {
        lineage: deck_id.to_string(),
        updated_at: updated.unwrap_or(0),
    })
}

/// Sets the lineage of a deck (that of where it came from) and the time of its version.
pub fn set(db: &Db, deck_id: &str, lineage: &str, updated_at: i64) -> AppResult<()> {
    db.conn()?.execute(
        "INSERT INTO deck_lineage (deck_id, lineage, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(deck_id) DO UPDATE SET lineage = excluded.lineage,
           updated_at = excluded.updated_at",
        (deck_id, lineage, updated_at),
    )?;
    Ok(())
}

/// The decks of this library with that lineage, the most recent first.
pub fn decks_of(db: &Db, lineage: &str) -> AppResult<Vec<(String, i64)>> {
    let c = db.conn()?;
    // Those without a row count with their id: they are searched both ways.
    let mut st = c.prepare(
        "SELECT d.id, COALESCE(l.updated_at, d.updated_at)
         FROM decks d LEFT JOIN deck_lineage l ON l.deck_id = d.id
         WHERE COALESCE(l.lineage, d.id) = ?1
         ORDER BY 2 DESC, d.id",
    )?;
    let v = st
        .query_map([lineage], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::decks;

    #[test]
    fn new_deck_is_own_lineage_duplicate_is_not() {
        let db = Db::in_memory().unwrap();
        let d = decks::create(&db, "A", None).unwrap();
        let l = of(&db, &d.id).unwrap();
        assert_eq!(l.lineage, d.id);
        let copy = decks::duplicate(&db, &d.id, "A (copia)").unwrap();
        let lc = of(&db, &copy.id).unwrap();
        assert_eq!(lc.lineage, copy.id);
        assert_ne!(lc.lineage, l.lineage);
        assert_eq!(decks_of(&db, &d.id).unwrap().len(), 1);
    }

    #[test]
    fn deleting_deck_deletes_lineage() {
        let db = Db::in_memory().unwrap();
        let d = decks::create(&db, "A", None).unwrap();
        set(&db, &d.id, "otro", 5).unwrap();
        assert_eq!(decks_of(&db, "otro").unwrap().len(), 1);
        decks::delete(&db, &d.id).unwrap();
        let n: i64 = db
            .conn()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM deck_lineage", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
        assert!(decks_of(&db, "otro").unwrap().is_empty());
    }

    #[test]
    fn save_records_content_time_keeps_lineage() {
        let db = Db::in_memory().unwrap();
        let mut d = decks::create(&db, "A", None).unwrap();
        set(&db, &d.id, "lejano", 1).unwrap();
        d.name = "B".into();
        let t = decks::save(&db, &d).unwrap();
        let l = of(&db, &d.id).unwrap();
        assert_eq!(l.lineage, "lejano");
        assert_eq!(l.updated_at, t);
    }

    #[test]
    fn deck_without_row_uses_its_id() {
        let db = Db::in_memory().unwrap();
        db.conn()
            .unwrap()
            .execute(
                "INSERT INTO decks (id, name, settings_json, schema_version, created_at, updated_at) VALUES ('x', 'x', '{}', 1, 0, 7)",
                [],
            )
            .unwrap();
        assert_eq!(
            of(&db, "x").unwrap(),
            Lineage {
                lineage: "x".into(),
                updated_at: 7
            }
        );
        assert_eq!(decks_of(&db, "x").unwrap(), vec![("x".to_string(), 7)]);
    }

    #[test]
    fn migration_gives_each_deck_a_lineage() {
        // A database with migration 8 and a deck; then 9 is applied.
        let c = rusqlite::Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        for sql in [
            include_str!("migrations/0001_init.sql"),
            include_str!("migrations/0002_blob_refs.sql"),
            include_str!("migrations/0003_biblioteca.sql"),
            include_str!("migrations/0004_idioma_deck.sql"),
            include_str!("migrations/0005_listas_juego.sql"),
            include_str!("migrations/0006_partidas.sql"),
            include_str!("migrations/0007_icono_etiqueta.sql"),
            include_str!("migrations/0008_partida_imagenes.sql"),
        ] {
            c.execute_batch(sql).unwrap();
        }
        c.execute(
            "INSERT INTO decks (id, name, settings_json, schema_version, created_at, updated_at) VALUES ('viejo', 'v', '{}', 1, 0, 42)",
            [],
        )
        .unwrap();
        c.execute_batch(include_str!("migrations/0009_linaje.sql"))
            .unwrap();
        let (l, a): (String, i64) = c
            .query_row(
                "SELECT linaje, actualizado FROM deck_linaje WHERE deck_id = 'viejo'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((l.as_str(), a), ("viejo", 42));
    }
}
