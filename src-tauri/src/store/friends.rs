//! **The conversation with each friend**, already decrypted, and what this device knows about their
//! keys (migration 0010). The server stores none of this in the clear.

use std::collections::BTreeMap;

use rusqlite::OptionalExtension;
use serde::Serialize;
use ts_rs::TS;

use super::db::Db;
use crate::error::AppResult;
use crate::friends::encryption::{Content, Letter};

/// A message of the conversation, as the frontend paints it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "MensajeAmigo")]
pub struct Message {
    #[ts(type = "number")]
    pub id: i64,
    #[serde(rename = "amigo")]
    pub friend: String,
    #[serde(rename = "mio")]
    pub mine: bool,
    /// `texto` or `invitacion` (then `texto` is the direct code of the game).
    #[serde(rename = "tipo")]
    pub kind: String,
    #[serde(rename = "texto")]
    pub text: String,
    #[ts(type = "number")]
    #[serde(rename = "enviado")]
    pub sent: i64,
    #[ts(type = "number")]
    #[serde(rename = "orden")]
    pub order: i64,
    /// `pendiente` · `enviado` · `entregado` · `fallido` (mine) · `recibido`.
    #[serde(rename = "estado")]
    pub status: String,
}

fn message_parts(c: &Letter) -> (&'static str, &str) {
    match &c.content {
        Content::Text { text } => ("texto", text),
        Content::Invitation { code } => ("invitacion", code),
    }
}

/// Records a received one. `false` if it was already there (the earlier `ack` was lost).
pub fn save_received(
    db: &Db,
    friend: &str,
    card: &Letter,
    server_id: &str,
    order: i64,
) -> AppResult<bool> {
    let (kind, text) = message_parts(card);
    let n = db.conn()?.execute(
        "INSERT OR IGNORE INTO amigos_mensajes
             (amigo, mio, tipo, texto, enviado, orden, estado, id_servidor)
         VALUES (?1, 0, ?2, ?3, ?4, ?5, 'recibido', ?6)",
        (friend, kind, text, card.sent_at, order, server_id),
    )?;
    Ok(n > 0)
}

/// Records one of mine before sending it (so it is not lost if the send fails).
pub fn save_mine(
    db: &Db,
    friend: &str,
    card: &Letter,
    client_id: &str,
    order: i64,
) -> AppResult<i64> {
    let (kind, text) = message_parts(card);
    let c = db.conn()?;
    c.execute(
        "INSERT INTO amigos_mensajes
             (amigo, mio, tipo, texto, enviado, orden, estado, id_cliente)
         VALUES (?1, 1, ?2, ?3, ?4, ?5, 'pendiente', ?6)",
        (friend, kind, text, card.sent_at, order, client_id),
    )?;
    Ok(c.last_insert_rowid())
}

pub fn set_status(db: &Db, client_id: &str, app_state: &str) -> AppResult<()> {
    db.conn()?.execute(
        "UPDATE amigos_mensajes SET estado = ?2 WHERE id_cliente = ?1 AND mio = 1
             AND estado != 'entregado'",
        (client_id, app_state),
    )?;
    Ok(())
}

pub fn mark_sent(db: &Db, client_id: &str, server_id: &str) -> AppResult<()> {
    db.conn()?.execute(
        "UPDATE amigos_mensajes SET estado = 'enviado', id_servidor = ?2
         WHERE id_cliente = ?1 AND mio = 1 AND estado != 'entregado'",
        (client_id, server_id),
    )?;
    Ok(())
}

/// A message of mine by its local id (to retry a failed one).
pub fn mine(db: &Db, id: i64) -> AppResult<Option<(Message, String)>> {
    Ok(db
        .conn()?
        .query_row(
            "SELECT id, amigo, mio, tipo, texto, enviado, orden, estado, id_cliente
             FROM amigos_mensajes WHERE id = ?1 AND mio = 1",
            [id],
            |r| {
                Ok((
                    message_from_row(r)?,
                    r.get::<_, Option<String>>(8)?.unwrap_or_default(),
                ))
            },
        )
        .optional()?)
}

/// Those of mine that have not reached the server yet (a network failure): they are retried with
/// the same `client_id` (the server does not duplicate).
pub fn pending(db: &Db) -> AppResult<Vec<(Message, String)>> {
    let c = db.conn()?;
    let mut st = c.prepare(
        "SELECT id, amigo, mio, tipo, texto, enviado, orden, estado, id_cliente
         FROM amigos_mensajes WHERE mio = 1 AND estado = 'pendiente' ORDER BY orden LIMIT 50",
    )?;
    let v = st
        .query_map([], |r| {
            Ok((
                message_from_row(r)?,
                r.get::<_, Option<String>>(8)?.unwrap_or_default(),
            ))
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

fn message_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Message> {
    Ok(Message {
        id: r.get(0)?,
        friend: r.get(1)?,
        mine: r.get::<_, i64>(2)? != 0,
        kind: r.get(3)?,
        text: r.get(4)?,
        sent: r.get(5)?,
        order: r.get(6)?,
        status: r.get(7)?,
    })
}

/// The conversation with a friend, from oldest to newest: the `limit` previous to `before` (an id),
/// or the latest ones.
pub fn conversation(
    db: &Db,
    friend: &str,
    before: Option<i64>,
    limit: u32,
) -> AppResult<Vec<Message>> {
    let c = db.conn()?;
    let mut st = c.prepare(
        "SELECT id, amigo, mio, tipo, texto, enviado, orden, estado FROM amigos_mensajes
         WHERE amigo = ?1 AND (?2 IS NULL OR id < ?2)
         ORDER BY orden DESC, id DESC LIMIT ?3",
    )?;
    let mut v: Vec<Message> = st
        .query_map((friend, before, limit), message_from_row)?
        .collect::<Result<_, _>>()?;
    v.reverse();
    Ok(v)
}

/// How many unread messages there are from each friend.
pub fn unread(db: &Db) -> AppResult<BTreeMap<String, u32>> {
    let c = db.conn()?;
    let mut st = c.prepare(
        "SELECT m.amigo, COUNT(*) FROM amigos_mensajes m
         LEFT JOIN amigos_claves k ON k.amigo = m.amigo
         WHERE m.mio = 0 AND m.orden > COALESCE(k.leido_hasta, 0)
         GROUP BY m.amigo",
    )?;
    let v = st
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn mark_read(db: &Db, friend: &str) -> AppResult<()> {
    db.conn()?.execute(
        "UPDATE amigos_claves SET leido_hasta =
             (SELECT COALESCE(MAX(orden), 0) FROM amigos_mensajes WHERE amigo = ?1)
         WHERE amigo = ?1",
        [friend],
    )?;
    Ok(())
}

/// What this device knows about the encryption key of a friend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Trust {
    pub verified: bool,
    /// Their key changed since the last time we saw it (it warns until it is looked at).
    pub changed: bool,
}

/// Records the encryption key `sync` brings for a friend. If it differs from the one there was, it
/// is marked as changed and stops being verified.
pub fn record_key(db: &Db, friend: &str, key: &str) -> AppResult<Trust> {
    let c = db.conn()?;
    let before: Option<(String, i64, i64)> = c
        .query_row(
            "SELECT clave_cifrado, verificado, cambio FROM amigos_claves WHERE amigo = ?1",
            [friend],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    match before {
        None => {
            c.execute(
                "INSERT INTO amigos_claves (amigo, clave_cifrado) VALUES (?1, ?2)",
                (friend, key),
            )?;
            Ok(Trust::default())
        }
        Some((old_one, verified, changed)) if old_one == key => Ok(Trust {
            verified: verified != 0,
            changed: changed != 0,
        }),
        Some(_) => {
            c.execute(
                "UPDATE amigos_claves SET clave_cifrado = ?2, verificado = 0, cambio = 1
                 WHERE amigo = ?1",
                (friend, key),
            )?;
            Ok(Trust {
                verified: false,
                changed: true,
            })
        }
    }
}

/// The safety number was checked (or the change notice was seen).
pub fn verify(db: &Db, friend: &str, verified: bool) -> AppResult<()> {
    db.conn()?.execute(
        "UPDATE amigos_claves SET verificado = ?2, cambio = 0 WHERE amigo = ?1",
        (friend, i64::from(verified)),
    )?;
    Ok(())
}

/// Deletes the conversation and what is known about a friend (when removing or blocking them).
pub fn forget(db: &Db, friend: &str) -> AppResult<()> {
    let c = db.conn()?;
    c.execute("DELETE FROM amigos_mensajes WHERE amigo = ?1", [friend])?;
    c.execute("DELETE FROM amigos_claves WHERE amigo = ?1", [friend])?;
    c.execute("DELETE FROM amigos_alias WHERE amigo = ?1", [friend])?;
    Ok(())
}

/// Deletes everything about friends on this device (on leaving the service and asking for it to be
/// deleted).
pub fn delete_all(db: &Db) -> AppResult<()> {
    let c = db.conn()?;
    c.execute("DELETE FROM amigos_mensajes", [])?;
    c.execute("DELETE FROM amigos_claves", [])?;
    c.execute("DELETE FROM amigos_alias", [])?;
    Ok(())
}

/// The longest the name I give a friend can be (in characters).
pub const MAX_ALIAS: usize = 32;
/// The longest a friend's note can be (in characters).
pub const MAX_NOTE_LENGTH: usize = 500;

/// What I record about a friend, only for me (migration 0011).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Personal {
    pub alias: Option<String>,
    pub note: Option<String>,
}

fn cleaned(text: &str, max: usize) -> Option<String> {
    let t: String = text.trim().chars().take(max).collect();
    let t = t.trim_end().to_string();
    (!t.is_empty()).then_some(t)
}

/// Sets the name I see a friend with and their note (empty removes each one). Returns what remains.
pub fn set_personal(db: &Db, friend: &str, alias: &str, note: &str) -> AppResult<Personal> {
    let p = Personal {
        alias: cleaned(alias, MAX_ALIAS),
        note: cleaned(note, MAX_NOTE_LENGTH),
    };
    let c = db.conn()?;
    if p.alias.is_none() && p.note.is_none() {
        c.execute("DELETE FROM amigos_alias WHERE amigo = ?1", [friend])?;
    } else {
        c.execute(
            "INSERT INTO amigos_alias (amigo, alias, nota) VALUES (?1, ?2, ?3)
             ON CONFLICT(amigo) DO UPDATE SET alias = excluded.alias, nota = excluded.nota",
            (friend, &p.alias, &p.note),
        )?;
    }
    Ok(p)
}

/// What is recorded about each friend.
pub fn personal(db: &Db) -> AppResult<BTreeMap<String, Personal>> {
    let c = db.conn()?;
    let mut st = c.prepare("SELECT amigo, alias, nota FROM amigos_alias")?;
    let rows = st.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            Personal {
                alias: r.get(1)?,
                note: r.get(2)?,
            },
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Only the names set, by friend (for the notifications).
pub fn alias(db: &Db) -> AppResult<BTreeMap<String, String>> {
    Ok(personal(db)?
        .into_iter()
        .filter_map(|(k, p)| p.alias.map(|a| (k, a)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn as_text(t: &str, sent: i64) -> Letter {
        Letter {
            content: Content::Text { text: t.into() },
            sent_at: sent,
        }
    }

    #[test]
    fn name_and_note_set_clear_and_forgotten_with_friend() {
        let db = Db::in_memory().unwrap();
        let p = set_personal(
            &db,
            "ana",
            "  Ana del club ",
            " Juega Atraxa, odia el control ",
        )
        .unwrap();
        assert_eq!(p.alias.as_deref(), Some("Ana del club"));
        assert_eq!(p.note.as_deref(), Some("Juega Atraxa, odia el control"));
        // Only the note: the name is removed and the row stays.
        let p = set_personal(&db, "ana", "", "nota").unwrap();
        assert_eq!(p.alias, None);
        assert!(alias(&db).unwrap().is_empty());
        assert_eq!(personal(&db).unwrap()["ana"].note.as_deref(), Some("nota"));
        let length = "x".repeat(600);
        let p = set_personal(&db, "bea", &length, &length).unwrap();
        assert_eq!(p.alias.map(|a| a.chars().count()), Some(MAX_ALIAS));
        assert_eq!(p.note.map(|a| a.chars().count()), Some(MAX_NOTE_LENGTH));
        // With nothing, the row goes.
        set_personal(&db, "bea", " ", "").unwrap();
        assert_eq!(personal(&db).unwrap().len(), 1);
        forget(&db, "ana").unwrap();
        assert!(personal(&db).unwrap().is_empty());
    }

    #[test]
    fn conversation_is_ordered_without_duplicates() {
        let db = Db::in_memory().unwrap();
        assert!(save_received(&db, "ana", &as_text("hola", 1), "s1", 100).unwrap());
        // The `ack` was lost and it arrives again: it is not duplicated.
        assert!(!save_received(&db, "ana", &as_text("hola", 1), "s1", 150).unwrap());
        save_mine(&db, "ana", &as_text("qué tal", 2), "c1", 200).unwrap();
        let invite = Letter {
            content: Content::Invitation {
                code: "PB1-x".into(),
            },
            sent_at: 3,
        };
        save_received(&db, "ana", &invite, "s2", 300).unwrap();
        save_received(&db, "bea", &as_text("otra", 1), "s3", 120).unwrap();
        let c = conversation(&db, "ana", None, 50).unwrap();
        let texts: Vec<_> = c
            .iter()
            .map(|m| (m.text.as_str(), m.mine, m.kind.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                ("hola", false, "texto"),
                ("qué tal", true, "texto"),
                ("PB1-x", false, "invitacion")
            ]
        );
        assert_eq!(c[1].status, "pendiente");
        // Paging backwards.
        let before = conversation(&db, "ana", Some(c[2].id), 1).unwrap();
        assert_eq!(before.len(), 1);
        assert_eq!(before[0].text, "qué tal");
    }

    #[test]
    fn my_statuses_advance_to_delivered_only() {
        let db = Db::in_memory().unwrap();
        let id = save_mine(&db, "ana", &as_text("x", 1), "c1", 1).unwrap();
        assert_eq!(pending(&db).unwrap().len(), 1);
        mark_sent(&db, "c1", "s9").unwrap();
        assert!(pending(&db).unwrap().is_empty());
        set_status(&db, "c1", "entregado").unwrap();
        // A late `mark_sent` (retry) does not send it back.
        mark_sent(&db, "c1", "s9").unwrap();
        set_status(&db, "c1", "fallido").unwrap();
        assert_eq!(mine(&db, id).unwrap().unwrap().0.status, "entregado");
    }

    #[test]
    fn unread_and_reading() {
        let db = Db::in_memory().unwrap();
        record_key(&db, "ana", "k").unwrap();
        save_received(&db, "ana", &as_text("a", 1), "s1", 10).unwrap();
        save_received(&db, "ana", &as_text("b", 1), "s2", 20).unwrap();
        save_mine(&db, "ana", &as_text("c", 1), "c1", 30).unwrap();
        assert_eq!(unread(&db).unwrap().get("ana"), Some(&2));
        mark_read(&db, "ana").unwrap();
        assert!(unread(&db).unwrap().is_empty());
        save_received(&db, "ana", &as_text("d", 1), "s3", 40).unwrap();
        assert_eq!(unread(&db).unwrap().get("ana"), Some(&1));
    }

    #[test]
    fn changed_friend_key_unverifies_and_warns() {
        let db = Db::in_memory().unwrap();
        assert_eq!(record_key(&db, "ana", "k1").unwrap(), Trust::default());
        verify(&db, "ana", true).unwrap();
        assert!(record_key(&db, "ana", "k1").unwrap().verified);
        let c = record_key(&db, "ana", "k2").unwrap();
        assert!(!c.verified && c.changed);
        // It keeps warning until it is looked at.
        assert!(record_key(&db, "ana", "k2").unwrap().changed);
        verify(&db, "ana", false).unwrap();
        assert!(!record_key(&db, "ana", "k2").unwrap().changed);
    }

    #[test]
    fn forget_and_delete_all() {
        let db = Db::in_memory().unwrap();
        record_key(&db, "ana", "k").unwrap();
        save_received(&db, "ana", &as_text("a", 1), "s1", 10).unwrap();
        save_received(&db, "bea", &as_text("b", 1), "s2", 10).unwrap();
        forget(&db, "ana").unwrap();
        assert!(conversation(&db, "ana", None, 10).unwrap().is_empty());
        assert_eq!(conversation(&db, "bea", None, 10).unwrap().len(), 1);
        delete_all(&db).unwrap();
        assert!(conversation(&db, "bea", None, 10).unwrap().is_empty());
    }
}
