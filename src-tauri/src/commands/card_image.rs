//! **Saving a single card as an image** (right click on the slot):
//! the same image that would go into the PDF —with the touch-ups, the darkening and the
//! designed card painted by the engine—, at the PPI of the PDF quality and
//! without bleed, in the format given by the file extension.

use std::path::PathBuf;

use tapete_core::design::compose::size_mm;
use tapete_core::design::render::RenderTarget;
use tapete_core::imaging::encode::{in_format, ImageEncoding};
use tapete_core::imaging::pipeline::{edge_for, render_rgba, RenderSpec, SpecTarget};
use tapete_core::model::{BackSpec, DeckCard, FaceImage, ImageFormat, PrintSettings};
use tauri::{AppHandle, Manager};

use crate::design::paint::{collections_by_id, effective_of, paint};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::blobs::write_atomic;

/// The path with its format; without an extension, PNG.
fn destination_and_format(path: &str) -> AppResult<(PathBuf, ImageEncoding)> {
    let path = PathBuf::from(path);
    match path.extension().and_then(|e| e.to_str()) {
        None => Ok((path.with_extension("png"), ImageEncoding::Png)),
        Some(e) => {
            let f = ImageEncoding::from_extension(e)
                .ok_or_else(|| AppError::new(ErrorCode::InvalidInput).with("reason", "format"))?;
            Ok((path, f))
        }
    }
}

/// Which face of the design this face of the slot is, if the card is designed.
fn design_face(card: &DeckCard, back: bool) -> Option<u32> {
    let d = card.design.as_ref()?;
    if !back {
        return Some(0);
    }
    match &card.back {
        BackSpec::Dfc { .. } if d.faces.len() >= 2 => Some(1),
        _ => None,
    }
}

/// The blob image of that face: the front, the card's own back, the one of the
/// other face or the deck's.
fn face_image(card: &DeckCard, back: bool, default_back: Option<&FaceImage>) -> Option<FaceImage> {
    if !back {
        return card.front.clone();
    }
    match &card.back {
        BackSpec::Dfc { image } | BackSpec::Custom { image } => Some(image.clone()),
        BackSpec::DeckDefault => default_back.cloned(),
    }
}

/// The format a file name asks for; without an extension, PNG. (An Android
/// `content://` carries no path: the format comes from the name the
/// system gives it.)
fn format_from_name(name: Option<&str>) -> AppResult<ImageEncoding> {
    match name.and_then(crate::file_access::extension) {
        None => Ok(ImageEncoding::Png),
        Some(e) => ImageEncoding::from_extension(&e)
            .ok_or_else(|| AppError::new(ErrorCode::InvalidInput).with("reason", "format")),
    }
}

/// The face image already encoded in `format`.
fn generate(
    state: &AppState,
    card: &DeckCard,
    back: bool,
    s: &PrintSettings,
    default_back: Option<&FaceImage>,
    format: ImageEncoding,
) -> AppResult<Vec<u8>> {
    let ppi = s.quality.dpi();
    let design = matches!((&card.design, design_face(card, back)), (Some(_), Some(_)));
    let mut image = match (&card.design, design_face(card, back)) {
        (Some(d), Some(face)) => {
            let e = effective_of(d, &collections_by_id(state)?);
            let (width_mm, _) = size_mm(&e, s.card_size);
            let width = (width_mm / 25.4 * ppi).round() as u32;
            paint(
                state,
                &e,
                face,
                s.design_lang,
                s.card_size,
                width,
                RenderTarget::Print,
            )?
            .image
        }
        _ => {
            let img = face_image(card, back, default_back)
                .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("reason", "no_image"))?;
            let is_back = back && !matches!(card.back, BackSpec::Dfc { .. });
            let spec = RenderSpec {
                blob: img.blob.clone(),
                origin: img.origin,
                // As on the sheet: the touch-ups belong to the front.
                edits: if back { Default::default() } else { card.edits },
                edge: edge_for(&s.edge_darkening, img.origin, is_back),
                card: s.card_size,
                bleed_mm: 0.0,
                bleed_mode: s.bleed_mode,
                fill_corners: s.fill_corners,
                target: SpecTarget::Dpi(ppi),
                format: ImageFormat::Png,
                jpeg_quality: s.encoding.jpeg_quality,
                design: None,
                seal: None,
                seal_style: Default::default(),
            };
            let (bytes, _) = state.read_blob(&img.blob)?;
            render_rgba(&bytes, &spec)?
        }
    };
    // The Tapete seal always goes on what is exported (it cannot be turned off).
    tapete_core::seal::paint_styled(
        &mut image,
        tapete_core::seal::card_language(card, s.design_lang),
        if design {
            tapete_core::seal::Origin::Design
        } else {
            tapete_core::seal::Origin::Custom
        },
        s.seal,
    );
    Ok(in_format(&image, format, s.encoding.jpeg_quality)?)
}

pub fn save(
    state: &AppState,
    card: &DeckCard,
    back: bool,
    s: &PrintSettings,
    default_back: Option<&FaceImage>,
    path: &str,
) -> AppResult<PathBuf> {
    let (destination, format) = destination_and_format(path)?;
    let bytes = generate(state, card, back, s, default_back, format)?;
    write_atomic(&destination, &bytes)?;
    Ok(destination)
}

/// Saves a face of a card as an image and returns the written path. On
/// Android `path` is a `content://`: the format comes from the name of the file
/// that was created, and the same URI is returned.
#[tauri::command]
pub async fn card_export_image(
    app: AppHandle,
    card: DeckCard,
    back: bool,
    settings: PrintSettings,
    deck_back: Option<FaceImage>,
    path: String,
) -> AppResult<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        if crate::file_access::is_uri(&path) {
            let name = crate::file_access::destination_name(&app, &path);
            let format = format_from_name(name.as_deref())?;
            let bytes = generate(&state, &card, back, &settings, deck_back.as_ref(), format)?;
            crate::file_access::write_bytes(&app, &path, &bytes)?;
            return Ok(path);
        }
        save(&state, &card, back, &settings, deck_back.as_ref(), &path)
            .map(|p: PathBuf| p.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Paths;
    use crate::store::blobs::tests::png;
    use tapete_core::model::{CardEdits, CardMeta, CardSource, ImageOrigin};

    #[test]
    fn extension_decides() {
        assert_eq!(
            destination_and_format("/x/carta.WEBP").unwrap().1,
            ImageEncoding::Webp
        );
        let (p, f) = destination_and_format("/x/carta").unwrap();
        assert_eq!((p, f), (PathBuf::from("/x/carta.png"), ImageEncoding::Png));
        assert!(destination_and_format("/x/carta.gif").is_err());
    }

    #[test]
    fn format_comes_from_name_default_png() {
        assert_eq!(format_from_name(None).unwrap(), ImageEncoding::Png);
        assert_eq!(format_from_name(Some("carta")).unwrap(), ImageEncoding::Png);
        assert_eq!(
            format_from_name(Some("Carta.JPG")).unwrap(),
            ImageEncoding::Jpeg
        );
        assert!(format_from_name(Some("carta.gif")).is_err());
    }

    #[test]
    fn saves_a_card_image_at_pdf_ppi() {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        let img = s
            .blobs
            .put_bytes(&s.db, &png(63, 88, 3), ImageOrigin::Upload)
            .unwrap();
        let card = DeckCard {
            id: "c".into(),
            source: CardSource::Blank,
            front: Some(img),
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta::default(),
            design: None,
            mark: None,
            own_data: None,
        };
        let print_settings = PrintSettings {
            quality: tapete_core::model::Quality::Dpi300,
            ..PrintSettings::default()
        };
        for ext in ["png", "jpg", "webp", "tiff", "bmp"] {
            let path = dir.path().join(format!("carta.{ext}"));
            let output = save(
                &s,
                &card,
                false,
                &print_settings,
                None,
                path.to_str().unwrap(),
            )
            .unwrap();
            let read_done = image::open(&output).unwrap();
            // 63 × 88 mm at 300 PPI.
            assert_eq!(
                (read_done.width(), read_done.height()),
                (744, 1039),
                "{ext}"
            );
        }
        // The back without a deck image does not exist.
        let r = save(
            &s,
            &card,
            true,
            &print_settings,
            None,
            dir.path().join("d.png").to_str().unwrap(),
        );
        assert!(r.is_err());
    }
}
