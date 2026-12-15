//! **The Tapete seal** ("Tapete · Not for sale", in the card's language): so that no
//! card that leaves the app can pass for an official one unnoticed (Tapete plan, Phase B).
//!
//! It cannot be turned off. It goes on what is printed or exported: in the PDF as
//! **vector text on top** of each card (that way the card's JPEG still goes in
//! unchanged, `passthrough`), and **painted into the image** in the sheet thumbnails and
//! exported images. Never at the table or in the editor.
//!
//! 🛑 A single computation for screen and paper: the glyphs and their position come from
//! [`text_line`] (in ems) and the box from [`rect`] (as fractions of the card); the PDF
//! (`pdf::seal`) and [`paint`] draw the same thing. No kerning on purpose: that way they
//! do not depend on two layout engines.
//!
//! Where: centered in the bottom strip, **below** the artist and copyright line (on
//! printed cards a free border of about 2.5 mm remains there). If there is a plain
//! background underneath (the border), the text goes alone, white or black according to
//! contrast; if there is art (borderless, full art), on a semi-transparent dark pill.
//!
//! **Its look can be adjusted** (Pablo, 2026-12-09; [`SealStyle`], in the export panel and
//! saved with the print settings): size (80–150 %), weight (normal or thin), position
//! (automatic, the above, or fixed on an edge: horizontal at the top or bottom, vertical on
//! the sides, never towards the center) and the pill always. 🛑 It is never turned off nor
//! hidden: the size has a floor, the color is still chosen by contrast and it never leaves the
//! card's border.
//!
//! Fonts: Montserrat (embedded, at weight 600) for Latin and Cyrillic; for Japanese,
//! Korean and Chinese, subsets of Noto Sans JP/KR/SC/TC with only the characters of the
//! texts (`assets/seal/`, produced by `scripts/seal-fonts.py`).

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::OnceLock;

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use skrifa::instance::{Location, LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
use ts_rs::TS;

use crate::design::model::DesignLang;

pub(crate) const MONTSERRAT: &[u8] = include_bytes!("../assets/fonts/Montserrat-Variable.ttf");
const FONT_JA: &[u8] = include_bytes!("../assets/seal/seal-ja.ttf");
const FONT_KO: &[u8] = include_bytes!("../assets/seal/seal-ko.ttf");
const FONT_ZHS: &[u8] = include_bytes!("../assets/seal/seal-zhs.ttf");
const FONT_ZHT: &[u8] = include_bytes!("../assets/seal/seal-zht.ttf");
const TEXTS: &str = include_str!("../assets/seal/texts.json");

/// Montserrat's weight (variable; its default instance is 100, too thin for 5 pt on
/// paper). The CJK subsets already come at this weight.
pub const WEIGHT: f32 = 600.0;
/// The thin weight ([`SealWeight::Thin`]): Montserrat's regular. Thinner (300) is lost at
/// 5 pt on paper. The CJK subsets have only one weight: they stay at [`WEIGHT`].
pub const THIN_WEIGHT: f32 = 400.0;

/// The smallest and largest size, in percent of the factory one: below 80 % (~4.1 pt) it
/// is no longer read on paper.
pub const MIN_SIZE: u16 = 80;
pub const MAX_SIZE: u16 = 150;

/// How thick the seal's letters are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SealWeight {
    /// The factory one (Montserrat 600).
    #[default]
    Normal,
    /// Montserrat 400 (Japanese, Korean and Chinese stay at the normal one).
    Thin,
}

/// Where the seal goes: automatic (the factory one: the bottom strip, looking at the card) or
/// fixed on an edge, never towards the center. On the sides it goes vertical, with the foot
/// of the letters towards the outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SealPosition {
    #[default]
    Auto,
    BottomLeft,
    BottomCenter,
    BottomRight,
    TopLeft,
    TopCenter,
    TopRight,
    Left,
    Right,
}

/// How the seal looks (Pablo, 2026-12-09): chosen in the export panel and saved with the
/// print settings (and the presets). 🛑 It changes how it looks, never whether it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SealStyle {
    /// Percent of the factory size ([`MIN_SIZE`]–[`MAX_SIZE`]; whatever is outside is
    /// brought inside when used).
    pub size: u16,
    pub weight: SealWeight,
    pub position: SealPosition,
    /// Always on the dark pill, even over a plain border.
    pub pill: bool,
}

impl Default for SealStyle {
    fn default() -> Self {
        SealStyle {
            size: 100,
            weight: SealWeight::Normal,
            position: SealPosition::Auto,
            pill: false,
        }
    }
}

impl SealStyle {
    /// The factory look: it is not written (stored settings and render keys stay as before).
    pub fn is_factory(&self) -> bool {
        *self == SealStyle::default()
    }

    /// The size as a factor of the factory one, within its limits.
    pub fn factor(&self) -> f64 {
        f64::from(self.size.clamp(MIN_SIZE, MAX_SIZE)) / 100.0
    }
}

impl SealWeight {
    /// Montserrat's `wght`.
    pub fn value(self) -> f32 {
        match self {
            SealWeight::Normal => WEIGHT,
            SealWeight::Thin => THIN_WEIGHT,
        }
    }
}

/// The em, as a fraction of the card's height: on an 88 mm one, 1.80 mm ≈ 5.1 pt, like
/// the copyright text of printed cards.
pub const SIZE: f64 = 0.0205;
/// Pill padding, in ems.
const PADDING_X: f64 = 0.45;
const ABOVE_BASELINE: f64 = 0.92;
const BELOW_BASELINE: f64 = 0.30;
/// How far the ink reaches, in ems: what is looked at of the background. Latin and
/// Cyrillic capitals reach ~0.72 and ideograms ~0.88; descenders, ~0.22.
const INK_ABOVE: f64 = 0.90;
const INK_BELOW: f64 = 0.24;
const INK_X: f64 = 0.10;

/// Where the seal can go: its scale (on [`SIZE`]) and its baseline, as a fraction of the
/// height from the bottom edge. In order of preference: the usual one and, if there is
/// something there (custom frames have the footer lower than printed cards), lower and a
/// bit smaller, down to 4.1 pt with descenders ~0.5 mm from the cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub scale: f64,
    /// From the edge of `side`, as a fraction of the card's height: to the baseline (bottom
    /// and sides) or, at the top, to the top of the letters.
    pub base: f64,
    /// Along the edge: centered or against one end (the right one, [`Align::End`], for the
    /// upper footer of a designed card whose first line has text in the center).
    pub align: Align,
    /// The edge it goes along.
    pub side: Side,
}

/// Where along its edge the seal goes. On the top and bottom edges, `Start` is the left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    Start,
    #[default]
    Center,
    End,
}

/// The edge of the card the seal goes along. On the sides it goes vertical, with the foot of
/// the letters towards the outside: on the left it reads downwards and on the right upwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Side {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}

/// At the top: from the edge to the top of the letters, as a fraction of the height (like
/// the gap that remains below the descenders at the bottom).
const TOP_GAP: f64 = 0.0090;

impl SealPosition {
    /// The fixed spot; `None` for the automatic one.
    pub fn spot(self) -> Option<Position> {
        let at = |side: Side, align: Align| Position {
            scale: 1.0,
            base: if side == Side::Top {
                TOP_GAP
            } else {
                SPOTS[0].base
            },
            align,
            side,
        };
        Some(match self {
            SealPosition::Auto => return None,
            SealPosition::BottomLeft => at(Side::Bottom, Align::Start),
            SealPosition::BottomCenter => at(Side::Bottom, Align::Center),
            SealPosition::BottomRight => at(Side::Bottom, Align::End),
            SealPosition::TopLeft => at(Side::Top, Align::Start),
            SealPosition::TopCenter => at(Side::Top, Align::Center),
            SealPosition::TopRight => at(Side::Top, Align::End),
            SealPosition::Left => at(Side::Left, Align::Center),
            SealPosition::Right => at(Side::Right, Align::Center),
        })
    }
}

/// How far to the right a seal against the margin reaches (fraction of the width):
/// within the rounded corners.
const RIGHT_MARGIN: f64 = 0.875;

/// Where the card comes from: a custom image (or Scryfall), whose footer is not known,
/// or the card editor, whose footer is: the first line carries only the number and the
/// rarity, on the left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Custom,
    Design,
}

/// On a designed card, the seal goes on the first footer line, at the height of the
/// number and rarity ("0016  R") and centered: it stays above the artist and the
/// copyright (which go on the second line) and without touching the frame line. It is
/// tried before the bottom ones and only used if the background there is plain (a custom
/// footer with more text rules it out).
pub const UPPER_FOOTER: Position = Position {
    scale: 0.90,
    base: 0.0505,
    align: Align::Center,
    side: Side::Bottom,
};

/// The same spot, against the right margin.
pub const UPPER_FOOTER_RIGHT: Position = Position {
    align: Align::End,
    ..UPPER_FOOTER
};

pub const SPOTS: [Position; 4] = [
    Position {
        scale: 1.0,
        base: 0.0135,
        align: Align::Center,
        side: Side::Bottom,
    },
    Position {
        scale: 1.0,
        base: 0.0118,
        align: Align::Center,
        side: Side::Bottom,
    },
    Position {
        scale: 0.88,
        base: 0.0108,
        align: Align::Center,
        side: Side::Bottom,
    },
    Position {
        scale: 0.80,
        base: 0.0100,
        align: Align::Center,
        side: Side::Bottom,
    },
];
/// Opacity of the dark pill: with white text it gives ≥ 4.5:1 on any background.
pub const PILL_OPACITY: f32 = 0.62;
/// Up to this luminance deviation (0–255) the background counts as plain.
const FLAT: f64 = 14.0;
/// A pixel that departs this much from the average (luminance 0–255) is a stroke, not background.
const STROKE: f64 = 28.0;
/// On a designed card (from which a clean border is expected) almost no stroke is
/// allowed inside the box: that way the seal moves away from the descenders of the
/// footer's letters.
const MAX_STROKES: f64 = 0.0004;

#[derive(Deserialize, Default)]
struct Texts {
    #[serde(alias = "carta")]
    card: BTreeMap<String, String>,
    #[serde(alias = "hoja")]
    sheet: BTreeMap<String, String>,
}

fn texts() -> &'static Texts {
    static T: OnceLock<Texts> = OnceLock::new();
    T.get_or_init(|| serde_json::from_str(TEXTS).unwrap_or_default())
}

fn from_table<'a>(t: &'a BTreeMap<String, String>, lang: DesignLang, fallback: &'a str) -> &'a str {
    t.get(lang.code())
        .or_else(|| t.get("en"))
        .map_or(fallback, String::as_str)
}

/// The text of a card's seal.
pub fn card_text(lang: DesignLang) -> &'static str {
    from_table(&texts().card, lang, "Tapete · Not for sale")
}

/// The margin line of each PDF sheet (in the app's language).
pub fn sheet_text(lang: DesignLang) -> &'static str {
    from_table(&texts().sheet, lang, "Made with Tapete · Not for sale")
}

/// The seal's language from a Scryfall or interface code; whatever is not one of the 15
/// (Latin, Hebrew, Phyrexian…), in English.
pub fn language(code: Option<&str>) -> DesignLang {
    code.and_then(DesignLang::from_code)
        .unwrap_or(DesignLang::En)
}

/// The language of a card's seal: that of its design if designed; if not, that of the
/// image (custom ones say it separately) or of the printing; if unknown, the deck's
/// design language.
pub fn card_language(c: &crate::model::DeckCard, lang_deck: DesignLang) -> DesignLang {
    if c.design.is_some() {
        return lang_deck;
    }
    c.meta
        .image_lang
        .as_deref()
        .or(c.meta.lang.as_deref())
        .map_or(lang_deck, |code| language(Some(code)))
}

/// A language's font: its bytes and whether it is the variable one (Montserrat).
pub fn font(lang: DesignLang) -> (&'static [u8], bool) {
    match lang {
        DesignLang::Ja => (FONT_JA, false),
        DesignLang::Ko => (FONT_KO, false),
        DesignLang::Zhs => (FONT_ZHS, false),
        DesignLang::Zht => (FONT_ZHT, false),
        _ => (MONTSERRAT, true),
    }
}

/// An already placed glyph: its id, where it starts (in ems from the start of the line),
/// how far it advances and which piece of the text it is (so the PDF can be searched and
/// copied).
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    pub id: u32,
    pub x: f32,
    pub advance: f32,
    pub range: Range<usize>,
}

/// A seal line: the text, its font, its weight and its glyphs.
#[derive(Debug, Clone)]
pub struct TextLine {
    pub text: &'static str,
    pub lang: DesignLang,
    pub glyphs: Vec<Glyph>,
    /// Total width, in ems.
    pub width: f32,
    /// Montserrat's `wght` (the CJK fonts have a single one).
    pub weight: f32,
}

fn location(source: &FontRef, variable: bool, weight: f32) -> Location {
    if variable {
        source.axes().location([("wght", weight)])
    } else {
        Location::default()
    }
}

/// Places a text with its language's font: each character, its glyph and its advance.
pub fn text_line(text: &'static str, lang: DesignLang) -> TextLine {
    text_line_weighted(text, lang, SealWeight::Normal)
}

/// Like [`text_line`], with a weight (the thin one changes the advances).
pub fn text_line_weighted(text: &'static str, lang: DesignLang, w: SealWeight) -> TextLine {
    let (data, variable) = font(lang);
    let weight = if variable { w.value() } else { WEIGHT };
    let mut glyphs = Vec::new();
    let mut x = 0.0f32;
    if let Ok(source) = FontRef::new(data) {
        let loc = location(&source, variable, weight);
        let upem = f32::from(
            source
                .metrics(Size::unscaled(), LocationRef::from(&loc))
                .units_per_em
                .max(1),
        );
        let metrics = source.glyph_metrics(Size::unscaled(), LocationRef::from(&loc));
        let map = source.charmap();
        for (i, c) in text.char_indices() {
            let id = map.map(c).unwrap_or(GlyphId::NOTDEF);
            let advance = metrics.advance_width(id).unwrap_or(0.0) / upem;
            glyphs.push(Glyph {
                id: id.to_u32(),
                x,
                advance,
                range: i..i + c.len_utf8(),
            });
            x += advance;
        }
    }
    TextLine {
        text,
        lang,
        glyphs,
        width: x,
        weight,
    }
}

/// A card's seal line.
pub fn card_line(lang: DesignLang) -> TextLine {
    text_line(card_text(lang), lang)
}

/// A card's seal line with a weight.
pub fn card_line_weighted(lang: DesignLang, w: SealWeight) -> TextLine {
    text_line_weighted(card_text(lang), lang, w)
}

/// Where the seal goes on a `width` × `height` card (in whatever units: px, mm or pt):
/// the em, the start of the text, the baseline, the pill box (x0, y0, x1, y1) and the
/// ink box (what is looked at of the background).
///
/// They are in the seal's **own frame**: the card turned so that its edge (`side`) is at
/// the bottom, where the text is always horizontal (at the top and bottom, the card's own
/// frame). [`Rect::to_card`], [`Rect::transform`] and the `*_on_card` boxes take them to the
/// card: a single computation for every edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub em: f64,
    pub x: f64,
    pub base: f64,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub ink: [f64; 4],
    pub side: Side,
    /// The card's size (to turn the frame).
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// The size of the seal's own frame (width along its edge, then height).
    pub fn frame(&self) -> (f64, f64) {
        match self.side {
            Side::Left | Side::Right => (self.height, self.width),
            Side::Bottom | Side::Top => (self.width, self.height),
        }
    }

    /// A point of the seal's frame, on the card.
    pub fn to_card(&self, u: f64, v: f64) -> (f64, f64) {
        match self.side {
            Side::Bottom | Side::Top => (u, v),
            Side::Left => (self.width - v, u),
            Side::Right => (v, self.height - u),
        }
    }

    /// From the seal's frame to the card, like tiny-skia's `Transform::from_row`
    /// (sx, ky, kx, sy, tx, ty).
    pub fn transform(&self) -> [f32; 6] {
        match self.side {
            Side::Bottom | Side::Top => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            Side::Left => [0.0, 1.0, -1.0, 0.0, self.width as f32, 0.0],
            Side::Right => [0.0, -1.0, 1.0, 0.0, 0.0, self.height as f32],
        }
    }

    fn on_card(&self, b: [f64; 4]) -> [f64; 4] {
        let (ax, ay) = self.to_card(b[0], b[1]);
        let (bx, by) = self.to_card(b[2], b[3]);
        [ax.min(bx), ay.min(by), ax.max(bx), ay.max(by)]
    }

    /// The ink box on the card (what is looked at of the background).
    pub fn ink_on_card(&self) -> [f64; 4] {
        self.on_card(self.ink)
    }

    /// The pill box on the card.
    pub fn box_on_card(&self) -> [f64; 4] {
        self.on_card([self.x0, self.y0, self.x1, self.y1])
    }
}

pub fn rect(l: &TextLine, width: f64, height: f64, spot: Position) -> Rect {
    // The em always goes by the card's height: the same size on every edge.
    let em = SIZE * spot.scale * height;
    let w = f64::from(l.width) * em;
    let (lw, lh) = match spot.side {
        Side::Left | Side::Right => (height, width),
        Side::Bottom | Side::Top => (width, height),
    };
    let x = match spot.align {
        Align::End => lw * RIGHT_MARGIN - w - PADDING_X * em,
        Align::Start => lw * (1.0 - RIGHT_MARGIN) + PADDING_X * em,
        Align::Center => (lw - w) / 2.0,
    };
    let base = match spot.side {
        Side::Top => spot.base * height + INK_ABOVE * em,
        _ => lh - spot.base * height,
    };
    Rect {
        em,
        x,
        base,
        x0: x - PADDING_X * em,
        y0: base - ABOVE_BASELINE * em,
        x1: x + w + PADDING_X * em,
        y1: base + BELOW_BASELINE * em,
        ink: [
            x - INK_X * em,
            base - INK_ABOVE * em,
            x + w + INK_X * em,
            base + INK_BELOW * em,
        ],
        side: spot.side,
        width,
        height,
    }
}

/// How the seal's background is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    /// On a plain background (the card's border): just the text, white or black.
    Band { light: bool },
    /// On the art: white text on a semi-transparent dark pill.
    Pill,
}

/// How and where the seal is painted on a specific card (decided by [`place`] looking at
/// the image; the PDF uses it as is). `spot.scale` already carries the chosen size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub spot: Position,
    pub background: Backdrop,
    pub weight: SealWeight,
}

impl Placement {
    /// The text color (r, g, b).
    pub fn color(self) -> (u8, u8, u8) {
        match self.background {
            Backdrop::Band { light: false } => (0, 0, 0),
            _ => (255, 255, 255),
        }
    }
}

fn linear(c: u8) -> f64 {
    let c = f64::from(c) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Luminance deviation (0–255), average relative luminance and what share of the pixels
/// departs a lot from the average (a thin stroke, like a letter's descender, barely
/// moves the deviation but does show here) of a rectangle.
fn background(img: &RgbaImage, r: [f64; 4]) -> Option<(f64, f64, f64)> {
    let (w, h) = img.dimensions();
    let x0 = r[0].max(0.0).floor() as u32;
    let y0 = r[1].max(0.0).floor() as u32;
    let x1 = (r[2].ceil().max(0.0) as u32).min(w);
    let y1 = (r[3].ceil().max(0.0) as u32).min(h);
    let (mut n, mut sum, mut sum2, mut lum) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut lumas: Vec<f64> = Vec::new();
    // What is transparent (the rounded corners) is seen over the white paper.
    for y in y0..y1 {
        for x in x0..x1 {
            let p = img.get_pixel(x, y).0;
            let a = f64::from(p[3]) / 255.0;
            let rgb = [0, 1, 2].map(|i| (f64::from(p[i]) * a + 255.0 * (1.0 - a)).round() as u8);
            let luma =
                0.299 * f64::from(rgb[0]) + 0.587 * f64::from(rgb[1]) + 0.114 * f64::from(rgb[2]);
            lumas.push(luma);
            sum += luma;
            sum2 += luma * luma;
            lum += 0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2]);
            n += 1.0;
        }
    }
    if n == 0.0 {
        return None;
    }
    let average = sum / n;
    let far = lumas
        .iter()
        .filter(|l| (**l - average).abs() > STROKE)
        .count();
    Some((
        (sum2 / n - average * average).max(0.0).sqrt(),
        lum / n,
        far as f64 / n,
    ))
}

/// Looks at the background of the already cropped card (without bleed) at each possible
/// spot and decides: the first plain one, without a pill and with the color of most
/// contrast; if none is, the one that varies least, with a pill.
/// The width at which the card is looked at before deciding: the same for the thumbnail
/// (146–745 px) as for the PDF (300–900 PPI), so both choose the same even if one sees
/// more detail.
const LOOK_WIDTH: u32 = 400;

pub fn place(img: &RgbaImage, l: &TextLine) -> Placement {
    place_as(img, l, Origin::Custom)
}

/// Like [`place`], knowing where the card comes from: a designed one first tries [`UPPER_FOOTER`].
pub fn place_as(img: &RgbaImage, l: &TextLine, origin: Origin) -> Placement {
    place_styled(img, l, origin, SealStyle::default())
}

/// The card shrunk to [`LOOK_WIDTH`] (if it is not already), to look at its background.
fn to_look_at(img: &RgbaImage) -> std::borrow::Cow<'_, RgbaImage> {
    let (w0, h0) = img.dimensions();
    if w0 == LOOK_WIDTH || w0 == 0 {
        return std::borrow::Cow::Borrowed(img);
    }
    let h = ((f64::from(h0) * f64::from(LOOK_WIDTH) / f64::from(w0)).round() as u32).max(1);
    std::borrow::Cow::Owned(image::imageops::resize(
        img,
        LOOK_WIDTH,
        h,
        image::imageops::Triangle,
    ))
}

/// White or black text on a plain background whose average relative luminance is `y`: with
/// the better of the two always ≥ 4.58:1 (WCAG AA asks for 4.5).
fn on_band(y: f64) -> Backdrop {
    let with_white = 1.05 / (y + 0.05);
    let with_black = (y + 0.05) / 0.05;
    Backdrop::Band {
        light: with_white >= with_black,
    }
}

/// Like [`place_as`], with a look ([`SealStyle`]): its size, its weight (which `l` already
/// has), a fixed spot instead of looking for one, and the pill always.
pub fn place_styled(img: &RgbaImage, l: &TextLine, origin: Origin, style: SealStyle) -> Placement {
    let look = to_look_at(img);
    let img = look.as_ref();
    let (w, h) = img.dimensions();
    let factor = style.factor();
    let scaled = |spot: Position| Position {
        scale: spot.scale * factor,
        ..spot
    };
    let (spot, background) = match style.position.spot() {
        // Fixed: there and nowhere else; the color, by contrast with what is underneath.
        Some(spot) => {
            let spot = scaled(spot);
            let c = rect(l, f64::from(w), f64::from(h), spot);
            let background = match background(img, c.ink_on_card()) {
                Some((std_deviation, y, _)) if std_deviation <= FLAT => on_band(y),
                _ => Backdrop::Pill,
            };
            (spot, background)
        }
        None => automatic(img, l, origin, factor),
    };
    Placement {
        spot,
        background: if style.pill {
            Backdrop::Pill
        } else {
            background
        },
        weight: style.weight,
    }
}

/// The factory search (the bottom strip, looking at the card), at `factor` of the size.
fn automatic(img: &RgbaImage, l: &TextLine, origin: Origin, factor: f64) -> (Position, Backdrop) {
    let (w, h) = img.dimensions();
    let mut best: Option<(f64, Position)> = None;
    // A custom image: the usual spots. A designed one: the upper footer and, for each spot,
    // also against the right (the artist usually takes the center-left of the footer and
    // the right stays free).
    let candidates: Vec<Position> = match origin {
        Origin::Custom => SPOTS.to_vec(),
        Origin::Design => [UPPER_FOOTER]
            .into_iter()
            .chain(SPOTS)
            .flat_map(|s| {
                [
                    s,
                    Position {
                        align: Align::End,
                        ..s
                    },
                ]
            })
            .collect(),
    };
    for spot in candidates {
        let at = Position {
            scale: spot.scale * factor,
            ..spot
        };
        let c = rect(l, f64::from(w), f64::from(h), at);
        let Some((std_deviation, y, strokes)) = background(img, c.ink_on_card()) else {
            continue;
        };
        let clean = origin == Origin::Custom || strokes <= MAX_STROKES;
        if std_deviation <= FLAT && clean {
            return (at, on_band(y));
        }
        // On the art, the pill goes where it already went: bottom and centered.
        if SPOTS.contains(&spot) && best.is_none_or(|(d, _)| std_deviation < d) {
            best = Some((std_deviation, at));
        }
    }
    let first = Position {
        scale: SPOTS[0].scale * factor,
        ..SPOTS[0]
    };
    (best.map_or(first, |(_, s)| s), Backdrop::Pill)
}

/// Where the seal goes on an image already prepared for the PDF (with its bleed around),
/// for each requested language: decodes it, removes the bleed and looks at it with
/// [`place`].
pub fn placements(
    bytes: &[u8],
    width_mm: f64,
    bleed_mm: f64,
    langs: &[DesignLang],
    origin: Origin,
    style: SealStyle,
) -> Result<Vec<(DesignLang, Placement)>, crate::imaging::ImagingError> {
    let img = crate::imaging::decode::decode(bytes)?;
    let (w, h) = img.dimensions();
    let px_mm = f64::from(w) / (width_mm + 2.0 * bleed_mm).max(f64::EPSILON);
    let b = ((bleed_mm * px_mm).round().max(0.0) as u32)
        .min(w / 4)
        .min(h / 4);
    let card = image::imageops::crop_imm(&img, b, b, w - 2 * b, h - 2 * b).to_image();
    Ok(langs
        .iter()
        .map(|&lang| {
            let l = card_line_weighted(lang, style.weight);
            (lang, place_styled(&card, &l, origin, style))
        })
        .collect())
}

/// A skrifa outline to a tiny-skia path, already in card pixels.
struct Pen<'a> {
    pb: &'a mut PathBuilder,
    dx: f32,
    base: f32,
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(self.dx + x, self.base - y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(self.dx + x, self.base - y);
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.pb
            .quad_to(self.dx + cx0, self.base - cy0, self.dx + x, self.base - y);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.pb.cubic_to(
            self.dx + cx0,
            self.base - cy0,
            self.dx + cx1,
            self.base - cy1,
            self.dx + x,
            self.base - y,
        );
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

/// A path stroke, to draw it the same with tiny-skia (the image) and with krilla (the PDF).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stroke {
    Move(f32, f32),
    TextLine(f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

/// A pill (a rectangle with round ends).
pub fn pill(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Stroke> {
    let r = ((y1 - y0) / 2.0).min((x1 - x0) / 2.0);
    // κ: quarter circles with cubics.
    let k = 0.552_284_8 * r;
    vec![
        Stroke::Move(x0 + r, y0),
        Stroke::TextLine(x1 - r, y0),
        Stroke::Cubic(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r),
        Stroke::Cubic(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1),
        Stroke::TextLine(x0 + r, y1),
        Stroke::Cubic(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r),
        Stroke::Cubic(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0),
        Stroke::Close,
    ]
}

/// Paints the seal on a card already cropped to its size (without bleed) and says how it
/// placed it.
pub fn paint(img: &mut RgbaImage, lang: DesignLang) -> Placement {
    paint_as(img, lang, Origin::Custom)
}

/// Like [`paint`], knowing where the card comes from (see [`place_as`]).
pub fn paint_as(img: &mut RgbaImage, lang: DesignLang, origin: Origin) -> Placement {
    paint_styled(img, lang, origin, SealStyle::default())
}

/// Like [`paint_as`], with a look ([`SealStyle`]).
pub fn paint_styled(
    img: &mut RgbaImage,
    lang: DesignLang,
    origin: Origin,
    style: SealStyle,
) -> Placement {
    let l = card_line_weighted(lang, style.weight);
    let placement = place_styled(img, &l, origin, style);
    draw(img, &l, placement);
    placement
}

/// Paints the line where `placement` says.
fn draw(img: &mut RgbaImage, l: &TextLine, placement: Placement) {
    let (w, h) = img.dimensions();
    let c = rect(l, f64::from(w), f64::from(h), placement.spot);
    let (fw, fh) = c.frame();
    // Only the box is painted, in the seal's own frame: a small canvas that is then blended
    // onto the card (turned, on the sides).
    let ox = c.x0.max(0.0).floor();
    let oy = c.y0.max(0.0).floor();
    let pw = ((c.x1.ceil() - ox) as u32)
        .min((fw as u32).saturating_sub(ox as u32))
        .max(1);
    let ph = ((c.y1.ceil() - oy) as u32)
        .min((fh as u32).saturating_sub(oy as u32))
        .max(1);
    let Some(mut canvas) = Pixmap::new(pw, ph) else {
        return;
    };
    let move_by = |v: f64, o: f64| (v - o) as f32;

    if placement.background == Backdrop::Pill {
        let mut pb = PathBuilder::new();
        for t in pill(
            move_by(c.x0, ox),
            move_by(c.y0, oy),
            move_by(c.x1, ox),
            move_by(c.y1, oy),
        ) {
            match t {
                Stroke::Move(x, y) => pb.move_to(x, y),
                Stroke::TextLine(x, y) => pb.line_to(x, y),
                Stroke::Cubic(a, b, c, d, x, y) => pb.cubic_to(a, b, c, d, x, y),
                Stroke::Close => pb.close(),
            }
        }
        if let Some(path) = pb.finish() {
            let mut p = Paint::default();
            p.set_color_rgba8(0, 0, 0, (PILL_OPACITY * 255.0).round() as u8);
            p.anti_alias = true;
            canvas.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
        }
    }

    let (data, variable) = font(l.lang);
    if let Ok(source) = FontRef::new(data) {
        let loc = location(&source, variable, l.weight);
        let outlines = source.outline_glyphs();
        let mut pb = PathBuilder::new();
        let size_pt = c.em as f32;
        for g in &l.glyphs {
            let Some(outline) = outlines.get(GlyphId::new(g.id)) else {
                continue;
            };
            let mut pen = Pen {
                pb: &mut pb,
                dx: move_by(c.x, ox) + g.x * size_pt,
                base: move_by(c.base, oy),
            };
            let adjustments = DrawSettings::unhinted(Size::new(size_pt), LocationRef::from(&loc));
            let _ = outline.draw(adjustments, &mut pen);
        }
        if let Some(path) = pb.finish() {
            let (r, g, b) = placement.color();
            let mut p = Paint::default();
            p.set_color_rgba8(r, g, b, 255);
            p.anti_alias = true;
            canvas.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
        }
    }

    // Blend (the canvas is premultiplied; the card is not). Each pixel of the frame, to its
    // pixel on the card.
    let (ox, oy) = (ox as u32, oy as u32);
    for j in 0..ph {
        for i in 0..pw {
            let Some(s) = canvas.pixel(i, j) else {
                continue;
            };
            let a = f32::from(s.alpha()) / 255.0;
            if a == 0.0 {
                continue;
            }
            let (u, v) = (ox + i, oy + j);
            let (x, y) = match c.side {
                Side::Bottom | Side::Top => (Some(u), Some(v)),
                Side::Left => (w.checked_sub(v + 1), Some(u)),
                Side::Right => (Some(v), h.checked_sub(u + 1)),
            };
            let (Some(x), Some(y)) = (x, y) else {
                continue;
            };
            if x >= w || y >= h {
                continue;
            }
            let d = img.get_pixel_mut(x, y);
            let [dr, dg, db, gives] = d.0;
            let fa = f32::from(gives) / 255.0;
            let comes_out_at = a + fa * (1.0 - a);
            let blend = |s: u8, d: u8| {
                let v =
                    (f32::from(s) + f32::from(d) * fa * (1.0 - a)) / comes_out_at.max(f32::EPSILON);
                v.round().clamp(0.0, 255.0) as u8
            };
            d.0 = [
                blend(s.red(), dr),
                blend(s.green(), dg),
                blend(s.blue(), db),
                (comes_out_at * 255.0).round() as u8,
            ];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn card(color: [u8; 3]) -> RgbaImage {
        RgbaImage::from_pixel(630, 880, Rgba([color[0], color[1], color[2], 255]))
    }

    #[test]
    fn all_fifteen_languages_have_text_and_glyphs() {
        for lang in DesignLang::ALL {
            for t in [card_text(lang), sheet_text(lang)] {
                assert!(t.contains("Tapete"), "{lang:?}: {t}");
                let l = text_line(t, lang);
                assert_eq!(l.glyphs.len(), t.chars().count());
                for (g, c) in l.glyphs.iter().zip(t.chars()) {
                    assert_ne!(g.id, 0, "{lang:?}: «{c}» has no glyph in its font");
                    assert!(
                        g.advance > 0.0 || c == ' ',
                        "{lang:?}: «{c}» has no advance"
                    );
                }
            }
        }
    }

    #[test]
    fn fits_a_card_without_squeezing_and_far_from_cut() {
        for lang in DesignLang::ALL {
            let l = card_line(lang);
            for spot in SPOTS {
                let c = rect(&l, 63.0, 88.0, spot);
                // Entirely within the card, with margin on the sides (the rounded corners).
                assert!(c.x0 > 63.0 * 0.12, "{lang:?} {spot:?}: {c:?}");
                assert!(c.x1 < 63.0 * 0.88, "{lang:?} {spot:?}: {c:?}");
                // Descenders, ~0.5 mm from the cut or more; the tallest part, below the artist line
                // (at ~3.3 % of the height from the bottom on printed cards).
                assert!(88.0 - c.ink[3] >= 0.5, "{lang:?} {spot:?}: {c:?}");
                assert!(88.0 - c.ink[1] < 88.0 * 0.033, "{lang:?} {spot:?}: {c:?}");
            }
            for spot in SPOTS {
                let c = rect(
                    &l,
                    63.0,
                    88.0,
                    Position {
                        align: Align::End,
                        ..spot
                    },
                );
                assert!(
                    c.x0 > 63.0 * 0.12 && c.x1 < 63.0 * 0.88,
                    "{lang:?} {spot:?}: {c:?}"
                );
            }
            // The size, never below ~4 pt (1.41 mm em).
            for spot in SPOTS {
                assert!(rect(&l, 63.0, 88.0, spot).em > 1.4);
            }
        }
    }

    #[test]
    fn upper_footer_spot_fits_between_frame_and_artist() {
        for lang in DesignLang::ALL {
            let c = rect(&card_line(lang), 63.0, 88.0, UPPER_FOOTER);
            assert!(c.x0 > 63.0 * 0.12 && c.x1 < 63.0 * 0.88, "{lang:?}: {c:?}");
            assert!(c.em > 1.4, "{lang:?}: {c:?}");
            let d = rect(&card_line(lang), 63.0, 88.0, UPPER_FOOTER_RIGHT);
            assert!(d.x0 > 63.0 * 0.12 && d.x1 < 63.0 * 0.88, "{lang:?}: {d:?}");
            // Above the artist and copyright line (3.3 % from the bottom) and below the frame line
            // (~7.1 %).
            assert!(88.0 - c.ink[3] > 88.0 * 0.033, "{lang:?}: {c:?}");
            assert!(88.0 - c.ink[1] < 88.0 * 0.070, "{lang:?}: {c:?}");
        }
    }

    #[test]
    fn designed_card_seals_first_footer_line_custom_at_bottom() {
        let l = card_line(DesignLang::Es);
        let img = card([10, 10, 12]);
        assert_eq!(place_as(&img, &l, Origin::Design).spot, UPPER_FOOTER);
        // Without knowing where it comes from, as usual.
        assert_eq!(place(&img, &l).spot, SPOTS[0]);
        assert_eq!(place_as(&img, &l, Origin::Custom).spot, SPOTS[0]);
    }

    #[test]
    fn busy_first_line_center_moves_right() {
        let l = card_line(DesignLang::Es);
        let mut img = card([0, 0, 0]);
        let c = rect(&l, 630.0, 880.0, UPPER_FOOTER);
        let y = ((c.ink[1] + c.ink[3]) / 2.0) as u32;
        // First column text at center-left, like the artist of the default footer.
        for x in 150..330 {
            img.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
        }
        let col = place_as(&img, &l, Origin::Design);
        assert_eq!(col.spot, UPPER_FOOTER_RIGHT);
        assert_eq!(col.background, Backdrop::Band { light: true });
    }

    #[test]
    fn text_in_first_footer_line_falls_back() {
        let l = card_line(DesignLang::Es);
        let mut img = card([0, 0, 0]);
        let c = rect(&l, 630.0, 880.0, UPPER_FOOTER);
        let y = ((c.ink[1] + c.ink[3]) / 2.0) as u32;
        for x in 100..560 {
            img.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
        }
        let col = place_as(&img, &l, Origin::Design);
        assert_eq!(col.spot, SPOTS[0]);
        assert_eq!(col.background, Backdrop::Band { light: true });
    }

    #[test]
    fn with_artist_centered_on_both_lines_goes_bottom_right() {
        // Like the editor's default footer: text in the center-left of both lines and the right
        // free (except the power/toughness box, which reaches the upper line).
        let l = card_line(DesignLang::Es);
        let mut img = card([0, 0, 0]);
        let height = rect(&l, 630.0, 880.0, UPPER_FOOTER);
        let low = rect(&l, 630.0, 880.0, SPOTS[0]);
        for c in [height, low] {
            let y = ((c.ink[1] + c.ink[3]) / 2.0) as u32;
            for x in 120..300 {
                img.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
            }
        }
        for x in 400..560 {
            img.put_pixel(x, height.ink[3] as u32, image::Rgba([255, 255, 255, 255]));
        }
        let col = place_as(&img, &l, Origin::Design);
        assert_eq!(
            col.spot,
            Position {
                align: Align::End,
                ..SPOTS[0]
            }
        );
        assert_eq!(col.background, Backdrop::Band { light: true });
    }

    #[test]
    fn designed_card_avoids_footer_descenders() {
        // A thin descender that enters the usual box from above: it barely moves the average
        // deviation (a custom image does not take it into account), but on a designed one it
        // counts.
        let l = card_line(DesignLang::Es);
        let mut img = card([0, 0, 0]);
        let c = rect(&l, 630.0, 880.0, SPOTS[0]);
        let y = c.ink[1].ceil() as u32 + 1;
        for x in 250..256 {
            img.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
            img.put_pixel(x, y + 1, image::Rgba([255, 255, 255, 255]));
        }
        // And the upper footer, occupied, so that the lower ones are reached.
        let height = rect(&l, 630.0, 880.0, UPPER_FOOTER);
        let ya = ((height.ink[1] + height.ink[3]) / 2.0) as u32;
        for x in 100..560 {
            img.put_pixel(x, ya, image::Rgba([255, 255, 255, 255]));
        }
        assert_eq!(place_as(&img, &l, Origin::Custom).spot, SPOTS[0]);
        let col = place_as(&img, &l, Origin::Design);
        assert_ne!(col.spot, SPOTS[0]);
        assert_eq!(col.background, Backdrop::Band { light: true });
    }

    #[test]
    fn over_art_designed_card_avoids_upper_footer_pill() {
        let mut img = card([20, 20, 20]);
        for (x, y, p) in img.enumerate_pixels_mut() {
            p.0 = [((x * 7) % 256) as u8, ((y * 13) % 256) as u8, 90, 255];
        }
        let col = place_as(&img, &card_line(DesignLang::En), Origin::Design);
        assert_eq!(col.background, Backdrop::Pill);
        assert_ne!(col.spot, UPPER_FOOTER);
    }

    #[test]
    fn language_of_a_card() {
        assert_eq!(language(Some("ja")), DesignLang::Ja);
        assert_eq!(language(Some("ph")), DesignLang::En);
        assert_eq!(language(None), DesignLang::En);
    }

    #[test]
    fn on_flat_border_goes_alone_with_contrast() {
        let l = card_line(DesignLang::Es);
        let band = |light| Placement {
            spot: SPOTS[0],
            background: Backdrop::Band { light },
            weight: SealWeight::Normal,
        };
        assert_eq!(place(&card([10, 10, 12]), &l), band(true));
        assert_eq!(place(&card([245, 245, 240]), &l), band(false));
        // Even the most awkward gray has 4.5:1 with one of the two.
        for gray in [100u8, 118, 120, 135] {
            assert!(matches!(
                place(&card([gray; 3]), &l).background,
                Backdrop::Band { .. }
            ));
        }
    }

    #[test]
    fn over_art_goes_in_a_pill() {
        let mut img = card([20, 20, 20]);
        for (x, y, p) in img.enumerate_pixels_mut() {
            p.0 = [((x * 7) % 256) as u8, ((y * 13) % 256) as u8, 90, 255];
        }
        assert_eq!(
            place(&img, &card_line(DesignLang::En)).background,
            Backdrop::Pill
        );
    }

    #[test]
    fn low_footer_finds_a_lower_spot() {
        // A black border with a line of white text right where the usual seal would go.
        let l = card_line(DesignLang::Es);
        let mut img = card([0, 0, 0]);
        let c = rect(&l, 630.0, 880.0, SPOTS[0]);
        let dash = c.ink[1].ceil() as u32 + 1;
        for x in 100..530 {
            img.put_pixel(x, dash, image::Rgba([255, 255, 255, 255]));
        }
        let col = place(&img, &l);
        assert_ne!(col.spot, SPOTS[0]);
        assert_eq!(col.background, Backdrop::Band { light: true });
        // And the chosen spot does not touch the line.
        let c = rect(&l, 630.0, 880.0, col.spot);
        assert!(c.ink[1] > f64::from(dash));
    }

    #[test]
    fn painting_changes_only_the_seal_strip() {
        for lang in [DesignLang::Es, DesignLang::Ja, DesignLang::Ru] {
            let before = card([12, 12, 12]);
            let mut img = before.clone();
            let col = paint(&mut img, lang);
            assert_eq!(col.background, Backdrop::Band { light: true });
            let c = rect(&card_line(lang), 630.0, 880.0, col.spot);
            let mut changed = 0;
            for (x, y, p) in img.enumerate_pixels() {
                if p != before.get_pixel(x, y) {
                    changed += 1;
                    let (x, y) = (f64::from(x), f64::from(y));
                    assert!(x >= c.x0.floor() && x <= c.x1.ceil(), "{lang:?} x={x}");
                    assert!(y >= c.y0.floor() && y <= c.y1.ceil(), "{lang:?} y={y}");
                }
            }
            assert!(
                changed > 200,
                "{lang:?}: almost nothing painted ({changed})"
            );
        }
    }

    #[test]
    fn bleed_image_placement_matches_the_card() {
        // Plain black border and a white bleed around: without removing it, the box would
        // touch the white below and give something else.
        let card_px = card([5, 5, 5]);
        let b = 30u32;
        let mut with = RgbaImage::from_pixel(630 + 2 * b, 880 + 2 * b, image::Rgba([255; 4]));
        image::imageops::overlay(&mut with, &card_px, i64::from(b), i64::from(b));
        let png = crate::imaging::encode::png(&with).unwrap();
        // 630 px = 63 mm → 10 px/mm → 3 mm of bleed.
        let r = placements(
            &png,
            63.0,
            3.0,
            &[DesignLang::Es, DesignLang::Ko],
            Origin::Custom,
            SealStyle::default(),
        )
        .unwrap();
        for (lang, c) in r {
            assert_eq!(c, place(&card_px, &card_line(lang)), "{lang:?}");
        }
    }

    /// The thumbnail and the PDF see the same card at very different sizes: they have to
    /// choose the same (plan B, "a single geometry").
    #[test]
    fn thumbnail_and_pdf_choose_the_same() {
        let mut large = RgbaImage::from_pixel(1488, 2079, image::Rgba([8, 8, 8, 255]));
        // A thin footer line, right where the usual seal would go.
        let l = card_line(DesignLang::Es);
        let c = rect(&l, 1488.0, 2079.0, SPOTS[0]);
        for y in (c.ink[1] as u32 + 2)..(c.ink[1] as u32 + 6) {
            for x in 300..1200 {
                large.put_pixel(x, y, image::Rgba([230, 230, 230, 255]));
            }
        }
        let expected = place(&large, &l);
        for width in [146u32, 244, 488, 745] {
            let height = (2079.0 * f64::from(width) / 1488.0).round() as u32;
            let mini = image::imageops::resize(&large, width, height, image::imageops::Triangle);
            assert_eq!(place(&mini, &l), expected, "{width}");
        }
    }

    #[test]
    fn same_input_gives_same_pixels() {
        let mut a = card([200, 30, 30]);
        let mut b = a.clone();
        paint(&mut a, DesignLang::Zht);
        paint(&mut b, DesignLang::Zht);
        assert_eq!(a, b);
    }

    const FIXED: [SealPosition; 8] = [
        SealPosition::BottomLeft,
        SealPosition::BottomCenter,
        SealPosition::BottomRight,
        SealPosition::TopLeft,
        SealPosition::TopCenter,
        SealPosition::TopRight,
        SealPosition::Left,
        SealPosition::Right,
    ];

    fn style(position: SealPosition, size: u16) -> SealStyle {
        SealStyle {
            size,
            position,
            ..SealStyle::default()
        }
    }

    #[test]
    fn the_factory_look_is_the_default_and_is_not_written() {
        let f = SealStyle::default();
        assert!(f.is_factory());
        assert_eq!(f.factor(), 1.0);
        // An empty object (a deck of earlier versions) reads as the factory one.
        let read: SealStyle = serde_json::from_str("{}").unwrap();
        assert_eq!(read, f);
        // The size always stays within its limits: the seal never disappears.
        assert_eq!(style(SealPosition::Auto, 10).factor(), 0.8);
        assert_eq!(style(SealPosition::Auto, 900).factor(), 1.5);
    }

    #[test]
    fn every_fixed_spot_stays_on_its_edge_at_every_size() {
        let (w, h) = (63.0, 88.0);
        for lang in DesignLang::ALL {
            for weight in [SealWeight::Normal, SealWeight::Thin] {
                let l = card_line_weighted(lang, weight);
                for position in FIXED {
                    for size in [MIN_SIZE, 100, MAX_SIZE] {
                        let spot = Position {
                            scale: style(position, size).factor(),
                            ..position.spot().unwrap()
                        };
                        let c = rect(&l, w, h, spot);
                        let [x0, y0, x1, y1] = c.ink_on_card();
                        let b = c.box_on_card();
                        let what = format!("{lang:?} {weight:?} {position:?} {size}");
                        // On the card, clear of the cut and of the rounded corners.
                        assert!(b[0] >= 0.0 && b[1] >= 0.0, "{what}: {b:?}");
                        assert!(b[2] <= w && b[3] <= h, "{what}: {b:?}");
                        // Never towards the center: within the outer 8 % of the edge.
                        match spot.side {
                            Side::Bottom => assert!(y0 > h * 0.92, "{what}: {y0}"),
                            Side::Top => assert!(y1 < h * 0.08, "{what}: {y1}"),
                            Side::Left => assert!(x1 < w * 0.08 + 1.0, "{what}: {x1}"),
                            Side::Right => assert!(x0 > w * 0.92 - 1.0, "{what}: {x0}"),
                        }
                        // Vertical on the sides, horizontal at the top and bottom.
                        let vertical = matches!(spot.side, Side::Left | Side::Right);
                        assert_eq!(y1 - y0 > x1 - x0, vertical, "{what}");
                    }
                }
            }
        }
    }

    #[test]
    fn size_and_weight_change_the_line() {
        let normal = card_line(DesignLang::En);
        let thin = card_line_weighted(DesignLang::En, SealWeight::Thin);
        assert!(thin.width < normal.width);
        assert_eq!(thin.weight, THIN_WEIGHT);
        // The CJK fonts have one weight: thin stays as it is.
        let ja = card_line_weighted(DesignLang::Ja, SealWeight::Thin);
        assert_eq!(ja.weight, WEIGHT);
        assert_eq!(ja.width, card_line(DesignLang::Ja).width);
        // The size scales the em.
        let img = card([5, 5, 5]);
        let big = place_styled(
            &img,
            &normal,
            Origin::Custom,
            style(SealPosition::Auto, 150),
        );
        let factory = place(&img, &normal);
        assert!((big.spot.scale / factory.spot.scale - 1.5).abs() < 1e-9);
    }

    #[test]
    fn a_fixed_spot_and_the_pill_are_kept() {
        let l = card_line(DesignLang::Es);
        let img = card([5, 5, 5]);
        let at = place_styled(&img, &l, Origin::Custom, style(SealPosition::TopLeft, 100));
        assert_eq!(at.spot.side, Side::Top);
        assert_eq!(at.spot.align, Align::Start);
        // Black border: white text, alone.
        assert_eq!(at.background, Backdrop::Band { light: true });
        let pill = SealStyle {
            pill: true,
            ..SealStyle::default()
        };
        assert_eq!(
            place_styled(&img, &l, Origin::Custom, pill).background,
            Backdrop::Pill
        );
        // Over the art (a checkerboard), a fixed spot also goes on the pill.
        let mut art = card([5, 5, 5]);
        for (x, y, p) in art.enumerate_pixels_mut() {
            if (x / 12 + y / 12) % 2 == 0 {
                *p = image::Rgba([250, 250, 250, 255]);
            }
        }
        assert_eq!(
            place_styled(&art, &l, Origin::Custom, style(SealPosition::Right, 100)).background,
            Backdrop::Pill
        );
    }

    #[test]
    fn on_the_sides_only_that_strip_changes() {
        for (position, left) in [(SealPosition::Left, true), (SealPosition::Right, false)] {
            let mut img = card([5, 5, 5]);
            let before = img.clone();
            paint_styled(
                &mut img,
                DesignLang::En,
                Origin::Custom,
                style(position, 100),
            );
            let mut changed = 0;
            for (x, y, p) in img.enumerate_pixels() {
                if p != before.get_pixel(x, y) {
                    changed += 1;
                    let strip = if left { x < 40 } else { x >= 630 - 40 };
                    assert!(strip, "{position:?}: ({x}, {y})");
                    // Centered along the edge: not at the ends.
                    assert!(y > 100 && y < 780, "{position:?}: ({x}, {y})");
                }
            }
            assert!(changed > 100, "{position:?}: {changed}");
        }
    }

    #[test]
    fn the_frame_turns_the_same_for_box_and_transform() {
        let l = card_line(DesignLang::Es);
        for position in FIXED {
            let c = rect(&l, 630.0, 880.0, position.spot().unwrap());
            let [sx, ky, kx, sy, tx, ty] = c.transform().map(f64::from);
            for (u, v) in [(c.x0, c.y0), (c.x1, c.y1), (c.x, c.base)] {
                let by_transform = (sx * u + kx * v + tx, ky * u + sy * v + ty);
                let (x, y) = c.to_card(u, v);
                assert!((by_transform.0 - x).abs() < 1e-3, "{position:?}");
                assert!((by_transform.1 - y).abs() < 1e-3, "{position:?}");
            }
        }
    }
}
