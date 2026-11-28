//! **The game lists of each deck** (`deck_game_lists`, migrations 0005 and 0013): which copies go to the game
//! when the deck has more than fit. Apart from the deck, like the tags: saving the deck does not
//! touch them and they do not change its date. They are deleted with the deck.

use rusqlite::params;
use table_engine::list::GameList;

use super::db::Db;
use crate::error::{AppError, AppResult, ErrorCode};

fn json(v: &[String]) -> AppResult<String> {
    serde_json::to_string(v).map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))
}

fn from_json(s: &str) -> Vec<String> {
    serde_json::from_str(s).unwrap_or_default()
}

/// The lists of a deck, by name.
pub fn of_deck(db: &Db, deck_id: &str) -> AppResult<Vec<GameList>> {
    let c = db.conn()?;
    let mut st = c.prepare(
        "SELECT id, name, commanders, cards FROM deck_game_lists
         WHERE deck_id = ?1 ORDER BY name COLLATE NOCASE, id",
    )?;
    let v = st
        .query_map([deck_id], |r| {
            Ok(GameList {
                id: r.get(0)?,
                name: r.get(1)?,
                commanders: from_json(&r.get::<_, String>(2)?),
                cards: from_json(&r.get::<_, String>(3)?),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

/// A list of a deck, if it exists.
pub fn one(db: &Db, deck_id: &str, id: &str) -> AppResult<Option<GameList>> {
    Ok(of_deck(db, deck_id)?.into_iter().find(|l| l.id == id))
}

/// Saves (creates or replaces) a list. Without an id, it gives it a new one; the name is cleaned
/// (no extra spaces, up to 60 characters).
pub fn save(db: &Db, deck_id: &str, list: &GameList) -> AppResult<GameList> {
    let mut l = list.clone();
    if l.id.trim().is_empty() {
        l.id = uuid::Uuid::new_v4().to_string();
    }
    l.name = l
        .name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(60)
        .collect();
    if l.name.is_empty() {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "unnamed_list"));
    }
    db.conn()?.execute(
        "INSERT INTO deck_game_lists (deck_id, id, name, commanders, cards, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(deck_id, id) DO UPDATE SET
           name = excluded.name, commanders = excluded.commanders,
           cards = excluded.cards, updated_at = excluded.updated_at",
        params![
            deck_id,
            l.id,
            l.name,
            json(&l.commanders)?,
            json(&l.cards)?,
            super::now_ms()
        ],
    )?;
    Ok(l)
}

pub fn remove(db: &Db, deck_id: &str, id: &str) -> AppResult<()> {
    db.conn()?.execute(
        "DELETE FROM deck_game_lists WHERE deck_id = ?1 AND id = ?2",
        params![deck_id, id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::decks;

    fn game_list(name: &str) -> GameList {
        GameList {
            id: String::new(),
            name: name.into(),
            commanders: vec!["a".into()],
            cards: vec!["b".into(), "c".into()],
        }
    }

    #[test]
    fn save_read_replace_and_delete() {
        let db = Db::in_memory().unwrap();
        let d = decks::create(&db, "Grande", None).unwrap();
        let l = save(&db, &d.id, &game_list("  Torneo   de  viernes ")).unwrap();
        assert!(!l.id.is_empty());
        assert_eq!(l.name, "Torneo de viernes");
        save(&db, &d.id, &game_list("Casual")).unwrap();
        let all = of_deck(&db, &d.id).unwrap();
        assert_eq!(
            all.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(),
            vec!["Casual", "Torneo de viernes"]
        );
        let mut another = l.clone();
        another.cards = vec!["z".into()];
        save(&db, &d.id, &another).unwrap();
        assert_eq!(one(&db, &d.id, &l.id).unwrap().unwrap().cards, vec!["z"]);
        remove(&db, &d.id, &l.id).unwrap();
        assert_eq!(of_deck(&db, &d.id).unwrap().len(), 1);
        assert!(save(&db, &d.id, &game_list("   ")).is_err());
    }

    #[test]
    fn removed_with_deck() {
        let db = Db::in_memory().unwrap();
        let d = decks::create(&db, "Grande", None).unwrap();
        save(&db, &d.id, &game_list("Torneo")).unwrap();
        decks::delete(&db, &d.id).unwrap();
        assert!(of_deck(&db, &d.id).unwrap().is_empty());
    }
}
