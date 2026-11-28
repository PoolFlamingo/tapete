//! **Las listas para jugar de cada deck** (`deck_listas`, migración 0005):
//! qué copias van a la partida cuando el deck tiene más de las que caben.
//! Aparte del deck, como las etiquetas: guardar el deck no las toca y no
//! cambian su fecha. Se borran con el deck.

use mesa::list::GameList;
use rusqlite::params;

use super::db::Db;
use crate::error::{AppError, AppResult, ErrorCode};

fn json(v: &[String]) -> AppResult<String> {
    serde_json::to_string(v).map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))
}

fn from_json(s: &str) -> Vec<String> {
    serde_json::from_str(s).unwrap_or_default()
}

/// Las listas de un deck, por nombre.
pub fn of_deck(db: &Db, deck_id: &str) -> AppResult<Vec<GameList>> {
    let c = db.conn()?;
    let mut st = c.prepare(
        "SELECT id, nombre, comandantes, cartas FROM deck_listas
         WHERE deck_id = ?1 ORDER BY nombre COLLATE NOCASE, id",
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

/// Una lista de un deck, si existe.
pub fn one(db: &Db, deck_id: &str, id: &str) -> AppResult<Option<GameList>> {
    Ok(of_deck(db, deck_id)?.into_iter().find(|l| l.id == id))
}

/// Guarda (crea o reemplaza) una lista. Sin id, le pone uno nuevo; el nombre
/// se limpia (sin espacios de más, hasta 60 caracteres).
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
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "lista_sin_nombre"));
    }
    db.conn()?.execute(
        "INSERT INTO deck_listas (deck_id, id, nombre, comandantes, cartas, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(deck_id, id) DO UPDATE SET
           nombre = excluded.nombre, comandantes = excluded.comandantes,
           cartas = excluded.cartas, updated_at = excluded.updated_at",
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
        "DELETE FROM deck_listas WHERE deck_id = ?1 AND id = ?2",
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
