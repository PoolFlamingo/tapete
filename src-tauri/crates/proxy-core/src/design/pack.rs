//! **Frame packs**: what each card style is like. A pack is a
//! `pack.json` and its layers, SVG or PNG (image frames, one per color). The house one
//! (`builtin`) goes inside the app and is written in this same format, so a pack made by anyone
//! works the same. The format is documented in `docs/frame-packs.md`. Packs of versions 1 to 3,
//! with Spanish names, keep loading (serde aliases here, identifiers in `pack_legacy`).
//!
//! - Measures in **millimeters** on the 63×88 card; the engine scales them
//!   to the card size and the output pixels.
//! - SVG layers have `{{name}}` variables that the engine fills in before
//!   painting them: palette colors, the geometry of the growing rules box
//!   and the gradients (`{{defs}}`).
//! - Slots can use simple expressions with those variables
//!   (`"yType+1.5"`).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::pack_legacy as legacy;

/// Version of the format this app understands.
/// Version 2 (2026-10-19) brings own styles, variants, symbols, labels,
/// text colors, background layers, `pixel` scaling and blends: an earlier
/// app rejects a pack that uses them instead of painting it wrong without warning.
/// Version 3 adds to PNG layers the fragment (`from`) and the mask (`mask`), and
/// the condition on the chosen rules box (`when.textBox`). Version 4 renames everything to
/// English: field names, values, identifiers (slots, font roles, layouts…) and template variables.
pub const PACK_VERSION: u32 = 4;

/// What can fail when loading a pack (codes, not prose).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PackError {
    #[error("pack.json cannot be understood: {0}")]
    Json(String),
    #[error("unsupported pack version: {0}")]
    Version(u32),
    #[error("missing file {0}")]
    MissingFile(String),
    #[error("missing slot {slot} in style {style}")]
    MissingSlot { style: String, slot: String },
    #[error("missing style {0}")]
    MissingStyle(String),
    #[error("badly written color: {0}")]
    Color(String),
    #[error("invalid expression: {0}")]
    Expression(String),
}

/// A number or an expression with variables (`"yType+1.5"`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum NumExpr {
    Num(f32),
    Expr(String),
}

impl NumExpr {
    pub fn evaluate(&self, vars: &BTreeMap<&str, f32>) -> Result<f32, PackError> {
        match self {
            NumExpr::Num(n) => Ok(*n),
            NumExpr::Expr(e) => evaluate(e, vars),
        }
    }
}

/// Addition and subtraction of numbers and variables, without parentheses.
pub fn evaluate(e: &str, vars: &BTreeMap<&str, f32>) -> Result<f32, PackError> {
    let mut total = 0.0;
    let mut sign = 1.0;
    let mut current = String::new();
    let close = |current: &mut String, sign: f32, total: &mut f32| -> Result<(), PackError> {
        let t = current.trim();
        if t.is_empty() {
            return Err(PackError::Expression(e.to_string()));
        }
        let v = match t.parse::<f32>() {
            Ok(n) => n,
            Err(_) => *vars
                .get(t)
                .ok_or_else(|| PackError::Expression(e.to_string()))?,
        };
        *total += sign * v;
        current.clear();
        Ok(())
    };
    for c in e.chars() {
        match c {
            '+' | '-' if !current.trim().is_empty() => {
                close(&mut current, sign, &mut total)?;
                sign = if c == '+' { 1.0 } else { -1.0 };
            }
            c => current.push(c),
        }
    }
    close(&mut current, sign, &mut total)?;
    Ok(total)
}

/// A color of a palette.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaletteDef {
    /// Highlight, body and shadow of the frame (vertical gradient).
    #[serde(alias = "claro")]
    pub light: String,
    #[serde(alias = "medio")]
    pub mid: String,
    #[serde(alias = "oscuro")]
    pub dark: String,
    /// Tint of the translucent rules box (borderless).
    #[serde(alias = "tinte")]
    pub tint: String,
    /// Light rules box (classic, extended) and its ink.
    #[serde(alias = "caja")]
    pub text_box: String,
    #[serde(alias = "tinta")]
    pub ink: String,
}

/// The font of a role (title, rules…).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontDef {
    #[serde(alias = "familia")]
    pub family: String,
    #[serde(default = "normal_weight")]
    #[serde(alias = "peso")]
    pub weight: f32,
    /// Cap height / size of this font (to measure text by the
    /// height of capital letters, which is what one sees).
    #[serde(alias = "mayuscula")]
    pub cap_height: f32,
}

fn normal_weight() -> f32 {
    400.0
}

/// When a layer is painted.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Condition {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "corona")]
    pub crown: Option<bool>,
    /// Has power/toughness.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "fr")]
    pub pt: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "cinta")]
    pub ribbon: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "emblema")]
    pub emblem: Option<bool>,
    /// Any of these card types (in English and lowercase: `land`,
    /// `creature`, `planeswalker`, `artifact`, `enchantment`, `instant`,
    /// `sorcery`, `battle`, `token`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "tipo")]
    pub card_type: Option<Vec<String>>,
    /// Basic land (or not).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "basica")]
    pub basic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "legendaria")]
    pub legendary: Option<bool>,
    /// How many colors the card has, as a range `[min, max]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "colores")]
    pub colors: Option<[u8; 2]>,
    /// How many symbols the cost has, as a range (`[3, 3]`: only with three).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "simbolos")]
    pub symbols: Option<[u8; 2]>,
    /// The style variant the user has chosen (`variants`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "variante")]
    pub variant: Option<String>,
    /// Any of these rules boxes chosen in the design (`auto`,
    /// `dark`, `light`, `tint`): the parchment of the Original borderless only
    /// with the automatic or the light one, so that the dark and tinted ones still
    /// let the art show through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "caja")]
    pub text_box: Option<Vec<String>>,
    /// The face has text in the box (rules or flavor, in the language being
    /// painted): the Original token without text is left without a box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "reglas")]
    pub rules: Option<bool>,
}

/// What is known about the card being painted, for the conditions (`when`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facts {
    pub crown: bool,
    pub pt: bool,
    pub ribbon: bool,
    pub emblem: bool,
    /// The types (in English and lowercase).
    pub types: Vec<String>,
    pub basic: bool,
    pub legendary: bool,
    pub colors: u8,
    pub symbols: u8,
    pub variant: Option<String>,
    /// The design's rules box (`auto`, `dark`, `light` or `tint`).
    pub text_box: String,
    /// There are rules or flavor to paint.
    pub rules: bool,
}

impl Condition {
    /// Is it met with these facts? What the condition does not ask for is fine.
    pub fn holds(&self, h: &Facts) -> bool {
        let same = |asks: Option<bool>, has: bool| asks.is_none_or(|p| p == has);
        let range = |asks: Option<[u8; 2]>, has: u8| asks.is_none_or(|[a, b]| has >= a && has <= b);
        same(self.crown, h.crown)
            && same(self.pt, h.pt)
            && same(self.ribbon, h.ribbon)
            && same(self.emblem, h.emblem)
            && same(self.basic, h.basic)
            && same(self.legendary, h.legendary)
            && same(self.rules, h.rules)
            && range(self.colors, h.colors)
            && range(self.symbols, h.symbols)
            && self.card_type.as_ref().is_none_or(|t| {
                t.iter()
                    .any(|x| h.types.iter().any(|y| y.eq_ignore_ascii_case(x)))
            })
            && self
                .variant
                .as_ref()
                .is_none_or(|v| h.variant.as_deref() == Some(v.as_str()))
            && self
                .text_box
                .as_ref()
                .is_none_or(|c| c.contains(&h.text_box))
    }
}

/// A rectangle in mm.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// A rectangle in mm whose sides can be expressions (`"yType-1.3"`):
/// the area of a layer that moves with the growing rules box.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AreaExpr {
    pub x: NumExpr,
    pub y: NumExpr,
    pub w: NumExpr,
    pub h: NumExpr,
}

impl AreaExpr {
    /// The area in mm with the card's variables (missing ones, error).
    pub fn evaluate(&self, vars: &BTreeMap<&str, f32>) -> Result<Area, PackError> {
        Ok(Area {
            x: self.x.evaluate(vars)?,
            y: self.y.evaluate(vars)?,
            w: self.w.evaluate(vars)?,
            h: self.h.evaluate(vars)?,
        })
    }
}

/// How a PNG layer is rescaled to its size on the card.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scaling {
    /// Smooth (Lanczos3): for painted or photographed frames.
    #[default]
    #[serde(alias = "suave")]
    Smooth,
    /// For pixel art: when enlarging, each pixel is repeated (nearest neighbor);
    /// when reducing, the average of what each pixel covers. No halos and no
    /// blurred edges.
    Pixel,
}

/// How a layer is blended with what is below.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LayerBlend {
    #[default]
    Normal,
    /// The darker of the two stays (Photoshop's "Darken": the scan
    /// lines of an old monitor).
    #[serde(alias = "oscurecer")]
    Darken,
    /// Multiply.
    #[serde(alias = "multiplicar")]
    Multiply,
}

/// A layer of the frame: an SVG (with variables) or a PNG image.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    /// Path of the SVG inside the pack.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub svg: String,
    /// Path of a PNG inside the pack. `{color}` is replaced with the letter of the
    /// frame color (see `colors`): `m15/m15Frame{color}.png`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub png: Option<String>,
    /// Where the PNG goes (stretched to that area); without it, the whole card. Its
    /// sides accept the variables of the growing box (`yType`, `yRules`,
    /// `rulesHeight`). Called `area` in `pack.json` (`en` before version 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "area", alias = "en")]
    pub en: Option<AreaExpr>,
    /// Stretch only the middle: the mm at the top and bottom (at the scale
    /// of its width) are painted without distortion and what is in between is stretched
    /// to the height of the area. For growing pixel art boxes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "tramos")]
    pub slices: Option<[f32; 2]>,
    /// Only this fragment of the PNG: a rectangle in mm measured as if the image
    /// covered the whole card. Without `area`, it goes in that same place on the
    /// card; with it, stretched to that area. To take a piece from another
    /// frame (the parchment of the classic rules box on the borderless).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "desde")]
    pub from: Option<AreaExpr>,
    /// A card-sized PNG of the pack whose transparency clips
    /// the layer (Card Conjurer's masks: only the type bar). With
    /// `from`, the same fragment of the mask is clipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "mascara")]
    pub mask: Option<String>,
    /// It is not an image: the tint of the rules box goes here (in its
    /// `area`) when the design asks for one (dark, light or another tint). For
    /// image frames, which bring the box painted; with it, the rules
    /// text changes color so that it can be read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[serde(alias = "cajaReglas")]
    pub rules_box_tint: bool,
    /// Color letters of this layer's own (palette → `{color}` text);
    /// whatever it does not say, like the pack.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(alias = "colores")]
    pub colors: BTreeMap<String, String>,
    #[serde(default)]
    #[serde(alias = "si")]
    pub when: Condition,
    /// How the PNG is rescaled (if it does not say, like the pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "escalado")]
    pub scaling: Option<Scaling>,
    /// How it is blended with what is below.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "mezcla")]
    pub blend: Option<LayerBlend>,
    /// Opacity of the PNG (0–1; initially, full): Balatro's scanline goes
    /// at 5 %.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "opacidad")]
    pub opacity: Option<f32>,
}

impl Layer {
    /// The PNG path for palette `key` (`W`, `gold`…), if it is a PNG one.
    /// `{color1}` and `{color2}` are the card's first and second color
    /// (in WUBRG order; without colors, the colorless letter; with only
    /// one, both the same): the color squares next to the title.
    pub fn png_for(&self, pack: &PackDef, key: &str, colors: &[String]) -> Option<String> {
        let template = self.png.as_ref()?;
        let letter_for = |key: &str| -> String {
            self.colors
                .get(key)
                .or_else(|| pack.colors.get(key))
                .cloned()
                .unwrap_or_else(|| default_color_letter(key).to_string())
        };
        let first = colors
            .first()
            .map_or_else(|| letter_for("colorless"), |c| letter_for(c));
        let second = colors
            .get(1)
            .map_or_else(|| first.clone(), |c| letter_for(c));
        Some(
            template
                .replace("{color}", &letter_for(key))
                .replace("{color1}", &first)
                .replace("{color2}", &second),
        )
    }
}

/// The letter of each palette if the pack does not say otherwise (Card Conjurer's).
pub fn default_color_letter(key: &str) -> &str {
    match key {
        "gold" => "M",
        "artifact" => "A",
        "land" => "L",
        "colorless" => "C",
        other => other,
    }
}

/// Alignment of a text in its slot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SlotAlign {
    #[default]
    #[serde(alias = "inicio")]
    Start,
    #[serde(alias = "centro")]
    Center,
    #[serde(alias = "fin")]
    End,
}

/// A rectangle of the card, with what is written in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameSlot {
    pub x: NumExpr,
    pub y: NumExpr,
    pub w: NumExpr,
    pub h: NumExpr,
    /// Font role (`titulo`, `tipo`, `reglas`, `fr`, `pie`, `cinta`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "rol")]
    pub role: Option<String>,
    /// Cap height in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "mayuscula")]
    pub cap_height: Option<f32>,
    /// Text color: `#rrggbb[aa]` or a variable (`{{tintaCaja}}`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default)]
    #[serde(alias = "alinear")]
    pub align: SlotAlign,
    #[serde(default)]
    #[serde(alias = "sombra")]
    pub shadow: bool,
    /// Tab stops in mm from the left edge (footer).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<f32>,
    /// Separation between lines in mm (two-line footer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "interlinea")]
    pub line_spacing: Option<f32>,
    /// Small caps (token titles).
    #[serde(default)]
    #[serde(alias = "versalitas")]
    pub small_caps: bool,
    /// All uppercase (the titles of some frames).
    #[serde(default)]
    #[serde(alias = "mayusculas")]
    pub uppercase: bool,
    /// Where the text goes vertically in a fixed box (the rules): initially,
    /// centered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "alinearV")]
    pub vertical_align: Option<SlotAlign>,
    /// In the `label` slot, what it holds: `rarity` (initially),
    /// `supertype` ("Legendary") or `landSubtype` ("Mountain").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "contenido")]
    pub content: Option<String>,
}

/// A label of the type line (the pack's `labels`, by value:
/// `common`, `uncommon`, `rare`, `mythic`, `special`, `bonus`, `legendary`,
/// `plains`…).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelDef {
    /// The text per language (`es`, `en`). Without that of the language, the English one.
    #[serde(default)]
    #[serde(alias = "texto")]
    pub text: BTreeMap<String, String>,
    /// The background: a PNG of the pack (stretched to the slot) or a color.
    #[serde(alias = "fondo")]
    pub background: String,
    /// The text color (if not, the slot's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// How the section badges (loyalty, chapters,
/// levels) are painted in a pack.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BadgesDef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "fondo")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "borde")]
    pub border: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "texto")]
    pub text: Option<String>,
    /// A PNG of the pack instead of the shape of the loyalty badge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "pngLealtad")]
    pub loyalty_png: Option<String>,
    /// Own colors for the level ones (leveler, station): on printed
    /// cards they are light even if loyalty and chapters are dark.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "nivel")]
    pub level: Option<BadgeSkin>,
}

/// The colors of a badge class; whatever it does not say, like the others.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BadgeSkin {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "fondo")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "borde")]
    pub border: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "texto")]
    pub text: Option<String>,
}

/// The growing rules box (§3.7 of the plan): from `minHeight` to `maxHeight`
/// with the bottom edge fixed at `bottom`. The type bar goes above.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrowingBox {
    /// Where the bottom edge of the box is (mm). Called `bottom` in `pack.json`.
    #[serde(rename = "bottom", alias = "fondo")]
    pub background: f32,
    #[serde(alias = "altoMin")]
    pub min_height: f32,
    #[serde(alias = "altoMax")]
    pub max_height: f32,
    #[serde(alias = "barraTipo")]
    pub type_bar: f32,
    #[serde(alias = "padArriba")]
    pub pad_top: f32,
    #[serde(alias = "padAbajo")]
    pub pad_bottom: f32,
    /// How far the box grows (mm) before shrinking the font a bit (down to
    /// 75 %): this way a long text does not eat the art. Without it, the box grows
    /// up to `maxHeight` with the full font.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "altoComodo")]
    pub comfort_height: Option<f32>,
    /// The box always measures `maxHeight` as long as the user does not ask for the height
    /// according to the text (fine tuning `rulesBoxDynamic`). Without this, by default
    /// it adapts to the text.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[serde(alias = "fijaDeSerie")]
    pub fixed_by_default: bool,
}

/// Which rules box the style has by default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DefaultBox {
    /// Translucent and tinted with the card's color (borderless).
    #[default]
    #[serde(alias = "tinte")]
    Tint,
    /// Light and opaque (classic, extended).
    #[serde(alias = "clara")]
    Light,
}

/// Changes of a layout (token…) over the style.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutDef {
    /// Another window for the art (the tall variant shortens it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "arte")]
    pub art: Option<FrameSlot>,
    /// Another growing rules box (the tall variant lets it grow more).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "caja")]
    pub text_box: Option<GrowingBox>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "capas")]
    pub layers: Option<Vec<Layer>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "fondo")]
    pub background: Option<Vec<Layer>>,
    #[serde(default)]
    #[serde(alias = "huecos")]
    pub slots: BTreeMap<String, FrameSlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleDef {
    /// Canvas size in mm (`[width, height]`); without it, 63×88. Landscape
    /// layouts (battle, plane) have their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "tamano")]
    pub size: Option<[f32; 2]>,
    /// Where the art goes.
    #[serde(alias = "arte")]
    pub art: FrameSlot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "caja")]
    pub text_box: Option<GrowingBox>,
    #[serde(default)]
    #[serde(alias = "cajaPorDefecto")]
    pub default_box: DefaultBox,
    #[serde(alias = "capas")]
    pub layers: Vec<Layer>,
    /// Layers that go **below** the art (the background of the art
    /// window, which shows through art with transparency).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(alias = "fondo")]
    pub background: Vec<Layer>,
    #[serde(alias = "huecos")]
    pub slots: BTreeMap<String, FrameSlot>,
    #[serde(default)]
    pub layouts: BTreeMap<String, LayoutDef>,
    /// Radius of the card corners on screen (mm).
    #[serde(default = "default_radius")]
    #[serde(alias = "radio")]
    pub radius: f32,
    /// Do legendaries have a crown without asking for it? If it does not say, only on
    /// borderless (like the house pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "coronaLegendaria")]
    pub legendary_crown: Option<bool>,
    /// How much (mm) the bottom edge of the art fades to black
    /// (the house extended one, so that it does not end abruptly). The fine
    /// tuning of the card or the collection changes it.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[serde(alias = "difuminadoArte")]
    pub art_fade: f32,
    /// How much (mm) the art continues below its slot, fading away
    /// (the fade extension). It goes with `difuminadoArte`: if the fine
    /// tuning sets its own fade, the extension is its own (or none).
    #[serde(default, skip_serializing_if = "is_zero")]
    #[serde(alias = "extensionDifuminado")]
    pub art_fade_extension: f32,
    /// The art window: outside it, black, with the corners
    /// rounded to its radius (or to the fine tuning's). Painted on top
    /// of the art and below the layers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "ventanaArte")]
    pub art_window: Option<ArtWindow>,
    /// The name shown for a pack's own style, per language
    /// (`{"es": "Tarot", "en": "Tarot"}`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(alias = "nombre")]
    pub name: BTreeMap<String, String>,
    /// In a pack's own style (not one of the four stock ones), which
    /// stock one it inherits behavior from (`borderless`, `extended`,
    /// `classic` or `fullArt`): what the engine decides by style (rounded
    /// corners, landscape symbol…) and which style it falls back to if the pack is not
    /// there. If it does not say, `classic`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// Variants the user chooses (id → name per language): they turn on the
    /// layers with `when.variant` and, if there is a layout with its same id, that one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(alias = "variantes")]
    pub variants: BTreeMap<String, BTreeMap<String, String>>,
    /// Layouts chosen by the card (the first rule that is met):
    /// `[{"when": {"cardType": ["land"], "basic": false}, "layout": "nonbasic"}]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(alias = "layoutSi")]
    pub layout_rules: Vec<LayoutRule>,
}

/// A layout of the style that applies when the card meets a condition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutRule {
    #[serde(alias = "si")]
    pub when: Condition,
    pub layout: String,
}

/// The stock styles (those of `DesignStyle`).
pub const STOCK_STYLES: &[&str] = &["borderless", "extended", "classic", "fullArt"];

/// The art window (mm).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtWindow {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(alias = "radio")]
    pub radius: f32,
    /// Only the bottom corners (the top ones are the card's).
    #[serde(default)]
    #[serde(alias = "soloAbajo")]
    pub bottom_only: bool,
    /// Areas (mm: `[x, y, width, height]`) where the window curve comes
    /// drawn in an image layer: with a radius in the fine tuning,
    /// the art (or the black) is painted again there on top of the layers,
    /// so that the corner ends up with that radius, larger or smaller.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(alias = "repintar")]
    pub repaint: Vec<[f32; 4]>,
    /// After how many layers it is repainted (so as not to cover those on top, like the
    /// P/T box). If it does not say, after all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "repintarTras")]
    pub repaint_after: Option<usize>,
}

fn default_radius() -> f32 {
    3.0
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// The `pack.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackDef {
    pub id: String,
    #[serde(alias = "nombre")]
    pub name: String,
    pub version: u32,
    #[serde(alias = "paletas")]
    pub palettes: BTreeMap<String, PaletteDef>,
    #[serde(alias = "letras")]
    pub fonts: BTreeMap<String, FontDef>,
    #[serde(alias = "estilos")]
    pub styles: BTreeMap<String, StyleDef>,
    /// Complete layouts valid for any style (saga, battle,
    /// plane…): used when the style does not bring its own in `layouts`.
    #[serde(default)]
    pub layouts: BTreeMap<String, StyleDef>,
    /// What is put in `{color}` of the PNG layers for each palette (`W`,
    /// `gold`…). Whatever is not said: `W U B R G`, `M`, `A`, `L` and `C`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(alias = "colores")]
    pub colors: BTreeMap<String, String>,
    /// Where the images come from, to say so in the app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "origen")]
    pub origin: Option<String>,
    /// How its PNG layers are rescaled if the layer does not say otherwise
    /// (`pixel` for a pixel art pack).
    #[serde(default)]
    #[serde(alias = "escalado")]
    pub scaling: Scaling,
    /// Own symbols (code without braces → path of an SVG or PNG of the pack):
    /// they override Scryfall's in the cost and in the text (`"W"`, `"2"`,
    /// `"T"`…). Those it does not bring, Scryfall's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(alias = "simbolos")]
    pub symbols: BTreeMap<String, String>,
    /// The labels of the type line (`label` slot), by value.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(alias = "etiquetas")]
    pub labels: BTreeMap<String, LabelDef>,
    /// The colors (and the loyalty image) of the badges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "insignias")]
    pub badges: Option<BadgesDef>,
    /// Colors inside the rules: what is marked with `[[…]]` and the ability
    /// words. Without them, everything in the normal color (and without the marks).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "coloresTexto")]
    pub text_colors: Option<TextColors>,
    /// Characters its font does not have and what they are replaced with when writing
    /// with this pack (`{"—": "-"}`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(alias = "sustituir")]
    pub substitutions: BTreeMap<String, String>,
    /// This pack's factory footer per language (`es`, `en`), with the same
    /// keys as that of collections (`{num}`, `{set}`…). Only when the
    /// collection does not set its own.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[serde(alias = "plantillaPie")]
    pub footer_template: BTreeMap<String, String>,
    /// Separation between the cost symbols, in proportion to their side (initially,
    /// 0.05).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "separacionCoste")]
    pub cost_spacing: Option<f32>,
    /// The own style that acts as stock style when the pack does not bring the
    /// one the card asks for (see `Pack::substitute_for`). If it does not say, the first
    /// (by id) of those based on that stock style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "estiloPorDefecto")]
    pub default_style: Option<String>,
}

/// The rules text colors of a pack.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextColors {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "resalte")]
    pub highlight: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "habilidad")]
    pub ability: Option<String>,
}

/// A loaded pack: the definition and its files.
#[derive(Debug, Clone)]
pub struct Pack {
    pub def: PackDef,
    pub files: BTreeMap<String, String>,
    /// The PNGs of the image layers, as they are (decoded when used).
    pub images: BTreeMap<String, Arc<Vec<u8>>>,
    /// Fingerprint of the whole pack (goes into the render fingerprint).
    pub fingerprint: String,
    /// Its own symbols, already loaded (if it brings any).
    pub symbols: Option<Arc<super::symbols::CustomSymbols>>,
}

/// The slots every style has to have.
pub const REQUIRED_SLOTS: &[&str] = &["title", "type", "rules", "footer"];
/// The palettes the engine picks on its own.
pub const PALETTES: &[&str] = &[
    "W",
    "U",
    "B",
    "R",
    "G",
    "gold",
    "artifact",
    "land",
    "colorless",
];
/// The font roles.
pub const ROLES: &[&str] = &["title", "type", "rules", "pt", "footer", "ribbon"];

/// `#rgb`, `#rrggbb` or `#rrggbbaa`?
pub fn is_valid_color(c: &str) -> bool {
    let Some(h) = c.strip_prefix('#') else {
        return false;
    };
    matches!(h.len(), 3 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit())
}

/// A `#rrggbb[aa]` color to RGBA.
pub fn rgba(c: &str) -> Option<[u8; 4]> {
    let h = c.strip_prefix('#')?;
    let n = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        3 => {
            let d = |i: usize| u8::from_str_radix(&h[i..=i].repeat(2), 16).ok();
            Some([d(0)?, d(1)?, d(2)?, 255])
        }
        6 => Some([n(0)?, n(2)?, n(4)?, 255]),
        8 => Some([n(0)?, n(2)?, n(4)?, n(6)?]),
        _ => None,
    }
}

impl Pack {
    /// Loads and validates a pack from its files (relative path → contents).
    pub fn load(files: BTreeMap<String, String>) -> Result<Pack, PackError> {
        Pack::load_with_images(files, BTreeMap::new())
    }

    /// Like `load`, with the PNGs of the image layers.
    pub fn load_with_images(
        files: BTreeMap<String, String>,
        images: BTreeMap<String, Arc<Vec<u8>>>,
    ) -> Result<Pack, PackError> {
        let json = files
            .get("pack.json")
            .ok_or_else(|| PackError::MissingFile("pack.json".into()))?;
        let mut def: PackDef =
            serde_json::from_str(json).map_err(|e| PackError::Json(e.to_string()))?;
        if def.version == 0 || def.version > PACK_VERSION {
            return Err(PackError::Version(def.version));
        }
        let old_names = def.version < legacy::ENGLISH_VERSION;
        if old_names {
            legacy::upgrade(&mut def);
        }
        for (name, p) in &def.palettes {
            for c in [&p.light, &p.mid, &p.dark, &p.tint, &p.text_box, &p.ink] {
                if !is_valid_color(c) {
                    return Err(PackError::Color(format!("{name}: {c}")));
                }
            }
        }
        for p in PALETTES {
            if !def.palettes.contains_key(*p) {
                return Err(PackError::Color(format!("missing palette {p}")));
            }
        }
        // The label backgrounds and the loyalty badge image.
        let requested_images = def
            .labels
            .values()
            .map(|e| &e.background)
            .filter(|f| f.ends_with(".png"))
            .chain(def.badges.iter().flat_map(|i| i.loyalty_png.iter()));
        for path in requested_images {
            if !images.contains_key(path) {
                return Err(PackError::MissingFile(path.clone()));
            }
        }
        for e in def.labels.values() {
            for c in std::iter::once(&e.background)
                .filter(|f| !f.ends_with(".png"))
                .chain(e.color.iter())
            {
                if !is_valid_color(c) {
                    return Err(PackError::Color(c.clone()));
                }
            }
        }
        if let Some(d) = &def.default_style {
            if !def.styles.contains_key(d) || STOCK_STYLES.contains(&d.as_str()) {
                return Err(PackError::Json(format!(
                    "the default style is not one of the pack's own styles: {d}"
                )));
            }
        }
        for (name, e) in &def.styles {
            if let Some(b) = &e.base {
                if !STOCK_STYLES.contains(&b.as_str()) {
                    return Err(PackError::Json(format!(
                        "style {name} has a base that does not exist: {b}"
                    )));
                }
            }
            for h in REQUIRED_SLOTS {
                if !e.slots.contains_key(*h) {
                    // With the name the pack itself uses.
                    let slot = if old_names {
                        legacy::old_name(legacy::SLOTS, h)
                    } else {
                        h
                    };
                    return Err(PackError::MissingSlot {
                        style: name.clone(),
                        slot: slot.into(),
                    });
                }
            }
            let layers = e
                .layers
                .iter()
                .chain(e.background.iter())
                .chain(e.layouts.values().flat_map(|l| l.layers.iter().flatten()))
                .chain(
                    e.layouts
                        .values()
                        .flat_map(|l| l.background.iter().flatten()),
                );
            for c in layers {
                check_layer(c, &def, &files, &images)?;
            }
            for h in e
                .slots
                .values()
                .chain(e.layouts.values().flat_map(|l| l.slots.values()))
            {
                if let Some(c) = &h.color {
                    if !c.starts_with("{{") && !is_valid_color(c) {
                        return Err(PackError::Color(c.clone()));
                    }
                }
            }
        }
        for (name, e) in &def.layouts {
            for c in &e.layers {
                check_layer(c, &def, &files, &images)?;
            }
            for h in e.slots.values() {
                if let Some(c) = &h.color {
                    if !c.starts_with("{{") && !is_valid_color(c) {
                        return Err(PackError::Color(format!("{name}: {c}")));
                    }
                }
            }
        }
        let mut h = Sha256::new();
        for (k, v) in &files {
            h.update(k.as_bytes());
            h.update([0]);
            h.update(v.as_bytes());
            h.update([0]);
        }
        for (k, v) in &images {
            h.update(k.as_bytes());
            h.update([0]);
            h.update(v.as_slice());
            h.update([0]);
        }
        // For a stock style it does not bring, a pack with own styles paints it
        // with one of its own (`substitute_for`; before, with the house one): only
        // the cards of those packs are repainted.
        let missing_stock = STOCK_STYLES.iter().any(|s| !def.styles.contains_key(*s));
        let has_own_styles = def
            .styles
            .keys()
            .any(|id| !STOCK_STYLES.contains(&id.as_str()));
        if missing_stock && has_own_styles {
            h.update(b"|sustituto-propio");
        }
        let fingerprint = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        let symbols = if def.symbols.is_empty() {
            None
        } else {
            let mut s = super::symbols::CustomSymbols::empty(def.scaling == Scaling::Pixel);
            for (code, path) in &def.symbols {
                let r = if path.ends_with(".svg") {
                    let svg = files
                        .get(path)
                        .ok_or_else(|| PackError::MissingFile(path.clone()))?;
                    s.load_svg(code, svg.as_bytes())
                } else {
                    let png = images
                        .get(path)
                        .ok_or_else(|| PackError::MissingFile(path.clone()))?;
                    s.load_png(code, png)
                };
                r.map_err(|e| PackError::Json(e.to_string()))?;
            }
            Some(Arc::new(s))
        };
        Ok(Pack {
            def,
            files,
            images,
            fingerprint,
            symbols,
        })
    }

    /// The house pack, loaded once (for what an imported pack does not
    /// bring: the Phase 5 layouts in earlier packs).
    pub fn shared_factory_default() -> Option<&'static Pack> {
        static FACTORY: std::sync::LazyLock<Option<Pack>> =
            std::sync::LazyLock::new(|| Pack::factory_default().ok());
        FACTORY.as_ref()
    }

    /// The house pack, inside the app.
    pub fn factory_default() -> Result<Pack, PackError> {
        let files = BUILTIN
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        Pack::load(files)
    }

    /// A complete layout of the pack (`saga`, `battle`…), if it brings it.
    pub fn layout(&self, name: &str) -> Option<&StyleDef> {
        self.def.layouts.get(name)
    }

    pub fn style(&self, name: &str) -> Result<&StyleDef, PackError> {
        self.def
            .styles
            .get(self.style_id(name))
            .ok_or_else(|| PackError::MissingStyle(name.into()))
    }

    /// The id this pack has for style `id`: itself or, for a style Tapete's own packs renamed
    /// (`tierra` and `land` in Balatro), whichever of the two the pack brings.
    pub fn style_id<'a>(&'a self, id: &'a str) -> &'a str {
        match self.other_style_id(id) {
            Some(other) if !self.def.styles.contains_key(id) => other,
            _ => id,
        }
    }

    /// The other id a renamed style also answers to (decks may name either).
    pub fn other_style_id(&self, id: &str) -> Option<&'static str> {
        legacy::other_style_id(&self.def.id, id)
    }

    /// Whether its identifiers are the Spanish ones of versions 1 to 3: its templates are then
    /// painted with the gradients they know.
    pub(super) fn has_old_names(&self) -> bool {
        self.def.version < legacy::ENGLISH_VERSION
    }

    /// The own style stock style `stock` is painted with if the
    /// pack does not bring it: one based on it (`defaultStyle` if it is one of
    /// those; if not, the first by id) or, if none, `defaultStyle`.
    /// This way a themed pack (Balatro) always paints with its frames and not with
    /// the house ones. `None` if the pack brings the stock one or has none of its own.
    pub fn substitute_for(&self, stock_style: &str) -> Option<&str> {
        if self.def.styles.contains_key(stock_style) {
            return None;
        }
        let fallback = self.def.default_style.as_deref();
        let based: Vec<&str> = self
            .def
            .styles
            .iter()
            .filter(|(id, e)| {
                !STOCK_STYLES.contains(&id.as_str())
                    && e.base.as_deref().unwrap_or("classic") == stock_style
            })
            .map(|(id, _)| id.as_str())
            .collect();
        fallback
            .filter(|d| based.contains(d))
            .or_else(|| based.first().copied())
            .or(fallback)
    }
}

/// A layer is SVG or PNG, and what it names is in the pack (the PNGs, for
/// each color that may apply).
fn check_layer(
    c: &Layer,
    def: &PackDef,
    files: &BTreeMap<String, String>,
    images: &BTreeMap<String, Arc<Vec<u8>>>,
) -> Result<(), PackError> {
    if c.rules_box_tint {
        return if c.png.is_none() && c.svg.is_empty() && c.en.is_some() {
            Ok(())
        } else {
            Err(PackError::Json(
                "the rules box goes alone and with its area".into(),
            ))
        };
    }
    // The fragment and the mask belong to PNGs, and are not mixed with slices.
    if (c.from.is_some() || c.mask.is_some()) && (c.png.is_none() || c.slices.is_some()) {
        return Err(PackError::Json(
            "a fragment and a mask go in png layers without slices".into(),
        ));
    }
    if let Some(m) = &c.mask {
        if !images.contains_key(m) {
            return Err(PackError::MissingFile(m.clone()));
        }
    }
    match (&c.png, c.svg.is_empty()) {
        (None, false) => {
            if !files.contains_key(&c.svg) {
                return Err(PackError::MissingFile(c.svg.clone()));
            }
        }
        (Some(_), true) => {
            // Each palette and, if the path has `{color1}`/`{color2}`, each color.
            let colors: Vec<Vec<String>> = std::iter::once(Vec::new())
                .chain(["W", "U", "B", "R", "G"].map(|c| vec![c.to_string()]))
                .collect();
            for key in PALETTES {
                for cs in &colors {
                    if let Some(path) = c.png_for(def, key, cs) {
                        if !images.contains_key(&path) {
                            return Err(PackError::MissingFile(path));
                        }
                    }
                }
            }
        }
        // Both or neither: it is not known what to paint.
        _ => {
            return Err(PackError::Json(
                "layer with both svg and png, or with neither".into(),
            ))
        }
    }
    Ok(())
}

/// Fills in the `{{x}}` variables of a template. Those that are not there are
/// left empty.
pub fn fill_template(template: &str, vars: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(template.len() + 256);
    let mut rest = template;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after_open = &rest[i + 2..];
        match after_open.find("}}") {
            Some(f) => {
                let name = after_open[..f].trim();
                if let Some(expr) = name.strip_prefix('=') {
                    // `{{= 56.25 - subeCaja}}`: the calculation with the variables
                    // that are numbers (the custom-sized rules box).
                    let nums: BTreeMap<&str, f32> = vars
                        .iter()
                        .filter_map(|(k, v)| Some((k.as_str(), v.parse::<f32>().ok()?)))
                        .collect();
                    if let Ok(v) = evaluate(expr, &nums) {
                        out.push_str(&format!("{v}"));
                    }
                } else if let Some(v) = vars.get(name) {
                    out.push_str(v);
                }
                rest = &after_open[f + 2..];
            }
            None => {
                out.push_str(&rest[i..]);
                return out;
            }
        }
    }
    out.push_str(rest);
    out
}

macro_rules! file {
    ($path:literal) => {
        (
            $path,
            include_str!(concat!("../../assets/frames/builtin/", $path)),
        )
    };
}

/// The files of the house pack.
const BUILTIN: &[(&str, &str)] = &[
    file!("pack.json"),
    file!("borderless/mask.svg"),
    file!("borderless/crown.svg"),
    file!("borderless/title.svg"),
    file!("borderless/ribbon.svg"),
    file!("borderless/rules.svg"),
    file!("borderless/pt.svg"),
    file!("extended/frame.svg"),
    file!("extended/frame-tall.svg"),
    file!("extended/ribbon.svg"),
    file!("extended/crown.svg"),
    file!("extended/pt.svg"),
    file!("classic/frame.svg"),
    file!("classic/frame-tall.svg"),
    file!("classic/ribbon.svg"),
    file!("classic/crown.svg"),
    file!("classic/pt.svg"),
    file!("landscape/band.svg"),
    file!("layouts/saga.svg"),
    file!("layouts/dungeon.svg"),
    file!("layouts/aftermath-top.svg"),
    file!("layouts/aftermath-bottom.svg"),
    file!("layouts/fuse.svg"),
    file!("layouts/flip.svg"),
    file!("layouts/battle.svg"),
    file!("layouts/plane.svg"),
    file!("layouts/scheme.svg"),
    file!("layouts/vanguard.svg"),
];

/// The **"Original"** pack: Card Conjurer's image frames. Only
/// its definition and its SVGs are here; the PNGs are downloaded the first time they are
/// used (the list, with the hash of each one, in `ORIGINAL_IMAGES`).
pub const ORIGINAL: &[(&str, &str)] = &[
    (
        "pack.json",
        include_str!("../../assets/frames/original/pack.json"),
    ),
    (
        "ribbon.svg",
        include_str!("../../assets/frames/original/ribbon.svg"),
    ),
    (
        "crown-cover.svg",
        include_str!("../../assets/frames/original/crown-cover.svg"),
    ),
    (
        "footer-shadow.svg",
        include_str!("../../assets/frames/original/footer-shadow.svg"),
    ),
    (
        "box-boost.svg",
        include_str!("../../assets/frames/original/box-boost.svg"),
    ),
];

/// The files of an older definition of the "Original" pack, under the names it had.
pub const ORIGINAL_OLD_FILES: &[&str] = &[
    "cinta.svg",
    "cubierta-corona.svg",
    "sombra-pie.svg",
    "refuerzo-caja.svg",
];

/// `{ commit, base, images: { path: sha256 } }` of the "Original" pack.
pub const ORIGINAL_IMAGES: &str = include_str!("../../assets/frames/original/images.json");

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn layer_area_accepts_expressions() {
        // With the version 4 names and with those of versions 1 to 3.
        for (json, y_type) in [
            (
                r#"{"png": "box.png", "area": {"x": 2, "y": "yType+1.5", "w": 59, "h": "80-yType"},
                    "slices": [1.6, 0.5]}"#,
                "yType",
            ),
            (
                r#"{"png": "box.png", "en": {"x": 2, "y": "yTipo+1.5", "w": 59, "h": "80-yTipo"},
                    "tramos": [1.6, 0.5]}"#,
                "yTipo",
            ),
        ] {
            let c: Layer = serde_json::from_str(json).unwrap();
            let mut v = BTreeMap::new();
            v.insert(y_type, 50.0);
            let z = c.en.as_ref().unwrap().evaluate(&v).unwrap();
            assert_eq!((z.x, z.y, z.w, z.h), (2.0, 51.5, 59.0, 30.0));
            assert_eq!(c.slices, Some([1.6, 0.5]));
            // Without the variable (fixed box), error: the layer is not painted.
            assert!(c.en.unwrap().evaluate(&BTreeMap::new()).is_err());
        }
    }

    #[test]
    fn expressions() {
        let mut v = BTreeMap::new();
        v.insert("yType", 50.0);
        assert_eq!(evaluate("yType+1.5", &v).unwrap(), 51.5);
        assert_eq!(evaluate("yType - 2 + 0.5", &v).unwrap(), 48.5);
        assert_eq!(evaluate("-3", &v).unwrap(), -3.0);
        assert!(evaluate("yNone+1", &v).is_err());
        assert!(evaluate("", &v).is_err());
    }

    #[test]
    fn colors() {
        assert_eq!(rgba("#ff0080"), Some([255, 0, 128, 255]));
        assert_eq!(rgba("#fff"), Some([255, 255, 255, 255]));
        assert_eq!(rgba("#00000080"), Some([0, 0, 0, 128]));
        assert!(!is_valid_color("red"));
        assert!(!is_valid_color("#12345"));
    }

    #[test]
    fn templates() {
        let mut v = BTreeMap::new();
        v.insert("a".to_string(), "1".to_string());
        assert_eq!(fill_template("x{{a}}y{{ b }}z{{", &v), "x1yz{{");
        assert_eq!(fill_template("{{= 5.5 - a}} {{= 2 + b}}", &v), "4.5 ");
    }

    #[test]
    fn house_pack_loads_and_its_svgs_parse() {
        let p = Pack::factory_default().unwrap();
        for e in ["borderless", "extended", "classic", "fullArt"] {
            p.style(e).unwrap();
        }
        // usvg understands every SVG, with its sample variables, without complaints.
        let vars = super::super::render::sample_vars();
        for (path, svg) in &p.files {
            if path.ends_with(".svg") {
                let s = fill_template(svg, &vars);
                resvg::usvg::Tree::from_str(&s, &resvg::usvg::Options::default())
                    .unwrap_or_else(|e| panic!("{path}: {e}"));
            }
        }
    }

    pub(crate) fn minimal() -> BTreeMap<String, String> {
        let p = Pack::factory_default().unwrap();
        p.files
    }

    /// Changes the `pack.json` as JSON (not as text: the formatting does not matter).
    pub(crate) fn with_json(
        f: &mut BTreeMap<String, String>,
        change: impl FnOnce(&mut serde_json::Value),
    ) {
        let mut v: serde_json::Value = serde_json::from_str(&f["pack.json"]).unwrap();
        change(&mut v);
        f.insert("pack.json".into(), serde_json::to_string(&v).unwrap());
    }

    #[test]
    fn each_error_gives_its_code() {
        let mut f = minimal();
        f.remove("borderless/crown.svg");
        assert_eq!(
            Pack::load(f).unwrap_err(),
            PackError::MissingFile("borderless/crown.svg".into())
        );

        let mut f = minimal();
        with_json(&mut f, |v| {
            v["styles"]["borderless"]["slots"]
                .as_object_mut()
                .unwrap()
                .remove("title");
        });
        assert_eq!(
            Pack::load(f).unwrap_err(),
            PackError::MissingSlot {
                style: "borderless".into(),
                slot: "title".into()
            }
        );

        let mut f = minimal();
        with_json(&mut f, |v| v["palettes"]["W"]["light"] = "#zzzzzz".into());
        assert!(matches!(Pack::load(f).unwrap_err(), PackError::Color(_)));

        let mut f = minimal();
        with_json(&mut f, |v| v["version"] = 99.into());
        assert_eq!(Pack::load(f).unwrap_err(), PackError::Version(99));

        let mut f = minimal();
        f.insert("pack.json".into(), "{".into());
        assert!(matches!(Pack::load(f).unwrap_err(), PackError::Json(_)));
    }

    /// A 2×2 PNG of one color.
    fn png(c: [u8; 4]) -> Arc<Vec<u8>> {
        let img = image::RgbaImage::from_pixel(2, 2, image::Rgba(c));
        Arc::new(crate::imaging::encode::png(&img).unwrap())
    }

    /// The house pack with a PNG layer per color on borderless.
    pub(crate) type PngMap = BTreeMap<String, Arc<Vec<u8>>>;

    pub(crate) fn with_png() -> (BTreeMap<String, String>, PngMap) {
        let mut f = minimal();
        with_json(&mut f, |v| {
            v["styles"]["borderless"]["layers"] = serde_json::json!([
                { "png": "frame{color}.png" },
                { "png": "pt-{color}.png", "area": { "x": 40, "y": 70, "w": 10, "h": 5 },
                  "colors": { "colorless": "c", "land": "c" }, "when": { "pt": true } }
            ]);
        });
        let mut im = BTreeMap::new();
        for l in ["W", "U", "B", "R", "G", "M", "A", "L", "C"] {
            im.insert(format!("frame{l}.png"), png([10, 20, 30, 255]));
        }
        for l in ["W", "U", "B", "R", "G", "M", "A", "c"] {
            im.insert(format!("pt-{l}.png"), png([200, 0, 0, 255]));
        }
        (f, im)
    }

    #[test]
    fn conditions_by_card_data() {
        let land = Facts {
            types: vec!["land".into()],
            basic: false,
            colors: 2,
            symbols: 0,
            ..Facts::default()
        };
        let when: Condition =
            serde_json::from_str(r#"{"cardType": ["land"], "basic": false, "colors": [2, 5]}"#)
                .unwrap();
        assert!(when.holds(&land));
        assert!(!when.holds(&Facts {
            basic: true,
            ..land.clone()
        }));
        assert!(!when.holds(&Facts {
            types: vec!["creature".into()],
            ..land.clone()
        }));
        let three: Condition = serde_json::from_str(r#"{"symbols": [3, 3]}"#).unwrap();
        assert!(!three.holds(&land));
        assert!(three.holds(&Facts {
            symbols: 3,
            ..Facts::default()
        }));
        let text_box: Condition =
            serde_json::from_str(r#"{"textBox": ["auto", "light"]}"#).unwrap();
        assert!(text_box.holds(&Facts {
            text_box: "light".into(),
            ..Facts::default()
        }));
        assert!(!text_box.holds(&Facts {
            text_box: "tint".into(),
            ..Facts::default()
        }));
        let textless: Condition = serde_json::from_str(r#"{"rules": false}"#).unwrap();
        assert!(textless.holds(&Facts::default()));
        assert!(!textless.holds(&Facts {
            rules: true,
            ..Facts::default()
        }));
        let variant: Condition = serde_json::from_str(r#"{"variant": "noDice"}"#).unwrap();
        assert!(!variant.holds(&Facts::default()));
        assert!(variant.holds(&Facts {
            variant: Some("noDice".into()),
            ..Facts::default()
        }));
        // Asking for nothing, it always holds.
        assert!(Condition::default().holds(&Facts::default()));
    }

    #[test]
    fn fragment_and_mask_go_in_png_layers_and_mask_exists() {
        let probe = |layer: serde_json::Value| {
            let (mut f, im) = with_png();
            with_json(&mut f, |v| {
                v["styles"]["borderless"]["layers"] = serde_json::json!([layer]);
            });
            Pack::load_with_images(f, im).map(|_| ())
        };
        let area = serde_json::json!({ "x": 0, "y": 0, "w": 10, "h": 10 });
        assert!(probe(serde_json::json!({ "png": "frame{color}.png", "from": area })).is_ok());
        assert!(probe(serde_json::json!({ "svg": "borderless/pt.svg", "from": area })).is_err());
        assert!(probe(
            serde_json::json!({ "png": "frame{color}.png", "from": area, "slices": [1, 1] })
        )
        .is_err());
        assert_eq!(
            probe(serde_json::json!({ "png": "frame{color}.png", "mask": "none.png" })),
            Err(PackError::MissingFile("none.png".into()))
        );
        assert!(
            probe(serde_json::json!({ "png": "frame{color}.png", "mask": "ptW.png" })).is_err()
        );
        assert!(
            probe(serde_json::json!({ "png": "frame{color}.png", "mask": "pt-W.png" })).is_ok()
        );
    }

    #[test]
    fn color_boxes_with_color1_and_color2() {
        let (f, im) = with_png();
        let p = Pack::load_with_images(f, im).unwrap();
        let layer = Layer {
            png: Some("box{color1}-{color2}.png".into()),
            ..Layer::default()
        };
        let c = |v: &[&str]| -> Option<String> {
            let v: Vec<String> = v.iter().map(|s| s.to_string()).collect();
            layer.png_for(&p.def, "gold", &v)
        };
        assert_eq!(c(&["U", "R"]).as_deref(), Some("boxU-R.png"));
        assert_eq!(c(&["G"]).as_deref(), Some("boxG-G.png"));
        assert_eq!(c(&[]).as_deref(), Some("boxC-C.png"));
    }

    #[test]
    fn png_layers_per_color() {
        let (f, im) = with_png();
        let p = Pack::load_with_images(f, im).unwrap();
        let layers = &p.style("borderless").unwrap().layers;
        assert_eq!(
            layers[0].png_for(&p.def, "gold", &[]).as_deref(),
            Some("frameM.png")
        );
        assert_eq!(
            layers[0].png_for(&p.def, "U", &[]).as_deref(),
            Some("frameU.png")
        );
        assert_eq!(
            layers[1].png_for(&p.def, "land", &[]).as_deref(),
            Some("pt-c.png")
        );
        assert_eq!(
            layers[1].png_for(&p.def, "artifact", &[]).as_deref(),
            Some("pt-A.png")
        );
    }

    #[test]
    fn a_color_png_is_missing() {
        let (f, mut im) = with_png();
        im.remove("frameL.png");
        assert_eq!(
            Pack::load_with_images(f, im).unwrap_err(),
            PackError::MissingFile("frameL.png".into())
        );
    }

    #[test]
    fn layer_is_svg_or_png_not_both() {
        let (mut f, im) = with_png();
        with_json(&mut f, |v| {
            v["styles"]["borderless"]["layers"][0]["svg"] = "borderless/title.svg".into();
        });
        assert!(matches!(
            Pack::load_with_images(f, im.clone()).unwrap_err(),
            PackError::Json(_)
        ));
        let (mut f, _) = with_png();
        with_json(&mut f, |v| {
            v["styles"]["borderless"]["layers"][0] = serde_json::json!({});
        });
        assert!(Pack::load_with_images(f, im).is_err());
    }

    #[test]
    fn images_are_part_of_the_fingerprint() {
        let (f, im) = with_png();
        let a = Pack::load_with_images(f.clone(), im.clone()).unwrap();
        let mut im2 = im;
        im2.insert("frameW.png".into(), png([1, 2, 3, 255]));
        let b = Pack::load_with_images(f, im2).unwrap();
        assert_ne!(a.fingerprint, b.fingerprint);
    }

    #[test]
    fn original_pack_is_valid_with_its_images() {
        let files: BTreeMap<String, String> = ORIGINAL
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        let list: serde_json::Value = serde_json::from_str(ORIGINAL_IMAGES).unwrap();
        let paths: Vec<String> = list["images"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        let im: BTreeMap<String, Arc<Vec<u8>>> = paths
            .iter()
            .map(|r| (r.clone(), png([0, 0, 0, 255])))
            .collect();
        let p = Pack::load_with_images(files.clone(), im.clone()).unwrap();
        assert_eq!(p.def.id, "original");
        for e in ["borderless", "extended", "classic", "fullArt", "token"] {
            p.style(e).unwrap();
        }
        // Token is an own style that inherits from borderless.
        let token = p.style("token").unwrap();
        assert_eq!(token.base.as_deref(), Some("borderless"));
        assert_eq!(token.name.len(), 15);
        // On borderless, the type bar and the box go after the window
        // repaint: its own radius repaints the sides also
        // next to the type bar (if not, the image's curve stays as
        // a black wedge) without eating its ends.
        let borderless = p.style("borderless").unwrap();
        let after_open = borderless
            .art_window
            .as_ref()
            .and_then(|v| v.repaint_after)
            .unwrap();
        let moved: Vec<usize> = borderless
            .layers
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                c.en.as_ref()
                    .is_some_and(|h| matches!(&h.y, NumExpr::Expr(y) if y.contains("yType")))
            })
            .map(|(i, _)| i)
            .collect();
        assert!(!moved.is_empty());
        assert!(
            moved.iter().all(|i| *i >= after_open),
            "{moved:?} < {after_open}"
        );
        // Basic lands (landscape) have the pack's frame, not the house
        // one: the marble bar, without the dark band.
        let full_art = p.style("fullArt").unwrap();
        assert!(full_art.layers.iter().any(|c| c.png.is_some()));
        assert!(full_art
            .layers
            .iter()
            .all(|c| c.svg != "paisaje/franja.svg"));
        // The level arrows, light like the printed ones; the other badges,
        // the usual dark ones.
        let badges = p.def.badges.clone().unwrap();
        assert!(badges.level.is_some_and(|n| n.background.is_some()));
        assert!(badges.background.is_none());
        // The list has exactly those the layers ask for: not one more nor one less.
        let mut requested = std::collections::BTreeSet::new();
        for e in p.def.styles.values() {
            for c in &e.layers {
                for k in PALETTES {
                    requested.extend(c.png_for(&p.def, k, &[]));
                }
                requested.extend(c.mask.clone());
            }
        }
        let list: std::collections::BTreeSet<String> = paths.into_iter().collect();
        assert_eq!(requested, list);
        // Without images it does not load.
        assert!(Pack::load(files).is_err());
    }
}
