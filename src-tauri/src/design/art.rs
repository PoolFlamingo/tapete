//! **The three art sources** of the editor (Pablo, 2026-10-14): upload/paste/drag an image, the
//! Scryfall `art_crop` as a starting point and crop the art of an already made card of the deck.

use image::RgbaImage;
use proxy_core::design::model::{ArtFraming, ArtRef, ArtSource};
use proxy_core::model::ImageOrigin;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::client::CardApi;
use crate::scryfall::models::ScryCard;
use crate::state::AppState;

fn art(image: proxy_core::model::FaceImage, source: ArtSource) -> ArtRef {
    ArtRef {
        image,
        source,
        framing: ArtFraming::default(),
    }
}

/// An image pasted from the clipboard (already read by `clipboard`).
pub fn from_image(state: &AppState, image: &RgbaImage) -> AppResult<ArtRef> {
    let bytes = proxy_core::imaging::encode::png(image)?;
    let img = state
        .blobs
        .put_bytes(&state.db, &bytes, ImageOrigin::Upload)?;
    Ok(art(img, ArtSource::Upload))
}

/// A file already imported into the store (uploaded or dragged).
pub fn from_blob(state: &AppState, blob: &str) -> AppResult<ArtRef> {
    let (_, img) = state.read_blob(blob)?;
    Ok(art(img, ArtSource::Upload))
}

/// Where the two pieces of art meet in the `art_crop` of a card with two halves (`split` in
/// Scryfall: split cards, Fuse, Rooms and Aftermath), which brings them side by side; `None` for
/// the others.
fn seam_of(c: &ScryCard) -> Option<f32> {
    use proxy_core::imaging::halves::{AFTERMATH_SEAM, SPLIT_SEAM};
    if c.layout != "split" {
        return None;
    }
    let is_aftermath = c
        .keywords
        .as_ref()
        .is_some_and(|k| k.iter().any(|k| k == "Aftermath"))
        || c.card_faces.iter().any(|f| {
            f.oracle_text
                .as_deref()
                .is_some_and(|t| t.starts_with("Aftermath"))
        });
    Some(if is_aftermath {
        AFTERMATH_SEAM
    } else {
        SPLIT_SEAM
    })
}

/// The Scryfall `art_crop` of a card: the one of the requested face in double-faced cards and, in
/// cards with two halves, only the part of the requested half.
pub async fn from_scryfall(state: &AppState, scryfall_id: &str, face: usize) -> AppResult<ArtRef> {
    let c =
        crate::design::draft::full_card(&state.db, state.scryfall.as_ref(), scryfall_id).await?;
    let art_of_face = |i: usize| {
        c.card_faces
            .get(i)
            .and_then(|f| f.image_uris.as_ref())
            .and_then(|u| u.art_crop.clone())
    };
    let own = art_of_face(face);
    let half = seam_of(&c).filter(|_| own.is_none() && face < 2);
    let url = own
        .or_else(|| c.image_uris.as_ref().and_then(|u| u.art_crop.clone()))
        .or_else(|| art_of_face(0))
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("motivo", "sin_arte"))?;
    let mut bytes = state.scryfall.download(&url).await?;
    if let Some(seam) = half {
        let img = proxy_core::imaging::decode::decode(&bytes)?;
        let chunk = proxy_core::imaging::halves::half(&img, seam, face);
        bytes = proxy_core::imaging::encode::png(&chunk)?;
    }
    let img = state
        .blobs
        .put_bytes(&state.db, &bytes, ImageOrigin::Upload)?;
    Ok(art(img, ArtSource::ScryfallArtCrop { url }))
}

/// Crops the area `(x, y, w, h)` (fractions from 0 to 1) of an image in the store, normally an
/// already made card, and saves it as art.
pub fn from_card(
    state: &AppState,
    blob: &str,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> AppResult<ArtRef> {
    let (bytes, _) = state.read_blob(blob)?;
    let img = proxy_core::imaging::decode::decode(&bytes)?;
    let (iw, ih) = (f64::from(img.width()), f64::from(img.height()));
    let c = |v: f64| v.clamp(0.0, 1.0);
    let (x0, y0) = ((c(x) * iw).round() as u32, (c(y) * ih).round() as u32);
    let (x1, y1) = (
        (c(x + w) * iw).round() as u32,
        (c(y + h) * ih).round() as u32,
    );
    if x1 <= x0 + 8 || y1 <= y0 + 8 {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "recorte_vacio"));
    }
    let crop = image::imageops::crop_imm(&img, x0, y0, x1 - x0, y1 - y0).to_image();
    let png = proxy_core::imaging::encode::png(&crop)?;
    let fresh = state
        .blobs
        .put_bytes(&state.db, &png, ImageOrigin::Upload)?;
    Ok(art(
        fresh,
        ArtSource::CardCrop {
            blob: blob.to_string(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{AppState, Paths};

    #[test]
    fn paste_and_crop() {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        let a = from_image(&s, &RgbaImage::new(100, 140)).unwrap();
        assert_eq!((a.image.width, a.image.height), (100, 140));
        let r = from_card(&s, &a.image.blob, 0.1, 0.1, 0.8, 0.5).unwrap();
        assert_eq!((r.image.width, r.image.height), (80, 70));
        assert!(matches!(r.source, ArtSource::CardCrop { .. }));
        assert!(from_card(&s, &a.image.blob, 0.5, 0.5, 0.0, 0.0).is_err());
    }

    /// Against Scryfall: each half of a split card and of an Aftermath card keeps its own art, and
    /// a flip card, the only one it has. `cargo test -p proxy-builder halves_live -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn halves_live() {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        let width = |id: &'static str, face: usize| {
            let s = &s;
            async move { from_scryfall(s, id, face).await.unwrap().image.width }
        };
        // Fire // Ice: 808 px, half and half.
        let fire = "18303862-4726-4136-814f-157aa7006579";
        for face in [0, 1] {
            let w = width(fire, face).await;
            assert!((390..404).contains(&w), "{w}");
        }
        // Dusk // Dawn: 1024 px, the seam at column 628.
        let dusk = "5f2facfb-dfde-4e5b-8f6d-4fabb4c85519";
        assert!((615..628).contains(&width(dusk, 0).await));
        assert!((385..396).contains(&width(dusk, 1).await));
        // Akki Lavarunner (flip): the whole image in both.
        let akki = "6ee6cd34-c117-4d7e-97d1-8f8464bfaac8";
        assert_eq!(width(akki, 1).await, width(akki, 0).await);
    }
}
