//! **La tubería completa** y la clave que identifica cada render.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::frame::{fit, px_per_mm, trim_px, Target};
use super::probe::{probe, Kind};
use super::{bleed, corners, decode::decode, edges, encode, ImagingError};
use crate::model::{BleedMode, CardEdits, CardSize, EdgeDarkening, ImageFormat, ImageOrigin};
use image::RgbaImage;

/// Subirla invalida todas las cachés de renders (cambió algún resultado).
pub const PIPELINE_VERSION: u32 = 5;

/// Todo lo que cambia el resultado de un render.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderSpec {
    pub blob: String,
    pub origin: ImageOrigin,
    pub edits: CardEdits,
    /// El oscurecido, solo si aplica a esta imagen (origen y cara).
    pub edge: Option<EdgeDarkening>,
    pub card: CardSize,
    pub bleed_mm: f64,
    pub bleed_mode: BleedMode,
    /// Rellenar las esquinas redondeadas con el color del borde; si no, lo
    /// transparente se pone sobre blanco (el papel).
    #[serde(default)]
    pub fill_corners: bool,
    pub target: SpecTarget,
    pub format: ImageFormat,
    pub jpeg_quality: u8,
    /// La casilla es de una carta diseñada: la imagen no sale del blob sino
    /// del motor de diseño, a la medida exacta del corte (§3.3 del plan de
    /// la 2.0). `blob` lleva entonces la miniatura, que no se usa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "diseno")]
    pub design: Option<DesignRef>,
    /// Pintar el sello de Tapete en este idioma (miniaturas de las hojas e imágenes
    /// exportadas). En el PDF va `None`: allí el sello es texto encima (`pdf::sello`) y el
    /// JPEG puede seguir pasando tal cual. Sin sello no entra en la clave: las de antes valen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "sello")]
    pub seal: Option<crate::diseno::modelo::DesignLang>,
}

/// Qué diseño pintar en una casilla: su huella (diseño efectivo + recursos),
/// la cara y el idioma.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignRef {
    #[serde(rename = "huella")]
    pub fingerprint: String,
    #[serde(rename = "cara")]
    pub face: u32,
    pub lang: crate::diseno::modelo::DesignLang,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpecTarget {
    Dpi(f64),
    Width(u32),
}

impl From<SpecTarget> for Target {
    fn from(t: SpecTarget) -> Target {
        match t {
            SpecTarget::Dpi(d) => Target::Dpi(d),
            SpecTarget::Width(w) => Target::Width(w),
        }
    }
}

impl RenderSpec {
    /// Clave estable (sha256 en hex) del render.
    pub fn key(&self) -> String {
        let json = serde_json::to_string(&(PIPELINE_VERSION, self)).unwrap_or_default();
        Sha256::digest(json.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}

/// Resultado de un render.
#[derive(Debug, Clone, PartialEq)]
pub enum Rendered {
    /// Los bytes originales sirven tal cual (JPEG sin procesado ni sangrado).
    Passthrough { bytes: Vec<u8> },
    Encoded {
        bytes: Vec<u8>,
        format: ImageFormat,
        width: u32,
        height: u32,
    },
}

impl Rendered {
    pub fn bytes(&self) -> &[u8] {
        match self {
            Rendered::Passthrough { bytes } | Rendered::Encoded { bytes, .. } => bytes,
        }
    }
    pub fn is_jpeg(&self) -> bool {
        matches!(self, Rendered::Passthrough { .. })
            || matches!(
                self,
                Rendered::Encoded {
                    format: ImageFormat::Jpeg,
                    ..
                }
            )
    }
}

/// ¿Se puede incrustar el original sin tocarlo?
fn passthrough(bytes: &[u8], s: &RenderSpec) -> bool {
    if s.bleed_mm > 0.0 || !s.edits.is_identity() || s.edge.is_some() || s.seal.is_some() {
        return false;
    }
    if !matches!(s.target, SpecTarget::Dpi(_)) {
        return false;
    }
    match probe(bytes) {
        Ok(p) if p.kind == Kind::Jpeg => {
            let aspect = f64::from(p.width) / f64::from(p.height);
            let card = s.card.width_mm / s.card.height_mm;
            (aspect / card - 1.0).abs() <= 0.005
        }
        _ => false,
    }
}

/// Lo que queda de la tubería cuando la imagen ya viene a la medida del
/// corte (las cartas diseñadas): sangrado y codificación. Sin esquinas,
/// encuadre, retoques ni oscurecido.
pub fn render_from_image(img: &RgbaImage, s: &RenderSpec) -> Result<Rendered, ImagingError> {
    let (tw, _) = img.dimensions();
    let px_mm = px_per_mm(s.card, tw);
    let b = (s.bleed_mm * px_mm).round().max(0.0) as u32;
    let img = match s.seal {
        Some(lang) => {
            let mut with = img.clone();
            // Esta tubería solo recibe cartas diseñadas (ya a la medida del corte).
            crate::seal::paint_as(&mut with, lang, crate::seal::Origin::Design);
            bleed::extend(&with, b, s.bleed_mode)
        }
        None => bleed::extend(img, b, s.bleed_mode),
    };
    let (width, height) = img.dimensions();
    let bytes = match s.format {
        ImageFormat::Jpeg => encode::jpeg(&img, s.jpeg_quality)?,
        ImageFormat::Png => encode::png(&img)?,
    };
    Ok(Rendered::Encoded {
        bytes,
        format: s.format,
        width,
        height,
    })
}

/// Procesa una imagen según la especificación.
pub fn render(bytes: &[u8], s: &RenderSpec) -> Result<Rendered, ImagingError> {
    if passthrough(bytes, s) {
        return Ok(Rendered::Passthrough {
            bytes: bytes.to_vec(),
        });
    }
    let img = render_rgba(bytes, s)?;
    let (width, height) = img.dimensions();
    let bytes = match s.format {
        ImageFormat::Jpeg => encode::jpeg(&img, s.jpeg_quality)?,
        ImageFormat::Png => encode::png(&img)?,
    };
    Ok(Rendered::Encoded {
        bytes,
        format: s.format,
        width,
        height,
    })
}

/// La tubería entera hasta los píxeles (sin codificar ni pasar el original
/// tal cual): para guardar la carta en otros formatos.
pub fn render_rgba(bytes: &[u8], s: &RenderSpec) -> Result<RgbaImage, ImagingError> {
    let mut img = decode(bytes)?;
    if s.fill_corners {
        corners::fill(&mut img);
    } else {
        corners::on_white(&mut img);
    }
    let (tw, th) = trim_px(s.card, s.target.into());
    let mut img = fit(img, s.edits.rotation, s.edits.crop, tw, th)?;
    let px_mm = px_per_mm(s.card, tw);
    super::adjust::apply(&mut img, &s.edits.adjust, px_mm);
    if let Some(e) = &s.edge {
        edges::apply(&mut img, e);
    }
    // El sello, en la carta ya a su medida y antes del sangrado: nunca cae en lo que se corta.
    if let Some(lang) = s.seal {
        crate::seal::paint(&mut img, lang);
    }
    let b = (s.bleed_mm * px_mm).round().max(0.0) as u32;
    Ok(bleed::extend(&img, b, s.bleed_mode))
}

/// ¿Se oscurece esta imagen? Según el origen y si es un dorso.
pub fn edge_for(e: &EdgeDarkening, origin: ImageOrigin, is_back: bool) -> Option<EdgeDarkening> {
    // Las cartas diseñadas ya traen su marco: nunca se oscurecen.
    if !e.enabled || origin == ImageOrigin::Designed {
        return None;
    }
    let by_origin = match origin {
        ImageOrigin::ScryfallPng | ImageOrigin::ScryfallLarge => e.apply_scryfall,
        ImageOrigin::Upload => e.apply_uploads,
        ImageOrigin::Generated | ImageOrigin::Designed => false,
    };
    let ok = if is_back { e.apply_backs } else { by_origin };
    ok.then_some(*e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imaging::corners::tests::card;
    use crate::model::Adjustments;

    fn spec(bleed: f64) -> RenderSpec {
        RenderSpec {
            blob: "a".repeat(64),
            origin: ImageOrigin::Upload,
            edits: CardEdits::default(),
            edge: None,
            card: CardSize::MTG,
            bleed_mm: bleed,
            bleed_mode: BleedMode::Clamp,
            fill_corners: true,
            target: SpecTarget::Dpi(300.0),
            format: ImageFormat::Jpeg,
            jpeg_quality: 95,
            design: None,
            seal: None,
        }
    }

    #[test]
    fn same_spec_same_key_and_any_change_another() {
        let a = spec(1.0);
        assert_eq!(a.key(), spec(1.0).key());
        assert_eq!(a.key().len(), 64);
        let mut b = spec(1.0);
        b.edits.adjust = Adjustments {
            brightness: 1.0,
            ..Default::default()
        };
        assert_ne!(a.key(), b.key());
        let mut c = spec(1.0);
        c.target = SpecTarget::Dpi(600.0);
        assert_ne!(a.key(), c.key());
    }

    #[test]
    fn untouched_63_88_jpeg_passes_through() {
        let img = card(630, 880, [20, 20, 20, 255], [20, 20, 20, 255]);
        let jpg = encode::jpeg(&img, 90).unwrap();
        let r = render(&jpg, &spec(0.0)).unwrap();
        assert_eq!(r, Rendered::Passthrough { bytes: jpg.clone() });
        // Con sangrado ya no.
        assert!(matches!(
            render(&jpg, &spec(1.0)).unwrap(),
            Rendered::Encoded { .. }
        ));
    }

    #[test]
    fn with_seal_only_the_bottom_strip_changes() {
        let img = card(630, 880, [20, 20, 20, 255], [20, 20, 20, 255]);
        let jpg = encode::jpeg(&img, 95).unwrap();
        let mut s = spec(0.0);
        let without = render_rgba(&jpg, &s).unwrap();
        s.seal = Some(crate::diseno::modelo::DesignLang::Es);
        assert_ne!(s.key(), spec(0.0).key());
        assert!(matches!(
            render(&jpg, &s).unwrap(),
            Rendered::Encoded { .. }
        ));
        let with = render_rgba(&jpg, &s).unwrap();
        let (_, height) = with.dimensions();
        let mut bottom = 0;
        for (x, y, p) in with.enumerate_pixels() {
            if p != without.get_pixel(x, y) {
                assert!(f64::from(y) > f64::from(height) * 0.96, "cambia y={y}");
                bottom += 1;
            }
        }
        assert!(bottom > 100);
    }

    #[test]
    fn scryfall_png_gets_bleed_at_requested_resolution() {
        let img = card(745, 1040, [10, 10, 10, 255], [0, 0, 0, 0]);
        let png = encode::png(&img).unwrap();
        let r = render(&png, &spec(1.0)).unwrap();
        let Rendered::Encoded { width, height, .. } = r else {
            panic!()
        };
        // 300 PPP: 744×1039 + 12 px por lado.
        assert_eq!((width, height), (744 + 24, 1039 + 24));
    }

    #[test]
    fn darkening_depends_on_origin_and_face() {
        let mut e = EdgeDarkening {
            enabled: true,
            ..Default::default()
        };
        assert!(edge_for(&e, ImageOrigin::ScryfallPng, false).is_some());
        assert!(edge_for(&e, ImageOrigin::Designed, false).is_none());
        assert!(edge_for(&e, ImageOrigin::Designed, true).is_none());
        assert!(edge_for(&e, ImageOrigin::Upload, false).is_none());
        assert!(edge_for(&e, ImageOrigin::ScryfallPng, true).is_none());
        e.apply_backs = true;
        assert!(edge_for(&e, ImageOrigin::Upload, true).is_some());
        e.enabled = false;
        assert!(edge_for(&e, ImageOrigin::ScryfallPng, false).is_none());
    }
}
