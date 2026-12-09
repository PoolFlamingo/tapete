//! **The seal in the PDF**: vector text on top of each card (that way the card image
//! still goes in unchanged) and each sheet's margin line. The glyphs, their position and
//! the box come from `crate::seal`, the same thing the thumbnail paints.

use std::collections::BTreeMap;

use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Transform};
use krilla::num::NormalizedF32;
use krilla::paint::{Fill, FillRule};
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, KrillaGlyph, Tag};
use krilla::Data;

use crate::design::model::DesignLang;
use crate::layout::{Page, RectMm};
use crate::seal::{self, Backdrop, Placement, Stroke, TextLine};
use crate::units::mm_to_pt;

/// A slot's seal: its language and how it goes (decided by `seal::place` looking at the
/// card image).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotSeal {
    pub lang: DesignLang,
    pub placement: Placement,
}

/// The size of the margin line (pt) and the minimum gap it needs (mm).
const SHEET_SIZE_PT: f32 = 6.0;
const SHEET_GAP_MM: f64 = 3.2;
const SHEET_GRAY: u8 = 120;

fn pt(mm: f64) -> f32 {
    mm_to_pt(mm) as f32
}

/// The document's fonts, one per language and weight (krilla subsets and embeds them once).
#[derive(Default)]
pub(crate) struct Fonts(BTreeMap<(DesignLang, u32), Option<Font>>);

impl Fonts {
    fn from(&mut self, lang: DesignLang, weight: f32) -> Option<Font> {
        self.0
            .entry((lang, weight.to_bits()))
            .or_insert_with(|| {
                let (data, variable) = seal::font(lang);
                let data = Data::from(data);
                if variable {
                    Font::new_variable(data, 0, &[(Tag::new(b"wght"), weight)])
                } else {
                    Font::new(data, 0)
                }
            })
            .clone()
    }
}

fn path(strokes: &[Stroke]) -> Option<krilla::geom::Path> {
    let mut pb = PathBuilder::new();
    for t in strokes {
        match *t {
            Stroke::Move(x, y) => pb.move_to(x, y),
            Stroke::TextLine(x, y) => pb.line_to(x, y),
            Stroke::Cubic(a, b, c, d, x, y) => pb.cubic_to(a, b, c, d, x, y),
            Stroke::Close => pb.close(),
        }
    }
    pb.finish()
}

fn fill(r: u8, g: u8, b: u8, opacity: f32) -> Fill {
    Fill {
        paint: rgb::Color::new(r, g, b).into(),
        opacity: NormalizedF32::new(opacity).unwrap_or(NormalizedF32::ONE),
        rule: FillRule::NonZero,
    }
}

fn text(s: &mut Surface, fonts: &mut Fonts, l: &TextLine, x: f32, base: f32, em: f32) {
    let Some(source) = fonts.from(l.lang, l.weight) else {
        return;
    };
    let glyphs: Vec<KrillaGlyph> = l
        .glyphs
        .iter()
        .map(|g| {
            KrillaGlyph::new(
                GlyphId::new(g.id),
                g.advance,
                0.0,
                0.0,
                0.0,
                g.range.clone(),
                None,
            )
        })
        .collect();
    s.draw_glyphs(Point::from_xy(x, base), &glyphs, source, l.text, em, false);
}

/// The seal on top of a card (`trim`, the slot's cut rectangle). It is drawn in the seal's own
/// frame (`seal::Rect`) with that frame's transform: turned on the sides, like the thumbnail.
pub(crate) fn draw_seal(s: &mut Surface, fonts: &mut Fonts, trim: &RectMm, seal: &SlotSeal) {
    let l = seal::card_line_weighted(seal.lang, seal.placement.weight);
    let (ox, oy) = (pt(trim.x), pt(trim.y));
    let c = seal::rect(
        &l,
        f64::from(pt(trim.w)),
        f64::from(pt(trim.h)),
        seal.placement.spot,
    );
    let [sx, ky, kx, sy, tx, ty] = c.transform();
    s.push_transform(&Transform::from_row(sx, ky, kx, sy, tx + ox, ty + oy));
    if seal.placement.background == Backdrop::Pill {
        let strokes = seal::pill(c.x0 as f32, c.y0 as f32, c.x1 as f32, c.y1 as f32);
        if let Some(p) = path(&strokes) {
            s.set_fill(Some(fill(0, 0, 0, seal::PILL_OPACITY)));
            s.draw_path(&p);
        }
    }
    let (r, g, b) = seal.placement.color();
    s.set_fill(Some(fill(r, g, b, 1.0)));
    text(s, fonts, &l, c.x as f32, c.base as f32, c.em as f32);
    s.set_fill(Some(Fill::default()));
    s.pop();
}

/// Where a sheet's margin line goes: centered in the bottom margin, below the cards and
/// guides; if it does not fit, in the top one; if not there either, it does not go.
/// Returns the baseline (mm from the top).
pub(crate) fn sheet_baseline(p: &Page) -> Option<f64> {
    let em_mm = f64::from(SHEET_SIZE_PT) * 25.4 / 72.0;
    let mut bottom = 0.0f64;
    let mut top = p.height_mm;
    for slot in &p.slots {
        bottom = bottom.max(slot.bleed.y + slot.bleed.h);
        top = top.min(slot.bleed.y);
    }
    for g in &p.guides {
        bottom = bottom.max(g.y1.max(g.y2));
        top = top.min(g.y1.min(g.y2));
    }
    let gap_below = p.height_mm - bottom;
    if gap_below >= SHEET_GAP_MM {
        return Some(bottom + gap_below / 2.0 + em_mm * 0.35);
    }
    if top >= SHEET_GAP_MM {
        return Some(top / 2.0 + em_mm * 0.35);
    }
    None
}

/// The margin line ("Made with Tapete · Not for sale", in the app's language).
pub(crate) fn draw_sheet_line(s: &mut Surface, fonts: &mut Fonts, p: &Page, lang: DesignLang) {
    let Some(base) = sheet_baseline(p) else {
        return;
    };
    let l = seal::text_line(seal::sheet_text(lang), lang);
    let width = l.width * SHEET_SIZE_PT;
    let x = (pt(p.width_mm) - width) / 2.0;
    s.set_fill(Some(fill(SHEET_GRAY, SHEET_GRAY, SHEET_GRAY, 1.0)));
    text(s, fonts, &l, x, pt(base), SHEET_SIZE_PT);
    s.set_fill(Some(Fill::default()));
}
