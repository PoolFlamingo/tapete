//! Card editor **collections**: what a group of designs shares (frame, emblem, footer…). They live
//! in `presets` with `kind = 'collection'` and are saved **by id**: renaming a collection does not
//! create another one (the usual `presets::save` goes by name).
//!
//! The emblem is an image of the store; it is recorded in `blob_refs` so that the cleanup does not
//! delete it.

use proxy_core::design::model::Collection;

use super::db::Db;
use crate::error::{AppError, AppResult, ErrorCode};

const KIND: &str = "collection";

pub fn list(db: &Db) -> AppResult<Vec<Collection>> {
    let c = db.conn()?;
    let mut st = c.prepare("SELECT json FROM presets WHERE kind = ?1 ORDER BY name")?;
    let rows = st.query_map([KIND], |r| r.get::<_, String>(0))?;
    let mut v = Vec::new();
    for f in rows {
        let json = f?;
        // A collection that cannot be understood (from a future version) is skipped.
        if let Ok(col) = serde_json::from_str::<Collection>(&json) {
            v.push(col);
        }
    }
    Ok(v)
}

pub fn get(db: &Db, id: &str) -> AppResult<Option<Collection>> {
    let json: Option<String> = rusqlite::OptionalExtension::optional(db.conn()?.query_row(
        "SELECT json FROM presets WHERE kind = ?1 AND id = ?2",
        (KIND, id),
        |r| r.get(0),
    ))?;
    json.map(|j| {
        serde_json::from_str(&j).map_err(|e| AppError::new(ErrorCode::Db).with("detalle", e))
    })
    .transpose()
}

/// Saves by id (a new one if it comes empty) and returns the saved collection.
pub fn save(db: &Db, col: &Collection) -> AppResult<Collection> {
    let mut col = col.clone();
    col.name = col.name.trim().to_string();
    if col.name.is_empty() {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "nombre_vacio"));
    }
    if col.id.is_empty() {
        col.id = uuid::Uuid::new_v4().to_string();
    }
    let json = serde_json::to_string(&col)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    let mut c = db.conn()?;
    let tx = c.transaction()?;
    if let Some(e) = &col.emblem {
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM blobs WHERE hash = ?1)",
            [&e.blob],
            |r| r.get(0),
        )?;
        if !exists {
            return Err(AppError::new(ErrorCode::InvalidInput)
                .with("motivo", "blob_missing")
                .with("blob", &e.blob));
        }
    }
    tx.execute(
        "INSERT INTO presets (id, kind, name, json, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, json = excluded.json, updated_at = excluded.updated_at",
        (&col.id, KIND, &col.name, &json, super::now_ms()),
    )?;
    tx.execute(
        "DELETE FROM blob_refs WHERE owner_kind = 'preset' AND owner_id = ?1",
        [&col.id],
    )?;
    if let Some(e) = &col.emblem {
        tx.execute(
            "INSERT OR IGNORE INTO blob_refs (owner_kind, owner_id, blob) VALUES ('preset', ?1, ?2)",
            (&col.id, &e.blob),
        )?;
    }
    tx.commit()?;
    Ok(col)
}

pub fn delete(db: &Db, id: &str) -> AppResult<()> {
    let mut c = db.conn()?;
    let tx = c.transaction()?;
    tx.execute(
        "DELETE FROM presets WHERE kind = ?1 AND id = ?2",
        (KIND, id),
    )?;
    tx.execute(
        "DELETE FROM blob_refs WHERE owner_kind = 'preset' AND owner_id = ?1",
        [id],
    )?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::store::blobs::{tests::png, BlobStore};
    use proxy_core::design::model::*;
    use proxy_core::model::ImageOrigin;

    pub(crate) fn new_collection(name: &str) -> Collection {
        Collection {
            id: String::new(),
            name: name.into(),
            default_style: DesignStyle::Borderless,
            default_pack_style: None,
            frame: FrameOptions::default(),
            emblem: None,
            set_code: "RTS".into(),
            rarity_letter: Some("S".into()),
            year: None,
            artist: Some("S.J.".into()),
            credit: None,
            universe: None,
            original_name: OriginalName::Footer,
            footer_template: ByLang::default(),
            font_title: None,
            font_rules: None,
            title_squeeze_min: DEFAULT_SQUEEZE_MIN,
            title_squeeze_base: DEFAULT_SQUEEZE_BASE,
            weight_title: None,
            weight_type: None,
            weight_rules: None,
            fine_tuning: None,
        }
    }

    #[test]
    fn rename_keeps_id_and_emblem() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::in_memory().unwrap();
        let s = BlobStore::new(dir.path().join("blobs"));
        let slime = s
            .put_bytes(&db, &png(4, 4, 3), ImageOrigin::Upload)
            .unwrap();
        let mut c = new_collection("Tensura 2");
        c.emblem = Some(slime.clone());
        let c = save(&db, &c).unwrap();
        assert!(!c.id.is_empty());
        let mut r = c.clone();
        r.name = "Tensura II".into();
        let r = save(&db, &r).unwrap();
        assert_eq!(r.id, c.id);
        assert_eq!(list(&db).unwrap().len(), 1);
        assert_eq!(get(&db, &c.id).unwrap().unwrap().name, "Tensura II");

        db.conn()
            .unwrap()
            .execute("UPDATE blobs SET created_at = 0", [])
            .unwrap();
        assert_eq!(s.gc(&db, false).unwrap().removed, 0);
        delete(&db, &c.id).unwrap();
        assert!(get(&db, &c.id).unwrap().is_none());
        assert_eq!(s.gc(&db, false).unwrap().removed, 1);
    }

    #[test]
    fn nameless_or_missing_emblem_is_not_saved() {
        let db = Db::in_memory().unwrap();
        assert_eq!(
            save(&db, &new_collection("  ")).unwrap_err().params["motivo"],
            "nombre_vacio"
        );
        let mut c = new_collection("X");
        c.emblem = Some(proxy_core::model::FaceImage {
            blob: "f".repeat(64),
            width: 1,
            height: 1,
            origin: ImageOrigin::Upload,
        });
        assert_eq!(save(&db, &c).unwrap_err().params["motivo"], "blob_missing");
    }
}
