//! **El tapete de la mesa**: una imagen de fondo por deck (o una general de
//! reserva), gratis y del usuario. Va al almacén de blobs como cualquier
//! imagen subida y se protege del borrado en `blob_refs` con
//! `owner_kind = 'mesa'` (no `deck`: `store/decks.rs` reescribe las
//! referencias `deck` de un deck cada vez que se guarda). Sus ajustes de
//! pantalla (velo y desenfoque) van con él en `app_settings`
//! (`mesa.tapete.<deck>` y `mesa.tapete`).

use mesa::model::ImageRef;
use proxy_core::model::ImageOrigin;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::images;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::client::CardApi;
use crate::state::AppState;
use crate::store::settings;

/// El ancho máximo de un tapete preparado.
pub const PLAYMAT_WIDTH: u32 = 1920;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Playmat {
    pub blob: String,
    /// 0–90: cuánto se oscurece para que se lean las cartas.
    #[serde(rename = "velo")]
    pub veil: u8,
    /// 0–20 px.
    #[serde(rename = "desenfoque")]
    pub blur: u8,
}

/// De dónde sale un tapete nuevo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export)]
pub enum PlaymatSource {
    /// Una imagen del equipo.
    #[serde(rename = "fichero")]
    File {
        #[serde(rename = "ruta")]
        path: String,
    },
    /// La ilustración (`art_crop`) de una carta de Scryfall.
    #[serde(rename_all = "camelCase")]
    Scryfall { scryfall_id: String },
    /// Una imagen que ya está en el almacén.
    Blob { blob: String },
}

fn key(deck: Option<&str>) -> String {
    match deck {
        Some(d) => format!("mesa.tapete.{d}"),
        None => "mesa.tapete".into(),
    }
}

fn owner(deck: Option<&str>) -> &str {
    deck.unwrap_or("general")
}

/// El tapete propio de un deck (sin el general de reserva).
pub fn own(state: &AppState, deck: Option<&str>) -> AppResult<Option<Playmat>> {
    Ok(settings::get(&state.db, &key(deck))?.and_then(|j| serde_json::from_str(&j).ok()))
}

/// El tapete que sale con este deck: el suyo o el general.
pub fn of_deck(state: &AppState, deck: &str) -> AppResult<Option<Playmat>> {
    match own(state, Some(deck))? {
        Some(t) => Ok(Some(t)),
        None => own(state, None),
    }
}

pub fn save(state: &AppState, deck: Option<&str>, t: Option<&Playmat>) -> AppResult<()> {
    let c = state.db.conn()?;
    c.execute(
        "DELETE FROM blob_refs WHERE owner_kind = 'mesa' AND owner_id = ?1",
        [owner(deck)],
    )?;
    match t {
        Some(t) => {
            c.execute(
                "INSERT OR IGNORE INTO blob_refs (owner_kind, owner_id, blob) VALUES ('mesa', ?1, ?2)",
                (owner(deck), &t.blob),
            )?;
            let j = serde_json::to_string(t)
                .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
            // La conexión se suelta antes de `settings::set`, que la vuelve a pedir.
            drop(c);
            settings::set(&state.db, &key(deck), &j)
        }
        None => {
            c.execute("DELETE FROM app_settings WHERE key = ?1", [key(deck)])?;
            Ok(())
        }
    }
}

/// Mete la imagen elegida en el almacén y devuelve su huella.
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
                .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("motivo", "sin_arte"))?;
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

/// El tapete preparado para la mesa (reducido a `ANCHO_TAPETE`).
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
        // Antes se quedaba esperando la conexión que ya tenía cogida.
        save(&s, Some("d1"), Some(&t)).unwrap();
        assert_eq!(own(&s, Some("d1")).unwrap(), Some(t.clone()));
        assert_eq!(of_deck(&s, "d1").unwrap(), Some(t));
        save(&s, Some("d1"), None).unwrap();
        assert_eq!(own(&s, Some("d1")).unwrap(), None);
    }
}
