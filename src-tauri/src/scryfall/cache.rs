//! Local cache of the Scryfall data (`scryfall_cards`): what has already been requested is not
//! requested again, and the statistics work without network.

use rusqlite::OptionalExtension;

use super::models::ScryCard;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::store::db::Db;

/// Game data: one week. Prices are refreshed separately (24 h).
pub const TTL_MS: i64 = 7 * 24 * 60 * 60 * 1000;

pub fn save(db: &Db, c: &ScryCard) -> AppResult<()> {
    let json = serde_json::to_string(c)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    db.conn()?.execute(
        "INSERT INTO scryfall_cards (id, oracle_id, name, lang, set_code, collector_number, json, fetched_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(id) DO UPDATE SET json = excluded.json, fetched_at = excluded.fetched_at",
        (
            &c.id,
            &c.oracle_id,
            &c.name,
            &c.lang,
            &c.set,
            &c.collector_number,
            json,
            crate::store::now_ms(),
        ),
    )?;
    Ok(())
}

/// A card from the cache and when it was requested (ms).
pub fn read(db: &Db, id: &str) -> AppResult<Option<(ScryCard, i64)>> {
    let row: Option<(String, i64)> = db
        .conn()?
        .query_row(
            "SELECT json, fetched_at FROM scryfall_cards WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    row.map(|(j, t)| {
        serde_json::from_str(&j)
            .map(|c| (c, t))
            .map_err(|e| AppError::new(ErrorCode::Db).with("detalle", e))
    })
    .transpose()
}

/// A specific printing (set, number and language) from the cache, the most recent.
pub fn read_printing(
    db: &Db,
    set: &str,
    number: &str,
    lang: &str,
) -> AppResult<Option<(ScryCard, i64)>> {
    let row: Option<(String, i64)> = db
        .conn()?
        .query_row(
            "SELECT json, fetched_at FROM scryfall_cards
             WHERE set_code = ?1 AND collector_number = ?2 AND lang = ?3
             ORDER BY fetched_at DESC LIMIT 1",
            (set, number, lang),
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    row.map(|(j, t)| {
        serde_json::from_str(&j)
            .map(|c| (c, t))
            .map_err(|e| AppError::new(ErrorCode::Db).with("detalle", e))
    })
    .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scryfall::resolve::tests::sample_card;

    #[test]
    fn save_and_read() {
        let db = Db::in_memory().unwrap();
        let c = sample_card(
            serde_json::json!({"id":"a","name":"Sol Ring","lang":"en","set":"cmm","collector_number":"410","prices":{"eur":"1.20"}}),
        );
        save(&db, &c).unwrap();
        save(&db, &c).unwrap();
        let (l, t) = read(&db, "a").unwrap().unwrap();
        assert_eq!(l, c);
        assert!(t > 0);
        assert!(read(&db, "b").unwrap().is_none());
    }

    #[test]
    fn read_a_printing_by_set_number_and_language() {
        let db = Db::in_memory().unwrap();
        for (id, lang) in [("en", "en"), ("es", "es")] {
            save(
                &db,
                &sample_card(serde_json::json!({"id":id,"name":"Sol Ring","lang":lang,"set":"cmm","collector_number":"410"})),
            )
            .unwrap();
        }
        let (c, _) = read_printing(&db, "cmm", "410", "en").unwrap().unwrap();
        assert_eq!(c.id, "en");
        assert!(read_printing(&db, "cmm", "411", "en").unwrap().is_none());
    }
}
