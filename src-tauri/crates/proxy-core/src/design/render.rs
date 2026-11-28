//! **El render de una carta diseñada.** De un `DisenoEfectivo` a una imagen
//! RGBA, siempre igual para la misma entrada.
//!
//! Orden: fondo negro → ilustración (con su encuadre) → capas del pack que
//! tocan → textos (título, coste, cinta, tipo, reglas, fuerza/resistencia) →
//! emblema → pie. Para imprimir, la carta sale opaca y con esquinas
//! cuadradas (el corte las redondea y el sangrado repite el borde); en
//! pantalla, con las esquinas del pack.

use std::collections::BTreeMap;
use std::sync::Arc;

use fast_image_resize::images::{Image, ImageRef};
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::RgbaImage;
use resvg::usvg;
use tiny_skia::{FillRule, FilterQuality, Mask, PathBuilder, Pixmap, PixmapPaint, Rect, Transform};

use super::bodies::{self, Content, LaidContent};
use super::draft::{effective_name, effective_rules, original_name_of};
use super::effective::EffectiveDesign;
use super::fonts::Fonts;
use super::layout_engine::Body;
use super::model::{
    CardData, DesignLang, DesignStyle, DesignWarning, FrameColor, OnOffAuto, OriginalName, Palette,
    RulesBox,
};
use super::pack::{
    fill_template, rgba, DefaultBox, Facts, FontDef, FrameSlot, Layer, LayerBlend, Pack,
    PaletteDef, SlotAlign, StyleDef,
};
use super::paint::{paint_block, TextPaint};
use super::structure;
use super::symbols::{sequence, Symbols};
use super::text::{
    self, fitted_line, fitted_line_with_base, Paragraph, TextAlign, TextStyle, Typesetter,
};
use super::{Color, DesignError, MM_PER_PT};

pub use super::compose::{render, render_overlay, OverlayLayer};

/// Las imágenes del almacén (arte, emblemas), ya decodificadas. El núcleo no
/// lee disco: se las da quien llama.
pub trait ImageSource {
    fn image(&self, blob: &str) -> Option<Arc<RgbaImage>>;
}

/// Sin imágenes (tests, vista sin arte).
pub struct NoImages;

impl ImageSource for NoImages {
    fn image(&self, _: &str) -> Option<Arc<RgbaImage>> {
        None
    }
}

/// Lo compartido entre renders.
pub struct Resources<'a> {
    pub pack: &'a Pack,
    pub symbols: &'a Symbols,
    pub images: &'a dyn ImageSource,
}

/// Lo que cada hilo necesita para maquetar (las letras y su caché).
pub struct Engine {
    pub fonts: Fonts,
    pub(super) m: Typesetter,
}

impl Engine {
    /// Con las letras de la casa (Spectral y Montserrat) y la de emoji.
    pub fn factory_default() -> Result<Engine, DesignError> {
        let mut fonts = Fonts::empty();
        for f in FACTORY_FONTS {
            fonts.load(f.to_vec())?;
        }
        fonts.load_emoji(EMOJI_FONT.to_vec())?;
        // Las de la casa tienen el latín de todos los idiomas de la app y el
        // cirílico ruso y ucraniano.
        fonts.set_fallbacks(&["Spectral", "Montserrat"]);
        Ok(Engine {
            fonts,
            m: Typesetter::create(),
        })
    }
}

const FACTORY_FONTS: &[&[u8]] = &[
    include_bytes!("../../assets/fuentes/Spectral-Regular.ttf"),
    include_bytes!("../../assets/fuentes/Spectral-Italic.ttf"),
    include_bytes!("../../assets/fuentes/Spectral-SemiBold.ttf"),
    include_bytes!("../../assets/fuentes/Spectral-Bold.ttf"),
    include_bytes!("../../assets/fuentes/Montserrat-Variable.ttf"),
];

/// Noto Color Emoji (COLRv1), para los emoji de cualquier texto: el fichero
/// `2D/fonts/Noto-COLRv1.ttf` de `googlefonts/noto-emoji`, commit
/// `e20cbc2bbec1926686be9f9bee7d1d2cfa1fea0e`, 5.038.236 bytes, SHA-256
/// `b8e25ea68db82f9e4d0aee921f4420be2be39887bd5c893a2ad98710531f9d0c`.
/// Licencia OFL 1.1; ver `Noto-COLRv1-LICENSE.txt`.
pub(crate) const EMOJI_FONT: &[u8] = include_bytes!("../../assets/fuentes/Noto-COLRv1.ttf");

/// Para qué es el render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderTarget {
    /// Vista previa: esquinas redondeadas transparentes.
    Screen,
    /// PDF y PNG: opaca y con esquinas cuadradas.
    Print,
}

pub struct Render {
    pub image: RgbaImage,
    pub warnings: Vec<DesignWarning>,
}

// ── Colores ────────────────────────────────────────────────────────────────

pub(super) fn hex(c: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn mix(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), 255]
}

pub(super) fn luminance(c: [u8; 4]) -> f32 {
    (0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32) / 255.0
}

/// Una paleta resuelta a colores.
#[derive(Debug, Clone, Copy)]
struct Tones {
    light: [u8; 4],
    mid: [u8; 4],
    dark: [u8; 4],
    tint: [u8; 4],
    text_box: [u8; 4],
    ink: [u8; 4],
}

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

impl Tones {
    fn of(p: &PaletteDef) -> Tones {
        let c = |s: &str| rgba(s).unwrap_or(BLACK);
        Tones {
            light: c(&p.light),
            mid: c(&p.mid),
            dark: c(&p.dark),
            tint: c(&p.tint),
            text_box: c(&p.text_box),
            ink: c(&p.ink),
        }
    }
    /// Una paleta a partir de un solo color.
    fn from_color(m: [u8; 4]) -> Tones {
        Tones {
            light: mix(m, WHITE, 0.45),
            mid: m,
            dark: mix(m, BLACK, 0.5),
            tint: mix(m, BLACK, 0.82),
            text_box: mix(m, WHITE, 0.86),
            ink: [21, 21, 21, 255],
        }
    }
    fn mix_tones(a: &Tones, b: &Tones) -> Tones {
        Tones {
            light: mix(a.light, b.light, 0.5),
            mid: mix(a.mid, b.mid, 0.5),
            dark: mix(a.dark, b.dark, 0.5),
            tint: mix(a.tint, b.tint, 0.5),
            text_box: mix(a.text_box, b.text_box, 0.5),
            ink: mix(a.ink, b.ink, 0.5),
        }
    }
}

fn palette_key(p: Palette) -> &'static str {
    match p {
        Palette::W => "W",
        Palette::U => "U",
        Palette::B => "B",
        Palette::R => "R",
        Palette::G => "G",
        Palette::Gold => "gold",
        Palette::Artifact => "artifact",
        Palette::Land => "land",
        Palette::Colorless => "colorless",
    }
}

fn palette(pack: &Pack, p: Palette) -> Tones {
    pack.def
        .palettes
        .get(palette_key(p))
        .map(Tones::of)
        .unwrap_or_else(|| Tones::from_color([128, 128, 128, 255]))
}

fn from_letter(c: &str) -> Option<Palette> {
    Some(match c {
        "W" => Palette::W,
        "U" => Palette::U,
        "B" => Palette::B,
        "R" => Palette::R,
        "G" => Palette::G,
        _ => return None,
    })
}

/// El color del marco que toca, antes de resolverlo a colores.
#[derive(Debug, Clone, Copy, PartialEq)]
enum FrameChoice {
    One(Palette),
    Two(Palette, Palette),
    Custom([u8; 4]),
}

/// El color del marco: con `Auto`, un color el suyo, dos un degradado y tres
/// o más oro; sin color, artefacto, tierra o incoloro (§3.7 del plan).
fn frame_colors(e: &EffectiveDesign, face: usize, pack: &Pack) -> (Tones, Option<Tones>) {
    match frame_choice(e, face) {
        FrameChoice::One(p) => (palette(pack, p), None),
        FrameChoice::Two(a, b) => (palette(pack, a), Some(palette(pack, b))),
        FrameChoice::Custom(c) => (Tones::from_color(c), None),
    }
}

/// ¿El marco del estilo es una imagen por paleta (`{color}` en una capa PNG,
/// como los Original)? Entonces sus piezas dibujadas (la cinta del nombre
/// original, la corona…) siguen a la imagen y no al degradado automático.
fn is_image_frame(style: &StyleDef) -> bool {
    style
        .layers
        .iter()
        .any(|c| c.png.as_deref().is_some_and(|p| p.contains("{color}")))
}

/// Como `colores_marco`, sabiendo si el marco es de imagen: ahí una carta de
/// dos colores en automático va en oro (`clave_marco`), y las piezas SVG
/// también, para que todo vaya a juego.
fn frame_colors_for(
    e: &EffectiveDesign,
    face: usize,
    pack: &Pack,
    image_frame: bool,
) -> (Tones, Option<Tones>) {
    if image_frame && is_auto_two_color(e, face) {
        return (palette(pack, Palette::Gold), None);
    }
    frame_colors(e, face, pack)
}

/// La paleta de los marcos de imagen (`{color}` de las capas PNG). Las
/// cartas de dos colores van en oro, como las multicolor de verdad.
pub(super) fn frame_key(e: &EffectiveDesign, face: usize) -> &'static str {
    if let FrameColor::Gradient { a, .. } = &e.frame.color {
        return palette_key(*a);
    }
    match frame_choice(e, face) {
        FrameChoice::One(p) => palette_key(p),
        FrameChoice::Two(..) => "gold",
        // Se tiñe el marco neutro (`marco_png`).
        FrameChoice::Custom(_) => "colorless",
    }
}

/// Lo que piden a los marcos de imagen un degradado o un color propio
/// elegidos a mano: la segunda paleta (se funde de izquierda a derecha) o el
/// color con que se tiñe el marco neutro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum FrameExtra {
    Unchanged,
    Gradient(&'static str),
    Tint([u8; 4]),
}

pub(super) fn frame_extra(e: &EffectiveDesign) -> FrameExtra {
    match &e.frame.color {
        FrameColor::Gradient { b, .. } => FrameExtra::Gradient(palette_key(*b)),
        FrameColor::Custom { hex } => FrameExtra::Tint(rgba(hex).unwrap_or([128, 128, 128, 255])),
        _ => FrameExtra::Unchanged,
    }
}

/// ¿Una carta de dos colores con el color del marco en automático?
pub(super) fn is_auto_two_color(e: &EffectiveDesign, face: usize) -> bool {
    matches!(e.frame.color, FrameColor::Auto)
        && matches!(frame_choice(e, face), FrameChoice::Two(..))
}

fn frame_choice(e: &EffectiveDesign, face: usize) -> FrameChoice {
    match &e.frame.color {
        FrameColor::Palette { palette } => FrameChoice::One(*palette),
        FrameColor::Gradient { a, b } => FrameChoice::Two(*a, *b),
        FrameColor::Custom { hex } => {
            FrameChoice::Custom(rgba(hex).unwrap_or([128, 128, 128, 255]))
        }
        FrameColor::Auto => {
            let card = &e.design.card;
            let f = card.faces.get(face);
            let card_type = f.map(|f| f.type_line.en.as_str()).unwrap_or("");
            let mut colors: Vec<Palette> = f
                .map(|f| f.colors.as_slice())
                .filter(|c| !c.is_empty())
                .unwrap_or(&card.colors)
                .iter()
                .filter_map(|c| from_letter(c))
                .collect();
            if colors.is_empty() && card_type.contains("Land") {
                colors = card
                    .color_identity
                    .iter()
                    .filter_map(|c| from_letter(c))
                    .collect();
                if colors.is_empty() {
                    return FrameChoice::One(Palette::Land);
                }
            }
            match colors.as_slice() {
                [] if card_type.contains("Artifact") => FrameChoice::One(Palette::Artifact),
                [] => FrameChoice::One(Palette::Colorless),
                [c] => FrameChoice::One(*c),
                [a, b] => FrameChoice::Two(*a, *b),
                _ => FrameChoice::One(Palette::Gold),
            }
        }
    }
}

/// Los degradados que usan las capas (`{{defs}}`).
fn defs(a: &Tones, b: Option<&Tones>, blend: &Tones) -> String {
    let frame = match b {
        None => format!(
            r##"<linearGradient id="marco" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{}"/><stop offset="0.45" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient>
<linearGradient id="brillo" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity="0.10"/><stop offset="0.5" stop-color="#ffffff" stop-opacity="0"/><stop offset="1" stop-color="#000000" stop-opacity="0.10"/></linearGradient>"##,
            hex(a.light),
            hex(a.mid),
            hex(a.dark)
        ),
        Some(b) => format!(
            r##"<linearGradient id="marco" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="{}"/><stop offset="0.35" stop-color="{}"/><stop offset="0.65" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient>
<linearGradient id="brillo" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity="0.45"/><stop offset="0.45" stop-color="#ffffff" stop-opacity="0"/><stop offset="1" stop-color="#000000" stop-opacity="0.40"/></linearGradient>"##,
            hex(a.mid),
            hex(a.mid),
            hex(b.mid),
            hex(b.mid)
        ),
    };
    let m = blend;
    format!(
        r##"{frame}
<linearGradient id="panel" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{oscuro}"/><stop offset="1" stop-color="{tinte}"/></linearGradient>
<linearGradient id="panelfr" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{claro}"/><stop offset="1" stop-color="{medio}"/></linearGradient>
<linearGradient id="crema" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{caja}"/><stop offset="1" stop-color="{caja2}"/></linearGradient>
<linearGradient id="lateral" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity="0.30"/><stop offset="0.3" stop-color="#ffffff" stop-opacity="0"/><stop offset="0.55" stop-color="#ffffff" stop-opacity="0.22"/><stop offset="1" stop-color="#000000" stop-opacity="0.28"/></linearGradient>
<linearGradient id="vetas" x1="0" y1="0" x2="1" y2="0.6"><stop offset="0" stop-color="#ffffff" stop-opacity="0"/><stop offset="0.12" stop-color="#ffffff" stop-opacity="0.16"/><stop offset="0.2" stop-color="#ffffff" stop-opacity="0"/><stop offset="0.42" stop-color="#000000" stop-opacity="0.12"/><stop offset="0.5" stop-color="#ffffff" stop-opacity="0"/><stop offset="0.7" stop-color="#ffffff" stop-opacity="0.14"/><stop offset="0.8" stop-color="#ffffff" stop-opacity="0"/><stop offset="0.93" stop-color="#000000" stop-opacity="0.12"/></linearGradient>
<linearGradient id="bisel" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="0.5" stop-color="#bdbdbd"/><stop offset="1" stop-color="#f0f0f0"/></linearGradient>
<linearGradient id="barra" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5a5a5a"/><stop offset="0.5" stop-color="#2a2a2a"/><stop offset="1" stop-color="#3c3c3c"/></linearGradient>"##,
        oscuro = hex(m.dark),
        tinte = hex(m.tint),
        claro = hex(m.light),
        medio = hex(m.mid),
        caja = hex(m.text_box),
        caja2 = hex(mix(m.text_box, m.dark, 0.12)),
    )
}

/// Las variables de ejemplo para comprobar que las capas se entienden.
pub fn sample_vars() -> BTreeMap<String, String> {
    let t = Tones::from_color([200, 150, 60, 255]);
    let mut v = BTreeMap::new();
    v.insert("defs".into(), defs(&t, Some(&t), &t));
    for (k, val) in [
        ("claro", "#ffffff"),
        ("medio", "#888888"),
        ("oscuro", "#333333"),
        ("tinte", "#222222"),
        ("fondoCaja", "#222222"),
        ("opacidadCaja", "0.8"),
        ("tintaCaja", "#ffffff"),
        ("yReglas", "60"),
        ("subeCaja", "0"),
        ("extensionArte", "0"),
        ("altoReglas", "23"),
        ("yTipo", "54"),
        ("yTipo04", "54.4"),
    ] {
        v.insert(k.into(), val.into());
    }
    v
}

// ── Lienzo ─────────────────────────────────────────────────────────────────

/// Un lienzo en píxeles con sus medidas en mm.
pub(super) struct Canvas {
    pub(super) px: Pixmap,
    pub(super) kx: f32,
    pub(super) ky: f32,
    pub(super) w_mm: f32,
    pub(super) h_mm: f32,
}

impl Canvas {
    pub(super) fn create(w_mm: f32, h_mm: f32, width: u32, height: u32) -> Option<Canvas> {
        Some(Canvas {
            px: Pixmap::new(width.max(1), height.max(1))?,
            kx: width.max(1) as f32 / w_mm,
            ky: height.max(1) as f32 / h_mm,
            w_mm,
            h_mm,
        })
    }

    pub(super) fn x(&self, mm: f32) -> f32 {
        mm * self.kx
    }
    pub(super) fn y(&self, mm: f32) -> f32 {
        mm * self.ky
    }

    /// Pinta un SVG que cubre el lienzo entero (su `viewBox` son los mm).
    pub(super) fn svg(&mut self, svg: &str) -> Result<(), String> {
        let tree =
            usvg::Tree::from_str(svg, &usvg::Options::default()).map_err(|e| e.to_string())?;
        let t = tree.size();
        resvg::render(
            &tree,
            Transform::from_scale(
                self.kx * self.w_mm / t.width(),
                self.ky * self.h_mm / t.height(),
            ),
            &mut self.px.as_mut(),
        );
        Ok(())
    }
}

fn premultiply(rgba: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(rgba.len());
    for p in rgba.as_chunks::<4>().0 {
        let a = p[3] as u16;
        v.extend_from_slice(&[
            ((p[0] as u16 * a + 127) / 255) as u8,
            ((p[1] as u16 * a + 127) / 255) as u8,
            ((p[2] as u16 * a + 127) / 255) as u8,
            p[3],
        ]);
    }
    v
}

pub(super) fn to_pixmap(img: &RgbaImage) -> Option<Pixmap> {
    Pixmap::from_vec(
        premultiply(img.as_raw()),
        tiny_skia::IntSize::from_wh(img.width(), img.height())?,
    )
}

/// Reescala pixel art: al ampliar, vecino más cercano (cada píxel se
/// repite); al reducir, la media del área (filtro caja).
pub(super) fn rescale_pixel(img: &RgbaImage, w: u32, h: u32) -> Option<RgbaImage> {
    let src = ImageRef::new(img.width(), img.height(), img.as_raw(), PixelType::U8x4).ok()?;
    let mut dst = Image::new(w.max(1), h.max(1), PixelType::U8x4);
    let enlarge = w >= img.width() && h >= img.height();
    let alg = if enlarge {
        ResizeAlg::Nearest
    } else {
        ResizeAlg::Convolution(FilterType::Box)
    };
    let op = ResizeOptions::new().resize_alg(alg).use_alpha(true);
    Resizer::new().resize(&src, &mut dst, &op).ok()?;
    RgbaImage::from_raw(w.max(1), h.max(1), dst.into_vec())
}

/// La pintura de una capa según su mezcla y su opacidad.
pub(super) fn blend_paint(blend: LayerBlend, opacity: f32) -> PixmapPaint {
    PixmapPaint {
        opacity: opacity.clamp(0.0, 1.0),
        blend_mode: match blend {
            LayerBlend::Normal => tiny_skia::BlendMode::SourceOver,
            LayerBlend::Darken => tiny_skia::BlendMode::Darken,
            LayerBlend::Multiply => tiny_skia::BlendMode::Multiply,
        },
        ..PixmapPaint::default()
    }
}

/// Reescala con Lanczos3 (la calidad de `imaging::frame`).
fn rescale(
    img: &RgbaImage,
    w: u32,
    h: u32,
    crop: Option<(f64, f64, f64, f64)>,
) -> Option<RgbaImage> {
    let src = ImageRef::new(img.width(), img.height(), img.as_raw(), PixelType::U8x4).ok()?;
    let mut dst = Image::new(w.max(1), h.max(1), PixelType::U8x4);
    let mut op = ResizeOptions::new()
        .resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3))
        .use_alpha(true);
    if let Some((l, t, cw, ch)) = crop {
        op = op.crop(l, t, cw, ch);
    }
    Resizer::new().resize(&src, &mut dst, &op).ok()?;
    RgbaImage::from_raw(w.max(1), h.max(1), dst.into_vec())
}

/// La imagen con su lado más largo en `lado` px como mucho (sin deformar);
/// si ya cabe, tal cual. Es la ilustración que mueve la vista previa.
pub fn shrunk(img: &RgbaImage, side: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let k = side as f64 / w.max(h).max(1) as f64;
    if k >= 1.0 {
        return img.clone();
    }
    let (nw, nh) = (
        ((w as f64 * k).round() as u32).max(1),
        ((h as f64 * k).round() as u32).max(1),
    );
    rescale(img, nw, nh, None).unwrap_or_else(|| img.clone())
}

/// La ilustración cubriendo su hueco, con zoom, desplazamiento y giro.
///
/// `extra` (mm): cuánto sigue por debajo del hueco (la extensión del
/// difuminado), con el mismo encuadre: lo que haya de la imagen debajo de lo
/// que se ve y, si se acaba, su última fila estirada (ahí ya está casi negro).
pub(super) fn paint_art(
    l: &mut Canvas,
    img: &RgbaImage,
    slot: (f32, f32, f32, f32),
    f: &super::model::ArtFraming,
    extra: f32,
) {
    let (x, y, w, h) = (l.x(slot.0), l.y(slot.1), l.x(slot.2), l.y(slot.3));
    let (tw, th) = (w.round().max(1.0) as u32, h.round().max(1.0) as u32);
    let te = l.y(extra.max(0.0)).round() as u32;
    let zoom = f.zoom.max(MIN_ZOOM);
    let rotated = f.rotation.rem_euclid(360.0).abs() > 0.01;
    let piece = if !rotated && zoom >= 1.0 {
        // Sin giro y cubriendo: recorte exacto + Lanczos en un paso.
        exact_crop(img, tw, th, te, zoom, f.offset_x, f.offset_y)
    } else {
        free_art(img, tw, th, te, zoom, f)
    };
    if let Some(p) = piece.as_ref().and_then(to_pixmap) {
        l.px.draw_pixmap(
            x.round() as i32,
            y.round() as i32,
            p.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
}

/// El zoom más pequeño de la ilustración: por debajo de 1 cabe entera en
/// su hueco (lo que sobra, la misma ilustración desenfocada).
pub const MIN_ZOOM: f64 = 0.1;

/// La ilustración cubriendo el hueco (`tw`×`th` px, y `te` px más por debajo
/// con la extensión del difuminado), sin giro y con zoom de 1 o más.
fn exact_crop(
    img: &RgbaImage,
    tw: u32,
    th: u32,
    te: u32,
    zoom: f64,
    offset_x: f64,
    offset_y: f64,
) -> Option<RgbaImage> {
    let (iw, ih) = (img.width() as f64, img.height() as f64);
    let cover = (tw as f64 / iw).max(th as f64 / ih) * zoom;
    let (cw, ch) = (tw as f64 / cover, th as f64 / cover);
    let (hx, hy) = ((iw - cw) / 2.0, (ih - ch) / 2.0);
    let l0 = hx + offset_x.clamp(-1.0, 1.0) * hx;
    let t0 = hy + offset_y.clamp(-1.0, 1.0) * hy;
    // Lo de debajo, en el mismo paso (sin costura): lo que quede.
    let below = (te as f64 / cover).min((ih - t0 - ch).max(0.0));
    let th_below = (below * cover).round() as u32;
    let below = if th_below == 0 { 0.0 } else { below };
    rescale(img, tw, th + th_below, Some((l0, t0, cw, ch + below)))
        .map(|p| stretch_bottom(p, th + te))
}

/// La ilustración girada o más pequeña que su hueco: escalada entera y
/// colocada con su centro. El desplazamiento recorre lo que sobra (si la
/// imagen es más grande) o lo que falta (si es más pequeña), igual que la
/// cuenta de la pantalla (`encuadre.ts`). Si no cubre el hueco, lo que falta
/// sale de sus bordes alargados y desenfocados (con fondo blanco, blanco).
fn free_art(
    img: &RgbaImage,
    tw: u32,
    th: u32,
    te: u32,
    zoom: f64,
    f: &super::model::ArtFraming,
) -> Option<RgbaImage> {
    let (iw, ih) = (img.width() as f64, img.height() as f64);
    let rotated = f.rotation.rem_euclid(360.0).abs() > 0.01;
    let a = f.rotation.to_radians();
    let (c, s) = (a.cos().abs(), a.sin().abs());
    let (wf, hf) = (tw as f64, th as f64);
    let cover = ((wf * c + hf * s) / iw).max((wf * s + hf * c) / ih) * zoom;
    let (rw, rh) = (
        (iw * cover).round().max(1.0) as u32,
        (ih * cover).round().max(1.0) as u32,
    );
    let scaled = rescale(img, rw, rh, None)?;
    let pm = to_pixmap(&scaled)?;
    let mut out = Pixmap::new(tw, th + te)?;
    let (bw, bh) = (rw as f64 * c + rh as f64 * s, rw as f64 * s + rh as f64 * c);
    let dx = f.offset_x.clamp(-1.0, 1.0) * (bw - wf) / 2.0;
    let dy = f.offset_y.clamp(-1.0, 1.0) * (bh - hf) / 2.0;
    if zoom < 1.0 {
        let corner = (
            (wf / 2.0 - dx - rw as f64 / 2.0).round() as i64,
            (hf / 2.0 - dy - rh as f64 / 2.0).round() as i64,
        );
        let background = blur(&stretched_edges(&scaled, corner, tw, th + te));
        if let Some(background) = background.as_ref().and_then(to_pixmap) {
            out.draw_pixmap(
                0,
                0,
                background.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
    }
    let t = if rotated {
        Transform::from_translate((wf / 2.0 - dx) as f32, (hf / 2.0 - dy) as f32)
            .pre_rotate(f.rotation as f32)
            .pre_translate(-(rw as f32) / 2.0, -(rh as f32) / 2.0)
    } else {
        // Sin giro, a píxel entero: nítida.
        Transform::from_translate(
            (wf / 2.0 - dx - rw as f64 / 2.0).round() as f32,
            (hf / 2.0 - dy - rh as f64 / 2.0).round() as f32,
        )
    };
    out.draw_pixmap(
        0,
        0,
        pm.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bicubic,
            ..PixmapPaint::default()
        },
        t,
        None,
    );
    Some(from_pixmap(&out))
}

/// Un lienzo de `w`×`h` con `img` en `esquina` y, fuera de ella, el píxel de
/// su borde más cercano (los bordes alargados).
fn stretched_edges(img: &RgbaImage, corner: (i64, i64), w: u32, h: u32) -> RgbaImage {
    let (iw, ih) = (i64::from(img.width()), i64::from(img.height()));
    RgbaImage::from_fn(w, h, |x, y| {
        let sx = (i64::from(x) - corner.0).clamp(0, iw - 1);
        let sy = (i64::from(y) - corner.1).clamp(0, ih - 1);
        *img.get_pixel(sx as u32, sy as u32)
    })
}

/// El color medio del borde de una imagen (un anillo del 3 % de su lado): el
/// fondo de la ilustración en la vista en directo cuando no cubre su hueco.
pub fn edge_color(img: &RgbaImage) -> [u8; 3] {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return [0, 0, 0];
    }
    let ring = (w.min(h) / 33).max(1);
    let (mut sum, mut n) = ([0u64; 3], 0u64);
    for (x, y, p) in img.enumerate_pixels() {
        if x < ring || y < ring || x >= w - ring || y >= h - ring {
            for (s, v) in sum.iter_mut().zip(p.0) {
                *s += u64::from(v);
            }
            n += 1;
        }
    }
    sum.map(|s| (s / n.max(1)) as u8)
}

/// Muy desenfocada (reducida mucho y vuelta a su tamaño): el fondo de una
/// ilustración que no cubre su hueco.
fn blur(img: &RgbaImage) -> Option<RgbaImage> {
    let (w, h) = img.dimensions();
    let k = 24;
    let small = rescale(img, (w / k).max(1), (h / k).max(1), None)?;
    let small = image::imageops::blur(&small, 1.5);
    rescale(&small, w, h, None)
}

/// La imagen alargada hasta `alto` px repitiendo su última fila, suavizada
/// en horizontal (repetida tal cual, salen rayas).
fn stretch_bottom(img: RgbaImage, height: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if h >= height || h == 0 || w == 0 {
        return img;
    }
    let radius = (w / 40).max(1) as i64;
    let row: Vec<image::Rgba<u8>> = (0..w as i64)
        .map(|x| {
            let (a, b) = ((x - radius).max(0), (x + radius).min(w as i64 - 1));
            let mut sum = [0u32; 4];
            for xx in a..=b {
                let p = img.get_pixel(xx as u32, h - 1);
                for (s, v) in sum.iter_mut().zip(p.0) {
                    *s += u32::from(v);
                }
            }
            let n = (b - a + 1) as u32;
            image::Rgba(sum.map(|s| (s / n) as u8))
        })
        .collect();
    let mut out = RgbaImage::new(w, height);
    image::imageops::replace(&mut out, &img, 0, 0);
    for y in h..height {
        for (x, p) in row.iter().enumerate() {
            out.put_pixel(x as u32, y, *p);
        }
    }
    out
}

/// Lo oscuro del difuminado en cada punto (de 0, arriba, a 1): muy suave al
/// empezar y al acabar (smootherstep), que no se note dónde empieza ni dónde
/// la imagen se pierde.
fn fade_curve(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Cuánto antes del final del hueco de la ilustración llega el difuminado a
/// negro del todo (mm).
const FADE_CUSHION_MM: f32 = 1.5;

/// Funde con negro los `mm` de abajo del hueco de la ilustración. Es un
/// degradado encima (no transparencia), así sale igual en la capa de la
/// vista en directo, donde la ilustración va por debajo.
fn fade_bottom(l: &mut Canvas, slot: (f32, f32, f32, f32), mm: f32) {
    let height = mm.min(slot.3);
    if height <= 0.0 {
        return;
    }
    // Negro del todo un poco antes del final del hueco: el marco suele tapar
    // el filo de abajo del arte, y la imagen tiene que haberse perdido antes
    // de llegar ahí (si no, se corta en seco contra él).
    let cushion = FADE_CUSHION_MM.min(height * 0.25);
    let background = slot.1 + slot.3;
    let (x, w) = (l.x(slot.0), l.x(slot.2));
    let (y0, black_y, y1) = (
        l.y(background - height),
        l.y(background - cushion),
        l.y(background),
    );
    let black =
        |a: f32| tiny_skia::Color::from_rgba(0.0, 0.0, 0.0, a).unwrap_or(tiny_skia::Color::BLACK);
    let stops = (0..=12)
        .map(|i| {
            let t = i as f32 / 12.0;
            let a = fade_curve(t);
            tiny_skia::GradientStop::new(t, black(a))
        })
        .collect();
    let (Some(shadow), Some(rect)) = (
        tiny_skia::LinearGradient::new(
            tiny_skia::Point::from_xy(0.0, y0),
            tiny_skia::Point::from_xy(0.0, black_y),
            stops,
            tiny_skia::SpreadMode::Pad,
            Transform::identity(),
        ),
        tiny_skia::Rect::from_xywh(x, y0, w, y1 - y0),
    ) else {
        return;
    };
    let solid_paint = tiny_skia::Paint {
        shader: shadow,
        anti_alias: false,
        ..Default::default()
    };
    l.px.fill_rect(rect, &solid_paint, Transform::identity(), None);
}

/// La ilustración (o lo que haya) y lo de dentro de la ventana, otra vez,
/// en las zonas `repintar` de la ventana: dentro de la ventana con el radio
/// pedido, la ilustración; fuera, negro. En la capa de la vista en directo
/// (`capa`), lo de dentro se deja transparente (la ilustración va debajo).
type PaintedArt = (
    Option<(Arc<RgbaImage>, super::model::ArtFraming)>,
    (f32, f32, f32, f32),
);

fn repaint_window(
    l: &mut Canvas,
    v: &super::pack::ArtWindow,
    radius: f32,
    art: Option<&PaintedArt>,
    layer: bool,
) {
    let (w, h) = (l.px.width(), l.px.height());
    let r = radius.clamp(0.0, v.w.min(v.h) / 2.0);
    let (Some(mut areas), Some(mut inside)) = (Mask::new(w, h), Mask::new(w, h)) else {
        return;
    };
    // Las zonas enteras, también junto a la barra del tipo cuando la caja que
    // crece la baja hasta ellas: la curva de la imagen sigue ahí y saldría
    // como una cuña negra. Por eso la barra del tipo va en las capas de
    // después de `repintarTras`, y sus extremos quedan encima.
    for z in &v.repaint {
        if let Some(rc) = Rect::from_xywh(l.x(z[0]), l.y(z[1]), l.x(z[2]), l.y(z[3])) {
            areas.fill_path(
                &PathBuilder::from_rect(rc),
                FillRule::Winding,
                false,
                Transform::identity(),
            );
        }
    }
    let (x0, y0, x1, y1) = (l.x(v.x), l.y(v.y), l.x(v.x + v.w), l.y(v.y + v.h));
    let Some(window) = rounded_path(x0, y0, x1, y1, l.x(r), v.bottom_only) else {
        return;
    };
    inside.fill_path(&window, FillRule::Winding, true, Transform::identity());
    // Dentro y fuera de la ventana, solo en las zonas.
    let mut outside = areas.clone();
    for ((d, f), z) in inside
        .data_mut()
        .iter_mut()
        .zip(outside.data_mut().iter_mut())
        .zip(areas.data())
    {
        let (vd, vz) = (u16::from(*d), u16::from(*z));
        *f = (vz * (255 - vd) / 255) as u8;
        *d = (vz * vd / 255) as u8;
    }
    let Some(all) = Rect::from_xywh(0.0, 0.0, w as f32, h as f32) else {
        return;
    };
    let mut black = tiny_skia::Paint::default();
    black.set_color(tiny_skia::Color::BLACK);
    l.px.fill_rect(all, &black, Transform::identity(), Some(&outside));
    if layer {
        let eraser = tiny_skia::Paint {
            blend_mode: tiny_skia::BlendMode::Clear,
            ..Default::default()
        };
        l.px.fill_rect(all, &eraser, Transform::identity(), Some(&inside));
        return;
    }
    let Some((img, slot)) = art else {
        return;
    };
    let Some(mut other) = Canvas::create(l.w_mm, l.h_mm, w, h) else {
        return;
    };
    match img {
        Some((i, f)) => paint_art(&mut other, i, *slot, f, 0.0),
        None => no_art(&mut other, *slot),
    }
    l.px.draw_pixmap(
        0,
        0,
        other.px.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        Some(&inside),
    );
}

/// Un rectángulo (px) con las esquinas redondeadas (o solo las de abajo).
fn rounded_path(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    r: f32,
    bottom_only: bool,
) -> Option<tiny_skia::Path> {
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    let ra = if bottom_only { 0.0 } else { r };
    let ka = if bottom_only { 0.0 } else { k };
    pb.move_to(x0 + ra, y0);
    pb.line_to(x1 - ra, y0);
    pb.cubic_to(x1 - ra + ka, y0, x1, y0 + ra - ka, x1, y0 + ra);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x0 + r, y1);
    pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
    pb.line_to(x0, y0 + ra);
    pb.cubic_to(x0, y0 + ra - ka, x0 + ra - ka, y0, x0 + ra, y0);
    pb.close();
    pb.finish()
}

/// Negro fuera de la ventana de la ilustración, con sus esquinas redondeadas.
pub(super) fn window_svg(w_mm: f32, h_mm: f32, v: &super::pack::ArtWindow, radius: f32) -> String {
    let r = radius.clamp(0.0, v.w.min(v.h) / 2.0);
    let (x0, y0, x1, y1) = (v.x, v.y, v.x + v.w, v.y + v.h);
    let arc = |x: f32, y: f32| {
        if r > 0.0 {
            format!("A{r},{r} 0 0 1 {x},{y}")
        } else {
            format!("L{x},{y}")
        }
    };
    let window = if v.bottom_only {
        format!(
            "M{x0},{y0} H{x1} V{} {} H{} {} Z",
            y1 - r,
            arc(x1 - r, y1),
            x0 + r,
            arc(x0, y1 - r)
        )
    } else {
        format!(
            "M{} {y0} H{} {} V{} {} H{} {} V{} {} Z",
            x0 + r,
            x1 - r,
            arc(x1, y0 + r),
            y1 - r,
            arc(x1 - r, y1),
            x0 + r,
            arc(x0, y1 - r),
            y0 + r,
            arc(x0 + r, y0)
        )
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w_mm} {h_mm}" width="{w_mm}" height="{h_mm}"><path fill-rule="evenodd" fill="#000" d="M-1,-1 H{} V{} H-1 Z {window}"/></svg>"##,
        w_mm + 1.0,
        h_mm + 1.0
    )
}

/// Sin ilustración: un degradado oscuro neutro (borradores).
pub(super) fn no_art(l: &mut Canvas, slot: (f32, f32, f32, f32)) {
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}" width="{}" height="{}"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#3a3f47"/><stop offset="1" stop-color="#15181c"/></linearGradient></defs><rect x="{}" y="{}" width="{}" height="{}" fill="url(#g)"/></svg>"##,
        l.w_mm, l.h_mm, l.w_mm, l.h_mm, slot.0, slot.1, slot.2, slot.3
    );
    let _ = l.svg(&svg);
}

/// Una imagen encajada sin deformar en el hueco, centrada.
fn paint_image(l: &mut Canvas, img: &RgbaImage, slot: (f32, f32, f32, f32)) {
    let (w, h) = (l.x(slot.2), l.y(slot.3));
    let scale = (w / img.width() as f32).min(h / img.height() as f32);
    let (rw, rh) = (
        (img.width() as f32 * scale).round().max(1.0) as u32,
        (img.height() as f32 * scale).round().max(1.0) as u32,
    );
    if let Some(p) = rescale(img, rw, rh, None).as_ref().and_then(to_pixmap) {
        l.px.draw_pixmap(
            (l.x(slot.0) + (w - rw as f32) / 2.0).round() as i32,
            (l.y(slot.1) + (h - rh as f32) / 2.0).round() as i32,
            p.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
}

/// Los PNG de los packs, decodificados y reescalados al pedirlos y guardados
/// un rato: al arrastrar el arte se repinta la carta muchas veces seguidas
/// con el mismo marco. Se guardan por la huella del pack, así que un pack
/// cambiado no reutiliza lo viejo.
pub(super) mod png_images {
    use std::sync::{Arc, LazyLock, Mutex};

    use image::RgbaImage;

    use super::{rescale, rescale_pixel};
    use crate::design::pack::{Pack, Scaling};

    /// Lo que se guarda como mucho (bytes RGBA) de cada tipo.
    const MAX_ORIGINALS: usize = 160 << 20;
    const MAX_SIZED: usize = 160 << 20;

    type ImageList = Vec<(String, Arc<RgbaImage>)>;
    static ORIGINALS: LazyLock<Mutex<ImageList>> = LazyLock::new(|| Mutex::new(Vec::new()));
    static SIZED: LazyLock<Mutex<ImageList>> = LazyLock::new(|| Mutex::new(Vec::new()));

    fn byte_size(i: &RgbaImage) -> usize {
        i.as_raw().len()
    }

    /// Busca y sube al principio (lo más usado se queda).
    fn find(list: &Mutex<ImageList>, key: &str) -> Option<Arc<RgbaImage>> {
        let mut l = list.lock().ok()?;
        let i = l.iter().position(|(k, _)| k == key)?;
        let e = l.remove(i);
        let img = e.1.clone();
        l.insert(0, e);
        Some(img)
    }

    fn store(list: &Mutex<ImageList>, key: String, img: Arc<RgbaImage>, max: usize) {
        let Ok(mut l) = list.lock() else {
            return;
        };
        l.insert(0, (key, img));
        let mut total = 0;
        let mut cut = l.len();
        for (i, (_, im)) in l.iter().enumerate() {
            total += byte_size(im);
            // Siempre se queda al menos la recién guardada.
            if total > max && i > 0 {
                cut = i;
                break;
            }
        }
        l.truncate(cut);
    }

    /// El PNG `ruta` del pack, decodificado.
    pub fn original(pack: &Pack, path: &str) -> Option<Arc<RgbaImage>> {
        let key = format!("{}/{path}", pack.fingerprint);
        if let Some(i) = find(&ORIGINALS, &key) {
            return Some(i);
        }
        let bytes = pack.images.get(path)?;
        let img = Arc::new(image::load_from_memory(bytes).ok()?.to_rgba8());
        store(&ORIGINALS, key, img.clone(), MAX_ORIGINALS);
        Some(img)
    }

    /// El PNG a `w`×`h` píxeles.
    pub fn sized(
        pack: &Pack,
        path: &str,
        w: u32,
        h: u32,
        scaling: Scaling,
    ) -> Option<Arc<RgbaImage>> {
        let key = format!("{}/{path}@{w}x{h}/{scaling:?}", pack.fingerprint);
        if let Some(i) = find(&SIZED, &key) {
            return Some(i);
        }
        let o = original(pack, path)?;
        let img = if o.width() == w && o.height() == h {
            o
        } else if scaling == Scaling::Pixel {
            Arc::new(rescale_pixel(&o, w, h)?)
        } else {
            Arc::new(rescale(&o, w, h, None)?)
        };
        store(&SIZED, key, img.clone(), MAX_SIZED);
        Some(img)
    }

    /// Como `a_medida`, con solo un trozo del PNG (`recorte`: `[x, y, ancho,
    /// alto]` en fracciones de la imagen) y, con `mascara`, recortado por la
    /// transparencia de ese otro PNG (el mismo trozo, a la misma medida).
    pub fn fragment(
        pack: &Pack,
        path: &str,
        crop: Option<[f32; 4]>,
        mask: Option<&str>,
        w: u32,
        h: u32,
        scaling: Scaling,
    ) -> Option<Arc<RgbaImage>> {
        if crop.is_none() && mask.is_none() {
            return sized(pack, path, w, h, scaling);
        }
        let key = format!(
            "{}/{path}[{crop:?}|{mask:?}]@{w}x{h}/{scaling:?}",
            pack.fingerprint
        );
        if let Some(i) = find(&SIZED, &key) {
            return Some(i);
        }
        let at_size = |r: &str| -> Option<RgbaImage> {
            let o = original(pack, r)?;
            let (ow, oh) = (o.width() as f64, o.height() as f64);
            let [x, y, rw, rh] = crop
                .unwrap_or([0.0, 0.0, 1.0, 1.0])
                .map(|v| f64::from(v.clamp(0.0, 1.0)));
            let (l, t) = (x * ow, y * oh);
            let (cw, ch) = ((rw * ow).min(ow - l), (rh * oh).min(oh - t));
            if cw <= 0.0 || ch <= 0.0 {
                return None;
            }
            if scaling == Scaling::Pixel {
                let (x0, y0) = (l.floor() as u32, t.floor() as u32);
                let fragment = image::imageops::crop_imm(
                    o.as_ref(),
                    x0,
                    y0,
                    ((l + cw).ceil() as u32).saturating_sub(x0).max(1),
                    ((t + ch).ceil() as u32).saturating_sub(y0).max(1),
                )
                .to_image();
                rescale_pixel(&fragment, w, h)
            } else {
                rescale(&o, w, h, Some((l, t, cw, ch)))
            }
        };
        let mut img = at_size(path)?;
        if let Some(m) = mask {
            let m = at_size(m)?;
            for (p, q) in img.pixels_mut().zip(m.pixels()) {
                p.0[3] = ((u16::from(p.0[3]) * u16::from(q.0[3]) + 127) / 255) as u8;
            }
        }
        let img = Arc::new(img);
        store(&SIZED, key, img.clone(), MAX_SIZED);
        Some(img)
    }
}

/// Qué parte de un PNG de capa se pinta: un trozo (`[x, y, ancho, alto]` en
/// fracciones de la imagen; sin él, entera) y la máscara que la recorta.
#[derive(Debug, Clone, Copy, Default)]
struct Fragment<'a> {
    crop: Option<[f32; 4]>,
    mask: Option<&'a str>,
}

/// La segunda imagen de un marco en degradado: transparente a la izquierda y
/// entera a la derecha, con el paso entre el 35 % y el 65 % del ancho de la
/// carta (como el degradado de los marcos SVG). `x0`: dónde empieza la imagen
/// en el lienzo (px); `k`: px por mm.
fn fade_in_to_the_right(img: &mut RgbaImage, x0: f32, k: f32) {
    let (a, b) = (63.0 * 0.35 * k, 63.0 * 0.65 * k);
    for (x, _, p) in img.enumerate_pixels_mut() {
        let t = ((x0 + x as f32 - a) / (b - a)).clamp(0.0, 1.0);
        p.0[3] = (f32::from(p.0[3]) * t).round() as u8;
    }
}

/// Tiñe una imagen de un color conservando sus luces y sombras (fusión
/// «superponer» de la luminosidad con el color): la textura del marco neutro
/// queda del color pedido.
fn tint_image(img: &mut RgbaImage, color: [u8; 4]) {
    let c = color.map(|v| f32::from(v) / 255.0);
    for p in img.pixels_mut() {
        let [r, g, b, _] = p.0.map(|v| f32::from(v) / 255.0);
        let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        for (channel, ci) in p.0.iter_mut().zip(c).take(3) {
            let v = if l < 0.5 {
                2.0 * l * ci
            } else {
                1.0 - 2.0 * (1.0 - l) * (1.0 - ci)
            };
            *channel = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
}

/// Hasta dónde baja la letra de las reglas antes de que la caja que crece pase
/// de su altura cómoda (`altoComodo`).
const COMFORT_FONT_SCALE: f32 = 0.75;

/// Un pixmap (premultiplicado) a imagen RGBA.
pub(super) fn from_pixmap(p: &Pixmap) -> RgbaImage {
    let mut img = RgbaImage::new(p.width(), p.height());
    for (d, s) in img.pixels_mut().zip(p.pixels()) {
        let c = s.demultiply();
        *d = image::Rgba([c.red(), c.green(), c.blue(), c.alpha()]);
    }
    img
}

// ── Contexto de una carta ──────────────────────────────────────────────────

pub(super) struct DrawnCard<'a> {
    pub(super) l: Canvas,
    pub(super) engine: &'a mut Engine,
    pub(super) rec: &'a Resources<'a>,
    pub(super) style: StyleDef,
    pub(super) vars: BTreeMap<String, String>,
    pub(super) nums: BTreeMap<&'static str, f32>,
    pub(super) warnings: Vec<DesignWarning>,
    pub(super) missing: Vec<String>,
    /// La paleta de las capas PNG (`W`, `gold`…).
    pub(super) color_key: &'static str,
    /// Degradado o color propio de los marcos de imagen.
    pub(super) frame_extra: FrameExtra,
    /// El tinte de la caja de reglas que pide el diseño (color y opacidad),
    /// para las capas `cajaReglas`; `None` con la caja automática.
    pub(super) requested_box_tint: Option<([u8; 4], f32)>,
    /// Los colores de la carta en orden WUBRG (`{color1}`/`{color2}`).
    pub(super) colors: Vec<String>,
    /// Lo que se sabe de la carta para las condiciones de las capas.
    pub(super) facts: Facts,
    /// Estrechado mínimo del título y el tipo (1 = ninguno).
    pub(super) base_squeeze: f32,
    /// Grosores pedidos por la colección.
    pub(super) weights: super::effective::Weights,
    /// Ajustes finos de posición (los huecos de texto se mueven con ellos).
    pub(super) fine_tuning: super::model::FineTuning,
    title_font: Option<String>,
    rules_font: Option<String>,
    /// La carta usa otro pack que su colección (`DisenoEfectivo::otro_pack`).
    other_pack: bool,
}

/// Si la letra de un papel en un pack es suya y no la de la casa (Spectral en
/// los textos, Montserrat en el pie; las del pack de la casa y de los marcos
/// «Original»).
fn has_own_font(role: &str, family: &str) -> bool {
    let house_font = if role == "pie" {
        "Montserrat"
    } else {
        "Spectral"
    };
    family != house_font
}

/// Un hueco ya evaluado (mm).
#[derive(Debug, Clone, Copy)]
pub(super) struct MmRect {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
}

impl DrawnCard<'_> {
    pub(super) fn slot(&self, name: &str) -> Option<(FrameSlot, MmRect)> {
        let h = self.style.slots.get(name)?.clone();
        let ev = |v: &super::pack::NumExpr| v.evaluate(&self.nums).unwrap_or(0.0);
        let r = &self.fine_tuning;
        // Los ajustes finos bajan (o suben) cada texto; las reglas se mueven
        // al pintarlas, no aquí (su hueco también mide la caja).
        let dy = match name {
            "titulo" => r.title,
            "coste" => r.cost,
            "tipo" => r.type_line,
            "emblema" => r.emblem,
            "fr" => r.pt,
            "pie" => r.footer,
            _ => 0.0,
        } as f32;
        let c = MmRect {
            x: ev(&h.x),
            y: ev(&h.y) + dy,
            w: ev(&h.w),
            h: ev(&h.h),
        };
        (c.w > 0.0 && c.h > 0.0).then_some((h, c))
    }

    pub(super) fn color(&self, h: &FrameSlot) -> Color {
        let c = h.color.as_deref().unwrap_or("#000000");
        let c = fill_template(c, &self.vars);
        rgba(&c).unwrap_or(BLACK)
    }

    /// La letra de un papel: la del pack, o la que pida la colección si está.
    fn font(&mut self, role: &str) -> FontDef {
        let base = self
            .rec
            .pack
            .def
            .fonts
            .get(role)
            .cloned()
            .unwrap_or(FontDef {
                family: "Spectral".into(),
                weight: 400.0,
                cap_height: 0.66,
            });
        // Lo que pide la colección es para su pack: con otro que trae sus
        // propias letras (no las de la casa), mandan las del pack.
        let from_collection = !(self.other_pack && has_own_font(role, &base.family));
        let requested = match role {
            "titulo" | "tipo" | "fr" => self.title_font.clone(),
            "reglas" | "cinta" => self.rules_font.clone(),
            _ => None,
        }
        .filter(|_| from_collection);
        // El grosor pedido por la colección pisa al del pack.
        let weight = match role {
            "titulo" => self.weights.title,
            "tipo" => self.weights.card_type,
            "reglas" => self.weights.rules,
            _ => None,
        }
        .filter(|_| from_collection);
        let mut l = self.font_without_weight(base, requested);
        if let Some(p) = weight {
            l.weight = p as f32;
        }
        l
    }

    fn font_without_weight(&mut self, base: FontDef, requested: Option<String>) -> FontDef {
        match requested {
            Some(f) if self.engine.fonts.has(&f) => FontDef {
                family: f,
                // La proporción de la importada no se conoce: la de la casa.
                ..base
            },
            Some(f) => {
                let warning = DesignWarning::FontNotFound { family: f };
                if !self.warnings.contains(&warning) {
                    self.warnings.push(warning);
                }
                base
            }
            None => base,
        }
    }

    /// Lo que se agranda o achica el texto de un papel (ajustes finos).
    pub(super) fn text_scale(&self, role: &str) -> f32 {
        let r = &self.fine_tuning;
        let v = match role {
            "titulo" | "cinta" => r.title_size,
            "coste" => r.cost_size,
            "tipo" => r.type_size,
            "reglas" => r.rules_size,
            "fr" => r.pt_size,
            "pie" => r.footer_size,
            _ => None,
        };
        v.unwrap_or(1.0) as f32
    }

    fn slot_text_style(&mut self, h: &FrameSlot) -> (TextStyle, f32) {
        let role = h.role.as_deref().unwrap_or("reglas");
        let font = self.font(role);
        let size = self.l.x(h.cap_height.unwrap_or(1.78)) / font.cap_height.max(0.3)
            * self.text_scale(role);
        (
            TextStyle {
                family: font.family,
                weight: font.weight,
                size,
                line_spacing: 1.06
                    * if role == "reglas" {
                        self.fine_tuning.rules_line_spacing.unwrap_or(1.0) as f32
                    } else {
                        1.0
                    },
                color: self.color(h),
                align: match h.align {
                    SlotAlign::Start => TextAlign::Start,
                    SlotAlign::Center => TextAlign::Center,
                    SlotAlign::End => TextAlign::End,
                },
                small_caps: h.small_caps,
                // Los colores de las reglas, si el pack los trae.
                highlight: self
                    .rec
                    .pack
                    .def
                    .text_colors
                    .as_ref()
                    .filter(|_| role == "reglas")
                    .and_then(|c| c.highlight.as_deref())
                    .and_then(rgba),
                ability: self
                    .rec
                    .pack
                    .def
                    .text_colors
                    .as_ref()
                    .filter(|_| role == "reglas")
                    .and_then(|c| c.ability.as_deref())
                    .and_then(rgba),
            },
            font.cap_height,
        )
    }

    /// Un trozo de SVG en mm del lienzo, con los degradados de la carta.
    pub(super) fn draw_shape(&mut self, body: &str) {
        let defs = self.vars.get("defs").cloned().unwrap_or_default();
        let (w, h) = (self.l.w_mm, self.l.h_mm);
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}"><defs>{defs}</defs>{body}</svg>"#
        );
        let _ = self.l.svg(&svg);
    }

    /// Un texto corto centrado en `(cx, cy)` mm, estrechado si no cabe.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn centered_text(
        &mut self,
        text: &str,
        role: &str,
        cap_mm: f32,
        color: Color,
        cx: f32,
        cy: f32,
        max_width: f32,
    ) {
        let font = self.font(role);
        let e = TextStyle {
            family: font.family,
            weight: font.weight,
            size: self.l.x(cap_mm) / font.cap_height.max(0.3) * self.text_scale(role),
            line_spacing: 1.06,
            color,
            align: TextAlign::Start,
            small_caps: false,
            highlight: None,
            ability: None,
        };
        let p = text::with_symbols(text);
        let (b, f, _) = fitted_line(
            &mut self.engine.m,
            &mut self.engine.fonts,
            &p,
            &e,
            self.l.x(max_width),
            0.6,
        );
        let w = b.width * f;
        let x0 = self.l.x(cx) - w / 2.0;
        let y0 = self.l.y(cy) - b.base + e.size * font.cap_height / 2.0;
        self.missing.extend(paint_block(
            &mut self.l.px.as_mut(),
            &b,
            x0,
            y0,
            TextPaint {
                x_scale: f,
                color: None,
            },
            self.rec.symbols,
        ));
    }

    /// Símbolos de un coste en fila, centrados en `(cx, cy)` mm.
    pub(super) fn symbols_in_row(
        &mut self,
        cost: &str,
        cx: f32,
        cy: f32,
        side: f32,
        max_width: f32,
    ) {
        let s = sequence(cost);
        if s.is_empty() {
            return;
        }
        let n = s.len() as f32;
        let side = side.min(max_width / (n * 1.05));
        let total = n * side + (n - 1.0) * side * 0.05;
        let mut x = cx - total / 2.0;
        for sym in s {
            let (sx, sy, sl) = (self.l.x(x), self.l.y(cy - side / 2.0), self.l.x(side));
            if !self
                .rec
                .symbols
                .paint(&sym, &mut self.l.px.as_mut(), sx, sy, sl)
            {
                self.missing.push(sym);
            }
            x += side * 1.05;
        }
    }

    /// Una línea centrada en vertical en su hueco, estrechada si no cabe.
    pub(super) fn line(&mut self, name: &str, p: &Paragraph, max_width: Option<f32>, squeeze: f32) {
        let Some((h, c)) = self.slot(name) else {
            return;
        };
        let upper;
        let p = if h.uppercase {
            upper = text::uppercased(p);
            &upper
        } else {
            p
        };
        let (e, cap) = self.slot_text_style(&h);
        let width = max_width.unwrap_or(c.w).min(c.w);
        // El estrechado mínimo de la colección, solo en el título y el tipo.
        let base = if matches!(name, "titulo" | "tipo") {
            self.base_squeeze
        } else {
            1.0
        };
        let (b, f, shrunk) = fitted_line_with_base(
            &mut self.engine.m,
            &mut self.engine.fonts,
            p,
            &e,
            self.l.x(width),
            squeeze,
            base,
        );
        if shrunk {
            self.warnings
                .push(DesignWarning::TitleShrunk { slot: name.into() });
        }
        let w = b.width * f;
        let x0 = match h.align {
            SlotAlign::Start => self.l.x(c.x),
            SlotAlign::Center => self.l.x(c.x) + (self.l.x(c.w) - w) / 2.0,
            SlotAlign::End => self.l.x(c.x + c.w) - w,
        };
        let cy = self.l.y(c.y + c.h / 2.0);
        let y0 = cy - b.base + e.size * cap / 2.0;
        if h.shadow {
            let d = (e.size * 0.05).max(1.0);
            self.missing.extend(paint_block(
                &mut self.l.px.as_mut(),
                &b,
                x0 + d,
                y0 + d,
                TextPaint {
                    x_scale: f,
                    color: Some([0, 0, 0, 170]),
                },
                self.rec.symbols,
            ));
        }
        self.missing.extend(paint_block(
            &mut self.l.px.as_mut(),
            &b,
            x0,
            y0,
            TextPaint {
                x_scale: f,
                color: None,
            },
            self.rec.symbols,
        ));
    }

    /// El coste, alineado a la derecha del hueco `coste`. Devuelve dónde
    /// empieza (mm), para que el título no lo pise.
    fn cost(&mut self, cost: &str) -> Option<f32> {
        let (h, c) = self.slot("coste")?;
        let symbols = sequence(cost);
        if symbols.is_empty() {
            return None;
        }
        // Con símbolos propios del pack (las fichas de Balatro): sin la sombra
        // de debajo y con la separación del pack.
        let own_ones = self.rec.pack.symbols.is_some();
        // Los símbolos más pequeños (ajustes finos) siguen pegados a la derecha
        // y centrados en la altura del hueco.
        let side = c.h * self.text_scale("coste");
        let slot = side * self.rec.pack.def.cost_spacing.unwrap_or(0.05);
        let n = symbols.len() as f32;
        let total = n * side + (n - 1.0) * slot;
        // A la derecha del hueco, o centrado si lo pide.
        let mut x = if h.align == SlotAlign::Center {
            c.x + (c.w - total) / 2.0
        } else {
            c.x + c.w - total
        };
        let x0 = x;
        let cy = c.y + c.h / 2.0;
        for s in symbols {
            let (px, py, r) = (
                self.l.x(x + side / 2.0 - side * 0.05),
                self.l.y(cy + side * 0.08),
                self.l.x(side / 2.0),
            );
            if !own_ones {
                super::symbols::circle(&mut self.l.px.as_mut(), px, py, r, [0, 0, 0, 200]);
            }
            let (sx, sy, sl) = (self.l.x(x), self.l.y(cy - side / 2.0), self.l.x(side));
            if !self
                .rec
                .symbols
                .paint(&s, &mut self.l.px.as_mut(), sx, sy, sl)
            {
                self.missing.push(s);
            }
            x += side + slot;
        }
        Some(x0)
    }

    fn image(&mut self, name: &str, blob: &str) {
        let Some((_, c)) = self.slot(name) else {
            return;
        };
        if let Some(img) = self.rec.images.image(blob) {
            paint_image(&mut self.l, &img, (c.x, c.y, c.w, c.h));
        }
    }

    pub(super) fn symbol(&mut self, name: &str, code: &str) {
        let Some((_, c)) = self.slot(name) else {
            return;
        };
        let side = c.w.min(c.h);
        let (x, y, l) = (
            self.l.x(c.x + (c.w - side) / 2.0),
            self.l.y(c.y + (c.h - side) / 2.0),
            self.l.x(side),
        );
        if !self
            .rec
            .symbols
            .paint(code, &mut self.l.px.as_mut(), x, y, l)
        {
            self.missing.push(code.into());
        }
    }

    fn paint_layers(&mut self, layers: &[Layer], facts: &Facts) {
        for layer in layers {
            if !layer.when.holds(facts) {
                continue;
            }
            if layer.rules_box_tint {
                self.box_tint(layer);
                continue;
            }
            if layer.png.is_some() {
                self.png_layer(layer);
                continue;
            }
            let Some(svg) =
                self.rec.pack.files.get(&layer.svg).or_else(|| {
                    Pack::shared_factory_default().and_then(|p| p.files.get(&layer.svg))
                })
            else {
                continue;
            };
            let s = fill_template(svg, &self.vars);
            let _ = self.l.svg(&s);
        }
    }

    /// Una capa PNG: la imagen del color del marco, estirada a su zona (o a
    /// la carta entera).
    pub(super) fn png_layer(&mut self, layer: &Layer) {
        let pack = self.rec.pack;
        let Some(path) = layer.png_for(&pack.def, self.color_key, &self.colors) else {
            return;
        };
        // Una variable que esta carta no tiene (caja fija): no va.
        let from = match layer.from.as_ref().map(|d| d.evaluate(&self.nums)) {
            Some(Ok(d)) => Some(d),
            Some(Err(_)) => return,
            None => None,
        };
        let z = match (&layer.en, from) {
            (Some(z), _) => match z.evaluate(&self.nums) {
                Ok(z) => z,
                Err(_) => return,
            },
            // El trozo, en su mismo sitio de la carta.
            (None, Some(d)) => d,
            (None, None) => super::pack::Area {
                x: 0.0,
                y: 0.0,
                w: self.l.w_mm,
                h: self.l.h_mm,
            },
        };
        let fragment = Fragment {
            crop: from.map(|d| {
                let (w, h) = (self.l.w_mm, self.l.h_mm);
                [d.x / w, d.y / h, d.w / w, d.h / h]
            }),
            mask: layer.mask.as_deref(),
        };
        let scaling = layer.scaling.unwrap_or(pack.def.scaling);
        if let Some([top, bottom]) = layer.slices {
            self.png_sliced(
                &path,
                z,
                top,
                bottom,
                scaling,
                layer.blend.unwrap_or_default(),
                layer.opacity.unwrap_or(1.0),
            );
            return;
        }
        let blend = layer.blend.unwrap_or_default();
        let opacity = layer.opacity.unwrap_or(1.0);
        // Solo las capas que cambian con el color del marco.
        let is_color_layer = layer.png.as_deref().is_some_and(|p| p.contains("{color}"));
        match self.frame_extra {
            FrameExtra::Gradient(b) if is_color_layer => {
                self.png_fragment(&path, fragment, z, scaling, blend, opacity);
                if let Some(path_b) = layer.png_for(&pack.def, b, &self.colors) {
                    self.png_mapped(
                        &path_b,
                        fragment,
                        z,
                        scaling,
                        blend,
                        opacity,
                        fade_in_to_the_right,
                    );
                }
            }
            FrameExtra::Tint(color) if is_color_layer => {
                self.png_mapped(&path, fragment, z, scaling, blend, opacity, |img, _, _| {
                    tint_image(img, color)
                });
            }
            _ => self.png_fragment(&path, fragment, z, scaling, blend, opacity),
        }
    }

    /// El tinte de la caja de reglas en la zona de la capa, si se pide.
    fn box_tint(&mut self, layer: &Layer) {
        let (Some((color, opacity)), Some(z)) = (self.requested_box_tint, &layer.en) else {
            return;
        };
        let Ok(z) = z.evaluate(&self.nums) else {
            return;
        };
        self.draw_shape(&format!(
            r##"<rect x="{}" y="{}" width="{}" height="{}" fill="{}" fill-opacity="{opacity}"/>"##,
            z.x,
            z.y,
            z.w,
            z.h,
            hex(color)
        ));
    }

    /// Como `png_trozo`, pasando antes la imagen (ya a su medida) por `f`
    /// con dónde empieza (px del lienzo) y los px por mm.
    #[allow(clippy::too_many_arguments)]
    fn png_mapped(
        &mut self,
        path: &str,
        fragment: Fragment<'_>,
        z: super::pack::Area,
        scaling: super::pack::Scaling,
        blend: LayerBlend,
        opacity: f32,
        f: impl Fn(&mut RgbaImage, f32, f32),
    ) {
        let (x, y) = (self.l.x(z.x).round(), self.l.y(z.y).round());
        let tw = (self.l.x(z.x + z.w).round() - x).max(1.0) as u32;
        let th = (self.l.y(z.y + z.h).round() - y).max(1.0) as u32;
        let Some(img) = png_images::fragment(
            self.rec.pack,
            path,
            fragment.crop,
            fragment.mask,
            tw,
            th,
            scaling,
        ) else {
            return;
        };
        let mut img = (*img).clone();
        f(&mut img, x, self.l.kx);
        if let Some(p) = to_pixmap(&img) {
            self.l.px.draw_pixmap(
                x as i32,
                y as i32,
                p.as_ref(),
                &blend_paint(blend, opacity),
                Transform::identity(),
                None,
            );
        }
    }

    /// Un PNG del pack en la zona `z` estirado solo por el medio: `arriba` y
    /// `abajo` mm (a la escala de su ancho) se pintan tal cual.
    #[allow(clippy::too_many_arguments)]
    fn png_sliced(
        &mut self,
        path: &str,
        z: super::pack::Area,
        top: f32,
        bottom: f32,
        scaling: super::pack::Scaling,
        blend: LayerBlend,
        opacity: f32,
    ) {
        let Some(o) = png_images::original(self.rec.pack, path) else {
            return;
        };
        if z.w <= 0.0 || o.width() == 0 {
            return;
        }
        // Píxeles del PNG por mm (los de la imagen son cuadrados).
        let k = o.width() as f32 / z.w;
        let a_src = ((top * k).round() as u32).min(o.height());
        let b_src = ((bottom * k).round() as u32).min(o.height() - a_src);
        let m_src = o.height() - a_src - b_src;
        let x = self.l.x(z.x).round();
        let tw = (self.l.x(z.x + z.w).round() - x).max(1.0) as u32;
        let y0 = self.l.y(z.y).round();
        let y3 = self.l.y(z.y + z.h).round();
        let y1 = self.l.y(z.y + top).round().min(y3);
        let y2 = self.l.y(z.y + z.h - bottom).round().max(y1);
        for (sy, sh, dy, dh) in [
            (0, a_src, y0, y1 - y0),
            (a_src, m_src, y1, y2 - y1),
            (a_src + m_src, b_src, y2, y3 - y2),
        ] {
            if sh == 0 || dh < 1.0 {
                continue;
            }
            let fragment = image::imageops::crop_imm(o.as_ref(), 0, sy, o.width(), sh).to_image();
            let img = if scaling == super::pack::Scaling::Pixel {
                rescale_pixel(&fragment, tw, dh as u32)
            } else {
                rescale(&fragment, tw, dh as u32, None)
            };
            let Some(p) = img.as_ref().and_then(to_pixmap) else {
                continue;
            };
            self.l.px.draw_pixmap(
                x as i32,
                dy as i32,
                p.as_ref(),
                &blend_paint(blend, opacity),
                Transform::identity(),
                None,
            );
        }
    }

    /// Un PNG del pack estirado a la zona `z` (mm).
    pub(super) fn pack_png(
        &mut self,
        path: &str,
        z: super::pack::Area,
        scaling: super::pack::Scaling,
        blend: LayerBlend,
        opacity: f32,
    ) {
        self.png_fragment(path, Fragment::default(), z, scaling, blend, opacity);
    }

    /// Como `png_del_pack`, con solo un trozo del PNG o recortado por una
    /// máscara (`Trozo`).
    fn png_fragment(
        &mut self,
        path: &str,
        fragment: Fragment<'_>,
        z: super::pack::Area,
        scaling: super::pack::Scaling,
        blend: LayerBlend,
        opacity: f32,
    ) {
        let pack = self.rec.pack;
        let (x, y) = (self.l.x(z.x).round(), self.l.y(z.y).round());
        let tw = (self.l.x(z.x + z.w).round() - x).max(1.0) as u32;
        let th = (self.l.y(z.y + z.h).round() - y).max(1.0) as u32;
        let Some(img) =
            png_images::fragment(pack, path, fragment.crop, fragment.mask, tw, th, scaling)
        else {
            return;
        };
        if let Some(p) = to_pixmap(&img) {
            self.l.px.draw_pixmap(
                x as i32,
                y as i32,
                p.as_ref(),
                &blend_paint(blend, opacity),
                Transform::identity(),
                None,
            );
        }
    }

    /// La caja de la etiqueta de la línea de tipo, si esta carta la lleva.
    pub(super) fn label_rect(&self, card: &CardData, face: usize) -> Option<MmRect> {
        let (h, text_box) = self.slot("etiqueta")?;
        let value = label_value(card, face, h.content.as_deref())?;
        self.rec
            .pack
            .def
            .labels
            .contains_key(&value)
            .then_some(text_box)
    }

    /// La etiqueta de la línea de tipo (la rareza, «Legendaria» o el tipo
    /// de tierra básica): su fondo (un PNG del pack o un color) y su texto en
    /// el idioma del diseño.
    pub(super) fn label(&mut self, card: &CardData, face: usize, lang: DesignLang) {
        let Some((h, text_box)) = self.slot("etiqueta") else {
            return;
        };
        let Some((value, def)) = label_value(card, face, h.content.as_deref())
            .and_then(|v| Some((v.clone(), self.rec.pack.def.labels.get(&v)?.clone())))
        else {
            return;
        };
        let z = super::pack::Area {
            x: text_box.x,
            y: text_box.y,
            w: text_box.w,
            h: text_box.h,
        };
        if def.background.ends_with(".png") {
            let scaling = self.rec.pack.def.scaling;
            self.pack_png(&def.background, z, scaling, LayerBlend::Normal, 1.0);
        } else if let Some(c) = rgba(&def.background) {
            let r = text_box.h * 0.3;
            self.draw_shape(&format!(
                r##"<rect x="{}" y="{}" width="{}" height="{}" rx="{r}" fill="rgb({},{},{})" fill-opacity="{}"/>"##,
                text_box.x,
                text_box.y,
                text_box.w,
                text_box.h,
                c[0],
                c[1],
                c[2],
                c[3] as f32 / 255.0
            ));
        }
        let code = lang.code();
        let text = def
            .text
            .get(code)
            .or_else(|| def.text.get("en"))
            .cloned()
            .unwrap_or(value);
        let color = def
            .color
            .as_deref()
            .and_then(rgba)
            .unwrap_or_else(|| self.color(&h));
        let role = h.role.clone().unwrap_or_else(|| "tipo".into());
        let cap = h.cap_height.unwrap_or(text_box.h * 0.42);
        let (cx, cy) = (text_box.x + text_box.w / 2.0, text_box.y + text_box.h / 2.0);
        // La sombra: el mismo texto, oscuro y un poco abajo a la izquierda.
        if h.shadow {
            let d = cap * 0.14;
            self.centered_text(
                &text,
                &role,
                cap,
                [0, 0, 0, 120],
                cx - d,
                cy + d,
                text_box.w * 0.9,
            );
        }
        self.centered_text(&text, &role, cap, color, cx, cy, text_box.w * 0.9);
    }

    /// El pie: líneas separadas por `\n`, columnas por `\t` (tabuladores del
    /// hueco) y lo que va tras `{>}`, pegado a la derecha. `★` y `✎` van como
    /// iconos.
    fn footer(&mut self, text: &str) {
        let Some((h, c)) = self.slot("pie") else {
            return;
        };
        let (e, cap) = self.slot_text_style(&h);
        let step = h.line_spacing.unwrap_or(1.6)
            * self.fine_tuning.footer_line_spacing.unwrap_or(1.0) as f32;
        // Sin tabuladores, las columnas van seguidas con este hueco entre ellas.
        const COLUMN_GAP: f32 = 1.2;
        let typeset = |engine: &mut Engine, col: &str| {
            let p = text::with_symbols(
                &col.trim()
                    .replace('★', "{ESTRELLA}")
                    .replace('✎', "{PINCEL}"),
            );
            engine.m.typeset(&mut engine.fonts, &p, &e, None)
        };
        for (i, line) in text.split('\n').enumerate() {
            let cy = c.y + (i as f32 + 0.5) * step;
            let y0 = |b: &text::TextBlock, l: &Canvas| l.y(cy) - b.base + e.size * cap / 2.0;
            let (line, right_part) = line.split_once("{>}").unwrap_or((line, ""));
            let columns: Vec<(usize, text::TextBlock)> = line
                .split('\t')
                .enumerate()
                .filter(|(_, col)| !col.trim().is_empty())
                .map(|(j, col)| (j, typeset(self.engine, col)))
                .collect();
            // Seguidas: si no caben, se estrecha la línea entera (hasta la mitad).
            let run_on = h.tabs.is_empty();
            let total: f32 = columns.iter().map(|(_, b)| b.width).sum::<f32>()
                + self.l.x(COLUMN_GAP) * columns.len().saturating_sub(1) as f32;
            // Lo de la derecha, al final del hueco; lo demás llega hasta donde
            // empieza. Si no caben juntas, se estrechan a la vez (la misma
            // escala, nunca una encima de la otra); si ni a la mitad caben, la
            // derecha no va.
            let mut width = c.w;
            let right_part = if right_part.trim().is_empty() {
                None
            } else {
                Some(typeset(self.engine, right_part))
            };
            let right_part = match right_part {
                Some(b) if run_on => {
                    let joined = total + self.l.x(COLUMN_GAP) + b.width;
                    let scale = (self.l.x(c.w) / joined).min(1.0);
                    (scale >= 0.5).then_some((b, scale))
                }
                // Con tabuladores, la derecha comparte sitio con la última
                // columna (la que llega hasta ella): las dos a la vez.
                Some(b) => {
                    let last = columns.last().map(|(j, col)| {
                        let x = column_bounds(&h.tabs, c.x, c.w, &[*j])[0].0;
                        (x, col.width)
                    });
                    let (from, occupied) = last.unwrap_or((c.x, 0.0));
                    let slot = if last.is_some() {
                        self.l.x(COLUMN_GAP)
                    } else {
                        0.0
                    };
                    let joined = occupied + slot + b.width;
                    let scale = (self.l.x(c.x + c.w - from) / joined).min(1.0);
                    (scale >= 0.5).then_some((b, scale))
                }
                None => None,
            };
            if let Some((b, scale)) = right_part {
                let x0 = self.l.x(c.x + c.w) - b.width * scale;
                width = (x0 / self.l.kx - c.x - COLUMN_GAP).max(0.0);
                let y = y0(&b, &self.l);
                self.missing.extend(paint_block(
                    &mut self.l.px.as_mut(),
                    &b,
                    x0,
                    y,
                    TextPaint {
                        x_scale: scale,
                        color: None,
                    },
                    self.rec.symbols,
                ));
            }
            let line_scale = if run_on && total > self.l.x(width) {
                (self.l.x(width) / total).max(0.5)
            } else {
                1.0
            };
            let mut run_x = self.l.x(c.x);
            let indices: Vec<usize> = columns.iter().map(|(j, _)| *j).collect();
            let limits = column_bounds(&h.tabs, c.x, width, &indices);
            for ((_, b), (x, end)) in columns.iter().zip(limits) {
                let (x0, scale) = if run_on {
                    (run_x, line_scale)
                } else {
                    let fits = self.l.x(end - x);
                    let scale = if b.width > fits && fits > 0.0 {
                        (fits / b.width).max(0.5)
                    } else {
                        1.0
                    };
                    (self.l.x(x), scale)
                };
                let y = y0(b, &self.l);
                self.missing.extend(paint_block(
                    &mut self.l.px.as_mut(),
                    b,
                    x0,
                    y,
                    TextPaint {
                        x_scale: scale,
                        color: None,
                    },
                    self.rec.symbols,
                ));
                run_x += (b.width + self.l.x(COLUMN_GAP)) * scale;
            }
        }
    }

    /// El indicador de cara a la izquierda del título (sol/luna de las
    /// transformables, triángulos de las MDFC). Devuelve cuánto ocupa (mm).
    fn indicator_mark(&mut self, ind: FaceIndicator) -> f32 {
        let Some((_, t)) = self.slot("titulo") else {
            return 0.0;
        };
        let side = (t.h * 0.72).min(3.6);
        let (cx, cy) = (t.x + side / 2.0 + 0.1, t.y + t.h / 2.0);
        let r = side / 2.0;
        let body = match ind {
            FaceIndicator::Sun => format!(
                r##"<circle cx="{cx}" cy="{cy}" r="{r}" fill="#f2f2f2" stroke="#000" stroke-opacity="0.6" stroke-width="0.12"/><circle cx="{cx}" cy="{cy}" r="{ri}" fill="#1a1a1a"/>"##,
                ri = r * 0.45
            ),
            FaceIndicator::Moon => format!(
                r##"<circle cx="{cx}" cy="{cy}" r="{r}" fill="#1a1a1a" stroke="#f2f2f2" stroke-width="0.16"/><path d="M{a},{b} A{rl},{rl} 0 1 0 {c},{d} A{rm},{rm} 0 1 1 {a},{b} Z" fill="#f2f2f2"/>"##,
                a = cx + r * 0.1,
                b = cy - r * 0.62,
                c = cx + r * 0.1,
                d = cy + r * 0.62,
                rl = r * 0.62,
                rm = r * 0.5
            ),
            FaceIndicator::Front => format!(
                r##"<circle cx="{cx}" cy="{cy}" r="{r}" fill="#1a1a1a" stroke="#f2f2f2" stroke-width="0.16"/><path d="M{x0},{y1} L{cx},{y0} L{x1},{y1} Z" fill="#f2f2f2"/>"##,
                x0 = cx - r * 0.5,
                x1 = cx + r * 0.5,
                y0 = cy - r * 0.45,
                y1 = cy + r * 0.38
            ),
            FaceIndicator::Back => format!(
                r##"<circle cx="{cx}" cy="{cy}" r="{r}" fill="#1a1a1a" stroke="#f2f2f2" stroke-width="0.16"/><path d="M{x0},{y0} L{x1},{y0} L{cx},{y1} Z" fill="#f2f2f2"/>"##,
                x0 = cx - r * 0.5,
                x1 = cx + r * 0.5,
                y0 = cy - r * 0.38,
                y1 = cy + r * 0.45
            ),
        };
        self.draw_shape(&body);
        side + 0.7
    }
}

fn style_name(s: DesignStyle) -> &'static str {
    match s {
        DesignStyle::Borderless => "borderless",
        DesignStyle::Extended => "extended",
        DesignStyle::Classic => "classic",
        DesignStyle::FullArt => "fullArt",
    }
}

/// El estilo que toca: el del diseño con los cambios del layout que pide la
/// carta (`ficha`) o un layout completo del pack (`saga`, `batalla`…). Si el
/// pack no lo trae, el estilo normal con el aviso.
pub(super) fn style_for(
    rec: &Resources<'_>,
    style: DesignStyle,
    own: Option<&str>,
    layout: Option<&str>,
    facts: Option<&Facts>,
    warnings: &mut Vec<DesignWarning>,
) -> Result<StyleDef, DesignError> {
    // Un estilo propio del pack, si lo tiene; si no, el de serie con aviso.
    let from_pack = own.and_then(|id| match rec.pack.style(id) {
        Ok(e) => Some(e),
        Err(_) => {
            warnings.push(DesignWarning::StyleNotInPack { style: id.into() });
            None
        }
    });
    // Un estilo de serie que el pack no trae: uno propio del pack que lo
    // sustituya (`Pack::propio_para`); si no tiene, el del pack de la casa
    // (sus capas se buscan allí); si tampoco, el despejado del pack.
    let factory = Pack::shared_factory_default();
    let base = match from_pack {
        Some(e) => e,
        None => rec
            .pack
            .style(style_name(style))
            .or_else(|e| {
                // Un pack con estilos propios (Balatro) pinta con uno suyo.
                rec.pack
                    .substitute_for(style_name(style))
                    .and_then(|id| rec.pack.style(id).ok())
                    .ok_or(e)
            })
            .or_else(|e| {
                factory
                    .and_then(|f| f.style(style_name(style)).ok())
                    .ok_or(e)
            })
            .or_else(|_| rec.pack.style("borderless"))
            .map_err(|_| DesignError::Canvas)?,
    };
    // La clase sin layout propio en el pack: la caja alta, como las demás
    // cartas con secciones.
    let layout = match layout {
        Some("clase")
            if !base.layouts.contains_key("clase") && rec.pack.layout("clase").is_none() =>
        {
            Some("alto")
        }
        l => l,
    };
    // Las fichas de un pack sin marco de ficha salen con el estilo del propio
    // pack, tal cual, para que se vean como el resto de cartas del tema (nunca
    // con el marco de la casa), y sin aviso; y como las demás cartas, con lo
    // que elija `layoutSi` (la ficha sin caja del Original).
    let layout = match layout {
        Some("ficha")
            if !base.layouts.contains_key("ficha") && rec.pack.layout("ficha").is_none() =>
        {
            None
        }
        l => l,
    };
    // Sin un layout pedido por la carta (saga, ficha con marco propio…): el
    // de la variante elegida si el estilo tiene uno con su id; si no, el
    // primero de `layoutSi` que cumpla la carta (tierra no básica…).
    let by_card: Option<String> = match (layout, facts) {
        (None, Some(h)) => h
            .variant
            .clone()
            .filter(|v| base.layouts.contains_key(v))
            .or_else(|| {
                base.layout_rules
                    .iter()
                    .find(|r| r.when.holds(h))
                    .map(|r| r.layout.clone())
            }),
        _ => None,
    };
    let layout = layout.or(by_card.as_deref());
    let mut e = base.clone();
    if let Some(l) = layout {
        if let Some(def) = base.layouts.get(l) {
            if let Some(a) = &def.art {
                e.art = a.clone();
            }
            if let Some(c) = &def.text_box {
                e.text_box = Some(c.clone());
            }
            if let Some(c) = &def.layers {
                e.layers = c.clone();
            }
            if let Some(f) = &def.background {
                e.background = f.clone();
            }
            for (k, v) in &def.slots {
                e.slots.insert(k.clone(), v.clone());
            }
        } else if let Some(full) = rec.pack.layout(l) {
            e = full.clone();
        } else if let Some(full) = Pack::shared_factory_default().and_then(|p| p.layout(l)) {
            // Un pack de antes sin este layout: el de la casa (sus capas se
            // buscan también en el pack de la casa).
            e = full.clone();
        } else {
            // La variante alta es opcional: sin ella, la caja normal.
            if l != "alto" {
                warnings.push(DesignWarning::PackWithoutLayout { layout: l.into() });
            }
        }
    }
    Ok(e)
}

/// Qué etiqueta lleva una cara: su rareza (`rare`…), `legendary` si es
/// legendaria o su tipo de tierra básica (`mountain`…), según `contenido`.
pub(super) fn label_value(card: &CardData, face: usize, content: Option<&str>) -> Option<String> {
    let card_type = card
        .faces
        .get(face)
        .or_else(|| card.faces.first())
        .map(|f| f.type_line.en.to_lowercase())
        .unwrap_or_default();
    match content.unwrap_or("rareza") {
        "rareza" => (!card.rarity.is_empty()).then(|| card.rarity.to_lowercase()),
        "supertipo" => {
            (card_type.contains("legendary") || card.is_legendary()).then(|| "legendary".into())
        }
        "subtipoTierra" => ["plains", "island", "swamp", "mountain", "forest", "wastes"]
            .into_iter()
            .find(|t| {
                card_type
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|p| p == *t)
            })
            .map(str::to_string),
        _ => None,
    }
}

/// Los colores de una cara (o de la carta) en orden WUBRG. Una carta sin
/// color (una tierra), los de su identidad: los que produce.
pub(super) fn wubrg_colors(e: &EffectiveDesign, face: usize) -> Vec<String> {
    let card = &e.design.card;
    let own_ones = card
        .faces
        .get(face)
        .map(|f| f.colors.as_slice())
        .filter(|c| !c.is_empty())
        .or_else(|| Some(card.colors.as_slice()).filter(|c| !c.is_empty()))
        .unwrap_or(&card.color_identity);
    ["W", "U", "B", "R", "G"]
        .iter()
        .filter(|w| own_ones.iter().any(|c| c == *w))
        .map(|w| w.to_string())
        .collect()
}

/// Lo que se sabe de una cara para las condiciones del pack (sin lo que
/// depende del marco elegido: corona, cinta y emblema, que pone `pintar_cara`).
pub(super) fn facts_of(e: &EffectiveDesign, face: usize, lang: DesignLang) -> Facts {
    let card = &e.design.card;
    let f = card.faces.get(face).or_else(|| card.faces.first());
    let card_type = f.map(|f| f.type_line.en.to_lowercase()).unwrap_or_default();
    // Lo mismo que llena la caja: las reglas que se pintan y el sabor si se
    // enseña.
    let flavor = e.design.options.show_flavor
        && e.design
            .faces
            .get(face)
            .is_some_and(|f| !f.texts(lang).flavor.trim().is_empty());
    let rules = flavor || !effective_rules(&e.design, face, lang).trim().is_empty();
    Facts {
        rules,
        pt: f.is_some_and(|f| f.power.is_some() && f.toughness.is_some()),
        types: card_type
            .split(|c: char| !c.is_alphanumeric())
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect(),
        basic: card_type.contains("basic"),
        legendary: card_type.contains("legendary") || card.is_legendary(),
        colors: wubrg_colors(e, face).len() as u8,
        symbols: f.map_or(0, |f| sequence(&f.mana_cost).len() as u8),
        variant: e.design.pack_variant.clone(),
        text_box: match e.frame.rules_box {
            RulesBox::Auto => "auto",
            RulesBox::Dark => "dark",
            RulesBox::Light => "light",
            RulesBox::Tint { .. } => "tint",
        }
        .into(),
        ..Facts::default()
    }
}

/// Rellena las fichas del pie.
pub(super) fn footer_text(e: &EffectiveDesign, lang: DesignLang, original: &str) -> String {
    templated_footer(e, lang, original, e.footer.template.get(lang))
}

/// Dónde empieza y hasta dónde puede llegar (mm) cada columna con texto de
/// una línea del pie (`indices`: su número de columna en la plantilla): en su
/// tabulador, hasta donde empieza la siguiente que lleve texto; la última,
/// hasta el final del hueco.
fn column_bounds(tabs: &[f32], x: f32, w: f32, indices: &[usize]) -> Vec<(f32, f32)> {
    let tab = |j: usize| {
        x + if j == 0 {
            0.0
        } else {
            tabs.get(j - 1).copied().unwrap_or(0.0)
        }
    };
    indices
        .iter()
        .enumerate()
        .map(|(i, j)| {
            let end = indices.get(i + 1).map_or(x + w, |k| tab(*k) - 0.4);
            (tab(*j), end)
        })
        .collect()
}

/// El pie con la plantilla del pack (`plantillaPie`) si la colección no ha
/// puesto una propia.
pub(super) fn pack_footer(
    e: &EffectiveDesign,
    lang: DesignLang,
    original: &str,
    pack: &super::pack::PackDef,
) -> String {
    let own = e.footer.template.get(lang);
    let from_pack = pack
        .footer_template
        .get(lang.code())
        .or_else(|| pack.footer_template.get("en"));
    match from_pack {
        Some(t) if own == super::effective::DEFAULT_FOOTER => {
            templated_footer(e, lang, original, t)
        }
        _ => footer_text(e, lang, original),
    }
}

fn templated_footer(
    e: &EffectiveDesign,
    lang: DesignLang,
    original: &str,
    template: &str,
) -> String {
    let p = &e.footer;
    let language = super::engine_texts::footer_code(lang);
    let mut t = template.to_string();
    // Universo, año y créditos: si la plantilla no los pone, van a la derecha
    // de la última línea (como el «™ & ©» de las cartas impresas).
    if !["{credit}", "{universe}", "{year}"]
        .iter()
        .any(|k| template.contains(k))
    {
        let rights = format!("{} {}", p.year.trim(), p.credit.trim());
        let rights = match rights.trim() {
            "" => String::new(),
            d => format!("© {d}"),
        };
        let extra = [p.universe.trim(), rights.as_str()]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        if !extra.is_empty() {
            t = format!("{t}{{>}}{extra}");
        }
    }
    for (k, v) in [
        ("{num}", p.number.as_str()),
        ("{rarity}", p.rarity.as_str()),
        ("{original}", original),
        ("{set}", p.set_code.as_str()),
        ("{lang}", language),
        ("{artist}", p.artist.as_str()),
        ("{credit}", p.credit.as_str()),
        ("{universe}", p.universe.as_str()),
        ("{year}", p.year.as_str()),
        ("{brush}", "{PINCEL}"),
        ("{star}", "{ESTRELLA}"),
    ] {
        t = t.replace(k, v);
    }
    t
}

/// La fuerza/resistencia (o lealtad, o defensa) de una cara.
fn pt_text(f: &super::model::FaceData) -> Option<String> {
    match (&f.power, &f.toughness) {
        (Some(p), Some(t)) => Some(format!("{p}/{t}")),
        _ => f.loyalty.clone().or_else(|| f.defense.clone()),
    }
}

/// El indicador de cara de las cartas de doble cara.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FaceIndicator {
    Sun,
    Moon,
    Front,
    Back,
}

/// Cómo se pinta una cara (o una pieza de una carta compuesta).
pub(super) struct PieceOptions {
    pub(super) face: usize,
    pub(super) body: Body,
    /// Lienzo transparente (piezas que se pegan sobre otra cosa).
    pub(super) transparent: bool,
    pub(super) width_px: u32,
    pub(super) height_px: u32,
    pub(super) indicator: Option<FaceIndicator>,
    /// MDFC: la franja con el tipo y el coste de la otra cara.
    pub(super) other_face: Option<(String, String)>,
    pub(super) no_footer: bool,
    pub(super) no_art: bool,
    /// Aventura: la cara del libro (va dentro de la caja de reglas).
    pub(super) adventure: Option<usize>,
    /// El libro a la derecha (Preparar) en vez de a la izquierda.
    pub(super) book_on_right: bool,
}

impl PieceOptions {
    pub(super) fn of(face: usize, body: Body, width_px: u32, height_px: u32) -> PieceOptions {
        PieceOptions {
            face,
            body,
            transparent: false,
            width_px,
            height_px,
            indicator: None,
            other_face: None,
            no_footer: false,
            no_art: false,
            adventure: None,
            book_on_right: false,
        }
    }
}

/// Una cara pintada.
pub(super) struct Piece {
    pub(super) px: Pixmap,
    pub(super) warnings: Vec<DesignWarning>,
    pub(super) missing: Vec<String>,
    /// El hueco de la ilustración en fracciones del lienzo (x, y, ancho,
    /// alto), si lo tiene.
    pub(super) art: Option<[f32; 4]>,
    /// Cuánto sigue la ilustración por debajo de su hueco (extensión del
    /// difuminado), en fracciones del alto del lienzo.
    pub(super) art_extension: f32,
    /// Cómo se ve girada la ilustración en el hueco (grados, positivo a la
    /// derecha): la mitad de abajo de una Secuela, 90; una partida, -90.
    pub(super) art_rotation: f32,
}

/// Las líneas de la caja de una mazmorra: salas en filas.
fn face_content(
    d: &super::model::CardDesign,
    o: &PieceOptions,
    lang: DesignLang,
    flavor: Vec<Paragraph>,
) -> Content {
    let rules_text = effective_rules(d, o.face, lang);
    if let Some(av) = o.adventure {
        let f = d.card.faces.get(av).cloned().unwrap_or_default();
        return bodies::adventure(
            o.book_on_right,
            &effective_name(d, av, lang),
            &f.mana_cost,
            f.type_line.get(lang),
            &effective_rules(d, av, lang),
            &rules_text,
            flavor,
        );
    }
    let rules_text = if d.card.layout == "planar" {
        with_chaos(&rules_text)
    } else {
        rules_text
    };
    bodies::content_for(o.body, &rules_text, flavor, lang)
}

/// Los planos llevan el símbolo del caos delante de su habilidad de caos.
fn with_chaos(rules: &str) -> String {
    rules
        .lines()
        .map(|l| {
            let chaos = [
                "Whenever chaos ensues",
                "Siempre que lances caos",
                "Siempre que se desate el caos",
            ]
            .iter()
            .any(|p| l.starts_with(p));
            if chaos && !l.starts_with('{') {
                format!("{{CHAOS}} {l}")
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Pinta una cara de una carta diseñada sobre el estilo dado (que ya trae
/// sus huecos, capas y medida).
pub(super) fn paint_face(
    engine: &mut Engine,
    e: &EffectiveDesign,
    lang: DesignLang,
    rec: &Resources<'_>,
    style: StyleDef,
    mut warnings: Vec<DesignWarning>,
    o: &PieceOptions,
) -> Result<Piece, DesignError> {
    let d = &e.design;
    let face = o.face;
    let [w_mm, h_mm] = style.size.unwrap_or([63.0, 88.0]);
    let mut l = Canvas::create(w_mm, h_mm, o.width_px, o.height_px).ok_or(DesignError::Canvas)?;
    if !o.transparent {
        l.px.fill(tiny_skia::Color::BLACK);
    }

    let data = d.card.faces.get(face).cloned().unwrap_or_default();
    let (a, b) = frame_colors_for(e, face, rec.pack, is_image_frame(&style));
    let blend = b.as_ref().map_or(a, |b| Tones::mix_tones(&a, b));

    // La caja de reglas: la del estilo, o la que pida el diseño.
    let box_mode = match &e.frame.rules_box {
        RulesBox::Auto => match style.default_box {
            DefaultBox::Tint => (blend.tint, 0.80),
            DefaultBox::Light => (blend.text_box, 1.0),
        },
        RulesBox::Dark => ([20, 20, 20, 255], 0.85),
        RulesBox::Light => ([242, 236, 220, 255], 0.92),
        // Con opacidad propia (`#rrggbbaa`) manda ella; sin ella, el 80 % de
        // siempre.
        RulesBox::Tint { hex } => match rgba(hex) {
            Some(c) if hex.len() == 9 => ([c[0], c[1], c[2], 255], f32::from(c[3]) / 255.0),
            Some(c) => (c, 0.80),
            None => (blend.tint, 0.80),
        },
    };
    // Más opaca si se pide en los ajustes finos.
    let boost = e.fine_tuning.rules_box_opacity as f32;
    let box_mode = (box_mode.0, box_mode.1 + (1.0 - box_mode.1) * boost);
    let box_ink = if luminance(box_mode.0) * box_mode.1 + (1.0 - box_mode.1) * 0.2 > 0.5 {
        blend.ink
    } else {
        WHITE
    };

    let mut vars = BTreeMap::new();
    vars.insert("defs".to_string(), defs(&a, b.as_ref(), &blend));
    for (k, c) in [
        ("claro", blend.light),
        ("medio", blend.mid),
        ("oscuro", blend.dark),
        ("tinte", blend.tint),
        ("caja", blend.text_box),
        ("fondoCaja", box_mode.0),
        ("tintaCaja", box_ink),
        ("tintaCrema", blend.ink),
        (
            "tintaFr",
            if luminance(blend.mid) > 0.45 {
                blend.ink
            } else {
                WHITE
            },
        ),
    ] {
        vars.insert(k.to_string(), hex(c));
    }
    vars.insert("opacidadCaja".into(), format!("{}", box_mode.1));
    // Para los marcos con la caja en la imagen (Original): cuánto oscurecerla.
    vars.insert("refuerzoCaja".into(), format!("{boost}"));
    // La caja de reglas a medida (ajustes finos): cuánto sube su borde de
    // arriba. Los marcos fijos lo usan en sus huecos y en sus SVG.
    let box_raise = e.fine_tuning.rules_box_height.unwrap_or(0.0) as f32;
    vars.insert("subeCaja".into(), format!("{box_raise}"));
    // Cuánto sigue la ilustración por debajo de su ventana (el negro del
    // marco empieza ese tanto más abajo). Con un difuminado propio, la
    // extensión también es la propia; sin él, las dos del marco.
    let art_extension = match e.fine_tuning.art_fade {
        Some(_) => e.fine_tuning.art_fade_extension.unwrap_or(0.0) as f32,
        None => e
            .fine_tuning
            .art_fade_extension
            .map_or(style.extension_difuminado, |v| v as f32),
    };
    vars.insert("extensionArte".into(), format!("{art_extension}"));

    let mut c = DrawnCard {
        l,
        engine,
        rec,
        style,
        vars,
        nums: BTreeMap::from([("subeCaja", box_raise), ("extensionArte", art_extension)]),
        warnings: Vec::new(),
        missing: Vec::new(),
        color_key: frame_key(e, face),
        frame_extra: frame_extra(e),
        requested_box_tint: (!matches!(e.frame.rules_box, RulesBox::Auto)).then_some(box_mode),
        colors: wubrg_colors(e, face),
        facts: facts_of(e, face, lang),
        base_squeeze: e.squeeze_base as f32,
        weights: e.weights,
        fine_tuning: e.fine_tuning,
        title_font: e.font_title.clone(),
        rules_font: e.font_rules.clone(),
        other_pack: e.other_pack,
    };
    c.warnings.append(&mut warnings);
    // Con un tinte pedido sobre la caja pintada en la imagen, el texto de las
    // reglas toma el color que se lee sobre él.
    if c.requested_box_tint.is_some() && c.style.layers.iter().any(|k| k.rules_box_tint) {
        if let Some(h) = c.style.slots.get_mut("reglas") {
            h.color = Some(hex(box_ink));
        }
    }

    // ── Reglas: maquetar primero, porque la caja que crece mueve el resto.
    if d.faces
        .get(face)
        .is_some_and(|f| f.texts(lang).rules_override.is_some())
    {
        c.warnings.push(DesignWarning::RulesEdited {
            face: face as u32,
            lang,
        });
    }
    let flavor_text = d
        .faces
        .get(face)
        .map(|f| f.texts(lang).flavor.clone())
        .filter(|s| d.options.show_flavor && !s.trim().is_empty())
        .unwrap_or_default();
    let flavor = text::flavor(&flavor_text);
    let rooms = if o.body == Body::Dungeon {
        structure::dungeon(&effective_rules(d, face, lang))
    } else {
        Vec::new()
    };
    let mut content = if rooms.is_empty() {
        face_content(d, o, lang, flavor)
    } else {
        Content::Text {
            rules: Vec::new(),
            flavor: Vec::new(),
        }
    };
    let mut pt = pt_text(&data);
    // Leveler: la F/R de base va en la franja de «Subir de nivel», como las
    // de cada rango, y la carta se queda sin la caja de abajo (como impresa).
    if o.body == Body::Leveler {
        if let Content::Sections { sections, .. } = &mut content {
            if let Some(s) = sections.first_mut().filter(|s| s.pt.is_none()) {
                s.pt = pt.take();
            }
        }
    }
    // MDFC: la franja de la otra cara se lleva un poco de la caja.
    let strip = if o.other_face.is_some() { 2.6 } else { 0.0 };

    let rules_slot = c.style.slots.get("reglas").cloned();
    let dynamic_box = c.style.text_box.clone();
    let mut rules_text: Option<(LaidContent, MmRect)> = None;
    // La caja que crece, en su alto máximo (altura dinámica apagada): el texto
    // se centra en ella como en las cajas fijas.
    let mut fixed_growing_box = false;
    let mut rules_box_mm: Option<MmRect> = None;
    if let Some(h) = rules_slot {
        let (st, _) = c.slot_text_style(&h);
        // La letra mínima legible: 6 pt de cuerpo.
        let min_size = c.l.x(6.0 * MM_PER_PT);
        let step = c.l.x(0.1 * MM_PER_PT);
        let k = c.l.kx;
        if let Some(din) = &dynamic_box {
            let width = match &h.w {
                super::pack::NumExpr::Num(n) => *n,
                super::pack::NumExpr::Expr(_) => 50.0,
            };
            let text_x = match &h.x {
                super::pack::NumExpr::Num(n) => *n,
                super::pack::NumExpr::Expr(_) => 5.95,
            };
            // Encaja el texto en una caja de hasta `max` mm: primero en la
            // altura cómoda (`comodo`) con la letra hasta el 75 %; si no
            // cabe, en la máxima con la letra entera (y bajando lo que haga
            // falta). Con un tamaño elegido a mano en los ajustes finos, ese
            // manda.
            let mut fit_into = |max: f32, comfort: Option<f32>| {
                let mut pad_bottom = din.pad_bottom + strip;
                let comfortable = comfort
                    .filter(|a| *a < max && c.fine_tuning.rules_size.is_none())
                    .map(|a| {
                        bodies::fit(
                            &content,
                            &mut c.engine.m,
                            &mut c.engine.fonts,
                            &st,
                            c.l.x(width),
                            c.l.y(a - din.pad_top - pad_bottom),
                            (st.size * COMFORT_FONT_SCALE).max(min_size).min(st.size),
                            step,
                            k,
                        )
                    })
                    .filter(|fitted| fitted.1 <= 0.0);
                let mut fitted = match comfortable {
                    Some(fitted) => fitted,
                    None => bodies::fit(
                        &content,
                        &mut c.engine.m,
                        &mut c.engine.fonts,
                        &st,
                        c.l.x(width),
                        c.l.y(max - din.pad_top - pad_bottom),
                        min_size.min(st.size),
                        step,
                        k,
                    ),
                };
                let mut text_height = fitted.0.height() / c.l.ky;
                // Si el último renglón llega a la caja de fuerza/resistencia,
                // se deja ese hueco libre por abajo.
                if pt.is_some() {
                    if let Some(pt_slot) = c.style.slots.get("fr") {
                        let pt_x = pt_slot.x.evaluate(&BTreeMap::new()).unwrap_or(48.0);
                        let pt_y = pt_slot.y.evaluate(&BTreeMap::new()).unwrap_or(80.0);
                        let free = c.l.x(pt_x - 0.6 - text_x);
                        let overlap = din.background - pt_y + 0.4;
                        if fitted.0.last_line_end() > free && pad_bottom < overlap {
                            pad_bottom = overlap;
                            fitted = bodies::fit(
                                &content,
                                &mut c.engine.m,
                                &mut c.engine.fonts,
                                &st,
                                c.l.x(width),
                                c.l.y(max - din.pad_top - pad_bottom),
                                min_size.min(st.size),
                                step,
                                k,
                            );
                            text_height = fitted.0.height() / c.l.ky;
                        }
                    }
                }
                (fitted, text_height, pad_bottom)
            };
            // La caja a medida (ajustes finos): más alta, crece por arriba y
            // el texto tiene más sitio; más baja, el texto se vuelve a encajar
            // en ella (con la letra más pequeña si hace falta).
            let raise = c.fine_tuning.rules_box_height.unwrap_or(0.0) as f32;
            let plus = raise.max(0.0);
            // Sin altura dinámica (la pide el usuario en los ajustes finos o
            // la trae el marco de serie), la caja es siempre del alto máximo
            // del marco y la letra solo baja si ni así cabe.
            let fixed = c
                .fine_tuning
                .rules_box_dynamic
                .map_or(din.fixed_by_default, |dynamic| !dynamic);
            fixed_growing_box = fixed;
            let comfort = if fixed {
                None
            } else {
                din.comfort_height.map(|a| a + plus)
            };
            let (mut fitted, text_height, mut pad_bottom) =
                fit_into(din.max_height + plus, comfort);
            let natural = text_height + din.pad_top + pad_bottom;
            let base = if fixed {
                din.max_height
            } else {
                natural.clamp(din.min_height, din.max_height)
            };
            let requested = base + raise;
            let box_height = if raise < 0.0 {
                let height = requested.max(din.pad_top + pad_bottom + 3.0);
                (fitted, _, pad_bottom) = fit_into(height, None);
                height
            } else {
                requested.max(natural).min(din.max_height + plus)
            };
            if fitted.1 > 0.0 {
                c.warnings.push(DesignWarning::TextDoesNotFit {
                    slot: "reglas".into(),
                    excess: f64::from(fitted.1 / c.l.ky),
                });
            }
            let rules_y = din.background - box_height;
            let type_y = rules_y - din.type_bar;
            c.nums.insert("yReglas", rules_y + din.pad_top);
            c.nums
                .insert("altoReglas", box_height - din.pad_top - pad_bottom);
            c.nums.insert("yTipo", type_y);
            c.vars.insert("yReglas".into(), format!("{rules_y}"));
            c.vars.insert("altoReglas".into(), format!("{box_height}"));
            c.vars.insert("yTipo".into(), format!("{type_y}"));
            c.vars.insert("yTipo04".into(), format!("{}", type_y + 0.4));
            rules_box_mm = Some(MmRect {
                x: text_x,
                y: rules_y,
                w: width,
                h: box_height,
            });
            rules_text = Some((
                fitted.0,
                MmRect {
                    x: text_x,
                    y: rules_y + din.pad_top,
                    w: width,
                    h: box_height - din.pad_top - pad_bottom,
                },
            ));
        } else if let Some((h, text_box)) = c.slot("reglas") {
            let (st, _) = c.slot_text_style(&h);
            let mut text_box = MmRect {
                h: text_box.h - strip,
                ..text_box
            };
            let mut fitted = bodies::fit(
                &content,
                &mut c.engine.m,
                &mut c.engine.fonts,
                &st,
                c.l.x(text_box.w),
                c.l.y(text_box.h),
                min_size.min(st.size),
                step,
                k,
            );
            // Altura dinámica pedida en un marco de caja fija (la de serie
            // es la fija): si el texto cabe, la caja se acorta lo que sobra
            // (hasta lo que dejan los ajustes finos: 10 mm menos). El marco
            // la sigue por `subeCaja`; si no lo usa, no pasa nada.
            if c.fine_tuning.rules_box_dynamic == Some(true) && fitted.1 <= 0.0 {
                let raise = c.nums.get("subeCaja").copied().unwrap_or(0.0);
                let needed = fitted.0.height() / c.l.ky + 1.0;
                let crop = (text_box.h - needed)
                    .min(raise + super::model::MAX_BOX_HEIGHT_MM as f32)
                    .max(0.0);
                if crop > 0.05 {
                    c.nums.insert("subeCaja", raise - crop);
                    match c.slot("reglas") {
                        Some((_, other)) if other.h - strip < text_box.h - 0.01 => {
                            c.vars
                                .insert("subeCaja".into(), format!("{}", raise - crop));
                            text_box = MmRect {
                                h: other.h - strip,
                                ..other
                            };
                            fitted = bodies::fit(
                                &content,
                                &mut c.engine.m,
                                &mut c.engine.fonts,
                                &st,
                                c.l.x(text_box.w),
                                c.l.y(text_box.h),
                                min_size.min(st.size),
                                step,
                                k,
                            );
                        }
                        _ => {
                            c.nums.insert("subeCaja", raise);
                        }
                    }
                }
            }
            if fitted.1 > 0.0 {
                c.warnings.push(DesignWarning::TextDoesNotFit {
                    slot: "reglas".into(),
                    excess: f64::from(fitted.1 / c.l.ky),
                });
            }
            rules_box_mm = Some(MmRect {
                h: text_box.h + strip,
                ..text_box
            });
            rules_text = Some((fitted.0, text_box));
        }
    }

    // ── El fondo de la ventana del arte (debajo de la ilustración). En la
    // carta sin ilustración (el arrastre en vivo) no: taparía el arte que la
    // pantalla pone debajo.
    if !o.no_art && !c.style.background.is_empty() {
        let background = c.style.background.clone();
        let facts = c.facts.clone();
        c.paint_layers(&background, &facts);
    }

    // ── Ilustración.
    let mut art_slot = None;
    let mut slot_extension = 0.0;
    let mut arte_pintado = None;
    {
        let h = c.style.art.clone();
        let ev = |v: &super::pack::NumExpr| v.evaluate(&c.nums).unwrap_or(0.0);
        let window = MmRect {
            x: ev(&h.x),
            y: ev(&h.y),
            w: ev(&h.w),
            h: ev(&h.h),
        };
        // Con la extensión del difuminado, la ilustración sigue por debajo
        // de su ventana (hasta el final de la carta como mucho).
        let art = MmRect {
            h: (window.h + art_extension).min(h_mm - window.y),
            ..window
        };
        let extended = art.h - window.h;
        if art.w > 0.0 && art.h > 0.0 {
            art_slot = Some([
                window.x / w_mm,
                window.y / h_mm,
                window.w / w_mm,
                window.h / h_mm,
            ]);
            slot_extension = extended / h_mm;
        }
        if !o.no_art && art.w > 0.0 && art.h > 0.0 {
            let r = (window.x, window.y, window.w, window.h);
            let img = d
                .faces
                .get(face)
                .and_then(|f| f.art.as_ref())
                .and_then(|a| rec.images.image(&a.image.blob).map(|i| (i, a.framing)));
            match &img {
                Some((i, f)) => paint_art(&mut c.l, i, r, f, extended),
                // Sin ilustración, el fondo del estilo si trae; si no, el gris.
                None if c.style.background.is_empty() => {
                    no_art(&mut c.l, (art.x, art.y, art.w, art.h))
                }
                None => {}
            }
            arte_pintado = Some((img, r));
        }
        let fade = e
            .fine_tuning
            .art_fade
            .map_or(c.style.art_fade, |v| v as f32);
        // El difuminado empieza donde siempre y acaba al final de la
        // extensión.
        if art.w > 0.0 && art.h > 0.0 {
            fade_bottom(&mut c.l, (art.x, art.y, art.w, art.h), fade + extended);
        }
    }
    if let Some(v) = c.style.art_window.clone() {
        let radius = e.fine_tuning.art_radius.map_or(v.radius, |r| r as f32);
        let _ = c.l.svg(&window_svg(c.l.w_mm, c.l.h_mm, &v, radius));
    }

    // ── Capas.
    let crown = match e.frame.crown {
        OnOffAuto::On => true,
        OnOffAuto::Off => false,
        OnOffAuto::Auto => {
            d.card.is_legendary()
                && c.style
                    .legendary_crown
                    .unwrap_or(d.style == DesignStyle::Borderless)
        }
    };
    let original = original_name_of(&d.card);
    let in_ribbon = e.original_name == OriginalName::Ribbon && c.style.slots.contains_key("cinta");
    if e.original_name == OriginalName::Ribbon && !in_ribbon {
        c.warnings.push(DesignWarning::NoRibbon);
    }
    let cond = Facts {
        crown,
        pt: pt.is_some(),
        ribbon: in_ribbon,
        emblem: e.emblem.is_some(),
        ..c.facts.clone()
    };
    let layers = c.style.layers.clone();
    // La curva de la ventana dibujada en una capa de imagen: con un radio
    // propio, se rehace encima de esa capa (y debajo de las siguientes).
    let repainting = match (c.style.art_window.clone(), e.fine_tuning.art_radius) {
        (Some(v), Some(radius)) if !v.repaint.is_empty() => Some((v, radius as f32)),
        _ => None,
    };
    let cut = repainting
        .as_ref()
        .and_then(|(v, _)| v.repaint_after)
        .unwrap_or(layers.len())
        .min(layers.len());
    c.paint_layers(&layers[..cut], &cond);
    if let Some((v, radius)) = &repainting {
        repaint_window(&mut c.l, v, *radius, arte_pintado.as_ref(), o.no_art);
    }
    c.paint_layers(&layers[cut..], &cond);

    // ── Textos.
    let squeeze = e.squeeze_min as f32;
    let cost_end = if d.card.is_token() {
        None
    } else {
        c.cost(&data.mana_cost)
    };
    let name = effective_name(d, face, lang);
    if d.faces
        .get(face)
        .is_some_and(|f| f.texts(lang).name.trim().is_empty())
    {
        c.warnings.push(DesignWarning::MissingName {
            face: face as u32,
            lang,
        });
    }
    // El indicador de cara empuja el título a la derecha.
    if let Some(ind) = o.indicator {
        let shift = c.indicator_mark(ind);
        if let Some(t) = c.style.slots.get_mut("titulo") {
            if let (super::pack::NumExpr::Num(x), super::pack::NumExpr::Num(w)) =
                (&mut t.x, &mut t.w)
            {
                *x += shift;
                *w -= shift;
            }
        }
    }
    // El coste solo le quita sitio al título si van a la misma altura (en
    // algunos marcos va debajo, centrado).
    let cost_beside = match (c.slot("titulo"), c.slot("coste")) {
        (Some((_, t)), Some((_, k))) => k.y < t.y + t.h && t.y < k.y + k.h,
        _ => false,
    };
    let title_width = c.slot("titulo").map(|(_, t)| {
        cost_end
            .filter(|_| cost_beside)
            .map_or(t.w, |x0| x0 - 0.6 - t.x)
    });
    c.line("titulo", &text::plain(&name), title_width, squeeze);
    if in_ribbon {
        let p = vec![text::Fragment::Text {
            text: original.clone(),
            italic: true,
        }];
        c.line("cinta", &p, None, squeeze);
    }
    let card_type = data.type_line.get(lang).clone();
    // Lo mismo con la etiqueta (la píldora de la rareza) en la línea de tipo.
    let type_width = match (c.slot("tipo"), c.label_rect(&d.card, face)) {
        (Some((_, t)), Some(e)) if e.y < t.y + t.h && t.y < e.y + e.h && e.x > t.x => {
            Some(t.w.min(e.x - 0.6 - t.x))
        }
        _ => None,
    };
    c.line("tipo", &text::with_symbols(&card_type), type_width, squeeze);
    c.label(&d.card, face, lang);
    if let Some(em) = &e.emblem {
        c.image("emblema", &em.blob);
    }
    if d.style == DesignStyle::FullArt && c.style.slots.contains_key("simbolo") {
        let s = d
            .card
            .color_identity
            .first()
            .cloned()
            .unwrap_or_else(|| "C".into());
        c.symbol("simbolo", &s);
    }
    let ink = c
        .vars
        .get("tintaCaja")
        .and_then(|t| rgba(t))
        .unwrap_or(WHITE);
    if let Some((laid, spot)) = &rules_text {
        // En las cajas fijas (también la que crece con la altura dinámica
        // apagada), el texto normal va centrado en vertical; las secciones
        // que reparten llenan la caja.
        let distributes = matches!(
            content,
            Content::Sections {
                distribute: true,
                ..
            }
        );
        let vertical = c
            .style
            .slots
            .get("reglas")
            .and_then(|h| h.vertical_align)
            .unwrap_or(SlotAlign::Center);
        let free = if (dynamic_box.is_some() && !fixed_growing_box) || distributes {
            0.0
        } else {
            let excess = (spot.h - laid.height() / c.l.ky).max(0.0);
            match vertical {
                SlotAlign::Start => 0.0,
                SlotAlign::Center => excess / 2.0,
                SlotAlign::End => excess,
            }
        };
        c.paint_content(
            &content,
            laid,
            spot.x,
            spot.y + free + e.fine_tuning.rules as f32,
            spot.w,
            spot.h - free,
            ink,
        );
    }
    if !rooms.is_empty() {
        if let Some((h, mut text_box)) = c.slot("reglas") {
            text_box.y += e.fine_tuning.rules as f32;
            let (st, _) = c.slot_text_style(&h);
            let note = structure::dungeon_note(&effective_rules(d, face, lang));
            c.paint_dungeon(&note, &rooms, text_box, &st, ink);
        }
    }
    // Vanguard: los modificadores de mano y vida.
    for (slot, value, es, en) in [
        ("mano", &d.card.hand_modifier, "Mano", "Hand"),
        ("vida", &d.card.life_modifier, "Vida", "Life"),
    ] {
        if let Some(v) = value {
            let word = if lang == DesignLang::Es { es } else { en };
            c.line(slot, &text::plain(&format!("{word} {v}")), None, squeeze);
        }
    }
    if let (Some((other_type, other_cost)), Some(text_box)) = (&o.other_face, rules_box_mm) {
        c.other_face_strip(other_type, other_cost, text_box, ink);
    }
    if let Some(pt) = &pt {
        c.line("fr", &text::plain(pt), None, squeeze);
    }
    if !o.no_footer {
        let footer_original = if in_ribbon || e.original_name == OriginalName::Hidden {
            String::new()
        } else {
            original
        };
        let footer = pack_footer(e, lang, &footer_original, &c.rec.pack.def);
        c.footer(&footer);
    }

    // ── Avisos.
    let missing = DesignWarning::MissingFonts { lang };
    if !c.engine.fonts.has_writing_system(lang.writing_system()) && !c.warnings.contains(&missing) {
        c.warnings.push(missing);
    }
    if d.card.is_textless_in(lang) && !c.warnings.contains(&DesignWarning::NoOfficialText) {
        c.warnings.push(DesignWarning::NoOfficialText);
    }
    Ok(Piece {
        px: c.l.px,
        warnings: c.warnings,
        missing: c.missing,
        art: art_slot,
        art_extension: slot_extension,
        art_rotation: 0.0,
    })
}

impl DrawnCard<'_> {
    /// MDFC: la pestaña de abajo a la izquierda con el tipo y el coste de la
    /// otra cara.
    fn other_face_strip(&mut self, card_type: &str, cost: &str, text_box: MmRect, ink: Color) {
        let (h, y) = (2.2, text_box.y + text_box.h - 2.45);
        let w = (text_box.w * 0.62).min(34.0);
        let x = text_box.x - 0.3;
        self.draw_shape(&format!(
            r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="0.5" fill="#101010" fill-opacity="0.85" stroke="url(#marco)" stroke-width="0.2"/><path d="M{a},{b} L{c},{d} L{a},{e} Z" fill="#f2f2f2"/>"##,
            a = x + 0.7,
            b = y + 0.55,
            c = x + 1.7,
            d = y + h / 2.0,
            e = y + h - 0.55
        ));
        let _ = ink;
        let text = if cost.is_empty() {
            card_type.to_string()
        } else {
            format!("{card_type}  {cost}")
        };
        let width = w - 2.6;
        self.left_text(
            &text,
            "reglas",
            0.95,
            [242, 242, 242, 255],
            x + 2.2,
            y + h / 2.0,
            width,
        );
    }

    /// Un texto corto alineado a la izquierda en `x`, centrado en `cy` (mm).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn left_text(
        &mut self,
        text: &str,
        role: &str,
        cap_mm: f32,
        color: Color,
        x: f32,
        cy: f32,
        max_width: f32,
    ) {
        let font = self.font(role);
        let e = TextStyle {
            family: font.family,
            weight: font.weight,
            size: self.l.x(cap_mm) / font.cap_height.max(0.3) * self.text_scale(role),
            line_spacing: 1.06,
            color,
            align: TextAlign::Start,
            small_caps: false,
            highlight: None,
            ability: None,
        };
        let p = text::with_symbols(text);
        let (b, f, _) = fitted_line(
            &mut self.engine.m,
            &mut self.engine.fonts,
            &p,
            &e,
            self.l.x(max_width),
            0.6,
        );
        let y0 = self.l.y(cy) - b.base + e.size * font.cap_height / 2.0;
        let x0 = self.l.x(x);
        self.missing.extend(paint_block(
            &mut self.l.px.as_mut(),
            &b,
            x0,
            y0,
            TextPaint {
                x_scale: f,
                color: None,
            },
            self.rec.symbols,
        ));
    }
}

pub(super) fn rounded_mask(w: u32, h: u32, r: f32) -> Option<Mask> {
    let mut m = Mask::new(w, h)?;
    let rect = Rect::from_xywh(0.0, 0.0, w as f32, h as f32)?;
    let mut pb = PathBuilder::new();
    let (x0, y0, x1, y1) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let k = 0.552_284_8 * r;
    pb.move_to(x0 + r, y0);
    pb.line_to(x1 - r, y0);
    pb.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x0 + r, y1);
    pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
    pb.line_to(x0, y0 + r);
    pb.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
    pb.close();
    let path = pb.finish()?;
    m.fill_path(&path, FillRule::Winding, true, Transform::identity());
    Some(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::effective::effective;
    use crate::design::model::tests::test_design;
    use crate::design::model::{FaceData, FrameColor};

    fn house_pack() -> Pack {
        Pack::factory_default().unwrap()
    }

    #[test]
    fn pixel_art_without_smoothing() {
        // Un damero de 2×2 ampliado ×3: bloques de 3×3 exactos.
        let img = RgbaImage::from_fn(2, 2, |x, y| {
            if (x + y) % 2 == 0 {
                image::Rgba([0, 0, 0, 255])
            } else {
                image::Rgba([255, 255, 255, 255])
            }
        });
        let g = rescale_pixel(&img, 6, 6).unwrap();
        for (x, y, p) in g.enumerate_pixels() {
            assert_eq!(p, img.get_pixel(x / 3, y / 3), "({x},{y})");
        }
        // Y al reducir bloques de 2×2 a 1 píxel, el color del bloque, sin halos.
        let shrunk = rescale_pixel(&rescale_pixel(&img, 4, 4).unwrap(), 2, 2).unwrap();
        assert_eq!(shrunk, img);
    }

    #[test]
    fn darken_keeps_the_darker() {
        let paint = |blend: LayerBlend| {
            let mut background = Pixmap::new(1, 1).unwrap();
            background.fill(tiny_skia::Color::from_rgba8(100, 100, 100, 255));
            let mut layer = Pixmap::new(1, 1).unwrap();
            layer.fill(tiny_skia::Color::from_rgba8(160, 160, 160, 255));
            background.draw_pixmap(
                0,
                0,
                layer.as_ref(),
                &blend_paint(blend, 1.0),
                Transform::identity(),
                None,
            );
            background.pixel(0, 0).unwrap().red()
        };
        assert_eq!(paint(LayerBlend::Normal), 160);
        assert_eq!(paint(LayerBlend::Darken), 100);
        assert!(paint(LayerBlend::Multiply) < 100);
    }

    /// El color medio de una paleta del pack.
    fn mid_color(pack: &Pack, key: &str) -> [u8; 4] {
        rgba(&pack.def.palettes[key].mid).unwrap()
    }

    /// Una carta normal de una cara con esos colores y ese tipo.
    fn card(colors: &[&str], card_type: &str) -> EffectiveDesign {
        let mut d = test_design();
        d.card.layout = "normal".into();
        d.card.faces.truncate(1);
        d.faces.truncate(1);
        d.card.colors.clear();
        d.card.faces[0].colors = colors.iter().map(|c| c.to_string()).collect();
        d.card.faces[0].type_line.en = card_type.into();
        effective(&d, None)
    }

    fn frame(e: &EffectiveDesign, pack: &Pack) -> ([u8; 4], Option<[u8; 4]>) {
        let (a, b) = frame_colors(e, 0, pack);
        (a.mid, b.map(|b| b.mid))
    }

    // ── Colores del marco ──

    #[test]
    fn one_color_gives_its_palette_without_gradient() {
        let p = house_pack();
        let e = card(&["U"], "Creature — Merfolk");
        assert_eq!(frame(&e, &p), (mid_color(&p, "U"), None));
    }

    #[test]
    fn two_colors_give_a_gradient_in_order() {
        let p = house_pack();
        let e = card(&["W", "U"], "Instant");
        assert_eq!(
            frame(&e, &p),
            (mid_color(&p, "W"), Some(mid_color(&p, "U")))
        );
        let e = card(&["U", "W"], "Instant");
        assert_eq!(
            frame(&e, &p),
            (mid_color(&p, "U"), Some(mid_color(&p, "W")))
        );
    }

    #[test]
    fn three_or_more_colors_are_gold() {
        let p = house_pack();
        let e = card(&["W", "U", "B"], "Sorcery");
        assert_eq!(frame(&e, &p), (mid_color(&p, "gold"), None));
        let e = card(&["W", "U", "B", "R", "G"], "Sorcery");
        assert_eq!(frame(&e, &p), (mid_color(&p, "gold"), None));
    }

    #[test]
    fn colorless_land_uses_identity_or_land_palette() {
        let p = house_pack();
        // Sin identidad: el marco de tierra.
        let e = card(&[], "Land");
        assert_eq!(frame(&e, &p), (mid_color(&p, "land"), None));
        // Con un color de identidad: ese color.
        let mut e = card(&[], "Land — Forest");
        e.design.card.color_identity = vec!["G".into()];
        assert_eq!(frame(&e, &p), (mid_color(&p, "G"), None));
        // Con dos: degradado.
        e.design.card.color_identity = vec!["G".into(), "W".into()];
        assert_eq!(
            frame(&e, &p),
            (mid_color(&p, "G"), Some(mid_color(&p, "W")))
        );
        // Una tierra artefacto sin identidad es tierra, no artefacto.
        let e = card(&[], "Artifact Land");
        assert_eq!(frame(&e, &p), (mid_color(&p, "land"), None));
    }

    #[test]
    fn colorless_is_artifact_or_colorless() {
        let p = house_pack();
        let e = card(&[], "Artifact — Equipment");
        assert_eq!(frame(&e, &p), (mid_color(&p, "artifact"), None));
        let e = card(&[], "Creature — Eldrazi");
        assert_eq!(frame(&e, &p), (mid_color(&p, "colorless"), None));
        // Letras que no son colores se ignoran.
        let e = card(&["C", "X"], "Creature — Eldrazi");
        assert_eq!(frame(&e, &p), (mid_color(&p, "colorless"), None));
    }

    #[test]
    fn face_without_colors_uses_card_colors() {
        let p = house_pack();
        let mut e = card(&[], "Instant");
        e.design.card.colors = vec!["R".into()];
        assert_eq!(frame(&e, &p), (mid_color(&p, "R"), None));
        // Una cara que no existe también cae a los de la carta.
        let (a, b) = frame_colors(&e, 5, &p);
        assert_eq!((a.mid, b.is_none()), (mid_color(&p, "R"), true));
    }

    #[test]
    fn requested_color_overrides_auto() {
        let p = house_pack();
        let mut e = card(&["U"], "Instant");
        e.frame.color = FrameColor::Palette {
            palette: Palette::Gold,
        };
        assert_eq!(frame(&e, &p), (mid_color(&p, "gold"), None));
        e.frame.color = FrameColor::Gradient {
            a: Palette::R,
            b: Palette::G,
        };
        assert_eq!(
            frame(&e, &p),
            (mid_color(&p, "R"), Some(mid_color(&p, "G")))
        );
        e.frame.color = FrameColor::Custom {
            hex: "#102030".into(),
        };
        assert_eq!(frame(&e, &p), ([16, 32, 48, 255], None));
        // Un color propio mal escrito sale gris, sin romper.
        e.frame.color = FrameColor::Custom { hex: "azul".into() };
        assert_eq!(frame(&e, &p), ([128, 128, 128, 255], None));
    }

    #[test]
    fn missing_pack_palette_comes_out_gray() {
        let mut p = house_pack();
        p.def.palettes.remove("gold");
        let t = palette(&p, Palette::Gold);
        assert_eq!(t.mid, [128, 128, 128, 255]);
    }

    #[test]
    fn one_color_palette_lightens_and_darkens_it() {
        let m = [200, 40, 40, 255];
        let t = Tones::from_color(m);
        assert_eq!(t.mid, m);
        assert!(luminance(t.light) > luminance(m));
        assert!(luminance(t.dark) < luminance(m));
        assert!(luminance(t.tint) < luminance(t.dark));
        assert!(luminance(t.text_box) > luminance(t.light));
        // Mezclar en los extremos da cada color.
        assert_eq!(mix(m, WHITE, 0.0), m);
        assert_eq!(mix(m, WHITE, 1.0), WHITE);
        assert!((luminance(WHITE) - 1.0).abs() < 1e-4);
        assert_eq!(luminance(BLACK), 0.0);
        assert_eq!(hex([255, 16, 0, 9]), "#ff1000");
    }

    #[test]
    fn frame_gradient_is_vertical_with_one_color_horizontal_with_two() {
        let a = Tones::from_color([200, 40, 40, 255]);
        let b = Tones::from_color([40, 40, 200, 255]);
        let one = defs(&a, None, &a);
        assert!(one.contains(r#"id="marco" x1="0" y1="0" x2="0" y2="1""#));
        let two = defs(&a, Some(&b), &Tones::mix_tones(&a, &b));
        assert!(two.contains(r#"id="marco" x1="0" y1="0" x2="1" y2="0""#));
        assert!(two.contains(&hex(b.mid)));
        // Las variables de ejemplo traen todo lo que usan las capas.
        let v = sample_vars();
        for k in ["defs", "tintaCaja", "yReglas", "altoReglas", "yTipo04"] {
            assert!(v.contains_key(k), "falta {k}");
        }
    }

    // ── Estilo según el layout ──

    fn resources<'a>(pack: &'a Pack, s: &'a Symbols) -> Resources<'a> {
        Resources {
            pack,
            symbols: s,
            images: &NoImages,
        }
    }

    #[test]
    fn pack_own_style_or_its_base() {
        let mut p = house_pack();
        // «prueba»: el clásico con otro radio, heredando del clásico.
        let mut own = p.style("classic").unwrap().clone();
        own.radius = 9.0;
        own.base = Some("classic".into());
        p.def.styles.insert("prueba".into(), own.clone());
        let s = Symbols::empty();
        let mut warnings = Vec::new();
        let e = style_for(
            &resources(&p, &s),
            DesignStyle::Classic,
            Some("prueba"),
            None,
            None,
            &mut warnings,
        )
        .unwrap();
        assert_eq!(e, own);
        assert!(warnings.is_empty());
        // Otro pack sin ese estilo: el clásico, con aviso.
        let q = house_pack();
        let e = style_for(
            &resources(&q, &s),
            DesignStyle::Classic,
            Some("prueba"),
            None,
            None,
            &mut warnings,
        )
        .unwrap();
        assert_eq!(&e, q.style("classic").unwrap());
        assert_eq!(
            warnings,
            vec![DesignWarning::StyleNotInPack {
                style: "prueba".into()
            }]
        );
    }

    #[test]
    fn layout_by_card_and_by_variant() {
        let mut p = house_pack();
        let mut classic = p.style("classic").unwrap().clone();
        // «noBasica»: otra ventana de arte; «sinCaja»: la variante.
        let mut nonbasic = super::super::pack::LayoutDef::default();
        let mut art = classic.art.clone();
        art.y = super::super::pack::NumExpr::Num(1.0);
        nonbasic.art = Some(art.clone());
        classic.layouts.insert("noBasica".into(), nonbasic.clone());
        let mut variant = nonbasic.clone();
        art.y = super::super::pack::NumExpr::Num(2.0);
        variant.art = Some(art);
        classic.layouts.insert("sinCaja".into(), variant.clone());
        classic.layout_rules = vec![super::super::pack::LayoutRule {
            when: serde_json::from_str(r#"{"tipo": ["land"], "basica": false}"#).unwrap(),
            layout: "noBasica".into(),
        }];
        p.def.styles.insert("classic".into(), classic);
        let s = Symbols::empty();
        let r = resources(&p, &s);
        let given = |h: Facts| {
            style_for(
                &r,
                DesignStyle::Classic,
                None,
                None,
                Some(&h),
                &mut Vec::new(),
            )
            .unwrap()
        };
        let land = Facts {
            types: vec!["land".into()],
            ..Facts::default()
        };
        assert_eq!(Some(&given(land.clone()).art), nonbasic.art.as_ref());
        // La variante elegida manda.
        let chosen = given(Facts {
            variant: Some("sinCaja".into()),
            ..land.clone()
        });
        assert_eq!(Some(&chosen.art), variant.art.as_ref());
        // Una básica o una criatura: el normal.
        let normal = p.style("classic").unwrap().art.clone();
        assert_eq!(
            given(Facts {
                basic: true,
                ..land
            })
            .art,
            normal
        );
        assert_eq!(given(Facts::default()).art, normal);
    }

    /// La ficha del Original: sin reglas ni sabor, sin caja (la barra del tipo
    /// abajo); con texto, la caja de siempre. También cuando la carta pide el
    /// layout `ficha`, que el Original no trae.
    #[test]
    fn original_token_without_text_has_no_box() {
        use crate::design::pack::{ORIGINAL, ORIGINAL_IMAGES};
        let files = ORIGINAL
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        let list: serde_json::Value = serde_json::from_str(ORIGINAL_IMAGES).unwrap();
        let mut b = Vec::new();
        image::RgbaImage::new(1, 1)
            .write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Png)
            .unwrap();
        let png = Arc::new(b);
        let im = list["imagenes"]
            .as_object()
            .unwrap()
            .keys()
            .map(|r| (r.clone(), png.clone()))
            .collect();
        let p = Pack::load_with_images(files, im).unwrap();
        let s = Symbols::empty();
        let r = resources(&p, &s);
        let token = p.style("ficha").unwrap();
        let no_rules = token.layouts["sinReglas"].layers.clone().unwrap();
        for layout in [None, Some("ficha")] {
            let given = |rules: bool| {
                style_for(
                    &r,
                    DesignStyle::Borderless,
                    Some("ficha"),
                    layout,
                    Some(&Facts {
                        rules,
                        ..Facts::default()
                    }),
                    &mut Vec::new(),
                )
                .unwrap()
            };
            let without = given(false);
            assert_eq!(without.layers, no_rules);
            assert!(without.layers.iter().all(|c| !c.rules_box_tint));
            let with_text = given(true);
            assert_eq!(with_text.layers, token.layers);
            assert!(with_text.layers.iter().any(|c| c.rules_box_tint));
        }
        // El despejado no cambia por no tener texto.
        let borderless = style_for(
            &r,
            DesignStyle::Borderless,
            None,
            Some("ficha"),
            Some(&Facts::default()),
            &mut Vec::new(),
        )
        .unwrap();
        assert_eq!(borderless.layers, p.style("borderless").unwrap().layers);
    }

    #[test]
    fn label_of_each_card() {
        let card = |rarity: &str, card_type: &str| CardData {
            rarity: rarity.into(),
            faces: vec![FaceData {
                type_line: super::super::model::ByLang {
                    es: String::new(),
                    en: card_type.into(),
                    others: Default::default(),
                },
                ..FaceData::default()
            }],
            ..CardData::default()
        };
        let rare = card("rare", "Legendary Creature — Human");
        assert_eq!(label_value(&rare, 0, None).as_deref(), Some("rare"));
        assert_eq!(
            label_value(&rare, 0, Some("supertipo")).as_deref(),
            Some("legendary")
        );
        assert_eq!(label_value(&rare, 0, Some("subtipoTierra")), None);
        let mountain = card("common", "Basic Land — Mountain");
        assert_eq!(
            label_value(&mountain, 0, Some("subtipoTierra")).as_deref(),
            Some("mountain")
        );
        assert_eq!(label_value(&mountain, 0, Some("supertipo")), None);
        assert_eq!(label_value(&card("", "Instant"), 0, None), None);
    }

    #[test]
    fn uppercase_leaves_symbols() {
        let p = text::with_symbols("Shivan Reef {T}");
        let m = text::uppercased(&p);
        assert_eq!(
            m[0],
            text::Fragment::Text {
                text: "SHIVAN REEF ".into(),
                italic: false
            }
        );
        assert_eq!(m[1], text::Fragment::Symbol("T".into()));
    }

    #[test]
    fn without_pack_style_fingerprint_is_unchanged() {
        // Los diseños de antes no llevan el campo: su JSON (y su huella) es igual.
        let d = test_design();
        assert!(d.pack_style.is_none());
        let json = serde_json::to_string(&d).unwrap();
        assert!(!json.contains("estiloPack"));
        let mut given = d.clone();
        given.pack_style = Some("tarot".into());
        assert!(serde_json::to_string(&given)
            .unwrap()
            .contains("\"estiloPack\":\"tarot\""));
    }

    #[test]
    fn without_layout_style_is_as_is() {
        let p = house_pack();
        let s = Symbols::empty();
        let mut warnings = Vec::new();
        let e = style_for(
            &resources(&p, &s),
            DesignStyle::Classic,
            None,
            None,
            None,
            &mut warnings,
        )
        .unwrap();
        assert_eq!(&e, p.style("classic").unwrap());
        assert!(warnings.is_empty());
    }

    #[test]
    fn style_layout_changes_only_what_it_brings() {
        let p = house_pack();
        let s = Symbols::empty();
        let base = p.style("borderless").unwrap();
        let def = &base.layouts["ficha"];
        let mut warnings = Vec::new();
        let e = style_for(
            &resources(&p, &s),
            DesignStyle::Borderless,
            None,
            Some("ficha"),
            None,
            &mut warnings,
        )
        .unwrap();
        assert!(warnings.is_empty());
        for (k, v) in &base.slots {
            let expected = def.slots.get(k).unwrap_or(v);
            assert_eq!(&e.slots[k], expected, "hueco {k}");
        }
        assert_eq!(&e.art, def.art.as_ref().unwrap_or(&base.art));
        assert_eq!(&e.layers, def.layers.as_ref().unwrap_or(&base.layers));
    }

    #[test]
    fn full_layout_comes_from_pack() {
        let p = house_pack();
        let s = Symbols::empty();
        let mut warnings = Vec::new();
        let e = style_for(
            &resources(&p, &s),
            DesignStyle::Extended,
            None,
            Some("saga"),
            None,
            &mut warnings,
        )
        .unwrap();
        assert_eq!(&e, p.layout("saga").unwrap());
        assert!(warnings.is_empty());
    }

    #[test]
    fn old_pack_without_layout_uses_house_one() {
        let mut p = house_pack();
        p.def.layouts.clear();
        let s = Symbols::empty();
        let mut warnings = Vec::new();
        let e = style_for(
            &resources(&p, &s),
            DesignStyle::Borderless,
            None,
            Some("batalla"),
            None,
            &mut warnings,
        )
        .unwrap();
        assert_eq!(&e, house_pack().layout("batalla").unwrap());
        assert!(warnings.is_empty());
    }

    #[test]
    fn layout_found_nowhere_warns_and_uses_style() {
        let p = house_pack();
        let s = Symbols::empty();
        let mut warnings = Vec::new();
        let e = style_for(
            &resources(&p, &s),
            DesignStyle::Borderless,
            None,
            Some("inventado"),
            None,
            &mut warnings,
        )
        .unwrap();
        assert_eq!(&e, p.style("borderless").unwrap());
        assert_eq!(
            warnings,
            vec![DesignWarning::PackWithoutLayout {
                layout: "inventado".into()
            }]
        );
        // El arte completo no trae «ficha»: su propio estilo, sin aviso.
        let mut warnings = Vec::new();
        let e = style_for(
            &resources(&p, &s),
            DesignStyle::FullArt,
            None,
            Some("ficha"),
            None,
            &mut warnings,
        )
        .unwrap();
        assert_eq!(&e, p.style("fullArt").unwrap());
        assert!(warnings.is_empty());
    }

    #[test]
    fn missing_tall_variant_does_not_warn() {
        let p = house_pack();
        let s = Symbols::empty();
        let mut warnings = Vec::new();
        let e = style_for(
            &resources(&p, &s),
            DesignStyle::FullArt,
            None,
            Some("alto"),
            None,
            &mut warnings,
        )
        .unwrap();
        assert_eq!(&e, p.style("fullArt").unwrap());
        assert!(warnings.is_empty());
    }

    #[test]
    fn missing_style_comes_from_house_pack() {
        let mut p = house_pack();
        let classic = p.style("classic").unwrap().clone();
        p.def.styles.remove("classic");
        p.def.styles.get_mut("borderless").unwrap().radius = 9.0;
        let s = Symbols::empty();
        let e = style_for(
            &resources(&p, &s),
            DesignStyle::Classic,
            None,
            None,
            None,
            &mut Vec::new(),
        );
        assert_eq!(e.unwrap(), classic);
    }

    #[test]
    fn pack_with_own_styles_paints_missing_ones_with_its_own() {
        let mut p = house_pack();
        let mut own = p.style("borderless").unwrap().clone();
        own.radius = 7.0;
        own.base = Some("classic".into());
        p.def.styles.insert("joker".into(), own.clone());
        let mut other = own.clone();
        other.radius = 8.0;
        p.def.styles.insert("espectral".into(), other.clone());
        p.def.styles.remove("classic");
        p.def.styles.remove("extended");
        let s = Symbols::empty();
        let asks = |p: &Pack, style| {
            style_for(&resources(p, &s), style, None, None, None, &mut Vec::new()).unwrap()
        };
        // Sin decir cuál, el primero por id de los basados en el clásico.
        assert_eq!(asks(&p, DesignStyle::Classic), other);
        p.def.default_style = Some("joker".into());
        assert_eq!(asks(&p, DesignStyle::Classic), own);
        // Ninguno se basa en el extendido: el de por defecto.
        assert_eq!(asks(&p, DesignStyle::Extended), own);
        // El que el pack sí trae, el suyo.
        assert_eq!(
            &asks(&p, DesignStyle::Borderless),
            p.style("borderless").unwrap()
        );
    }

    #[test]
    fn tokens_of_pack_without_token_frame_use_its_style_without_warning() {
        let mut p = house_pack();
        p.def
            .styles
            .get_mut("borderless")
            .unwrap()
            .layouts
            .remove("ficha");
        // Un estilo del pack distinto del de la casa, para notar el cambio.
        p.def.styles.get_mut("borderless").unwrap().radius = 9.0;
        let s = Symbols::empty();
        let mut warnings = Vec::new();
        let e = style_for(
            &resources(&p, &s),
            DesignStyle::Borderless,
            None,
            Some("ficha"),
            None,
            &mut warnings,
        )
        .unwrap();
        // Nada del marco de la casa: el estilo del pack, tal cual.
        assert_eq!(&e, p.style("borderless").unwrap());
        assert!(warnings.is_empty());
    }

    #[test]
    fn collection_weight_overrides_pack() {
        let p = house_pack();
        let s = Symbols::empty();
        let rec = resources(&p, &s);
        let mut engine = Engine::factory_default().unwrap();
        let paint_with = |engine: &mut Engine, e: &EffectiveDesign| {
            render(
                engine,
                e,
                0,
                DesignLang::Es,
                &rec,
                crate::model::CardSize::MTG,
                300,
                RenderTarget::Print,
            )
            .unwrap()
            .image
        };
        let mut e = card(&["U"], "Instant");
        let bold = paint_with(&mut engine, &e);
        // Pedir 700 es lo mismo que el pack (que ya pone negrita).
        e.weights.title = Some(700.0);
        assert_eq!(paint_with(&mut engine, &e), bold);
        // Sin negrita, el título cambia.
        e.weights.title = Some(400.0);
        assert_ne!(paint_with(&mut engine, &e), bold);
    }

    // ── Marcos de imagen ──

    #[test]
    fn palette_of_image_frames() {
        assert_eq!(frame_key(&card(&["R"], "Instant"), 0), "R");
        assert_eq!(frame_key(&card(&["R", "G"], "Instant"), 0), "gold");
        assert_eq!(frame_key(&card(&["W", "U", "B"], "Instant"), 0), "gold");
        assert_eq!(frame_key(&card(&[], "Artifact"), 0), "artifact");
        // Color propio: el marco neutro, teñido.
        let mut e = card(&["R"], "Instant");
        e.frame.color = FrameColor::Custom {
            hex: "#123456".into(),
        };
        assert_eq!(frame_key(&e, 0), "colorless");
        assert_eq!(frame_extra(&e), FrameExtra::Tint([0x12, 0x34, 0x56, 255]));
        // Degradado a mano: la primera paleta y, fundida, la segunda.
        e.frame.color = FrameColor::Gradient {
            a: Palette::R,
            b: Palette::U,
        };
        assert_eq!(frame_key(&e, 0), "R");
        assert_eq!(frame_extra(&e), FrameExtra::Gradient("U"));
    }

    #[test]
    fn image_frames_get_matching_drawn_pieces() {
        let p = house_pack();
        // Dos colores en automático: el marco de imagen va en oro, y la cinta
        // y lo demás dibujado también (no el degradado).
        let e = card(&["W", "U"], "Creature — Wall");
        let (a, b) = frame_colors_for(&e, 0, &p, true);
        assert_eq!((a.mid, b.is_none()), (mid_color(&p, "gold"), true));
        // En los marcos dibujados, el degradado de siempre.
        let (_, b) = frame_colors_for(&e, 0, &p, false);
        assert!(b.is_some());
        // Un degradado elegido a mano se respeta (la imagen se funde igual).
        let mut e = e;
        e.frame.color = FrameColor::Gradient {
            a: Palette::W,
            b: Palette::U,
        };
        let (_, b) = frame_colors_for(&e, 0, &p, true);
        assert!(b.is_some());
    }

    #[test]
    fn tint_keeps_lights_and_shadows() {
        let mut img = RgbaImage::from_pixel(3, 1, image::Rgba([0, 0, 0, 200]));
        img.put_pixel(1, 0, image::Rgba([128, 128, 128, 255]));
        img.put_pixel(2, 0, image::Rgba([255, 255, 255, 255]));
        tint_image(&mut img, [0, 200, 100, 255]);
        // El negro sigue negro y el blanco, blanco; el gris medio toma el
        // color. La transparencia no cambia.
        assert_eq!(img.get_pixel(0, 0).0, [0, 0, 0, 200]);
        assert_eq!(img.get_pixel(2, 0).0, [255, 255, 255, 255]);
        let mid = img.get_pixel(1, 0).0;
        assert!(mid[1] > mid[0] && mid[1] > mid[2], "{mid:?}");
    }

    #[test]
    fn size_and_line_spacing_change_text() {
        use crate::design::model::FineTuning;
        let p = house_pack();
        let s = Symbols::empty();
        let rec = resources(&p, &s);
        let mut engine = Engine::factory_default().unwrap();
        let mut paint_with = |e: &EffectiveDesign| {
            render(
                &mut engine,
                e,
                0,
                DesignLang::Es,
                &rec,
                crate::model::CardSize::MTG,
                315,
                RenderTarget::Print,
            )
            .unwrap()
            .image
        };
        let mut e = card(&["U"], "Instant");
        let base = paint_with(&e);
        for f in [
            FineTuning {
                rules_size: Some(0.7),
                ..FineTuning::default()
            },
            FineTuning {
                rules_line_spacing: Some(1.4),
                ..FineTuning::default()
            },
            FineTuning {
                title_size: Some(0.7),
                ..FineTuning::default()
            },
            FineTuning {
                cost_size: Some(0.6),
                ..FineTuning::default()
            },
            FineTuning {
                type_size: Some(1.3),
                ..FineTuning::default()
            },
            FineTuning {
                footer_size: Some(1.3),
                ..FineTuning::default()
            },
            FineTuning {
                footer_line_spacing: Some(1.4),
                ..FineTuning::default()
            },
        ] {
            e.fine_tuning = f.clamped();
            assert_ne!(paint_with(&e), base, "{f:?}");
        }
        // Al 100 %, como sin tocar.
        e.fine_tuning = FineTuning {
            title_size: Some(1.0),
            footer_line_spacing: Some(1.0),
            ..FineTuning::default()
        };
        assert_eq!(paint_with(&e), base);
    }

    #[test]
    fn gradient_fades_left_to_right() {
        // 63 px de ancho = 1 px por mm: transparente hasta el 35 %, entero
        // desde el 65 %.
        let mut img = RgbaImage::from_pixel(63, 1, image::Rgba([255, 0, 0, 255]));
        fade_in_to_the_right(&mut img, 0.0, 1.0);
        assert_eq!(img.get_pixel(10, 0).0[3], 0);
        assert_eq!(img.get_pixel(50, 0).0[3], 255);
        let mid = img.get_pixel(31, 0).0[3];
        assert!((100..160).contains(&mid), "{mid}");
    }

    #[test]
    fn png_layer_paints_in_its_area_with_card_color() {
        let (f, im) = crate::design::pack::tests::with_png();
        let p = Pack::load_with_images(f, im).unwrap();
        let s = Symbols::empty();
        let rec = resources(&p, &s);
        let mut engine = Engine::factory_default().unwrap();
        let mut e = card(&["G"], "Creature — Elf");
        e.design.style = DesignStyle::Borderless;
        e.design.card.faces[0].power = Some("2".into());
        e.design.card.faces[0].toughness = Some("2".into());
        let r = render(
            &mut engine,
            &e,
            0,
            DesignLang::Es,
            &rec,
            crate::model::CardSize::MTG,
            630,
            RenderTarget::Print,
        )
        .unwrap();
        // 10 px por mm. El marco cubre la carta (no se ve el arte)…
        assert_eq!(r.image.get_pixel(15, 400).0, [10, 20, 30, 255]);
        // …y la caja de F/R va en su zona (40, 70, 10×5 mm).
        assert_eq!(r.image.get_pixel(402, 702).0, [200, 0, 0, 255]);
        assert_eq!(r.image.get_pixel(395, 702).0, [10, 20, 30, 255]);
        // Sin fuerza/resistencia no hay caja.
        e.design.card.faces[0].power = None;
        e.design.card.faces[0].toughness = None;
        let r = render(
            &mut engine,
            &e,
            0,
            DesignLang::Es,
            &rec,
            crate::model::CardSize::MTG,
            630,
            RenderTarget::Print,
        )
        .unwrap();
        assert_eq!(r.image.get_pixel(402, 702).0, [10, 20, 30, 255]);
    }

    #[test]
    fn png_layer_paints_only_its_fragment_and_mask() {
        // Un PNG mitad rojo y mitad verde; una máscara opaca a la izquierda.
        let halves = |a: [u8; 4], b: [u8; 4]| {
            let img = RgbaImage::from_fn(2, 1, |x, _| image::Rgba(if x == 0 { a } else { b }));
            Arc::new(crate::imaging::encode::png(&img).unwrap())
        };
        let (mut f, mut im) = crate::design::pack::tests::with_png();
        im.insert(
            "mitades.png".into(),
            halves([255, 0, 0, 255], [0, 255, 0, 255]),
        );
        im.insert("mascara.png".into(), halves([0, 0, 0, 255], [0, 0, 0, 0]));
        crate::design::pack::tests::with_json(&mut f, |v| {
            v["estilos"]["borderless"]["capas"] = serde_json::json!([
                { "png": "marco{color}.png" },
                // La mitad derecha (verde) en un cuadro de arriba a la izquierda.
                { "png": "mitades.png", "desde": { "x": 31.5, "y": 0, "w": 31.5, "h": 88 },
                  "en": { "x": 0, "y": 0, "w": 10, "h": 10 } },
                // Sin `en`: en su sitio (la mitad derecha de la carta, abajo).
                { "png": "mitades.png", "desde": { "x": 31.5, "y": 60, "w": 31.5, "h": 28 } },
                // Entera, pero solo lo que deja la máscara (la mitad izquierda).
                { "png": "mitades.png", "mascara": "mascara.png",
                  "en": { "x": 0, "y": 30, "w": 63, "h": 20 } }
            ]);
        });
        let p = Pack::load_with_images(f, im).unwrap();
        let s = Symbols::empty();
        let rec = resources(&p, &s);
        let mut engine = Engine::factory_default().unwrap();
        let mut e = card(&["G"], "Instant");
        e.design.style = DesignStyle::Borderless;
        let r = render(
            &mut engine,
            &e,
            0,
            DesignLang::Es,
            &rec,
            crate::model::CardSize::MTG,
            630,
            RenderTarget::Print,
        )
        .unwrap();
        // 10 px por mm.
        let px = |x, y| r.image.get_pixel(x, y).0;
        assert_eq!(px(50, 50), [0, 255, 0, 255]);
        assert_eq!(px(150, 50), [10, 20, 30, 255]);
        assert_eq!(px(500, 700), [0, 255, 0, 255]);
        assert_eq!(px(200, 700), [10, 20, 30, 255]);
        assert_eq!(px(50, 400), [255, 0, 0, 255]);
        assert_eq!(px(580, 400), [10, 20, 30, 255]);
    }

    #[test]
    fn zoom_below_1_fits_whole_image_and_fills_with_edge() {
        // Una imagen de 40×20 blanca con el centro rojo, en un hueco de 40×20 mm.
        let img = RgbaImage::from_fn(40, 20, |x, y| {
            if (10..30).contains(&x) && (5..15).contains(&y) {
                image::Rgba([220, 20, 20, 255])
            } else {
                image::Rgba([255, 255, 255, 255])
            }
        });
        let mut l = Canvas::create(40.0, 20.0, 400, 200).unwrap();
        let f = super::super::model::ArtFraming {
            zoom: 0.5,
            ..Default::default()
        };
        paint_art(&mut l, &img, (0.0, 0.0, 40.0, 20.0), &f, 0.0);
        let px = |x: u32, y: u32| {
            let c = l.px.pixel(x, y).unwrap();
            [c.red(), c.green(), c.blue()]
        };
        // Centrada a la mitad: el rojo en el centro y blanco alrededor (los
        // bordes alargados), también en las esquinas del hueco.
        assert!(px(200, 100)[0] > 200 && px(200, 100)[1] < 60);
        for (x, y) in [(5, 5), (395, 5), (5, 195), (395, 195), (120, 100)] {
            assert!(px(x, y).iter().all(|v| *v > 240), "{x},{y}: {:?}", px(x, y));
        }
        assert_eq!(edge_color(&img), [255, 255, 255]);
    }

    // ── Textos ──

    #[test]
    fn footer_fills_every_placeholder() {
        let mut e = card(&["W"], "Instant");
        e.footer.number = "007".into();
        e.footer.rarity = "M".into();
        e.footer.set_code = "RTS".into();
        e.footer.artist = "S.J.".into();
        e.footer.credit = "Pablo".into();
        e.footer.universe = "Tensura".into();
        e.footer.year = "2026".into();
        let all = "{num}|{rarity}|{original}|{set}|{lang}|{artist}|{credit}|{universe}|{year}|{brush}|{star}";
        e.footer.template.es = all.into();
        e.footer.template.en = format!("{all}|{{num}}|{{otra}}");
        assert_eq!(
            footer_text(&e, DesignLang::Es, "Dusk"),
            "007|M|Dusk|RTS|ES|S.J.|Pablo|Tensura|2026|{PINCEL}|{ESTRELLA}"
        );
        // Cada idioma con su plantilla; una ficha repetida se rellena las dos
        // veces y una que no existe se queda tal cual.
        assert_eq!(
            footer_text(&e, DesignLang::En, ""),
            "007|M||RTS|EN|S.J.|Pablo|Tensura|2026|{PINCEL}|{ESTRELLA}|007|{otra}"
        );
    }

    #[test]
    fn factory_footer_has_two_lines() {
        let e = card(&["W"], "Instant");
        let t = footer_text(&e, DesignLang::Es, "Dusk");
        assert_eq!(t, "0002\tR\tDusk\nAKH • ES\t{PINCEL} ");
    }

    #[test]
    fn universe_year_and_credits_go_right_if_template_omits_them() {
        let mut e = card(&["W"], "Instant");
        e.footer.universe = "Monster Hunter".into();
        e.footer.year = "2026".into();
        e.footer.credit = "Capcom".into();
        let t = footer_text(&e, DesignLang::Es, "");
        assert!(
            t.ends_with("{PINCEL} {>}Monster Hunter · © 2026 Capcom"),
            "{t}"
        );
        // Solo el año.
        e.footer.universe.clear();
        e.footer.credit.clear();
        assert!(footer_text(&e, DesignLang::Es, "").ends_with("{>}© 2026"));
        // Si la plantilla pone alguno, manda ella.
        e.footer.template.es = "{num}\t{year}".into();
        assert_eq!(footer_text(&e, DesignLang::Es, ""), "0002\t2026");
    }

    #[test]
    fn last_footer_column_reaches_the_end() {
        // El de fábrica: tabuladores en 8 y 10,6 mm. En la segunda línea
        // («MH2 • ES» y el artista) el artista llega al final del hueco, no
        // al tabulador que viene detrás (que esa línea no usa).
        let close_to = |l: Vec<(f32, f32)>, e: &[(f32, f32)]| {
            assert_eq!(l.len(), e.len(), "{l:?}");
            for ((a, b), (c, d)) in l.iter().zip(e) {
                assert!(
                    (a - c).abs() < 1e-4 && (b - d).abs() < 1e-4,
                    "{l:?} != {e:?}"
                );
            }
        };
        close_to(
            column_bounds(&[8.0, 10.6], 4.0, 50.0, &[0, 1]),
            &[(4.0, 11.6), (12.0, 54.0)],
        );
        // En la primera, cada una hasta la siguiente.
        close_to(
            column_bounds(&[8.0, 10.6], 4.0, 50.0, &[0, 1, 2]),
            &[(4.0, 11.6), (12.0, 14.2), (14.6, 54.0)],
        );
        // Una columna vacía en medio no cuenta.
        close_to(
            column_bounds(&[8.0, 10.6], 4.0, 50.0, &[0, 2]),
            &[(4.0, 14.2), (14.6, 54.0)],
        );
    }

    #[test]
    fn pack_footer_only_if_collection_has_none() {
        let mut e = card(&["W"], "Instant");
        let mut pack = Pack::factory_default().unwrap().def;
        pack.footer_template
            .insert("en".into(), "{set} • {lang} {num}\t{brush} {artist}".into());
        // Sin el del idioma, el inglés.
        assert_eq!(
            pack_footer(&e, DesignLang::Es, "Dusk", &pack),
            "AKH • ES 0002\t{PINCEL} "
        );
        // La de la colección manda.
        e.footer.template.es = "{num}".into();
        assert_eq!(pack_footer(&e, DesignLang::Es, "Dusk", &pack), "0002");
    }

    #[test]
    fn pack_footer_in_its_language_or_english() {
        let e = card(&["W"], "Instant");
        let mut pack = Pack::factory_default().unwrap().def;
        pack.footer_template
            .insert("en".into(), "EN {lang} {num}".into());
        pack.footer_template
            .insert("es".into(), "ES {lang} {num}".into());
        pack.footer_template
            .insert("fr".into(), "FR {lang} {num}".into());
        assert_eq!(pack_footer(&e, DesignLang::Fr, "Dusk", &pack), "FR FR 0002");
        assert_eq!(pack_footer(&e, DesignLang::De, "Dusk", &pack), "EN DE 0002");
        assert_eq!(pack_footer(&e, DesignLang::Ko, "Dusk", &pack), "EN KR 0002");
        assert_eq!(pack_footer(&e, DesignLang::Es, "Dusk", &pack), "ES ES 0002");
    }

    fn face(p: Option<&str>, t: Option<&str>, l: Option<&str>, d: Option<&str>) -> FaceData {
        FaceData {
            power: p.map(Into::into),
            toughness: t.map(Into::into),
            loyalty: l.map(Into::into),
            defense: d.map(Into::into),
            ..FaceData::default()
        }
    }

    #[test]
    fn power_toughness_loyalty_or_defense() {
        assert_eq!(
            pt_text(&face(Some("2"), Some("3"), None, None)).as_deref(),
            Some("2/3")
        );
        assert_eq!(
            pt_text(&face(Some("*"), Some("1+*"), None, None)).as_deref(),
            Some("*/1+*")
        );
        assert_eq!(
            pt_text(&face(None, None, Some("4"), None)).as_deref(),
            Some("4")
        );
        assert_eq!(
            pt_text(&face(None, None, None, Some("5"))).as_deref(),
            Some("5")
        );
        // La F/R manda sobre la lealtad.
        assert_eq!(
            pt_text(&face(Some("1"), Some("1"), Some("3"), None)).as_deref(),
            Some("1/1")
        );
        // Solo la fuerza no vale: no se pinta media caja.
        assert_eq!(pt_text(&face(Some("2"), None, None, None)), None);
        assert_eq!(pt_text(&FaceData::default()), None);
    }

    #[test]
    fn chaos_goes_before_its_ability_only() {
        let r = "Cuando caminas a este plano, roba.\nSiempre que se desate el caos, gana 2 vidas.";
        assert_eq!(
            with_chaos(r),
            "Cuando caminas a este plano, roba.\n{CHAOS} Siempre que se desate el caos, gana 2 vidas."
        );
        assert_eq!(
            with_chaos("Whenever chaos ensues, draw."),
            "{CHAOS} Whenever chaos ensues, draw."
        );
        assert_eq!(
            with_chaos("Siempre que lances caos, roba."),
            "{CHAOS} Siempre que lances caos, roba."
        );
        // Ya con su símbolo, o con la frase en medio, no se toca.
        assert_eq!(
            with_chaos("{CHAOS} Whenever chaos ensues, draw."),
            "{CHAOS} Whenever chaos ensues, draw."
        );
        assert_eq!(
            with_chaos("Draw. Whenever chaos ensues, draw."),
            "Draw. Whenever chaos ensues, draw."
        );
        assert_eq!(with_chaos(""), "");
    }

    // ── Píxeles ──

    #[test]
    fn rounded_mask_leaves_corners_out() {
        let m = rounded_mask(40, 60, 8.0).unwrap();
        let a = |x: u32, y: u32| m.data()[(y * 40 + x) as usize];
        for (x, y) in [(0, 0), (39, 0), (0, 59), (39, 59)] {
            assert_eq!(a(x, y), 0, "esquina ({x}, {y})");
        }
        assert_eq!(a(20, 30), 255);
        assert_eq!(a(0, 30), 255);
        assert_eq!(a(20, 0), 255);
        assert!(rounded_mask(0, 10, 2.0).is_none());
    }

    #[test]
    fn image_to_pixmap_and_back() {
        let img = RgbaImage::from_fn(5, 4, |x, y| {
            let a = if x == 0 { 0 } else { 255 };
            image::Rgba([(x * 40) as u8, (y * 50) as u8, 7, a])
        });
        let roundtrip = from_pixmap(&to_pixmap(&img).unwrap());
        for (p, q) in img.pixels().zip(roundtrip.pixels()) {
            if p.0[3] == 255 {
                assert_eq!(p, q);
            } else {
                assert_eq!(q.0[3], 0);
            }
        }
    }

    #[test]
    fn zero_pixel_canvas_has_at_least_one() {
        let l = Canvas::create(63.0, 88.0, 0, 0).unwrap();
        assert_eq!((l.px.width(), l.px.height()), (1, 1));
        let l = Canvas::create(63.0, 88.0, 630, 880).unwrap();
        assert_eq!((l.x(1.0), l.y(1.0)), (10.0, 10.0));
    }
}
