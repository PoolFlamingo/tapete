//! **The saved decks**, with all their cards.

use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use tapete_core::model::{BackSpec, Deck, DeckCard, FaceImage, PrintSettings, DECK_SCHEMA_VERSION};
use tapete_core::stats::DeckKind;
use ts_rs::TS;

use super::db::Db;
use crate::error::{AppError, AppResult, ErrorCode};

/// What is shown of a deck in the Library (the cheap part: it comes from the database without
/// reading the cards; what has to be counted goes in `DeckDetails`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeckSummary {
    pub id: String,
    pub name: String,
    pub card_count: u32,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
    /// When it was last opened (`None`: never since 2.2).
    #[ts(type = "number | null")]
    pub opened_at: Option<i64>,
    /// Hash of the cover image (the chosen one or the first card).
    pub thumbnail: Option<String>,
    /// The name of the cover card.
    pub cover_name: Option<String>,
    /// The card chosen as cover, if one was chosen.
    pub cover_card_id: Option<String>,
    pub pinned: bool,
    pub notes: String,
    /// The language chosen by hand (Scryfall code); it takes precedence over the one computed from
    /// the cards.
    pub lang_override: Option<String>,
    /// The format chosen by hand; it takes precedence over the one deduced from the cards.
    pub kind_override: Option<DeckKind>,
    /// Its unlinked cards can be written by hand (`design::own_card`).
    pub experimental: bool,
    /// The deck tags (ids of `tags`).
    pub tags: Vec<String>,
}

fn json<T: Serialize>(v: &T) -> AppResult<String> {
    serde_json::to_string(v).map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))
}

fn from_json<T: serde::de::DeserializeOwned>(s: &str) -> AppResult<T> {
    serde_json::from_str(s).map_err(|e| AppError::new(ErrorCode::Db).with("detail", e))
}

fn back_blob(b: &BackSpec) -> Option<&str> {
    match b {
        BackSpec::Dfc { image } | BackSpec::Custom { image } => Some(&image.blob),
        BackSpec::DeckDefault => None,
    }
}

/// Creates an empty deck with the factory settings and the generic back.
pub fn create(db: &Db, name: &str, default_back: Option<FaceImage>) -> AppResult<Deck> {
    let deck = Deck {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.trim().to_string(),
        decklist_text: String::new(),
        cards: Vec::new(),
        settings: PrintSettings::default(),
        default_back,
        schema_version: DECK_SCHEMA_VERSION,
    };
    save(db, &deck)?;
    Ok(deck)
}

pub fn open(db: &Db, id: &str) -> AppResult<Deck> {
    let c = db.conn()?;
    let row: Option<(String, String, String, Option<String>, u32)> = c
        .query_row(
            "SELECT name, decklist_text, settings_json, default_back_json, schema_version FROM decks WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let (name, decklist_text, settings, back, schema_version) =
        row.ok_or_else(|| AppError::new(ErrorCode::NotFound).with("deck", id))?;
    let mut st =
        c.prepare("SELECT card_json FROM deck_cards WHERE deck_id = ?1 ORDER BY position")?;
    let cards = st
        .query_map([id], |r| r.get::<_, String>(0))?
        .map(|r| {
            r.map_err(AppError::from)
                .and_then(|s| from_json::<DeckCard>(&s))
        })
        .collect::<AppResult<Vec<_>>>()?;
    Ok(Deck {
        id: id.to_string(),
        name,
        decklist_text,
        cards,
        settings: from_json(&settings)?,
        default_back: back.as_deref().map(from_json).transpose()?,
        schema_version,
    })
}

/// Saves the whole deck in a transaction: deck data and all its cards in order. Returns the save
/// time (ms).
pub fn save(db: &Db, deck: &Deck) -> AppResult<i64> {
    let now = super::now_ms();
    let mut c = db.conn()?;
    let tx = c.transaction()?;
    save_in(&tx, deck, now)?;
    tx.commit()?;
    Ok(now)
}

/// Saves a deck whose images have changed file but which is still the same: neither its date nor
/// that of its version changes (otherwise, on another device it would look like a newer version).
pub fn save_images(db: &Db, deck: &Deck) -> AppResult<()> {
    let mut c = db.conn()?;
    let tx = c.transaction()?;
    let updated_at: i64 = tx.query_row(
        "SELECT updated_at FROM decks WHERE id = ?1",
        [&deck.id],
        |r| r.get(0),
    )?;
    let version: Option<i64> = tx
        .query_row(
            "SELECT updated_at FROM deck_lineage WHERE deck_id = ?1",
            [&deck.id],
            |r| r.get(0),
        )
        .optional()?;
    save_in(&tx, deck, updated_at)?;
    if let Some(v) = version {
        tx.execute(
            "UPDATE deck_lineage SET updated_at = ?2 WHERE deck_id = ?1",
            params![deck.id, v],
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn save_in(tx: &rusqlite::Transaction<'_>, deck: &Deck, now: i64) -> AppResult<()> {
    // Every referenced image has to be in the store.
    {
        let mut exists = tx.prepare_cached("SELECT EXISTS(SELECT 1 FROM blobs WHERE hash = ?1)")?;
        let mut signatures: Vec<&str> = Vec::new();
        for card in &deck.cards {
            if let Some(f) = &card.front {
                signatures.push(&f.blob);
            }
            if let Some(b) = back_blob(&card.back) {
                signatures.push(b);
            }
        }
        if let Some(b) = &deck.default_back {
            signatures.push(&b.blob);
        }
        // The card editor ones: art, emblems, "before".
        let refs = deck_refs(deck);
        signatures.extend(refs.iter().copied());
        for h in signatures {
            let ok: bool = exists.query_row([h], |r| r.get(0))?;
            if !ok {
                return Err(AppError::new(ErrorCode::InvalidInput)
                    .with("reason", "blob_missing")
                    .with("blob", h));
            }
        }
    }

    tx.execute(
        "INSERT INTO decks (id, name, decklist_text, settings_json, default_back_json, default_back_blob, schema_version, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, decklist_text = excluded.decklist_text,
           settings_json = excluded.settings_json, default_back_json = excluded.default_back_json,
           default_back_blob = excluded.default_back_blob, schema_version = excluded.schema_version,
           updated_at = excluded.updated_at",
        params![
            deck.id,
            deck.name,
            deck.decklist_text,
            json(&deck.settings)?,
            deck.default_back.as_ref().map(json).transpose()?,
            deck.default_back.as_ref().map(|b| b.blob.as_str()),
            DECK_SCHEMA_VERSION,
            now,
        ],
    )?;
    // The lineage: a new deck is its own; one that already has one keeps it and records the time of
    // this content.
    tx.execute(
        "INSERT INTO deck_lineage (deck_id, lineage, updated_at) VALUES (?1, ?1, ?2)
         ON CONFLICT(deck_id) DO UPDATE SET updated_at = excluded.updated_at",
        params![deck.id, now],
    )?;
    tx.execute("DELETE FROM deck_cards WHERE deck_id = ?1", [&deck.id])?;
    write_refs(tx, &deck.id, &deck_refs(deck))?;
    {
        let mut ins = tx.prepare_cached(
            "INSERT INTO deck_cards (id, deck_id, position, front_blob, back_blob, card_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for (i, card) in deck.cards.iter().enumerate() {
            ins.execute(params![
                card.id,
                deck.id,
                i as i64,
                card.front.as_ref().map(|f| f.blob.as_str()),
                back_blob(&card.back),
                json(card)?,
            ])
            .map_err(|e| match e {
                rusqlite::Error::SqliteFailure(f, _)
                    if f.code == rusqlite::ErrorCode::ConstraintViolation =>
                {
                    AppError::new(ErrorCode::InvalidInput)
                        .with("reason", "duplicate_card_id")
                        .with("card", &card.id)
                }
                other => other.into(),
            })?;
        }
    }
    Ok(())
}

pub fn list(db: &Db) -> AppResult<Vec<DeckSummary>> {
    let c = db.conn()?;
    // The cover: the chosen card if it is still in the deck and has an image; otherwise, the first
    // one with an image.
    let mut st = c.prepare(
        "SELECT d.id, d.name, d.created_at, d.updated_at, d.opened_at, d.pinned, d.notes, d.cover_card_id,
                (SELECT COUNT(*) FROM deck_cards WHERE deck_id = d.id),
                p.front_blob, json_extract(p.card_json, '$.meta.name'), d.lang_override, d.kind_override,
                d.experimental
         FROM decks d
         LEFT JOIN deck_cards p ON p.deck_id = d.id AND p.id = COALESCE(
             (SELECT x.id FROM deck_cards x WHERE x.deck_id = d.id AND x.id = d.cover_card_id AND x.front_blob IS NOT NULL),
             (SELECT x.id FROM deck_cards x WHERE x.deck_id = d.id AND x.front_blob IS NOT NULL ORDER BY x.position LIMIT 1))
         ORDER BY d.updated_at DESC",
    )?;
    let rows = st.query_map([], |r| {
        Ok(DeckSummary {
            id: r.get(0)?,
            name: r.get(1)?,
            created_at: r.get(2)?,
            updated_at: r.get(3)?,
            opened_at: r.get(4)?,
            pinned: r.get::<_, i64>(5)? != 0,
            notes: r.get(6)?,
            cover_card_id: r.get(7)?,
            card_count: r.get(8)?,
            thumbnail: r.get(9)?,
            cover_name: r.get(10)?,
            lang_override: r.get(11)?,
            kind_override: kind_from_text(r.get::<_, Option<String>>(12)?.as_deref()),
            experimental: r.get(13)?,
            tags: Vec::new(),
        })
    })?;
    let mut v: Vec<DeckSummary> = rows.collect::<Result<_, _>>()?;
    let mut st = c.prepare("SELECT deck_id, tag_id FROM deck_tags")?;
    let mut by_deck: std::collections::HashMap<String, Vec<String>> = Default::default();
    for f in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (d, t) = f?;
        by_deck.entry(d).or_default().push(t);
    }
    for d in &mut v {
        if let Some(t) = by_deck.remove(&d.id) {
            d.tags = t;
        }
    }
    Ok(v)
}

/// The deck notes.
pub fn notes_of(db: &Db, id: &str) -> AppResult<String> {
    Ok(db
        .conn()?
        .query_row("SELECT notes FROM decks WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .unwrap_or_default())
}

/// The language chosen by hand.
pub fn language_of(db: &Db, id: &str) -> AppResult<Option<String>> {
    Ok(db
        .conn()?
        .query_row("SELECT lang_override FROM decks WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?
        .flatten())
}

/// The format saved in the column (`commander`…); one that cannot be understood, none.
pub fn kind_from_text(s: Option<&str>) -> Option<DeckKind> {
    s.and_then(|s| serde_json::from_value(serde_json::Value::String(s.to_string())).ok())
}

/// What is saved in the column for a format.
pub fn kind_to_text(k: DeckKind) -> String {
    match serde_json::to_value(k) {
        Ok(serde_json::Value::String(s)) => s,
        _ => String::new(),
    }
}

/// The format chosen by hand.
pub fn kind_of(db: &Db, id: &str) -> AppResult<Option<DeckKind>> {
    let s: Option<String> = db
        .conn()?
        .query_row("SELECT kind_override FROM decks WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?
        .flatten();
    Ok(kind_from_text(s.as_deref()))
}

/// Whether the deck is marked as experimental.
pub fn experimental_of(db: &Db, id: &str) -> AppResult<bool> {
    Ok(db
        .conn()?
        .query_row("SELECT experimental FROM decks WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?
        .unwrap_or_default())
}

/// The card chosen as cover (`None`: the first one with an image).
pub fn cover_of(db: &Db, id: &str) -> AppResult<Option<String>> {
    Ok(db
        .conn()?
        .query_row("SELECT cover_card_id FROM decks WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?
        .flatten())
}

/// Records that the deck has just been opened.
pub fn mark_opened(db: &Db, id: &str) -> AppResult<()> {
    db.conn()?.execute(
        "UPDATE decks SET opened_at = ?2 WHERE id = ?1",
        (id, super::now_ms()),
    )?;
    Ok(())
}

pub fn rename(db: &Db, id: &str, name: &str) -> AppResult<()> {
    let now = super::now_ms();
    let c = db.conn()?;
    let n = c.execute(
        "UPDATE decks SET name = ?2, updated_at = ?3 WHERE id = ?1",
        (id, name.trim(), now),
    )?;
    if n == 0 {
        return Err(AppError::new(ErrorCode::NotFound).with("deck", id));
    }
    c.execute(
        "UPDATE deck_lineage SET updated_at = ?2 WHERE deck_id = ?1",
        (id, now),
    )?;
    Ok(())
}

/// Copies a deck with new ids (the images are shared, not copied). The copy also takes the tags,
/// the notes and the cover (not the favorite).
pub fn duplicate(db: &Db, id: &str, name: &str) -> AppResult<Deck> {
    let mut d = open(db, id)?;
    d.id = uuid::Uuid::new_v4().to_string();
    d.name = name.trim().to_string();
    let mut ids = std::collections::HashMap::new();
    for c in &mut d.cards {
        let fresh = uuid::Uuid::new_v4().to_string();
        ids.insert(std::mem::replace(&mut c.id, fresh.clone()), fresh);
    }
    save(db, &d)?;
    let c = db.conn()?;
    let (notes, cover, language, kind_value, experimental): (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        bool,
    ) = c.query_row(
        "SELECT notes, cover_card_id, lang_override, kind_override, experimental FROM decks WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )?;
    c.execute(
        "UPDATE decks SET notes = ?2, cover_card_id = ?3, lang_override = ?4, kind_override = ?5, experimental = ?6 WHERE id = ?1",
        (
            &d.id,
            notes,
            cover.and_then(|p| ids.get(&p).cloned()),
            language,
            kind_value,
            experimental,
        ),
    )?;
    c.execute(
        "INSERT INTO deck_tags (deck_id, tag_id) SELECT ?2, tag_id FROM deck_tags WHERE deck_id = ?1",
        (id, &d.id),
    )?;
    c.execute(
        "INSERT INTO deck_dismissed_combos (deck_id, combo_id)
         SELECT ?2, combo_id FROM deck_dismissed_combos WHERE deck_id = ?1",
        (id, &d.id),
    )?;
    // The cards that were not found keep their id: it is not one of the deck's cards.
    c.execute(
        "INSERT INTO deck_missing_cards (deck_id, id, name, section, position)
         SELECT ?2, id, name, section, position FROM deck_missing_cards WHERE deck_id = ?1",
        (id, &d.id),
    )?;
    // The game lists, with the new ids of the copies (without the lock: `game_lists` asks for the
    // connection again).
    drop(c);
    let new_id = |i: &String| {
        ids.get(i)
            .or_else(|| super::missing_cards::is_missing_id(i).then_some(i))
            .cloned()
    };
    let remap = |v: &[String]| -> Vec<String> { v.iter().filter_map(new_id).collect() };
    for l in super::game_lists::of_deck(db, id)? {
        super::game_lists::save(
            db,
            &d.id,
            &table_engine::list::GameList {
                commanders: remap(&l.commanders),
                cards: remap(&l.cards),
                ..l
            },
        )?;
    }
    Ok(d)
}

pub fn delete(db: &Db, id: &str) -> AppResult<()> {
    let mut c = db.conn()?;
    let tx = c.transaction()?;
    tx.execute("DELETE FROM decks WHERE id = ?1", [id])?;
    tx.execute(
        "DELETE FROM blob_refs WHERE owner_kind = 'deck' AND owner_id = ?1",
        [id],
    )?;
    // The playmat of the deck on the game table (`table/playmat.rs`).
    tx.execute(
        "DELETE FROM blob_refs WHERE owner_kind = 'table' AND owner_id = ?1",
        [id],
    )?;
    tx.execute(
        "DELETE FROM app_settings WHERE key = ?1",
        [format!("table.playmat.{id}")],
    )?;
    tx.commit()?;
    Ok(())
}

/// The deck images that are neither front nor back (the card editor ones), without repeats.
fn deck_refs(deck: &Deck) -> Vec<&str> {
    let mut v: Vec<&str> = deck
        .cards
        .iter()
        .filter_map(|c| c.design.as_ref())
        .flat_map(|d| d.blobs())
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

fn write_refs(tx: &rusqlite::Transaction<'_>, deck: &str, blobs: &[&str]) -> AppResult<()> {
    tx.execute(
        "DELETE FROM blob_refs WHERE owner_kind = 'deck' AND owner_id = ?1",
        [deck],
    )?;
    let mut ins = tx.prepare_cached(
        "INSERT OR IGNORE INTO blob_refs (owner_kind, owner_id, blob) VALUES ('deck', ?1, ?2)",
    )?;
    for b in blobs {
        ins.execute([deck, b])?;
    }
    Ok(())
}

/// `app_settings` key that marks that `blob_refs` has already been filled from the existing decks
/// (only once; "if it is empty" is no good, because a deck without designs leaves the table empty).
const REFS_MARKER: &str = "blob_refs_v1";

/// Fills `blob_refs` from all the saved decks, once.
pub fn backfill_refs(db: &Db) -> AppResult<()> {
    let already_done: bool = db.conn()?.query_row(
        "SELECT EXISTS(SELECT 1 FROM app_settings WHERE key = ?1)",
        [REFS_MARKER],
        |r| r.get(0),
    )?;
    if already_done {
        return Ok(());
    }
    let ids: Vec<String> = {
        let c = db.conn()?;
        let mut st = c.prepare("SELECT id FROM decks")?;
        let v = st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        v
    };
    for id in ids {
        let deck = open(db, &id)?;
        let mut c = db.conn()?;
        let tx = c.transaction()?;
        write_refs(&tx, &id, &deck_refs(&deck))?;
        tx.commit()?;
    }
    db.conn()?.execute(
        "INSERT OR REPLACE INTO app_settings (key, value) VALUES (?1, '1')",
        [REFS_MARKER],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::blobs::{tests::png, BlobStore};
    use tapete_core::model::*;

    fn environment() -> (tempfile::TempDir, Db, BlobStore) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::in_memory().unwrap();
        let s = BlobStore::new(dir.path().join("blobs"));
        (dir, db, s)
    }

    fn sample_card(i: usize, img: &FaceImage) -> DeckCard {
        DeckCard {
            id: format!("c{i}"),
            source: CardSource::Custom {
                scryfall_id: None,
                external: None,
            },
            front: Some(img.clone()),
            back: BackSpec::DeckDefault,
            edits: CardEdits {
                rotation: Rotation::R90,
                crop: Crop {
                    zoom: 1.2,
                    offset_x: 0.1,
                    offset_y: -0.3,
                },
                adjust: Adjustments {
                    brightness: i as f64,
                    ..Default::default()
                },
            },
            locked: i.is_multiple_of(2),
            meta: CardMeta {
                name: format!("Carta {i}"),
                ..Default::default()
            },
            design: None,
            mark: None,
            own_data: None,
        }
    }

    #[test]
    fn save_and_reopen_135_cards_matches() {
        let (_d, db, s) = environment();
        let img = s
            .put_bytes(&db, &png(3, 4, 7), ImageOrigin::Upload)
            .unwrap();
        let back_image = s.generic_back(&db).unwrap();
        let mut deck = create(&db, "Prueba", Some(back_image)).unwrap();
        deck.cards = (0..135).map(|i| sample_card(i, &img)).collect();
        deck.settings.gap_mm = 3.0;
        deck.decklist_text = "1 Sol Ring".into();
        let t = std::time::Instant::now();
        save(&db, &deck).unwrap();
        assert!(t.elapsed().as_millis() < 500, "{:?}", t.elapsed());
        assert_eq!(open(&db, &deck.id).unwrap(), deck);
        let l = list(&db).unwrap();
        assert_eq!(l[0].card_count, 135);
        assert_eq!(l[0].thumbnail.as_deref(), Some(img.blob.as_str()));
    }

    #[test]
    fn card_with_missing_image_is_not_saved() {
        let (_d, db, _s) = environment();
        let mut deck = create(&db, "x", None).unwrap();
        let fake = FaceImage {
            blob: "f".repeat(64),
            width: 1,
            height: 1,
            origin: ImageOrigin::Upload,
        };
        deck.cards.push(sample_card(0, &fake));
        let e = save(&db, &deck).unwrap_err();
        assert_eq!(e.code, ErrorCode::InvalidInput);
        assert_eq!(e.params["reason"], "blob_missing");
        assert!(open(&db, &deck.id).unwrap().cards.is_empty());
    }

    #[test]
    fn duplicate_rename_and_delete() {
        let (_d, db, s) = environment();
        let img = s
            .put_bytes(&db, &png(3, 4, 1), ImageOrigin::Upload)
            .unwrap();
        let mut deck = create(&db, "Uno", None).unwrap();
        deck.cards = (0..3).map(|i| sample_card(i, &img)).collect();
        save(&db, &deck).unwrap();
        let copy = duplicate(&db, &deck.id, "Dos").unwrap();
        assert_ne!(copy.id, deck.id);
        assert_ne!(copy.cards[0].id, deck.cards[0].id);
        assert_eq!(copy.cards[0].front, deck.cards[0].front);
        rename(&db, &deck.id, "Uno bis").unwrap();
        assert_eq!(open(&db, &deck.id).unwrap().name, "Uno bis");
        delete(&db, &deck.id).unwrap();
        assert_eq!(open(&db, &deck.id).unwrap_err().code, ErrorCode::NotFound);
        assert_eq!(list(&db).unwrap().len(), 1);
    }

    #[test]
    fn chosen_cover_and_what_a_copy_takes() {
        use crate::store::tags;
        let (_d, db, s) = environment();
        let imgs: Vec<FaceImage> = (0..3)
            .map(|i| {
                s.put_bytes(&db, &png(3, 4, i), ImageOrigin::Upload)
                    .unwrap()
            })
            .collect();
        let mut deck = create(&db, "Uno", None).unwrap();
        deck.cards = (0..3).map(|i| sample_card(i, &imgs[i])).collect();
        save(&db, &deck).unwrap();
        let summary = |id: &str| list(&db).unwrap().into_iter().find(|d| d.id == id).unwrap();
        // Without choosing: the first one.
        assert_eq!(
            summary(&deck.id).thumbnail.as_deref(),
            Some(imgs[0].blob.as_str())
        );
        assert_eq!(summary(&deck.id).cover_name.as_deref(), Some("Carta 0"));
        tags::set_cover(&db, &deck.id, Some("c2")).unwrap();
        assert_eq!(
            summary(&deck.id).thumbnail.as_deref(),
            Some(imgs[2].blob.as_str())
        );
        assert_eq!(summary(&deck.id).cover_name.as_deref(), Some("Carta 2"));

        // The copy: tags, notes and cover (with the new card id).
        let t = tags::create(&db, "Modern", "red").unwrap();
        tags::tag_decks(
            &db,
            std::slice::from_ref(&deck.id),
            std::slice::from_ref(&t.id),
            &[],
        )
        .unwrap();
        tags::set_notes(&db, &deck.id, "Notas").unwrap();
        tags::set_pinned(&db, std::slice::from_ref(&deck.id), true).unwrap();
        let copy = duplicate(&db, &deck.id, "Dos").unwrap();
        let r = summary(&copy.id);
        assert_eq!(r.tags, vec![t.id.clone()]);
        assert_eq!(r.notes, "Notas");
        assert!(!r.pinned);
        assert_eq!(r.cover_card_id.as_deref(), Some(copy.cards[2].id.as_str()));
        assert_eq!(r.thumbnail.as_deref(), Some(imgs[2].blob.as_str()));

        // If the cover card leaves the deck, the first one comes back.
        deck.cards.pop();
        save(&db, &deck).unwrap();
        assert_eq!(
            summary(&deck.id).thumbnail.as_deref(),
            Some(imgs[0].blob.as_str())
        );
        // Opening records the date.
        assert_eq!(summary(&deck.id).opened_at, None);
        mark_opened(&db, &deck.id).unwrap();
        assert!(summary(&deck.id).opened_at.is_some());
    }

    #[test]
    fn duplicate_card_id_is_a_clear_error() {
        let (_d, db, s) = environment();
        let img = s
            .put_bytes(&db, &png(3, 4, 1), ImageOrigin::Upload)
            .unwrap();
        let mut deck = create(&db, "x", None).unwrap();
        deck.cards = vec![sample_card(0, &img), sample_card(0, &img)];
        let e = save(&db, &deck).unwrap_err();
        assert_eq!(e.params["reason"], "duplicate_card_id");
    }

    fn with_design(card: &mut DeckCard, art: &FaceImage) {
        use tapete_core::design::model::*;
        card.design = Some(CardDesign {
            version: DESIGN_VERSION,
            status: DesignStatus::Draft,
            collection: None,
            style: DesignStyle::Borderless,
            pack_style: None,
            pack_variant: None,
            frame: None,
            faces: vec![FaceDesign {
                art: Some(ArtRef {
                    image: art.clone(),
                    source: ArtSource::Upload,
                    framing: ArtFraming::default(),
                }),
                texts: ByLang::default(),
                settings: None,
            }],
            before: BeforeDesign {
                source: card.source.clone(),
                front: card.front.clone(),
                back: card.back.clone(),
                edits: card.edits,
            },
            card: CardData::default(),
            footer: FooterOptions::default(),
            options: DesignOptions::default(),
            emblem: EmblemChoice::Inherit,
            thumb_key: None,
        });
    }

    fn age_cache(db: &Db) {
        db.conn()
            .unwrap()
            .execute("UPDATE blobs SET created_at = 0", [])
            .unwrap();
    }

    #[test]
    fn gc_keeps_design_art() {
        let (_d, db, s) = environment();
        let img = s
            .put_bytes(&db, &png(3, 4, 1), ImageOrigin::Upload)
            .unwrap();
        let art = s
            .put_bytes(&db, &png(5, 4, 2), ImageOrigin::Upload)
            .unwrap();
        let mut deck = create(&db, "Uno", None).unwrap();
        deck.cards = vec![sample_card(0, &img)];
        with_design(&mut deck.cards[0], &art);
        save(&db, &deck).unwrap();
        age_cache(&db);
        // The art is neither front nor back, but the design uses it.
        assert_eq!(s.gc(&db, false).unwrap().removed, 0);

        // Duplicating copies the references; deleting the original does not release them.
        let copy = duplicate(&db, &deck.id, "Dos").unwrap();
        delete(&db, &deck.id).unwrap();
        age_cache(&db);
        assert_eq!(s.gc(&db, false).unwrap().removed, 0);

        // Without a design, the art is orphaned and gets cleaned up.
        let mut copy = open(&db, &copy.id).unwrap();
        copy.cards[0].design = None;
        save(&db, &copy).unwrap();
        let r = s.gc(&db, false).unwrap();
        assert_eq!(r.removed, 1);
        assert!(s.locate(&db, &art.blob).unwrap().is_none());
        assert!(s.locate(&db, &img.blob).unwrap().is_some());
    }

    #[test]
    fn duplicate_copies_game_lists_with_new_ids() {
        let (_d, db, s) = environment();
        let img = s
            .put_bytes(&db, &png(3, 4, 1), ImageOrigin::Upload)
            .unwrap();
        let mut deck = create(&db, "Uno", None).unwrap();
        deck.cards = vec![sample_card(0, &img), sample_card(1, &img)];
        save(&db, &deck).unwrap();
        let (a, b) = (deck.cards[0].id.clone(), deck.cards[1].id.clone());
        crate::store::game_lists::save(
            &db,
            &deck.id,
            &table_engine::list::GameList {
                id: String::new(),
                name: "Torneo".into(),
                commanders: vec![a],
                cards: vec![b],
            },
        )
        .unwrap();
        let copy = duplicate(&db, &deck.id, "Dos").unwrap();
        let l = crate::store::game_lists::of_deck(&db, &copy.id).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].commanders, vec![copy.cards[0].id.clone()]);
        assert_eq!(l[0].cards, vec![copy.cards[1].id.clone()]);
        // That of the original keeps its own.
        assert_eq!(
            crate::store::game_lists::of_deck(&db, &deck.id).unwrap()[0].cards,
            vec![deck.cards[1].id.clone()]
        );
    }

    #[test]
    fn design_with_missing_art_is_not_saved() {
        let (_d, db, s) = environment();
        let img = s
            .put_bytes(&db, &png(3, 4, 1), ImageOrigin::Upload)
            .unwrap();
        let mut deck = create(&db, "x", None).unwrap();
        deck.cards = vec![sample_card(0, &img)];
        let fake = FaceImage {
            blob: "f".repeat(64),
            ..img.clone()
        };
        with_design(&mut deck.cards[0], &fake);
        let e = save(&db, &deck).unwrap_err();
        assert_eq!(e.params["reason"], "blob_missing");
    }

    #[test]
    fn ref_backfill_runs_once() {
        let (_d, db, s) = environment();
        let img = s
            .put_bytes(&db, &png(3, 4, 1), ImageOrigin::Upload)
            .unwrap();
        let art = s
            .put_bytes(&db, &png(5, 4, 2), ImageOrigin::Upload)
            .unwrap();
        let mut deck = create(&db, "Uno", None).unwrap();
        deck.cards = vec![sample_card(0, &img)];
        with_design(&mut deck.cards[0], &art);
        save(&db, &deck).unwrap();
        // As if the deck came from before the table.
        db.conn()
            .unwrap()
            .execute("DELETE FROM blob_refs", [])
            .unwrap();
        backfill_refs(&db).unwrap();
        let n: i64 = db
            .conn()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM blob_refs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 2); // the art and the "before" image
        db.conn()
            .unwrap()
            .execute("DELETE FROM blob_refs", [])
            .unwrap();
        backfill_refs(&db).unwrap(); // already done: it does not fill again
        let n: i64 = db
            .conn()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM blob_refs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }
}
