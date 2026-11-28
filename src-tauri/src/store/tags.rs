//! **Organizar la biblioteca**: las etiquetas del usuario (nombre y color) y
//! lo que se apunta de cada deck sin tocar sus cartas (favorito, notas,
//! portada). Nada de esto cambia la fecha de modificación del deck.

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::db::Db;
use crate::error::{AppError, AppResult, ErrorCode};
use proxy_core::stats::DeckKind;

/// Colores de etiqueta que entiende la pantalla.
pub const COLORS: [&str; 10] = [
    "gray", "red", "orange", "amber", "green", "teal", "sky", "blue", "violet", "pink",
];

/// Una etiqueta del usuario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Tag {
    pub id: String,
    pub name: String,
    /// Uno de [`COLORES`].
    pub color: String,
    /// Un id de Iconify (`game-icons:crown`), si se le puso.
    #[serde(default)]
    pub icon: Option<String>,
}

fn invalid(reason: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput).with("motivo", reason)
}

/// Nombre limpio (sin espacios de más, hasta 40 caracteres) y color válido.
fn clean(name: &str, color: &str) -> AppResult<(String, String)> {
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name.chars().take(40).collect();
    if name.is_empty() {
        return Err(invalid("tag_vacio"));
    }
    let color = if COLORS.contains(&color) {
        color.to_string()
    } else {
        COLORS[0].to_string()
    };
    Ok((name, color))
}

/// Todas, por nombre.
pub fn list(db: &Db) -> AppResult<Vec<Tag>> {
    let c = db.conn()?;
    let mut st =
        c.prepare("SELECT id, name, color, icon FROM tags ORDER BY name COLLATE NOCASE")?;
    let v = st
        .query_map([], |r| {
            Ok(Tag {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                icon: r.get(3)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

fn find_by_name(db: &Db, name: &str) -> AppResult<Option<Tag>> {
    Ok(db
        .conn()?
        .query_row(
            "SELECT id, name, color, icon FROM tags WHERE name = ?1 COLLATE NOCASE",
            [name],
            |r| {
                Ok(Tag {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                    icon: r.get(3)?,
                })
            },
        )
        .optional()?)
}

/// Crea una etiqueta. Si ya hay una con ese nombre (sin mirar mayúsculas),
/// devuelve esa.
pub fn create(db: &Db, name: &str, color: &str) -> AppResult<Tag> {
    let (name, color) = clean(name, color)?;
    if let Some(t) = find_by_name(db, &name)? {
        return Ok(t);
    }
    let t = Tag {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        color,
        icon: None,
    };
    db.conn()?.execute(
        "INSERT INTO tags (id, name, color, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![t.id, t.name, t.color, super::now_ms()],
    )?;
    Ok(t)
}

/// Cambia nombre y color. Un nombre que ya tiene otra etiqueta no vale.
pub fn update(db: &Db, id: &str, name: &str, color: &str) -> AppResult<Tag> {
    let (name, color) = clean(name, color)?;
    if find_by_name(db, &name)?.is_some_and(|t| t.id != id) {
        return Err(invalid("tag_repetido").with("nombre", &name));
    }
    let n = db.conn()?.execute(
        "UPDATE tags SET name = ?2, color = ?3 WHERE id = ?1",
        (id, &name, &color),
    )?;
    if n == 0 {
        return Err(AppError::new(ErrorCode::NotFound).with("tag", id));
    }
    let icon = db
        .conn()?
        .query_row("SELECT icon FROM tags WHERE id = ?1", [id], |r| r.get(0))?;
    Ok(Tag {
        id: id.to_string(),
        name,
        color,
        icon,
    })
}

/// Pone o quita el icono (un id de Iconify).
pub fn set_icon(db: &Db, id: &str, icon: Option<&str>) -> AppResult<()> {
    if icon.is_some_and(|i| !crate::icons::valid_id(i)) {
        return Err(invalid("icono"));
    }
    let n = db
        .conn()?
        .execute("UPDATE tags SET icon = ?2 WHERE id = ?1", (id, icon))?;
    if n == 0 {
        return Err(AppError::new(ErrorCode::NotFound).with("tag", id));
    }
    Ok(())
}

/// Borra la etiqueta (y se la quita a sus decks).
pub fn delete(db: &Db, id: &str) -> AppResult<()> {
    db.conn()?.execute("DELETE FROM tags WHERE id = ?1", [id])?;
    Ok(())
}

/// Pone las etiquetas `poner` y quita `quitar` a todos los `decks`.
pub fn tag_decks(db: &Db, decks: &[String], add: &[String], to_remove: &[String]) -> AppResult<()> {
    let mut c = db.conn()?;
    let tx = c.transaction()?;
    {
        let mut ins = tx.prepare_cached(
            "INSERT OR IGNORE INTO deck_tags (deck_id, tag_id)
             SELECT ?1, ?2 WHERE EXISTS(SELECT 1 FROM decks WHERE id = ?1)
                            AND EXISTS(SELECT 1 FROM tags WHERE id = ?2)",
        )?;
        let mut del =
            tx.prepare_cached("DELETE FROM deck_tags WHERE deck_id = ?1 AND tag_id = ?2")?;
        for d in decks {
            for t in add {
                ins.execute([d, t])?;
            }
            for t in to_remove {
                del.execute([d, t])?;
            }
        }
    }
    tx.commit()?;
    Ok(())
}

/// Las etiquetas de un deck (con nombre y color, para llevarlas en un `.pbdeck`).
pub fn of_deck(db: &Db, deck: &str) -> AppResult<Vec<Tag>> {
    let c = db.conn()?;
    let mut st = c.prepare(
        "SELECT t.id, t.name, t.color, t.icon FROM tags t JOIN deck_tags dt ON dt.tag_id = t.id
         WHERE dt.deck_id = ?1 ORDER BY t.name COLLATE NOCASE",
    )?;
    let v = st
        .query_map([deck], |r| {
            Ok(Tag {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                icon: r.get(3)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

/// Marca o desmarca como favoritos.
pub fn set_pinned(db: &Db, decks: &[String], enabled: bool) -> AppResult<()> {
    let mut c = db.conn()?;
    let tx = c.transaction()?;
    {
        let mut st = tx.prepare_cached("UPDATE decks SET pinned = ?2 WHERE id = ?1")?;
        for d in decks {
            st.execute(params![d, i64::from(enabled)])?;
        }
    }
    tx.commit()?;
    Ok(())
}

fn ensure_found(n: usize, id: &str) -> AppResult<()> {
    if n == 0 {
        return Err(AppError::new(ErrorCode::NotFound).with("deck", id));
    }
    Ok(())
}

/// Las notas del deck (texto libre, hasta 4000 caracteres).
pub fn set_notes(db: &Db, deck: &str, text: &str) -> AppResult<()> {
    let text: String = text.trim_end().chars().take(4000).collect();
    let n = db
        .conn()?
        .execute("UPDATE decks SET notes = ?2 WHERE id = ?1", (deck, text))?;
    ensure_found(n, deck)
}

/// Los idiomas que se pueden elegir para un deck (los de la Biblioteca).
pub const LANGUAGES: [&str; 12] = [
    "es", "en", "fr", "de", "it", "pt", "ja", "ko", "ru", "zhs", "zht", "ph",
];

/// El idioma de varios decks elegido a mano (`None`: el que se calcula).
pub fn set_language(db: &Db, decks: &[String], lang: Option<&str>) -> AppResult<()> {
    if let Some(l) = lang {
        if !LANGUAGES.contains(&l) {
            return Err(AppError::new(ErrorCode::InvalidInput)
                .with("motivo", "idioma")
                .with("idioma", l));
        }
    }
    let mut c = db.conn()?;
    let tx = c.transaction()?;
    {
        let mut st = tx.prepare_cached("UPDATE decks SET lang_override = ?2 WHERE id = ?1")?;
        for d in decks {
            st.execute(params![d, lang])?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// El formato de varios decks elegido a mano (`None`: el que se deduce). No
/// toca `updated_at`: no cambia el deck.
pub fn set_kind(db: &Db, decks: &[String], kind: Option<DeckKind>) -> AppResult<()> {
    let text = kind.map(crate::store::decks::kind_to_text);
    let mut c = db.conn()?;
    let tx = c.transaction()?;
    {
        let mut st = tx.prepare_cached("UPDATE decks SET kind_override = ?2 WHERE id = ?1")?;
        for d in decks {
            st.execute(params![d, text])?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// La carta de la portada (`None`: la primera).
pub fn set_cover(db: &Db, deck: &str, card: Option<&str>) -> AppResult<()> {
    let n = db.conn()?.execute(
        "UPDATE decks SET cover_card_id = ?2 WHERE id = ?1",
        (deck, card),
    )?;
    ensure_found(n, deck)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::decks;

    fn db_with_decks(n: usize) -> (Db, Vec<String>) {
        let db = Db::in_memory().unwrap();
        let ids = (0..n)
            .map(|i| decks::create(&db, &format!("Deck {i}"), None).unwrap().id)
            .collect();
        (db, ids)
    }

    #[test]
    fn creating_same_name_returns_existing() {
        let (db, _) = db_with_decks(0);
        let a = create(&db, "  Commander  ", "red").unwrap();
        assert_eq!(a.name, "Commander");
        let b = create(&db, "commander", "blue").unwrap();
        assert_eq!(a, b);
        assert_eq!(list(&db).unwrap().len(), 1);
        // Color desconocido: gris. Nombre vacío: no.
        assert_eq!(create(&db, "Otra", "fucsia").unwrap().color, "gray");
        assert_eq!(
            create(&db, "   ", "red").unwrap_err().code,
            ErrorCode::InvalidInput
        );
    }

    #[test]
    fn rename_does_not_overwrite_another_tag() {
        let (db, _) = db_with_decks(0);
        let a = create(&db, "Español", "red").unwrap();
        create(&db, "Inglés", "blue").unwrap();
        let e = update(&db, &a.id, "inglés", "red").unwrap_err();
        assert_eq!(e.params["motivo"], "tag_repetido");
        // El mismo nombre con otras mayúsculas, en la misma etiqueta, sí.
        let a2 = update(&db, &a.id, "ESPAÑOL", "green").unwrap();
        assert_eq!((a2.name.as_str(), a2.color.as_str()), ("ESPAÑOL", "green"));
        assert_eq!(
            update(&db, "x", "Z", "red").unwrap_err().code,
            ErrorCode::NotFound
        );
    }

    #[test]
    fn bulk_tagging_and_delete_cleans_up() {
        let (db, ids) = db_with_decks(3);
        let a = create(&db, "A", "red").unwrap();
        let b = create(&db, "B", "blue").unwrap();
        tag_decks(&db, &ids, &[a.id.clone(), b.id.clone()], &[]).unwrap();
        // Repetir no duplica; un deck o etiqueta que no existe se ignora.
        tag_decks(
            &db,
            &[ids[0].clone(), "no".into()],
            &[a.id.clone(), "x".into()],
            &[],
        )
        .unwrap();
        tag_decks(&db, &ids[1..2], &[], std::slice::from_ref(&a.id)).unwrap();
        let l = decks::list(&db).unwrap();
        let from = |id: &str| {
            let mut t = l.iter().find(|d| d.id == id).unwrap().tags.clone();
            t.sort();
            t
        };
        let mut ab = vec![a.id.clone(), b.id.clone()];
        ab.sort();
        assert_eq!(from(&ids[0]), ab);
        assert_eq!(from(&ids[1]), vec![b.id.clone()]);
        assert_eq!(of_deck(&db, &ids[0]).unwrap().len(), 2);
        // Borrar la etiqueta se la quita a todos; borrar un deck, sus filas.
        delete(&db, &b.id).unwrap();
        decks::delete(&db, &ids[0]).unwrap();
        let n: i64 = db
            .conn()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM deck_tags", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1); // el deck 2 con «A»
    }

    #[test]
    fn pin_notes_and_cover_keep_date() {
        let (db, ids) = db_with_decks(1);
        let before = decks::list(&db).unwrap()[0].updated_at;
        set_pinned(&db, &ids, true).unwrap();
        set_notes(&db, &ids[0], "Para el viernes  \n").unwrap();
        set_cover(&db, &ids[0], Some("c3")).unwrap();
        let d = &decks::list(&db).unwrap()[0];
        assert!(d.pinned);
        assert_eq!(d.notes, "Para el viernes");
        assert_eq!(d.cover_card_id.as_deref(), Some("c3"));
        assert_eq!(d.updated_at, before);
        assert_eq!(
            set_notes(&db, "x", "a").unwrap_err().code,
            ErrorCode::NotFound
        );
    }

    #[test]
    fn chosen_language_keeps_date_and_can_be_removed() {
        let (db, ids) = db_with_decks(2);
        let dates = |db: &Db| -> Vec<(String, i64)> {
            let mut v: Vec<_> = decks::list(db)
                .unwrap()
                .into_iter()
                .map(|d| (d.id, d.updated_at))
                .collect();
            v.sort();
            v
        };
        let before = dates(&db);
        set_language(&db, &ids, Some("es")).unwrap();
        let l = decks::list(&db).unwrap();
        assert!(l.iter().all(|d| d.lang_override.as_deref() == Some("es")));
        assert_eq!(dates(&db), before);
        set_language(&db, &ids[..1], None).unwrap();
        assert_eq!(decks::language_of(&db, &ids[0]).unwrap(), None);
        assert_eq!(
            decks::language_of(&db, &ids[1]).unwrap().as_deref(),
            Some("es")
        );
        let e = set_language(&db, &ids, Some("klingon")).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        // La copia se lleva el idioma.
        let copy = decks::duplicate(&db, &ids[1], "Copia").unwrap();
        assert_eq!(
            decks::language_of(&db, &copy.id).unwrap().as_deref(),
            Some("es")
        );
    }
}
