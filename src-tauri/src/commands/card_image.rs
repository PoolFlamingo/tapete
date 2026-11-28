//! **Guardar una carta suelta como imagen** (clic derecho en la casilla):
//! la misma imagen que iría al PDF —con los retoques, el oscurecido y la
//! carta diseñada pintada por el motor—, a los PPP de la calidad del PDF y
//! sin sangrado, en el formato que diga la extensión del fichero.

use std::path::PathBuf;

use proxy_core::design::compose::size_mm;
use proxy_core::design::render::RenderTarget;
use proxy_core::imaging::encode::{in_format, ImageEncoding};
use proxy_core::imaging::pipeline::{edge_for, render_rgba, RenderSpec, SpecTarget};
use proxy_core::model::{BackSpec, DeckCard, FaceImage, ImageFormat, PrintSettings};
use tauri::{AppHandle, Manager};

use crate::design::paint::{collections_by_id, effective_of, paint};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::blobs::write_atomic;

/// La ruta con su formato; sin extensión, PNG.
fn destination_and_format(path: &str) -> AppResult<(PathBuf, ImageEncoding)> {
    let path = PathBuf::from(path);
    match path.extension().and_then(|e| e.to_str()) {
        None => Ok((path.with_extension("png"), ImageEncoding::Png)),
        Some(e) => {
            let f = ImageEncoding::from_extension(e)
                .ok_or_else(|| AppError::new(ErrorCode::InvalidInput).with("motivo", "formato"))?;
            Ok((path, f))
        }
    }
}

/// Qué cara del diseño es esta cara de la casilla, si la carta está diseñada.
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

/// La imagen del blob de esa cara: el frente, el dorso propio, el de la
/// otra cara o el del deck.
fn face_image(card: &DeckCard, back: bool, default_back: Option<&FaceImage>) -> Option<FaceImage> {
    if !back {
        return card.front.clone();
    }
    match &card.back {
        BackSpec::Dfc { image } | BackSpec::Custom { image } => Some(image.clone()),
        BackSpec::DeckDefault => default_back.cloned(),
    }
}

/// El formato que pide un nombre de fichero; sin extensión, PNG. (Un
/// `content://` de Android no lleva ruta: el formato sale del nombre que le
/// da el sistema.)
fn format_from_name(name: Option<&str>) -> AppResult<ImageEncoding> {
    match name.and_then(crate::file_access::extension) {
        None => Ok(ImageEncoding::Png),
        Some(e) => ImageEncoding::from_extension(&e)
            .ok_or_else(|| AppError::new(ErrorCode::InvalidInput).with("motivo", "formato")),
    }
}

/// La imagen de la cara ya codificada en `formato`.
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
                .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("motivo", "sin_imagen"))?;
            let is_back = back && !matches!(card.back, BackSpec::Dfc { .. });
            let spec = RenderSpec {
                blob: img.blob.clone(),
                origin: img.origin,
                // Como en la hoja: los retoques son del frente.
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
            };
            let (bytes, _) = state.read_blob(&img.blob)?;
            render_rgba(&bytes, &spec)?
        }
    };
    // El sello de Tapete va siempre en lo que se exporta (no se puede apagar).
    proxy_core::seal::paint_as(
        &mut image,
        proxy_core::seal::card_language(card, s.design_lang),
        if design {
            proxy_core::seal::Origin::Design
        } else {
            proxy_core::seal::Origin::Custom
        },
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

/// Guarda una cara de una carta como imagen y devuelve la ruta escrita. En
/// Android `path` es un `content://`: el formato sale del nombre del fichero
/// que se creó, y se devuelve la misma URI.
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
    .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Paths;
    use crate::store::blobs::tests::png;
    use proxy_core::model::{CardEdits, CardMeta, CardSource, ImageOrigin};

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
        };
        let print_settings = PrintSettings {
            quality: proxy_core::model::Quality::Dpi300,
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
            // 63 × 88 mm a 300 PPP.
            assert_eq!(
                (read_done.width(), read_done.height()),
                (744, 1039),
                "{ext}"
            );
        }
        // El dorso sin imagen del deck no existe.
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
