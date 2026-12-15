//! **The table images**: the final image of each face (the same one that
//! would go into the PDF), prepared once at `TABLE_WIDTH` and saved in
//! `app_cache_dir/mesa/` (cache: if deleted, it is prepared again).
//!
//! - `Custom { sha256 }` → `mesa/<2 hex>/<sha256>.jpg`, by the fingerprint of the
//!   JPEG bytes (what travels to the others in Phase E).
//! - `Scryfall { id, face }` → `mesa/s/<id>-<cara>.jpg`: without touch-ups; the
//!   others download it from `cards.scryfall.io` (the `url`).
//!
//! The screen requests them through `tapimg://…/m/<sha256>/<ancho>` and
//! `/m/s/<id>/<cara>/<ancho>`, shrunk to the usual `PREPARED_WIDTHS`.

use std::path::{Path, PathBuf};

use image::RgbaImage;
use sha2::{Digest, Sha256};
use table_engine::model::ImageRef;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::blobs::{is_fingerprint, write_atomic};

/// The width each face is prepared at (like Scryfall's PNG).
pub const TABLE_WIDTH: u32 = 745;
const QUALITY: u8 = 85;

pub fn folder(state: &AppState) -> PathBuf {
    state.paths.cache.join("mesa")
}

pub fn custom_path(state: &AppState, sha: &str) -> PathBuf {
    custom_path_in(&folder(state), sha)
}

/// Where the copy of an image of a history game is saved (it is not
/// cache: the replay needs it and the others' cannot be remade).
fn history_path(state: &AppState, sha: &str) -> PathBuf {
    custom_path_in(
        &crate::data_folders::entry(&state.paths.data, crate::data_folders::GAMES, "images"),
        sha,
    )
}

/// Copies (if not already there) the images of a game that goes into the history.
/// Whatever is not in the cache is skipped: nothing better can be done.
pub fn save_for_history(state: &AppState, shas: &[String]) {
    for sha in shas.iter().filter(|s| is_fingerprint(s)) {
        let destination = history_path(state, sha);
        if destination.exists() {
            continue;
        }
        if let Ok(b) = std::fs::read(custom_path(state, sha)) {
            if let Err(e) = write_atomic(&destination, &b) {
                tracing::warn!(code = ?e.code, "could not save a game image");
            }
        }
    }
}

/// Whether a custom image can be shown without a network: it is in the cache or in the
/// history copy.
pub fn available(state: &AppState, sha: &str) -> bool {
    is_fingerprint(sha) && (custom_path(state, sha).exists() || history_path(state, sha).exists())
}

/// The Scryfall printings (`CardOrigin.scryfall_id`) of the cards of
/// these games that have some custom face that cannot be shown: the
/// replay paints them with their original instead of with a card back. Cards
/// without a link have nothing better to show.
pub fn missing_images_of(state: &AppState, games: &[&table_engine::model::Game]) -> Vec<String> {
    missing_images_with(games, |sha| available(state, sha))
}

/// `missing_images_of` with the question of whether an image is there (to test it without disk).
fn missing_images_with(
    games: &[&table_engine::model::Game],
    is_present: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut ids: Vec<String> = games
        .iter()
        .flat_map(|p| p.cards.values())
        .filter_map(|c| {
            let id = c.origin.scryfall_id.as_ref()?;
            let is_missing = c.origin.faces.iter().any(|r| match r {
                ImageRef::Custom { sha256, .. } => !is_present(sha256),
                _ => false,
            });
            (is_missing && is_scryfall_id(id)).then(|| id.clone())
        })
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Deletes the copy of an image no history game uses any more.
pub fn forget_from_history(state: &AppState, sha: &str) {
    if is_fingerprint(sha) {
        let _ = std::fs::remove_file(history_path(state, sha));
    }
}

pub fn scryfall_path(state: &AppState, id: &str, face: u8) -> PathBuf {
    scryfall_path_in(&folder(state), id, face)
}

/// `custom_path` inside the table folder `folder`.
pub fn custom_path_in(folder: &Path, sha: &str) -> PathBuf {
    let two = sha.get(..2).unwrap_or("00");
    folder.join(two).join(format!("{sha}.jpg"))
}

pub fn scryfall_path_in(folder: &Path, id: &str, face: u8) -> PathBuf {
    folder.join("s").join(format!("{id}-{face}.jpg"))
}

/// A Scryfall id (a uuid): only hexadecimal and hyphens.
pub fn is_scryfall_id(s: &str) -> bool {
    s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// Saves an already painted image and returns its reference.
pub fn save_custom(state: &AppState, img: &RgbaImage) -> AppResult<ImageRef> {
    let jpg = tapete_core::imaging::encode::jpeg(img, QUALITY)?;
    let sha: String = Sha256::digest(&jpg)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let path = custom_path(state, &sha);
    if !path.exists() {
        write_atomic(&path, &jpg)?;
    }
    Ok(ImageRef::Custom {
        sha256: sha,
        width: img.width(),
        height: img.height(),
    })
}

/// Saves the image of a Scryfall card without touch-ups.
pub fn save_scryfall(state: &AppState, id: &str, face: u8, img: &RgbaImage) -> AppResult<()> {
    save_scryfall_in(&folder(state), id, face, img)
}

/// The same, inside the table folder `folder`.
pub fn save_scryfall_in(folder: &Path, id: &str, face: u8, img: &RgbaImage) -> AppResult<()> {
    let jpg = tapete_core::imaging::encode::jpeg(img, QUALITY)?;
    write_atomic(&scryfall_path_in(folder, id, face), &jpg)
}

/// What is already prepared for a face, by its key (what makes it unique: the
/// design fingerprint or the render one).
fn index_path(state: &AppState, key: &str) -> PathBuf {
    folder(state).join("i").join(format!("{key}.json"))
}

pub fn from_index(state: &AppState, key: &str) -> Option<ImageRef> {
    let txt = std::fs::read_to_string(index_path(state, key)).ok()?;
    let r: ImageRef = serde_json::from_str(&txt).ok()?;
    let exists = match &r {
        ImageRef::Custom { sha256, .. } => custom_path(state, sha256).exists(),
        ImageRef::Scryfall { id, face, .. } => scryfall_path(state, id, *face).exists(),
        ImageRef::Generic => true,
    };
    exists.then_some(r)
}

pub fn add_to_index(state: &AppState, key: &str, r: &ImageRef) {
    if let Ok(j) = serde_json::to_vec(r) {
        let _ = write_atomic(&index_path(state, key), &j);
    }
}

/// The widths the board asks for (thumbnails, hand and zones, the large view):
/// they are made when preparing the deck so that nothing appears card by card.
pub const PREPARED_WIDTHS: [u32; 3] = [146, 244, 488];

/// Leaves the shrunk versions of a face made (if already there, does nothing). A
/// failure stops nothing: the screen will ask for it and it will be made then.
pub fn shrink_in_advance(state: &AppState, r: &ImageRef) {
    let img = match r {
        ImageRef::Custom { sha256, .. } => TableImage::Custom(sha256.clone()),
        ImageRef::Scryfall { id, face, .. } => TableImage::Scryfall(id.clone(), *face),
        ImageRef::Generic => return,
    };
    for width in PREPARED_WIDTHS {
        let _ = serve(state, &img, width);
    }
}

/// Which image the screen asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableImage {
    Custom(String),
    Scryfall(String, u8),
}

/// The requested image at that width (from the render cache if already made).
pub fn serve(state: &AppState, img: &TableImage, width: u32) -> AppResult<Vec<u8>> {
    let (origin, name) = match img {
        TableImage::Custom(sha) if is_fingerprint(sha) => {
            let path = custom_path(state, sha);
            // With the cache deleted, that of a history game comes back from its copy.
            if !path.exists() {
                if let Ok(b) = std::fs::read(history_path(state, sha)) {
                    let _ = write_atomic(&path, &b);
                }
            }
            (path, sha.clone())
        }
        TableImage::Scryfall(id, face) if is_scryfall_id(id) => {
            (scryfall_path(state, id, *face), format!("s-{id}-{face}"))
        }
        _ => return Err(AppError::new(ErrorCode::InvalidInput)),
    };
    if width >= TABLE_WIDTH {
        return std::fs::read(&origin)
            .map_err(|_| AppError::new(ErrorCode::NotFound).with("image", name));
    }
    let shrunk = state
        .renders_dir()
        .join("m")
        .join(format!("{name}-{width}.jpg"));
    if let Ok(b) = std::fs::read(&shrunk) {
        return Ok(b);
    }
    let bytes = std::fs::read(&origin)
        .map_err(|_| AppError::new(ErrorCode::NotFound).with("image", name))?;
    let img = tapete_core::imaging::decode::decode(&bytes)?;
    let height =
        ((u64::from(img.height()) * u64::from(width)) / u64::from(img.width().max(1))) as u32;
    let r = image::imageops::resize(
        &img,
        width,
        height.max(1),
        image::imageops::FilterType::Triangle,
    );
    let out = tapete_core::imaging::encode::jpeg(&r, QUALITY)?;
    let _ = write_atomic(&shrunk, &out);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::session::tests::{config, test_deck};
    use crate::table::session::Session;

    const SCRY: &str = "0000579f-7b35-4ed3-b44c-db2a538066fe";

    #[test]
    fn missing_images_lists_linked_cards_without_custom_image() {
        let mut m = test_deck();
        let own = |sha: &str| ImageRef::Custom {
            sha256: sha.into(),
            width: 745,
            height: 1040,
        };
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        // Linked and without its image: it comes out.
        m.cards[0].origin.faces = vec![own(&a)];
        m.cards[0].origin.scryfall_id = Some(SCRY.into());
        // Linked with its image: no.
        m.cards[1].origin.faces = vec![own(&b)];
        m.cards[1].origin.scryfall_id = Some("1111579f-7b35-4ed3-b44c-db2a538066fe".into());
        // Without a link: nothing better to show.
        m.cards[2].origin.faces = vec![own(&a)];
        let s = Session::create(config(), vec![m]).unwrap();
        let ids = missing_images_with(&[s.game(), s.game()], |sha| sha == b);
        assert_eq!(ids, vec![SCRY.to_string()]);
    }
}
