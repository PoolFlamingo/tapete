//! **The table playmat**: a background image per deck (or a general
//! fallback one), free and the user's own. It goes into the blob store like any
//! uploaded image and is protected from deletion in `blob_refs` with
//! `owner_kind = 'table'` (not `deck`: `store/decks.rs` rewrites a deck's
//! `deck` references every time it is saved). Its screen
//! settings (veil and blur) go with it in `app_settings`
//! (`table.playmat.<deck>` and `table.playmat`).

use proxy_core::model::ImageOrigin;
use serde::{Deserialize, Serialize};
use table_engine::model::ImageRef;
use ts_rs::TS;

use super::images;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::client::CardApi;
use crate::state::AppState;
use crate::store::settings;

/// The maximum width of a prepared playmat.
pub const PLAYMAT_WIDTH: u32 = 1920;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Playmat {
    pub blob: String,
    /// 0–90: how much it is darkened so that the cards can be read.
    #[serde(alias = "velo")]
    pub veil: u8,
    /// 0–20 px.
    #[serde(alias = "desenfoque")]
    pub blur: u8,
}

/// Where a new playmat comes from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum PlaymatSource {
    /// An image from the device.
    #[serde(alias = "fichero")]
    File {
        #[serde(alias = "ruta")]
        path: String,
    },
    /// The art (`art_crop`) of a Scryfall card.
    #[serde(rename_all = "camelCase")]
    Scryfall { scryfall_id: String },
    /// An image already in the store.
    Blob { blob: String },
}

fn key(deck: Option<&str>) -> String {
    match deck {
        Some(d) => format!("table.playmat.{d}"),
        None => "table.playmat".into(),
    }
}

fn owner(deck: Option<&str>) -> &str {
    deck.unwrap_or("general")
}

/// A deck's own playmat (without the general fallback).
pub fn own(state: &AppState, deck: Option<&str>) -> AppResult<Option<Playmat>> {
    Ok(settings::get(&state.db, &key(deck))?.and_then(|j| serde_json::from_str(&j).ok()))
}

/// The playmat that comes out with this deck: its own or the general one.
pub fn of_deck(state: &AppState, deck: &str) -> AppResult<Option<Playmat>> {
    match own(state, Some(deck))? {
        Some(t) => Ok(Some(t)),
        None => own(state, None),
    }
}

pub fn save(state: &AppState, deck: Option<&str>, t: Option<&Playmat>) -> AppResult<()> {
    let c = state.db.conn()?;
    c.execute(
        "DELETE FROM blob_refs WHERE owner_kind = 'table' AND owner_id = ?1",
        [owner(deck)],
    )?;
    match t {
        Some(t) => {
            c.execute(
                "INSERT OR IGNORE INTO blob_refs (owner_kind, owner_id, blob) VALUES ('table', ?1, ?2)",
                (owner(deck), &t.blob),
            )?;
            let j = serde_json::to_string(t)
                .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
            // The connection is released before `settings::set`, which requests it again.
            drop(c);
            settings::set(&state.db, &key(deck), &j)
        }
        None => {
            c.execute("DELETE FROM app_settings WHERE key = ?1", [key(deck)])?;
            Ok(())
        }
    }
}

/// Puts the chosen image into the store and returns its fingerprint.
pub async fn import_file<A: CardApi>(
    state: &AppState,
    api: &A,
    origin: &PlaymatSource,
) -> AppResult<String> {
    match origin {
        PlaymatSource::File { path } => {
            let imgs = state
                .blobs
                .import_files(&state.db, &[std::path::PathBuf::from(path)])?;
            imgs.into_iter()
                .next()
                .map(|i| i.blob)
                .ok_or_else(|| AppError::new(ErrorCode::Image))
        }
        PlaymatSource::Scryfall { scryfall_id } => {
            let card = match crate::scryfall::cache::read(&state.db, scryfall_id)? {
                Some((c, _)) => c,
                None => api
                    .card(scryfall_id)
                    .await?
                    .ok_or_else(|| AppError::new(ErrorCode::NotFound))?,
            };
            let url = card
                .face_uris(0)
                .and_then(|u| u.art_crop.clone())
                .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("reason", "no_art"))?;
            let bytes = api.download(&url).await?;
            Ok(state
                .blobs
                .put_bytes(&state.db, &bytes, ImageOrigin::Upload)?
                .blob)
        }
        PlaymatSource::Blob { blob } => {
            state.read_blob(blob)?;
            Ok(blob.clone())
        }
    }
}

/// The playmat prepared for the table (shrunk to `PLAYMAT_WIDTH`).
pub fn for_table(state: &AppState, blob: &str) -> AppResult<ImageRef> {
    let key = format!("t-{blob}");
    if let Some(r) = images::from_index(state, &key) {
        return Ok(r);
    }
    let (bytes, _) = state.read_blob(blob)?;
    let img = proxy_core::imaging::decode::decode(&bytes)?;
    let img = if img.width() > PLAYMAT_WIDTH {
        let height =
            (u64::from(img.height()) * u64::from(PLAYMAT_WIDTH) / u64::from(img.width())) as u32;
        image::imageops::resize(
            &img,
            PLAYMAT_WIDTH,
            height.max(1),
            image::imageops::FilterType::Triangle,
        )
    } else {
        img
    };
    let r = images::save_custom(state, &img)?;
    images::add_to_index(state, &key, &r);
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Paths;

    #[test]
    fn save_and_remove_a_playmat() {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        let t = Playmat {
            blob: "a".repeat(64),
            veil: 40,
            blur: 2,
        };
        // It used to stay waiting for the connection it already held.
        save(&s, Some("d1"), Some(&t)).unwrap();
        assert_eq!(own(&s, Some("d1")).unwrap(), Some(t.clone()));
        assert_eq!(of_deck(&s, "d1").unwrap(), Some(t));
        save(&s, Some("d1"), None).unwrap();
        assert_eq!(own(&s, Some("d1")).unwrap(), None);
    }
}
