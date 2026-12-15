//! **The look of the player's dice and coin**: own color (or the
//! player's), number color, finish, an own image and the metal
//! of the coin. It is only paint: the result of each roll is still
//! decided by the engine. It goes in `app_settings` (`table.dice`); the image is
//! prepared on importing it (a square of `IMAGE_SIDE` px, cropped from the
//! center) and saved in the blob store, protected from deletion in
//! `blob_refs` (`owner_kind = 'table'`, `owner_id = 'dice'`, like the playmat).
//! It reaches the screen as a `data:` URL: that way the WebGL canvas can use it
//! as a texture without the `tapimg:` scheme "tainting" it (another origin).

use base64::Engine;
use serde::{Deserialize, Serialize};
use tapete_core::model::ImageOrigin;
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::settings;

const KEY: &str = "table.dice";
const OWNER: &str = "dice";

/// The side of the prepared image: plenty for a die face.
pub const IMAGE_SIDE: u32 = 256;
/// Like the blob store: a larger image is not even opened.
const MAX_SIDE: u32 = 12_000;

/// The die finish (painted on screen; translucent only in 3D).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DiceFinish {
    #[default]
    #[serde(alias = "liso")]
    Smooth,
    #[serde(alias = "nacarado")]
    Pearl,
    #[serde(alias = "marmol")]
    Marble,
    #[serde(alias = "purpurina")]
    Glitter,
    #[serde(alias = "translucido")]
    Translucent,
}

/// The coin metal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Metal {
    #[default]
    #[serde(alias = "oro")]
    Gold,
    #[serde(alias = "plata")]
    Silver,
    #[serde(alias = "cobre")]
    Copper,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DiceLook {
    /// `#rrggbb`; without it, the player's color.
    pub color: Option<String>,
    /// `#rrggbb` of the numbers and symbols.
    #[serde(alias = "numeros")]
    pub numbers: String,
    #[serde(alias = "acabado")]
    pub finish: DiceFinish,
    /// The fingerprint of the already prepared own image; it covers the color and the finish.
    #[serde(alias = "imagen")]
    pub image: Option<String>,
    #[serde(alias = "moneda")]
    pub coin: Metal,
}

impl Default for DiceLook {
    fn default() -> Self {
        Self {
            color: None,
            numbers: "#ffffff".into(),
            finish: DiceFinish::Smooth,
            image: None,
            coin: Metal::Gold,
        }
    }
}

/// The look and its image ready to paint.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiceLookView {
    pub look: DiceLook,
    /// `data:image/jpeg;base64,…`, if there is an own image and it is still in the store.
    pub image: Option<String>,
}

fn is_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}

fn bad_color() -> AppError {
    AppError::new(ErrorCode::InvalidInput).with("reason", "color")
}

/// The saved look (or the factory one).
pub fn read(state: &AppState) -> AppResult<DiceLook> {
    Ok(settings::get(&state.db, KEY)?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default())
}

/// The look with its image for the screen. If the image is no longer in the
/// store, it comes out without it (the saved look does not change).
pub fn view(state: &AppState) -> AppResult<DiceLookView> {
    let look = read(state)?;
    let image = look
        .image
        .as_deref()
        .and_then(|h| state.read_blob(h).ok())
        .map(|(bytes, _)| {
            format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            )
        });
    Ok(DiceLookView { look, image })
}

/// Saves the look (checking the colors and that the image exists) and
/// protects its image from deletion.
pub fn save(state: &AppState, a: &DiceLook) -> AppResult<()> {
    let a = DiceLook {
        color: a.color.as_ref().map(|c| c.to_ascii_lowercase()),
        numbers: a.numbers.to_ascii_lowercase(),
        ..a.clone()
    };
    if !is_color(&a.numbers) || a.color.as_deref().is_some_and(|c| !is_color(c)) {
        return Err(bad_color());
    }
    if let Some(h) = &a.image {
        state.read_blob(h)?;
    }
    {
        // The connection is released before `settings::set`, which requests it again.
        let c = state.db.conn()?;
        c.execute(
            "DELETE FROM blob_refs WHERE owner_kind = 'table' AND owner_id = ?1",
            [OWNER],
        )?;
        if let Some(h) = &a.image {
            c.execute(
                "INSERT OR IGNORE INTO blob_refs (owner_kind, owner_id, blob) VALUES ('table', ?1, ?2)",
                (OWNER, h),
            )?;
        }
    }
    let j = serde_json::to_string(&a)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    settings::set(&state.db, KEY, &j)
}

/// Prepares an image from the device for the dice (the center square at
/// `IMAGE_SIDE` px, in JPEG) and puts it in the store. Returns its fingerprint.
pub fn import_image(state: &AppState, path: &std::path::Path) -> AppResult<String> {
    import_image_bytes(state, &std::fs::read(path)?)
}

/// The most that is read from the dice image (the Android picker gives a
/// URI, not a path to measure beforehand).
pub const IMAGE_CAP: u64 = 128 * 1024 * 1024;

/// Like [`import_image`], with the image already read (from a path or from a
/// `content://`).
pub fn import_image_bytes(state: &AppState, bytes: &[u8]) -> AppResult<String> {
    let info = tapete_core::imaging::probe::probe(bytes)?;
    if info.width > MAX_SIDE || info.height > MAX_SIDE {
        return Err(AppError::new(ErrorCode::Image).with("reason", "too_large"));
    }
    let img = tapete_core::imaging::decode::decode(bytes)?;
    let side = img.width().min(img.height()).max(1);
    let square = image::imageops::crop_imm(
        &img,
        (img.width() - side) / 2,
        (img.height() - side) / 2,
        side,
        side,
    )
    .to_image();
    let list = image::imageops::resize(
        &square,
        IMAGE_SIDE,
        IMAGE_SIDE,
        image::imageops::FilterType::Triangle,
    );
    let jpg = tapete_core::imaging::encode::jpeg(&list, 90)?;
    Ok(state
        .blobs
        .put_bytes(&state.db, &jpg, ImageOrigin::Upload)?
        .blob)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Paths;

    fn state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        (dir, s)
    }

    fn refs(s: &AppState) -> Vec<String> {
        let c = s.db.conn().unwrap();
        let mut q = c
            .prepare("SELECT blob FROM blob_refs WHERE owner_kind = 'table' AND owner_id = 'dice'")
            .unwrap();
        let v = q
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        v
    }

    #[test]
    fn nothing_saved_gives_factory_look() {
        let (_d, s) = state();
        assert_eq!(read(&s).unwrap(), DiceLook::default());
        assert_eq!(view(&s).unwrap().image, None);
    }

    #[test]
    fn colors_are_checked() {
        let (_d, s) = state();
        let bad = DiceLook {
            color: Some("rojo".into()),
            ..DiceLook::default()
        };
        assert_eq!(save(&s, &bad).unwrap_err().code, ErrorCode::InvalidInput);
        let good = DiceLook {
            color: Some("#AA00ff".into()),
            numbers: "#000000".into(),
            finish: DiceFinish::Marble,
            coin: Metal::Copper,
            image: None,
        };
        save(&s, &good).unwrap();
        let read_back = read(&s).unwrap();
        assert_eq!(read_back.color.as_deref(), Some("#aa00ff"));
        assert_eq!(read_back.finish, DiceFinish::Marble);
    }

    #[test]
    fn image_is_squared_and_protected() {
        let (dir, s) = state();
        let path = dir.path().join("foto.png");
        image::RgbaImage::from_pixel(600, 300, image::Rgba([200, 30, 30, 255]))
            .save(&path)
            .unwrap();
        let h = import_image(&s, &path).unwrap();
        let (bytes, _) = s.read_blob(&h).unwrap();
        let img = tapete_core::imaging::decode::decode(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (IMAGE_SIDE, IMAGE_SIDE));

        let a = DiceLook {
            image: Some(h.clone()),
            ..DiceLook::default()
        };
        save(&s, &a).unwrap();
        assert_eq!(refs(&s), vec![h]);
        let v = view(&s).unwrap();
        assert!(v.image.unwrap().starts_with("data:image/jpeg;base64,"));

        // Without an image, it stops being protected.
        save(&s, &DiceLook::default()).unwrap();
        assert!(refs(&s).is_empty());
    }

    #[test]
    fn a_missing_image_is_not_saved() {
        let (_d, s) = state();
        let a = DiceLook {
            image: Some("0".repeat(64)),
            ..DiceLook::default()
        };
        assert!(save(&s, &a).is_err());
    }
}
