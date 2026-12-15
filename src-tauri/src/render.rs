//! **Renders**: from a blob and some settings to the processed image, with a disk cache by key.
//! Used by the thumbnail protocol and the export.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tapete_core::imaging::pipeline::{edge_for, render, RenderSpec, Rendered, SpecTarget};
use tapete_core::imaging::ImagingError;
use tapete_core::layout::{Slot, SlotFace};
use tapete_core::model::{
    BleedMode, CardEdits, CardSize, EdgeDarkening, FaceImage, ImageFormat, PrintSettings,
};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;

impl From<ImagingError> for AppError {
    fn from(e: ImagingError) -> Self {
        match e {
            ImagingError::Unsupported => AppError::new(ErrorCode::Unsupported),
            ImagingError::TooLarge => AppError::new(ErrorCode::Image).with("reason", "too_large"),
            other => AppError::new(ErrorCode::Image).with("detail", other),
        }
    }
}

/// What the frontend sends in the URL of a thumbnail (base64url of this JSON).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PreviewParams {
    pub edits: CardEdits,
    /// The edge darkening settings of the deck; Rust decides whether they apply to this image (by
    /// its origin and by being a back), the same as when exporting.
    pub edge: EdgeDarkening,
    pub back: bool,
    pub bleed_mm: f64,
    pub bleed_mode: BleedMode,
    #[serde(default)]
    pub fill_corners: bool,
    pub card: CardSize,
    /// Paint the Tapete seal in this language: only the sheet preview asks for it (with the slot
    /// language, `Slot.seal`); not the editor, the lists or the table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "sello")]
    pub seal: Option<tapete_core::design::model::DesignLang>,
    /// How that seal looks (the deck's `PrintSettings::seal`); without it, the factory one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub seal_style: Option<tapete_core::seal::SealStyle>,
}

/// The render spec of a slot of the plan, for printing.
pub fn slot_spec(slot: &Slot, img: &FaceImage, edits: &CardEdits, s: &PrintSettings) -> RenderSpec {
    let is_back = slot.face == SlotFace::Back;
    RenderSpec {
        blob: img.blob.clone(),
        origin: img.origin,
        edits: if slot.apply_edits {
            *edits
        } else {
            CardEdits::default()
        },
        edge: edge_for(&s.edge_darkening, img.origin, is_back),
        // The size of the slot: that of the card, or of an oversized card.
        card: CardSize {
            width_mm: slot.trim.w,
            height_mm: slot.trim.h,
        },
        bleed_mm: slot.bleed_full_mm,
        bleed_mode: s.bleed_mode,
        fill_corners: s.fill_corners,
        target: SpecTarget::Dpi(s.quality.dpi()),
        format: s.encoding.format,
        jpeg_quality: s.encoding.jpeg_quality,
        design: None,
        // In the PDF the seal goes as text on top (`tapete_core::pdf`): the JPEG can pass through as
        // is.
        seal: None,
        seal_style: Default::default(),
    }
}

pub fn thumbnail_spec(blob: &str, img: &FaceImage, p: &PreviewParams, width: u32) -> RenderSpec {
    RenderSpec {
        blob: blob.to_string(),
        origin: img.origin,
        edits: p.edits,
        edge: edge_for(&p.edge, img.origin, p.back),
        card: p.card,
        bleed_mm: p.bleed_mm,
        bleed_mode: p.bleed_mode,
        fill_corners: p.fill_corners,
        target: SpecTarget::Width(width),
        format: ImageFormat::Jpeg,
        jpeg_quality: 85,
        design: None,
        seal: p.seal,
        seal_style: p.seal_style.unwrap_or_default(),
    }
}

impl AppState {
    pub fn renders_dir(&self) -> PathBuf {
        self.paths.cache.join("renders")
    }

    /// Bytes of a blob in the store.
    pub fn read_blob(&self, hash: &str) -> AppResult<(Vec<u8>, FaceImage)> {
        let (path, _) = self
            .blobs
            .locate(&self.db, hash)?
            .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("blob", hash))?;
        let bytes = std::fs::read(&path)?;
        let probe = tapete_core::imaging::probe::probe(&bytes)?;
        let origin_text: String =
            self.db
                .conn()?
                .query_row("SELECT origin FROM blobs WHERE hash = ?1", [hash], |r| {
                    r.get(0)
                })?;
        let origin = serde_json::from_value(serde_json::Value::String(origin_text))
            .unwrap_or(tapete_core::model::ImageOrigin::Upload);
        Ok((
            bytes,
            FaceImage {
                blob: hash.to_string(),
                width: probe.width,
                height: probe.height,
                origin,
            },
        ))
    }

    /// Render of a thumbnail, from the cache if it already exists.
    pub fn thumbnail(&self, blob: &str, p: &PreviewParams, width: u32) -> AppResult<Vec<u8>> {
        let (bytes, img) = self.read_blob(blob)?;
        let spec = thumbnail_spec(blob, &img, p, width);
        let path = self.renders_dir().join(format!("{}.jpg", spec.key()));
        if let Ok(b) = std::fs::read(&path) {
            return Ok(b);
        }
        let r = render(&bytes, &spec)?;
        let out = r.bytes().to_vec();
        let _ = crate::store::blobs::write_atomic(&path, &out);
        Ok(out)
    }
}

/// Render for printing (without disk cache: it is too heavy).
pub fn render_for_pdf(state: &AppState, spec: &RenderSpec) -> AppResult<Rendered> {
    let (bytes, _) = state.read_blob(&spec.blob)?;
    Ok(render(&bytes, spec)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Paths;
    use crate::store::blobs::tests::png;
    use tapete_core::layout::RectMm;
    use tapete_core::model::{ImageOrigin, Quality, Rotation};

    fn test_state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        (dir, s)
    }

    fn image(origin: ImageOrigin) -> FaceImage {
        FaceImage {
            blob: "a".repeat(64),
            width: 10,
            height: 14,
            origin,
        }
    }

    fn slot(face: SlotFace, apply_edits: bool) -> Slot {
        Slot {
            index: 0,
            row: 0,
            col: 0,
            card_id: "c".into(),
            face,
            image: None,
            apply_edits,
            trim: RectMm {
                x: 10.0,
                y: 10.0,
                w: 88.9,
                h: 127.0,
            },
            bleed: RectMm {
                x: 9.0,
                y: 9.0,
                w: 90.9,
                h: 129.0,
            },
            bleed_full_mm: 1.5,
            seal: tapete_core::design::model::DesignLang::Es,
        }
    }

    fn rotated() -> CardEdits {
        CardEdits {
            rotation: Rotation::R90,
            ..CardEdits::default()
        }
    }

    fn darkening() -> EdgeDarkening {
        EdgeDarkening {
            enabled: true,
            apply_scryfall: true,
            apply_uploads: false,
            apply_backs: false,
            ..EdgeDarkening::default()
        }
    }

    // ── Errors ──

    #[test]
    fn image_errors_arrive_with_their_code() {
        assert_eq!(
            AppError::from(ImagingError::Unsupported).code,
            ErrorCode::Unsupported
        );
        let e = AppError::from(ImagingError::TooLarge);
        assert_eq!(e.code, ErrorCode::Image);
        assert_eq!(
            e.params.get("reason").map(String::as_str),
            Some("too_large")
        );
        let e = AppError::from(ImagingError::Corrupt("x".into()));
        assert_eq!(e.code, ErrorCode::Image);
        assert!(e.params.contains_key("detail"));
    }

    // ── Specs ──

    #[test]
    fn slot_sets_size_bleed_and_dpi() {
        let s = PrintSettings {
            quality: Quality::Dpi300,
            fill_corners: true,
            ..PrintSettings::default()
        };
        let img = image(ImageOrigin::ScryfallPng);
        let spec = slot_spec(&slot(SlotFace::Front, true), &img, &rotated(), &s);
        assert_eq!(spec.blob, img.blob);
        assert_eq!(spec.origin, ImageOrigin::ScryfallPng);
        assert_eq!(spec.edits, rotated());
        // An oversized card: the size of its slot, not that of the deck.
        assert_eq!((spec.card.width_mm, spec.card.height_mm), (88.9, 127.0));
        assert_eq!(spec.bleed_mm, 1.5);
        assert_eq!(spec.target, SpecTarget::Dpi(300.0));
        assert_eq!(spec.format, s.encoding.format);
        assert_eq!(spec.jpeg_quality, s.encoding.jpeg_quality);
        assert!(spec.fill_corners);
        assert!(spec.design.is_none());
    }

    /// The seal: painted in the sheet thumbnail (if the frontend asks for it with the slot
    /// language); in the PDF, never in the image (it goes on top as text).
    #[test]
    fn seal_goes_on_thumbnail_and_never_into_pdf_image() {
        use tapete_core::design::model::DesignLang;
        let img = image(ImageOrigin::ScryfallPng);
        let mut p = params();
        assert!(thumbnail_spec("b", &img, &p, 244).seal.is_none());
        p.seal = Some(DesignLang::Ja);
        assert_eq!(
            thumbnail_spec("b", &img, &p, 244).seal,
            Some(DesignLang::Ja)
        );
        let print_slot = slot(SlotFace::Front, true);
        let s = PrintSettings::default();
        assert!(slot_spec(&print_slot, &img, &CardEdits::default(), &s)
            .seal
            .is_none());
    }

    #[test]
    fn slot_without_edits_uses_factory_edits() {
        let s = PrintSettings::default();
        let img = image(ImageOrigin::Upload);
        let spec = slot_spec(&slot(SlotFace::Back, false), &img, &rotated(), &s);
        assert_eq!(spec.edits, CardEdits::default());
    }

    #[test]
    fn darkening_depends_on_origin_and_being_a_back() {
        let s = PrintSettings {
            edge_darkening: darkening(),
            ..PrintSettings::default()
        };
        let png = image(ImageOrigin::ScryfallPng);
        let uploaded = image(ImageOrigin::Upload);
        let e = CardEdits::default();
        let front_side = slot(SlotFace::Front, true);
        let back = slot(SlotFace::Back, false);
        assert!(slot_spec(&front_side, &png, &e, &s).edge.is_some());
        assert!(slot_spec(&front_side, &uploaded, &e, &s).edge.is_none());
        // As a back only if requested for backs.
        assert!(slot_spec(&back, &png, &e, &s).edge.is_none());
        // The other face of a DFC as a separate card is not a back.
        let face = slot(SlotFace::DfcFace, false);
        assert!(slot_spec(&face, &png, &e, &s).edge.is_some());
    }

    fn params() -> PreviewParams {
        PreviewParams {
            edits: rotated(),
            edge: darkening(),
            back: false,
            bleed_mm: 2.0,
            bleed_mode: BleedMode::default(),
            fill_corners: false,
            card: CardSize::MTG,
            seal: None,
            seal_style: None,
        }
    }

    #[test]
    fn thumbnail_is_jpeg_at_requested_width() {
        let img = image(ImageOrigin::ScryfallLarge);
        let spec = thumbnail_spec("b", &img, &params(), 240);
        assert_eq!(spec.blob, "b");
        assert_eq!(spec.target, SpecTarget::Width(240));
        assert_eq!(spec.format, ImageFormat::Jpeg);
        assert_eq!(spec.jpeg_quality, 85);
        assert_eq!(spec.edits, rotated());
        assert_eq!(spec.bleed_mm, 2.0);
        assert!(spec.edge.is_some());
        // The back is not darkened unless requested.
        let p = PreviewParams {
            back: true,
            ..params()
        };
        assert!(thumbnail_spec("b", &img, &p, 240).edge.is_none());
        // Another width is another cache key.
        assert_ne!(
            thumbnail_spec("b", &img, &params(), 240).key(),
            thumbnail_spec("b", &img, &params(), 241).key()
        );
    }

    #[test]
    fn url_params_allow_missing_fill_corners() {
        let mut v = serde_json::to_value(params()).unwrap();
        v.as_object_mut().unwrap().remove("fillCorners");
        let p: PreviewParams = serde_json::from_value(v).unwrap();
        assert!(!p.fill_corners);
    }

    // ── Store and cache ──

    #[test]
    fn reading_a_blob_gives_bytes_size_and_origin() {
        let (_dir, s) = test_state();
        let bytes = png(5, 7, 3);
        let img = s
            .blobs
            .put_bytes(&s.db, &bytes, ImageOrigin::ScryfallPng)
            .unwrap();
        let (contents, info) = s.read_blob(&img.blob).unwrap();
        assert_eq!(contents, bytes);
        assert_eq!(info, img);
        assert_eq!((info.width, info.height), (5, 7));
        assert_eq!(info.origin, ImageOrigin::ScryfallPng);
    }

    #[test]
    fn missing_blob_is_not_found() {
        let (_dir, s) = test_state();
        let e = s.read_blob(&"f".repeat(64)).unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
        // Something that is not even a hash, neither.
        assert_eq!(s.read_blob("../etc").unwrap_err().code, ErrorCode::NotFound);
    }

    #[test]
    fn thumbnail_is_cached_and_served_from_cache() {
        let (_dir, s) = test_state();
        let img = s
            .blobs
            .put_bytes(&s.db, &png(63, 88, 5), ImageOrigin::Upload)
            .unwrap();
        let p = PreviewParams {
            edits: CardEdits::default(),
            edge: EdgeDarkening::default(),
            ..params()
        };
        let a = s.thumbnail(&img.blob, &p, 50).unwrap();
        assert_eq!(&a[..2], &[0xFF, 0xD8], "it is a JPEG");
        let spec = thumbnail_spec(&img.blob, &img, &p, 50);
        let path = s.renders_dir().join(format!("{}.jpg", spec.key()));
        assert_eq!(std::fs::read(&path).unwrap(), a);
        // The second time it comes from disk: if the file is changed, the changed one is served.
        std::fs::write(&path, b"de la cache").unwrap();
        assert_eq!(s.thumbnail(&img.blob, &p, 50).unwrap(), b"de la cache");
        // Deleting the cache breaks nothing: it is made again the same.
        std::fs::remove_dir_all(s.renders_dir()).unwrap();
        assert_eq!(s.thumbnail(&img.blob, &p, 50).unwrap(), a);
    }

    #[test]
    fn print_render_leaves_nothing_in_cache() {
        let (_dir, s) = test_state();
        let img = s
            .blobs
            .put_bytes(&s.db, &png(63, 88, 5), ImageOrigin::Upload)
            .unwrap();
        let settings = PrintSettings {
            quality: Quality::Dpi300,
            ..PrintSettings::default()
        };
        let spec = slot_spec(
            &slot(SlotFace::Front, true),
            &img,
            &CardEdits::default(),
            &settings,
        );
        let r = render_for_pdf(&s, &spec).unwrap();
        assert!(!r.bytes().is_empty());
        assert!(!s.renders_dir().exists());
        // A blob that does not exist is an error, not a panic.
        let another = RenderSpec {
            blob: "e".repeat(64),
            ..spec
        };
        assert_eq!(
            render_for_pdf(&s, &another).unwrap_err().code,
            ErrorCode::NotFound
        );
    }
}
