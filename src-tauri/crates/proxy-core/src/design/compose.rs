//! **Composite cards** (Phase 5): those that are not a normal face.
//!
//! - Split, Fuse and Room: two mini cards turned 90°.
//! - Aftermath: the top half normal and the bottom one turned to the right,
//!   each with its own art.
//! - Flip: two half cards, the bottom one turned 180°, with the art in the middle.
//! - Battle: the front face landscape and turned.
//! - Meld: the back is half of the melded card, turned.
//! - Large cards: planes (landscape), schemes and Vanguard.
//!
//! All of them are built with [`paint_face`] on canvases of the right size and
//! pasted turned: a single engine for everything.

use image::RgbaImage;
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

use super::effective::EffectiveDesign;
use super::layout_engine::{body_of, card_layout, large_size_mm, Body, CardLayout};
use super::model::{CardData, DesignLang, DesignWarning};
use super::pack::{Pack, StyleDef};
use super::render::{
    footer_text, from_pixmap, paint_face, rounded_mask, style_for, Engine, FaceIndicator, Piece,
    PieceOptions, Render, RenderTarget, Resources,
};
use super::{engine_texts, DesignError};
use crate::model::CardSize;

/// How a piece is turned when pasting it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PieceTurn {
    Unchanged,
    /// 90° to the left: the top of the piece ends up on the left.
    Left,
    /// 90° to the right: the top of the piece ends up on the right.
    Right,
    Half,
}

impl PieceTurn {
    /// In degrees, as `tiny-skia` (and CSS) turn them: positive, to the right.
    fn degrees(self) -> f32 {
        match self {
            PieceTurn::Unchanged => 0.0,
            PieceTurn::Left => -90.0,
            PieceTurn::Right => 90.0,
            PieceTurn::Half => 180.0,
        }
    }
}

/// Pastes `src` into the rectangle `(x, y, w, h)` (px) of `dest`, turned and
/// fitted without distortion, centered. Returns the transform (to know
/// where each point of the piece ends up).
fn paste(
    dest: &mut Pixmap,
    src: &Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    rotation: PieceTurn,
) -> Transform {
    let (sw, sh) = (src.width() as f32, src.height() as f32);
    let (rw, rh) = match rotation {
        PieceTurn::Left | PieceTurn::Right => (sh, sw),
        _ => (sw, sh),
    };
    let s = (w / rw).min(h / rh);
    let t = Transform::from_translate(x + w / 2.0, y + h / 2.0)
        .pre_rotate(rotation.degrees())
        .pre_scale(s, s)
        .pre_translate(-sw / 2.0, -sh / 2.0);
    dest.draw_pixmap(
        0,
        0,
        src.as_ref(),
        &PixmapPaint {
            quality: if (s - 1.0).abs() < 1e-3 && rotation != PieceTurn::Unchanged {
                FilterQuality::Nearest
            } else {
                FilterQuality::Bicubic
            },
            ..PixmapPaint::default()
        },
        t,
        None,
    );
    t
}

/// Where in `dest` (fractions) the art slot of a piece (fractions of
/// the piece) pasted with the transform `t` ends up.
fn pasted_slot(slot: [f32; 4], src: &Pixmap, t: Transform, dest: &Pixmap) -> [f32; 4] {
    let (sw, sh) = (src.width() as f32, src.height() as f32);
    let [x, y, w, h] = slot;
    let mut p = [
        tiny_skia::Point::from_xy(x * sw, y * sh),
        tiny_skia::Point::from_xy((x + w) * sw, (y + h) * sh),
    ];
    t.map_points(&mut p);
    let (dw, dh) = (dest.width() as f32, dest.height() as f32);
    let (x0, x1) = (p[0].x.min(p[1].x), p[0].x.max(p[1].x));
    let (y0, y1) = (p[0].y.min(p[1].y), p[0].y.max(p[1].y));
    [x0 / dw, y0 / dh, (x1 - x0) / dw, (y1 - y0) / dh]
}

/// The canvas of a composite: black or, for the live preview overlay,
/// transparent (the screen puts the black and the art underneath).
fn composite_canvas(width: u32, height: u32, layer: Option<usize>) -> Result<Pixmap, DesignError> {
    let mut l = Pixmap::new(width, height).ok_or(DesignError::Canvas)?;
    if layer.is_none() {
        l.fill(tiny_skia::Color::BLACK);
    }
    Ok(l)
}

fn style(
    rec: &Resources<'_>,
    e: &EffectiveDesign,
    lang: DesignLang,
    layout: Option<&str>,
    warnings: &mut Vec<DesignWarning>,
) -> Result<StyleDef, DesignError> {
    face_style(rec, e, 0, lang, layout, warnings)
}

/// The style of a face (the pack conditions look at that face, in the
/// language being painted).
fn face_style(
    rec: &Resources<'_>,
    e: &EffectiveDesign,
    face: usize,
    lang: DesignLang,
    layout: Option<&str>,
    warnings: &mut Vec<DesignWarning>,
) -> Result<StyleDef, DesignError> {
    style_for(
        rec,
        e.design.style,
        e.design.pack_style.as_deref(),
        layout,
        Some(&super::render::facts_of(e, face, lang)),
        warnings,
    )
}

/// The layout of a simple face according to its body.
fn face_layout(
    e: &EffectiveDesign,
    face: usize,
    body: Body,
    layout_kind: CardLayout,
) -> Option<&'static str> {
    if body == Body::Chapters {
        return Some("saga");
    }
    if body == Body::Dungeon {
        return Some("dungeon");
    }
    // Classes with their own layout (art on one side, levels on the other) if
    // the pack brings it; if not, the tall box (`style_for`).
    if body == Body::Levels && layout_kind == CardLayout::Class {
        return Some("class");
    }
    let _ = face;
    let token = e.design.card.is_token()
        || matches!(
            layout_kind,
            CardLayout::Emblem | CardLayout::DoubleFacedToken
        );
    if token {
        return Some("token");
    }
    // Bodies with sections need a bigger box.
    matches!(
        body,
        Body::Loyalty | Body::Levels | Body::Case | Body::Leveler | Body::Station
    )
    .then_some("tall")
}

/// MDFC without the other-face tab: it says nothing new when it is of the same
/// type and costs nothing (both are Land, like the Pathways).
pub(super) fn redundant_tab(card: &CardData, lang: DesignLang, face: usize) -> bool {
    let (Some(own), Some(other)) = (card.faces.get(face), card.faces.get(1 - face.min(1))) else {
        return false;
    };
    other.mana_cost.is_empty() && own.type_line.get(lang).trim() == other.type_line.get(lang).trim()
}

/// Paints a "simple" face (with its body and, on double-faced ones, its
/// indicator) at the given size.
#[allow(clippy::too_many_arguments)]
fn simple_face(
    engine: &mut Engine,
    e: &EffectiveDesign,
    lang: DesignLang,
    rec: &Resources<'_>,
    layout_kind: CardLayout,
    face: usize,
    width: u32,
    height: u32,
    layer: bool,
) -> Result<Piece, DesignError> {
    let d = &e.design;
    let body = body_of(&d.card, face);
    let mut warnings = Vec::new();
    let st = face_style(
        rec,
        e,
        face,
        lang,
        face_layout(e, face, body, layout_kind),
        &mut warnings,
    )?;
    let mut o = PieceOptions::of(face, body, width, height);
    // The overlay: everything except the art, over transparency.
    o.transparent = layer;
    o.no_art = layer;
    match layout_kind {
        CardLayout::Transform | CardLayout::Battle | CardLayout::Meld => {
            o.indicator = Some(if face == 0 {
                FaceIndicator::Sun
            } else {
                FaceIndicator::Moon
            });
        }
        CardLayout::Mdfc => {
            o.indicator = Some(if face == 0 {
                FaceIndicator::Front
            } else {
                FaceIndicator::Back
            });
            let other = d
                .card
                .faces
                .get(1 - face.min(1))
                .cloned()
                .unwrap_or_default();
            if !redundant_tab(&d.card, lang, face) {
                o.other_face = Some((other.type_line.get(lang).clone(), other.mana_cost));
            }
        }
        CardLayout::Adventure => o.adventure = Some(1),
        CardLayout::Prepare => {
            o.adventure = Some(1);
            o.book_on_right = true;
        }
        _ => {}
    }
    paint_face(engine, e, lang, rec, st, warnings, &o)
}

/// Two turned mini cards: split, Fuse and Room. In portrait, the first
/// half at the bottom and the second at the top (turning the card to the right
/// they read from left to right). With `layer`, that half goes without art
/// and the piece says where its slot is (the live preview).
#[allow(clippy::too_many_arguments)]
fn split_card(
    engine: &mut Engine,
    e: &EffectiveDesign,
    lang: DesignLang,
    rec: &Resources<'_>,
    layout_kind: CardLayout,
    width: u32,
    height: u32,
    layer: Option<usize>,
) -> Result<Piece, DesignError> {
    let mut canvas = composite_canvas(width, height, layer)?;
    let mut slot = None;
    let (aw, ah) = (width as f32, height as f32);
    let k = aw / 63.0;
    // Fuse: the common strip goes on the right (at the bottom, in landscape).
    let strip = if layout_kind == CardLayout::Fuse {
        6.0 * k
    } else {
        0.0
    };
    let margin = 0.8 * k;
    let half_height = (ah - 3.0 * margin) / 2.0;
    let region_w = aw - strip - 2.0 * margin;
    // The mini card in portrait: its width is the height of the half.
    let (pw, ph) = {
        let w = half_height;
        let h = w * 88.0 / 63.0;
        if h <= region_w {
            (w, h)
        } else {
            (region_w * 63.0 / 88.0, region_w)
        }
    };
    let mut warnings = Vec::new();
    let mut missing = Vec::new();
    // Fuse: the Fuse line goes in the strip, not in each half.
    let without_fuse = (layout_kind == CardLayout::Fuse).then(|| {
        let mut e2 = e.clone();
        for (i, f) in e2.design.faces.iter_mut().enumerate() {
            let rules = super::draft::effective_rules(&e.design, i, lang);
            let clean_lines: Vec<&str> = rules
                .lines()
                .filter(|x| !engine_texts::is_fuse_line(x))
                .collect();
            let t = f.texts.get_mut(lang);
            if t.rules_override.is_none() {
                t.rules_override = Some(clean_lines.join("\n"));
            }
        }
        e2
    });
    let halves_design = without_fuse.as_ref().unwrap_or(e);
    for (i, face) in [0usize, 1].into_iter().enumerate() {
        if e.design.card.faces.len() <= face {
            break;
        }
        let mut av = Vec::new();
        let body = body_of(&e.design.card, face);
        let st = style(rec, e, lang, None, &mut av)?;
        let mut o = PieceOptions::of(face, body, pw.round() as u32, ph.round() as u32);
        let remove_art = layer == Some(face);
        o.transparent = remove_art;
        o.no_art = remove_art;
        let mut p = paint_face(engine, halves_design, lang, rec, st, av, &o)?;
        // The rules put here are not "edited by hand" (unless they already
        // were).
        let by_hand = e
            .design
            .faces
            .get(face)
            .is_some_and(|f| f.has_manual_rules());
        if without_fuse.is_some() && !by_hand {
            p.warnings
                .retain(|a| !matches!(a, DesignWarning::RulesEdited { .. }));
        }
        let y = if i == 0 {
            2.0 * margin + half_height
        } else {
            margin
        };
        let t = paste(
            &mut canvas,
            &p.px,
            margin,
            y,
            region_w,
            half_height,
            PieceTurn::Left,
        );
        if remove_art {
            slot = p.art.map(|a| pasted_slot(a, &p.px, t, &canvas));
        }
        warnings.extend(p.warnings);
        missing.extend(p.missing);
    }
    if strip > 0.0 {
        fuse_strip(
            engine,
            e,
            lang,
            rec,
            &mut canvas,
            aw - strip,
            strip,
            &mut missing,
        )?;
    }
    Ok(Piece {
        px: canvas,
        warnings,
        missing,
        art: slot,
        art_extension: 0.0,
        art_rotation: PieceTurn::Left.degrees(),
    })
}

/// The Fuse strip: a landscape piece with the reminder.
#[allow(clippy::too_many_arguments)]
fn fuse_strip(
    engine: &mut Engine,
    e: &EffectiveDesign,
    lang: DesignLang,
    rec: &Resources<'_>,
    canvas: &mut Pixmap,
    x: f32,
    w: f32,
    missing: &mut Vec<String>,
) -> Result<(), DesignError> {
    let mut av = Vec::new();
    // A pack without its own strip uses the house one.
    let Some(st) = rec
        .pack
        .layout("fuse")
        .or_else(|| Pack::shared_factory_default().and_then(|p| p.layout("fuse")))
        .cloned()
    else {
        return Ok(());
    };
    let height_px = canvas.height();
    let [wm, hm] = st.size.unwrap_or([88.0, 6.0]);
    // The piece is landscape (88 × 6) and is turned to end up vertical.
    let width_px = (height_px as f32 * wm / 88.0).round() as u32;
    let piece_height = (width_px as f32 * hm / wm).round() as u32;
    let mut o = PieceOptions::of(0, Body::Text, width_px, piece_height);
    o.no_footer = true;
    o.no_art = true;
    o.transparent = true;
    // The strip text is the Fuse line of the first half.
    let text = super::draft::effective_rules(&e.design, 0, lang);
    let line = text
        .lines()
        .find(|l| engine_texts::is_fuse_line(l))
        .unwrap_or(engine_texts::fuse_reminder(lang))
        .to_string();
    let mut e2 = e.clone();
    if let Some(f) = e2.design.faces.get_mut(0) {
        let t = f.texts.get_mut(lang);
        t.rules_override = Some(line);
        t.flavor.clear();
    }
    let p = paint_face(engine, &e2, lang, rec, st, std::mem::take(&mut av), &o)?;
    missing.extend(p.missing);
    paste(canvas, &p.px, x, 0.0, w, height_px as f32, PieceTurn::Left);
    Ok(())
}

/// Aftermath: the first half on top, normal; the second at the bottom, turned to
/// the right as on printed ones (its title ends up on the right edge and reads
/// from top to bottom; split cards turn the other way).
#[allow(clippy::too_many_arguments)]
fn aftermath(
    engine: &mut Engine,
    e: &EffectiveDesign,
    lang: DesignLang,
    rec: &Resources<'_>,
    width: u32,
    height: u32,
    layer: Option<usize>,
) -> Result<Piece, DesignError> {
    let mut canvas = composite_canvas(width, height, layer)?;
    // The slot of the half that goes without art (the live preview).
    let mut slot = None;
    let (aw, ah) = (width as f32, height as f32);
    let k = ah / 88.0;
    let mut warnings = Vec::new();
    let mut missing = Vec::new();
    // Top: a 63 × 51 canvas.
    let mut av = Vec::new();
    let top = style(rec, e, lang, Some("aftermathTop"), &mut av)?;
    let [wa, ha] = top.size.unwrap_or([63.0, 51.0]);
    let height_a = (aw * ha / wa).round() as u32;
    let mut o = PieceOptions::of(0, body_of(&e.design.card, 0), width, height_a);
    o.no_footer = true;
    o.transparent = layer == Some(0);
    o.no_art = layer == Some(0);
    let p = paint_face(engine, e, lang, rec, top, av, &o)?;
    let t = paste(
        &mut canvas,
        &p.px,
        0.0,
        0.0,
        aw,
        height_a as f32,
        PieceTurn::Unchanged,
    );
    if layer == Some(0) {
        slot = p.art.map(|a| {
            let ext = p.art_extension * height_a as f32 / ah;
            (pasted_slot(a, &p.px, t, &canvas), ext, PieceTurn::Unchanged)
        });
    }
    warnings.extend(p.warnings);
    missing.extend(p.missing);
    // Bottom: a portrait canvas that gets turned.
    let mut av = Vec::new();
    let bottom = style(rec, e, lang, Some("aftermathBottom"), &mut av)?;
    let [wb, hb] = bottom.size.unwrap_or([33.0, 63.0]);
    let y0 = height_a as f32;
    let region_h = ah - y0 - 4.6 * k;
    let pw = region_h.round() as u32;
    let ph = (region_h * hb / wb).round() as u32;
    // With its own art, as on printed ones (that of the second
    // face of the design); a pack without an art window in `aftermathBottom`
    // leaves it out.
    let mut o = PieceOptions::of(1, body_of(&e.design.card, 1), pw, ph);
    o.no_footer = true;
    o.transparent = layer == Some(1);
    o.no_art = layer == Some(1);
    let p = paint_face(engine, e, lang, rec, bottom, av, &o)?;
    let t = paste(&mut canvas, &p.px, 0.0, y0, aw, region_h, PieceTurn::Right);
    if layer == Some(1) {
        // Turned, the fade extension does not go downwards: without it.
        slot = p
            .art
            .map(|a| (pasted_slot(a, &p.px, t, &canvas), 0.0, PieceTurn::Right));
    }
    warnings.extend(p.warnings);
    missing.extend(p.missing);
    loose_footer(engine, e, lang, rec, &mut canvas, &mut missing)?;
    Ok(Piece {
        px: canvas,
        warnings,
        missing,
        art: slot.map(|h| h.0),
        art_extension: slot.map_or(0.0, |h| h.1),
        art_rotation: slot.map_or(0.0, |h| h.2.degrees()),
    })
}

/// The footer of the whole card (for composites), with the `footer` layout.
fn loose_footer(
    engine: &mut Engine,
    e: &EffectiveDesign,
    lang: DesignLang,
    rec: &Resources<'_>,
    canvas: &mut Pixmap,
    missing: &mut Vec<String>,
) -> Result<(), DesignError> {
    // A pack without its own uses the house one.
    let Some(st) = rec
        .pack
        .layout("footer")
        .or_else(|| Pack::shared_factory_default().and_then(|p| p.layout("footer")))
        .cloned()
    else {
        return Ok(());
    };
    let (w, h) = (canvas.width(), canvas.height());
    let mut o = PieceOptions::of(0, Body::Text, w, h);
    o.transparent = true;
    o.no_art = true;
    let mut e2 = e.clone();
    // Footer only: no name and no rules.
    for f in &mut e2.design.faces {
        for l in [DesignLang::Es, DesignLang::En, lang] {
            let t = f.texts.get_mut(l);
            t.rules_override = Some(String::new());
            t.flavor.clear();
        }
    }
    let _ = footer_text;
    let p = paint_face(engine, &e2, lang, rec, st, Vec::new(), &o)?;
    missing.extend(p.missing);
    paste(
        canvas,
        &p.px,
        0.0,
        0.0,
        w as f32,
        h as f32,
        PieceTurn::Unchanged,
    );
    Ok(())
}

/// Flip: half a card on top and the other turned 180°, with the art in the middle.
/// Both halves are painted on the whole card (the `flip` layout only
/// uses the top half) and the second one is turned.
#[allow(clippy::too_many_arguments)]
fn flip(
    engine: &mut Engine,
    e: &EffectiveDesign,
    lang: DesignLang,
    rec: &Resources<'_>,
    width: u32,
    height: u32,
    layer: Option<usize>,
) -> Result<Piece, DesignError> {
    let mut canvas = composite_canvas(width, height, layer)?;
    let (aw, ah) = (width as f32, height as f32);
    let mut warnings = Vec::new();
    let mut missing = Vec::new();
    // The art (that of the first half) goes in the top piece.
    let mut slot = None;
    for face in [0usize, 1] {
        let mut av = Vec::new();
        let st = style(rec, e, lang, Some("flip"), &mut av)?;
        let mut o = PieceOptions::of(face, Body::Text, width, height);
        let remove_art = face == 0 && layer == Some(0);
        o.no_footer = true;
        o.transparent = face == 1 || remove_art;
        o.no_art = face == 1 || remove_art;
        let p = paint_face(engine, e, lang, rec, st, av, &o)?;
        let rotation = if face == 0 {
            PieceTurn::Unchanged
        } else {
            PieceTurn::Half
        };
        let t = paste(&mut canvas, &p.px, 0.0, 0.0, aw, ah, rotation);
        if remove_art {
            slot = p
                .art
                .map(|a| (pasted_slot(a, &p.px, t, &canvas), p.art_extension));
        }
        warnings.extend(p.warnings);
        missing.extend(p.missing);
    }
    loose_footer(engine, e, lang, rec, &mut canvas, &mut missing)?;
    Ok(Piece {
        px: canvas,
        warnings,
        missing,
        art: slot.map(|h| h.0),
        art_extension: slot.map_or(0.0, |h| h.1),
        art_rotation: 0.0,
    })
}

/// A landscape piece (battle, plane) painted across and turned to the
/// left for the portrait card.
#[allow(clippy::too_many_arguments)]
fn landscape_piece(
    engine: &mut Engine,
    e: &EffectiveDesign,
    lang: DesignLang,
    rec: &Resources<'_>,
    layout: &str,
    face: usize,
    width: u32,
    height: u32,
    indicator: Option<FaceIndicator>,
    layer: Option<usize>,
) -> Result<Piece, DesignError> {
    let mut av = Vec::new();
    let st = style(rec, e, lang, Some(layout), &mut av)?;
    // Landscape: its width is the height of the card.
    let mut o = PieceOptions::of(face, body_of(&e.design.card, face), height, width);
    o.indicator = indicator;
    let remove_art = layer == Some(face);
    o.transparent = remove_art;
    o.no_art = remove_art;
    let p = paint_face(engine, e, lang, rec, st, av, &o)?;
    let mut canvas = composite_canvas(width, height, layer)?;
    let t = paste(
        &mut canvas,
        &p.px,
        0.0,
        0.0,
        width as f32,
        height as f32,
        PieceTurn::Left,
    );
    let slot = p
        .art
        .filter(|_| remove_art)
        .map(|a| pasted_slot(a, &p.px, t, &canvas));
    Ok(Piece {
        px: canvas,
        warnings: p.warnings,
        missing: p.missing,
        art: slot,
        art_extension: 0.0,
        art_rotation: PieceTurn::Left.degrees(),
    })
}

/// The back of a meld card: half of the melded card (face 1 of the design),
/// turned. The melded one is a portrait card the size of two.
fn meld_back(
    engine: &mut Engine,
    e: &EffectiveDesign,
    lang: DesignLang,
    rec: &Resources<'_>,
    width: u32,
    height: u32,
) -> Result<Piece, DesignError> {
    let mut av = Vec::new();
    let st = style(rec, e, lang, None, &mut av)?;
    // The melded one: as wide as the card is tall and twice as tall as it is wide.
    let (fw, fh) = (height, width * 2);
    let mut o = PieceOptions::of(1, body_of(&e.design.card, 1), fw, fh);
    o.indicator = None;
    let p = paint_face(engine, e, lang, rec, st, av, &o)?;
    let top = e.design.card.meld_top.unwrap_or(true);
    let mut half = Pixmap::new(fw, fh / 2).ok_or(DesignError::Canvas)?;
    let dy = if top { 0.0 } else { -((fh / 2) as f32) };
    half.draw_pixmap(
        0,
        0,
        p.px.as_ref(),
        &PixmapPaint::default(),
        Transform::from_translate(0.0, dy),
        None,
    );
    let mut canvas = Pixmap::new(width, height).ok_or(DesignError::Canvas)?;
    canvas.fill(tiny_skia::Color::BLACK);
    paste(
        &mut canvas,
        &half,
        0.0,
        0.0,
        width as f32,
        height as f32,
        PieceTurn::Left,
    );
    Ok(Piece {
        px: canvas,
        warnings: p.warnings,
        missing: p.missing,
        art: None,
        art_extension: 0.0,
        art_rotation: 0.0,
    })
}

/// Is face `face` painted as a normal face (without turned pieces or
/// large sizes)?
fn is_simple(e: &EffectiveDesign, layout_kind: CardLayout, face: usize) -> bool {
    !(layout_kind.is_split()
        || matches!(
            layout_kind,
            CardLayout::Aftermath
                | CardLayout::Flip
                | CardLayout::Plane
                | CardLayout::Scheme
                | CardLayout::Vanguard
        )
        || (layout_kind == CardLayout::Battle && face == 0)
        || (layout_kind == CardLayout::Meld && face == 1 && e.design.card.faces.len() > 1))
}

/// The card without the art, over transparency, and where the art
/// goes: the preview moves it by itself underneath while dragging,
/// without waiting for a whole render at each step.
pub struct OverlayLayer {
    pub image: RgbaImage,
    /// The art slot, in fractions of the card (x, y, width,
    /// height).
    pub art: [f32; 4],
    /// How far the art continues below the slot (fade extension), in
    /// fractions of the card height.
    pub extension: f32,
    /// The color of the art's edge: the background of the slot on
    /// screen while it moves, if the image does not cover it (zoom below 1).
    pub background: [u8; 3],
    /// The corner radius, in fractions of the width and of the height.
    pub radius: [f32; 2],
    /// The design face whose art goes in the slot.
    pub face: usize,
    /// How turned the art looks in the slot (degrees, positive to the
    /// right): 90 in the bottom half of an Aftermath, -90 on split cards.
    pub rotation: f32,
}

/// The [`OverlayLayer`] of a face or part with an art slot: on composites
/// and large cards, the whole card with that slot transparent and
/// where it is (turned, if the piece is turned). `None` if the part has no
/// art of its own (the second one of a flip) or it is the back of a meld.
#[allow(clippy::too_many_arguments)]
pub fn render_overlay(
    engine: &mut Engine,
    e: &EffectiveDesign,
    face: usize,
    lang: DesignLang,
    rec: &Resources<'_>,
    card: CardSize,
    width_px: u32,
) -> Result<Option<OverlayLayer>, DesignError> {
    prepare(engine, rec, lang);
    let (layout_kind, _) = card_layout(&e.design.card);
    // The part of the design whose art moves (on split cards and
    // Aftermaths, one of the two halves of the only printed face).
    let part = face;
    let face = face.min(super::layout_engine::printed_faces(&e.design.card) - 1);
    // With the face's own settings, if it has them.
    let e = e.for_face(face);
    let d = &e.design;
    let simple = is_simple(e, layout_kind, face);
    if !simple && !super::layout_engine::has_own_art(&d.card, part) {
        return Ok(None);
    }
    let (w_mm, h_mm) = size_mm(e, card);
    let width = width_px.max(16);
    let height = (width as f64 * h_mm / w_mm).round() as u32;
    let (piece, face) = if simple {
        let p = simple_face(engine, e, lang, rec, layout_kind, face, width, height, true)?;
        (p, face)
    } else {
        let p = compose_piece(
            engine,
            e,
            lang,
            rec,
            layout_kind,
            face,
            width,
            height,
            Some(part),
        )?;
        (p, part)
    };
    let Some(art) = piece.art else {
        return Ok(None);
    };
    let mut px = piece.px;
    let radius = e.fine_tuning.card_radius.map_or_else(
        || {
            style_for(
                rec,
                d.style,
                d.pack_style.as_deref(),
                None,
                None,
                &mut Vec::new(),
            )
            .map_or(3.0, |s| s.radius)
        },
        |r| r as f32,
    );
    let r = radius * (width as f32 / w_mm as f32);
    if radius > 0.0 {
        if let Some(m) = rounded_mask(width, height, r) {
            px.apply_mask(&m);
        }
    }
    Ok(Some(OverlayLayer {
        image: from_pixmap(&px),
        art,
        extension: piece.art_extension,
        background: d
            .faces
            .get(face)
            .and_then(|f| f.art.as_ref())
            .and_then(|a| rec.images.image(&a.image.blob))
            .map_or([0, 0, 0], |i| super::render::edge_color(&i)),
        radius: [r / width as f32, r / height as f32],
        face,
        rotation: piece.art_rotation,
    }))
}

/// The size (mm) the card comes out at.
pub fn size_mm(e: &EffectiveDesign, card: CardSize) -> (f64, f64) {
    let (layout_kind, _) = card_layout(&e.design.card);
    if layout_kind.is_large() && e.design.card.oversized {
        large_size_mm()
    } else {
        (card.width_mm, card.height_mm)
    }
}

/// What the engine takes from the pack before painting (the characters its
/// font does not have).
fn prepare(engine: &mut Engine, rec: &Resources<'_>, lang: DesignLang) {
    engine.m.locale = match lang {
        DesignLang::Es | DesignLang::En => None,
        l => parley::Language::parse(l.locale()).ok(),
    };
    engine.m.substitutions = rec
        .pack
        .def
        .substitutions
        .iter()
        .map(|(a, b)| (a.clone(), b.clone()))
        .collect();
}

/// The whole card of one face, piece by piece. With `layer`, that face of the
/// design (or part, on split cards and Aftermaths) goes without art and with a
/// transparent background, and the piece says where its slot is: the live
/// preview of composites.
#[allow(clippy::too_many_arguments)]
fn compose_piece(
    engine: &mut Engine,
    e: &EffectiveDesign,
    lang: DesignLang,
    rec: &Resources<'_>,
    layout_kind: CardLayout,
    face: usize,
    width: u32,
    height: u32,
    layer: Option<usize>,
) -> Result<Piece, DesignError> {
    let d = &e.design;
    Ok(match layout_kind {
        m if m.is_split() => split_card(engine, e, lang, rec, m, width, height, layer)?,
        CardLayout::Aftermath => aftermath(engine, e, lang, rec, width, height, layer)?,
        CardLayout::Flip => flip(engine, e, lang, rec, width, height, layer)?,
        CardLayout::Battle if face == 0 => landscape_piece(
            engine,
            e,
            lang,
            rec,
            "battle",
            0,
            width,
            height,
            Some(FaceIndicator::Sun),
            layer,
        )?,
        CardLayout::Meld if face == 1 && d.card.faces.len() > 1 => {
            meld_back(engine, e, lang, rec, width, height)?
        }
        CardLayout::Plane => {
            landscape_piece(engine, e, lang, rec, "plane", 0, width, height, None, layer)?
        }
        CardLayout::Scheme | CardLayout::Vanguard => {
            let name = if layout_kind == CardLayout::Scheme {
                "scheme"
            } else {
                "vanguard"
            };
            let mut av = Vec::new();
            let st = style(rec, e, lang, Some(name), &mut av)?;
            let mut o = PieceOptions::of(0, Body::Text, width, height);
            o.transparent = layer == Some(0);
            o.no_art = layer == Some(0);
            paint_face(engine, e, lang, rec, st, av, &o)?
        }
        _ => simple_face(
            engine,
            e,
            lang,
            rec,
            layout_kind,
            face,
            width,
            height,
            layer.is_some(),
        )?,
    })
}

/// Paints a face of a designed card.
#[allow(clippy::too_many_arguments)]
pub fn render(
    engine: &mut Engine,
    e: &EffectiveDesign,
    face: usize,
    lang: DesignLang,
    rec: &Resources<'_>,
    card: CardSize,
    width_px: u32,
    output: RenderTarget,
) -> Result<Render, DesignError> {
    prepare(engine, rec, lang);
    let (layout_kind, unknown) = card_layout(&e.design.card);
    let face = face.min(super::layout_engine::printed_faces(&e.design.card) - 1);
    // With the face's own settings, if it has them.
    let e = e.for_face(face);
    let d = &e.design;
    let mut warnings = Vec::new();
    if unknown {
        warnings.push(DesignWarning::UnknownLayout {
            layout: d.card.layout.clone(),
        });
    }
    let (w_mm, h_mm) = size_mm(e, card);
    let width = width_px.max(16);
    let height = (width as f64 * h_mm / w_mm).round() as u32;
    let piece = compose_piece(engine, e, lang, rec, layout_kind, face, width, height, None)?;
    warnings.extend(piece.warnings);
    let mut missing = piece.missing;
    missing.retain(|s| !matches!(s.as_str(), "BRUSH" | "STAR" | "PINCEL" | "ESTRELLA"));
    missing.sort();
    missing.dedup();
    if !missing.is_empty() {
        warnings.push(DesignWarning::MissingSymbols { symbols: missing });
    }
    // Without repeating (the pieces of a composite give the same warnings).
    let mut seen = Vec::new();
    warnings.retain(|a| {
        if seen.contains(a) {
            false
        } else {
            seen.push(a.clone());
            true
        }
    });

    let mut px = piece.px;
    // The corners: those of the fine tuning (on screen and when printing) or, without
    // it, those of the frame on screen and square when printing.
    let radius = match e.fine_tuning.card_radius {
        Some(r) => Some(r as f32),
        None if output == RenderTarget::Screen => Some(
            style_for(
                rec,
                d.style,
                d.pack_style.as_deref(),
                None,
                None,
                &mut Vec::new(),
            )
            .map_or(3.0, |s| s.radius),
        ),
        None => None,
    };
    if let Some(radius) = radius.filter(|r| *r > 0.0) {
        let r = radius * (width as f32 / w_mm as f32);
        if let Some(m) = rounded_mask(width, height, r) {
            px.apply_mask(&m);
        }
    }
    let image: RgbaImage = from_pixmap(&px);
    Ok(Render { image, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::effective::effective;
    use crate::design::model::tests::test_design;
    use crate::design::model::FaceSettings;
    use crate::design::pack::Pack;
    use crate::design::render::NoImages;
    use crate::design::symbols::Symbols;

    /// A normal single-faced card (the sample one is a split card).
    fn normal() -> EffectiveDesign {
        let mut d = test_design();
        d.card.layout = "normal".into();
        d.card.faces.truncate(1);
        d.faces.truncate(1);
        effective(&d, None)
    }

    #[test]
    fn two_land_mdfc_has_no_other_face_tab() {
        let mut e = with_layout("modal_dfc", 2);
        let card = &mut e.design.card;
        for f in &mut card.faces {
            f.mana_cost = String::new();
            *f.type_line.get_mut(DesignLang::Es) = "Tierra".into();
        }
        assert!(redundant_tab(card, DesignLang::Es, 0));
        assert!(redundant_tab(card, DesignLang::Es, 1));
        // A spell on the other side does have it, and the fingerprint changes.
        card.faces[1].mana_cost = "{1}{R}".into();
        *card.faces[1].type_line.get_mut(DesignLang::Es) = "Conjuro".into();
        assert!(!redundant_tab(card, DesignLang::Es, 0));
        assert!(!redundant_tab(card, DesignLang::Es, 1));
    }

    fn with_layout(layout: &str, faces: usize) -> EffectiveDesign {
        let mut e = normal();
        e.design.card.layout = layout.into();
        while e.design.card.faces.len() < faces {
            let mut f = e.design.card.faces[0].clone();
            f.name = format!("Cara {}", e.design.card.faces.len());
            e.design.card.faces.push(f);
            e.design.faces.push(Default::default());
        }
        e
    }

    fn symbols(codes: &[&str]) -> Symbols {
        let mut s = Symbols::empty();
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><circle cx="50" cy="50" r="48" fill="#cccccc"/></svg>"##;
        for c in codes {
            s.load(c, svg).unwrap();
        }
        s
    }

    fn paint(
        e: &EffectiveDesign,
        face: usize,
        width: u32,
        s: &Symbols,
        output: RenderTarget,
    ) -> Render {
        let pack = Pack::factory_default().unwrap();
        let rec = Resources {
            pack: &pack,
            symbols: s,
            images: &NoImages,
        };
        let mut engine = Engine::factory_default().unwrap();
        render(
            &mut engine,
            e,
            face,
            DesignLang::Es,
            &rec,
            CardSize::MTG,
            width,
            output,
        )
        .unwrap()
    }

    // ── Fine tuning ──

    /// The rows (in mm) where two renders differ.
    fn differing_rows(a: &RgbaImage, b: &RgbaImage) -> Option<(f32, f32)> {
        let k = a.height() as f32 / 88.0;
        let mut r: Option<(f32, f32)> = None;
        for (x, y, p) in a.enumerate_pixels() {
            let q = b.get_pixel(x, y);
            if (0..4).any(|i| p[i].abs_diff(q[i]) > 8) {
                let mm = y as f32 / k;
                r = Some(r.map_or((mm, mm), |(a, b)| (a.min(mm), b.max(mm))));
            }
        }
        r
    }

    #[test]
    fn fine_tuning_moves_only_its_own() {
        use crate::design::model::FineTuning;
        let s = symbols(&["2", "W"]);
        let base = normal();
        let given = |f: FineTuning| {
            let mut e = base.clone();
            e.fine_tuning = f.clamped();
            paint(&e, 0, 315, &s, RenderTarget::Print).image
        };
        let before = paint(&base, 0, 315, &s, RenderTarget::Print).image;
        // The title, 1 mm down: it changes only at the top.
        let (a, b) = differing_rows(
            &before,
            &given(FineTuning {
                title: 1.0,
                ..FineTuning::default()
            }),
        )
        .unwrap();
        assert!(a > 2.0 && b < 12.0, "title: {a}–{b}");
        // The footer, 1 mm up: only at the bottom.
        let (a, _) = differing_rows(
            &before,
            &given(FineTuning {
                footer: -1.0,
                ..FineTuning::default()
            }),
        )
        .unwrap();
        assert!(a > 80.0, "footer from {a}");
        // The rules: inside the box.
        let (a, b) = differing_rows(
            &before,
            &given(FineTuning {
                rules: 0.5,
                ..FineTuning::default()
            }),
        )
        .unwrap();
        assert!(a > 55.0 && b < 84.0, "rules: {a}–{b}");
        // The box (light, so that it shows against the dark background) more opaque:
        // only the box changes.
        let light = |f: FineTuning| {
            let mut e = base.clone();
            e.frame.rules_box = crate::design::model::RulesBox::Light;
            e.fine_tuning = f;
            paint(&e, 0, 315, &s, RenderTarget::Print).image
        };
        let (a, b) = differing_rows(
            &light(FineTuning::default()),
            &light(FineTuning {
                rules_box_opacity: 1.0,
                ..FineTuning::default()
            }),
        )
        .unwrap();
        assert!(a > 50.0 && b < 84.0, "box: {a}–{b}");
        // More radius in the art window: the bottom corners.
        let (a, b) = differing_rows(
            &before,
            &given(FineTuning {
                art_radius: Some(14.0),
                ..FineTuning::default()
            }),
        )
        .unwrap();
        assert!(a > 68.0 && b < 83.5, "window: {a}–{b}");
        // Whatever goes past the limits stays at them.
        let f = FineTuning {
            title: 50.0,
            rules_box_opacity: 7.0,
            card_radius: Some(-2.0),
            ..FineTuning::default()
        }
        .clamped();
        assert_eq!(
            (f.title, f.rules_box_opacity, f.card_radius),
            (3.0, 1.0, Some(0.0))
        );
    }

    /// A frame with the window curve painted in a layer (like the
    /// Original ones): with its own radius, in the `repaint` zones the art
    /// comes back on top of that layer.
    #[test]
    fn art_radius_redraws_a_layer_curve() {
        use crate::design::model::FineTuning;
        let mut pack = Pack::factory_default().unwrap();
        pack.files.insert(
            "prueba/curva.svg".into(),
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 63 88" width="63" height="88"><rect x="0" y="70" width="8" height="13" fill="#000"/></svg>"##.into(),
        );
        let st = pack.def.styles.get_mut("borderless").unwrap();
        st.layers.insert(
            0,
            serde_json::from_str(r#"{"svg":"prueba/curva.svg"}"#).unwrap(),
        );
        let v = st.art_window.as_mut().unwrap();
        v.repaint = vec![[0.0, 60.0, 8.0, 23.0]];
        v.repaint_after = Some(1);
        let s = symbols(&["2", "W"]);
        let rec = Resources {
            pack: &pack,
            symbols: &s,
            images: &RedImages,
        };
        let mut engine = Engine::factory_default().unwrap();
        let mut paint_with = |radius: Option<f64>, layer: bool| {
            let mut e = normal();
            e.fine_tuning = FineTuning {
                art_radius: radius,
                ..FineTuning::default()
            };
            let img = if layer {
                render_overlay(&mut engine, &e, 0, DesignLang::Es, &rec, CardSize::MTG, 630)
                    .unwrap()
                    .unwrap()
                    .image
            } else {
                render(
                    &mut engine,
                    &e,
                    0,
                    DesignLang::Es,
                    &rec,
                    CardSize::MTG,
                    630,
                    RenderTarget::Print,
                )
                .unwrap()
                .image
            };
            // In the bottom left corner of the window (1, 82 mm).
            *img.get_pixel(10, 820)
        };
        // Without its own radius: the layer's curve (black).
        assert_eq!(paint_with(None, false).0[..3], [0, 0, 0]);
        // At 0 mm: the art reaches the corner.
        assert_eq!(paint_with(Some(0.0), false).0[..3], [220, 30, 30]);
        // In the live preview overlay, there is a hole for the art there.
        assert_eq!(paint_with(Some(0.0), true).0[3], 0);
        // With a large radius, black again.
        assert_eq!(paint_with(Some(10.0), false).0[..3], [0, 0, 0]);
    }

    #[test]
    fn card_radius_applies_on_screen_and_print() {
        use crate::design::model::FineTuning;
        let s = symbols(&["2", "W"]);
        let corner = |radius: Option<f64>, output: RenderTarget| {
            let mut e = normal();
            e.fine_tuning = FineTuning {
                card_radius: radius,
                ..FineTuning::default()
            };
            paint(&e, 0, 200, &s, output).image.get_pixel(0, 0)[3]
        };
        // Without asking for it: rounded on screen, square when printing.
        assert_eq!(corner(None, RenderTarget::Screen), 0);
        assert_eq!(corner(None, RenderTarget::Print), 255);
        // With 0 mm, square in both; with 3 mm, rounded in both.
        assert_eq!(corner(Some(0.0), RenderTarget::Screen), 255);
        assert_eq!(corner(Some(3.0), RenderTarget::Print), 0);
    }

    // ── Overlay for moving the art ──

    /// Single-color art, for any blob.
    struct RedImages;
    impl crate::design::render::ImageSource for RedImages {
        fn image(&self, _: &str) -> Option<std::sync::Arc<RgbaImage>> {
            Some(std::sync::Arc::new(RgbaImage::from_pixel(
                300,
                200,
                image::Rgba([220, 30, 30, 255]),
            )))
        }
    }

    #[test]
    fn overlay_over_black_plus_art_is_the_whole_card() {
        use crate::design::model::DesignStyle;
        for style in [
            DesignStyle::Borderless,
            DesignStyle::Extended,
            DesignStyle::Classic,
            DesignStyle::FullArt,
        ] {
            let mut e = normal();
            e.design.style = style;
            assert!(e.design.faces[0].art.is_some());
            let pack = Pack::factory_default().unwrap();
            let s = symbols(&["2", "W"]);
            let rec = Resources {
                pack: &pack,
                symbols: &s,
                images: &RedImages,
            };
            let mut engine = Engine::factory_default().unwrap();
            let width = 400;
            let whole = render(
                &mut engine,
                &e,
                0,
                DesignLang::Es,
                &rec,
                CardSize::MTG,
                width,
                RenderTarget::Screen,
            )
            .unwrap()
            .image;
            let layer = render_overlay(
                &mut engine,
                &e,
                0,
                DesignLang::Es,
                &rec,
                CardSize::MTG,
                width,
            )
            .unwrap()
            .unwrap();
            assert_eq!(layer.face, 0);
            assert_eq!(layer.image.dimensions(), whole.dimensions());
            let (w, h) = whole.dimensions();
            let [ax, ay, aw, ah] = layer.art;
            assert!(
                aw > 0.5 && ah > 0.2 && ax >= 0.0 && ay >= 0.0,
                "{:?}",
                layer.art
            );
            // Assembled as the screen assembles it: black, the art (red) in
            // its slot and the overlay on top.
            let (x0, y0) = ((ax * w as f32).round(), (ay * h as f32).round());
            let (x1, y1) = (x0 + (aw * w as f32).round(), y0 + (ah * h as f32).round());
            let mut diff = 0u64;
            for (x, y, p) in layer.image.enumerate_pixels() {
                let (fx, fy) = (x as f32, y as f32);
                let background = if fx >= x0 && fx < x1 && fy >= y0 && fy < y1 {
                    [220.0, 30.0, 30.0]
                } else {
                    [0.0, 0.0, 0.0]
                };
                let a = p[3] as f32 / 255.0;
                let q = whole.get_pixel(x, y);
                // The corners: transparent in both.
                if q[3] == 0 {
                    continue;
                }
                for k in 0..3 {
                    let m = p[k] as f32 * a + background[k] * (1.0 - a);
                    diff += (m - q[k] as f32).abs() as u64;
                }
            }
            let average = diff as f64 / (w * h * 3) as f64;
            assert!(average < 1.0, "{style:?}: mean difference {average}");
        }
    }

    /// The overlay assembled as the screen assembles it (black, the art, here
    /// plain red, in its slot, and the overlay on top) against the whole card:
    /// mean difference per channel.
    fn mounted_versus_full(layer: &OverlayLayer, whole: &RgbaImage) -> f64 {
        let (w, h) = whole.dimensions();
        let [ax, ay, aw, ah] = layer.art;
        let (x0, y0) = (ax * w as f32, ay * h as f32);
        let (x1, y1) = (x0 + aw * w as f32, y0 + ah * h as f32);
        let mut diff = 0u64;
        for (x, y, p) in layer.image.enumerate_pixels() {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let background = if fx >= x0 && fx < x1 && fy >= y0 && fy < y1 {
                [220.0, 30.0, 30.0]
            } else {
                [0.0, 0.0, 0.0]
            };
            let a = p[3] as f32 / 255.0;
            let q = whole.get_pixel(x, y);
            if q[3] == 0 {
                continue;
            }
            for k in 0..3 {
                let m = p[k] as f32 * a + background[k] * (1.0 - a);
                diff += (m - q[k] as f32).abs() as u64;
            }
        }
        diff as f64 / (w * h * 3) as f64
    }

    #[test]
    fn composites_have_an_overlay_per_part_with_rotation() {
        let pack = Pack::factory_default().unwrap();
        let s = symbols(&["2", "W"]);
        let rec = Resources {
            pack: &pack,
            symbols: &s,
            images: &RedImages,
        };
        let mut engine = Engine::factory_default().unwrap();
        let width = 400;
        let with_art = |mut e: EffectiveDesign| {
            let art = e.design.faces[0].art.clone();
            for f in &mut e.design.faces {
                f.art = art.clone();
            }
            e
        };
        let split_design = with_art(with_layout("split", 2));
        let mut aftermath = with_art(with_layout("split", 2));
        aftermath.design.card.keywords.push("Aftermath".into());
        let flip = with_art(with_layout("flip", 2));
        // (design, part, expected turn or no overlay)
        for (name, e, part, rotation) in [
            ("partida", &split_design, 0, Some(-90.0)),
            ("partida", &split_design, 1, Some(-90.0)),
            ("secuela", &aftermath, 0, Some(0.0)),
            ("secuela", &aftermath, 1, Some(90.0)),
            ("flip", &flip, 0, Some(0.0)),
            ("flip", &flip, 1, None),
        ] {
            let layer = render_overlay(
                &mut engine,
                e,
                part,
                DesignLang::Es,
                &rec,
                CardSize::MTG,
                width,
            )
            .unwrap();
            let Some(rotation) = rotation else {
                assert!(layer.is_none(), "{name} {part}");
                continue;
            };
            let layer = layer.unwrap();
            assert_eq!(
                (layer.face, layer.rotation),
                (part, rotation),
                "{name} {part}"
            );
            let whole = render(
                &mut engine,
                e,
                0,
                DesignLang::Es,
                &rec,
                CardSize::MTG,
                width,
                RenderTarget::Screen,
            )
            .unwrap()
            .image;
            assert_eq!(layer.image.dimensions(), whole.dimensions());
            let average = mounted_versus_full(&layer, &whole);
            assert!(average < 1.5, "{name} {part}: mean difference {average}");
        }
        // Where they fall: the first half of a split card, at the bottom; the second,
        // at the top; the bottom one of an Aftermath, at the bottom and upright.
        let slot = |e: &EffectiveDesign, part: usize, engine: &mut Engine| {
            render_overlay(engine, e, part, DesignLang::Es, &rec, CardSize::MTG, width)
                .unwrap()
                .unwrap()
                .art
        };
        assert!(slot(&split_design, 0, &mut engine)[1] > 0.5);
        assert!(slot(&split_design, 1, &mut engine)[1] < 0.5);
        let [_, y, w, h] = slot(&aftermath, 1, &mut engine);
        assert!(y > 0.55 && w * 63.0 < h * 88.0, "{y} {w} {h}");
    }

    #[test]
    fn fade_extension_leaves_window_alone() {
        use crate::design::model::{DesignStyle, FineTuning};
        let pack = Pack::factory_default().unwrap();
        let s = symbols(&["2", "W"]);
        let rec = Resources {
            pack: &pack,
            symbols: &s,
            images: &RedImages,
        };
        let mut engine = Engine::factory_default().unwrap();
        let mut layer = |extension: Option<f64>| {
            let mut e = normal();
            e.design.style = DesignStyle::Extended;
            e.fine_tuning = FineTuning {
                art_fade_extension: extension,
                ..FineTuning::default()
            };
            render_overlay(&mut engine, &e, 0, DesignLang::Es, &rec, CardSize::MTG, 400)
                .unwrap()
                .unwrap()
        };
        let (without, given, factory) = (layer(Some(0.0)), layer(Some(10.0)), layer(None));
        // The slot (the framing) is the same; the extension goes separately.
        assert_eq!(without.art, given.art);
        assert_eq!(without.art, factory.art);
        assert_eq!(without.extension, 0.0);
        // That of the house extended style: 7 mm.
        assert!(
            (factory.extension * 88.0 - 7.0).abs() < 0.01,
            "{}",
            factory.extension
        );
        assert!(
            (given.extension * 88.0 - 10.0).abs() < 0.01,
            "{}",
            given.extension
        );
    }

    #[test]
    fn custom_rules_box_shortens_art_on_fixed_frames() {
        use crate::design::model::{DesignStyle, FineTuning};
        let pack = Pack::factory_default().unwrap();
        let s = symbols(&["2", "W"]);
        let rec = Resources {
            pack: &pack,
            symbols: &s,
            images: &RedImages,
        };
        let mut engine = Engine::factory_default().unwrap();
        for style in [DesignStyle::Extended, DesignStyle::Classic] {
            let mut height = |raise: Option<f64>| {
                let mut e = normal();
                e.design.style = style;
                e.fine_tuning = FineTuning {
                    rules_box_height: raise,
                    ..FineTuning::default()
                };
                let c =
                    render_overlay(&mut engine, &e, 0, DesignLang::Es, &rec, CardSize::MTG, 400)
                        .unwrap()
                        .unwrap();
                c.art[3] * 88.0
            };
            let (zero, plus, minus) = (height(None), height(Some(5.0)), height(Some(-3.0)));
            assert!((zero - plus - 5.0).abs() < 0.01, "{style:?}: {zero} {plus}");
            assert!(
                (minus - zero - 3.0).abs() < 0.01,
                "{style:?}: {zero} {minus}"
            );
        }
    }

    /// The normal card with little text (like tokens).
    fn with_little_text() -> EffectiveDesign {
        let mut e = normal();
        for c in &mut e.design.card.faces {
            c.rules = Default::default();
        }
        for f in &mut e.design.faces {
            f.texts = Default::default();
        }
        e
    }

    #[test]
    fn dynamic_height_shortens_box_with_little_text() {
        use crate::design::model::{DesignStyle, FineTuning};
        let pack = Pack::factory_default().unwrap();
        let s = symbols(&["2", "W"]);
        let rec = Resources {
            pack: &pack,
            symbols: &s,
            images: &RedImages,
        };
        let mut engine = Engine::factory_default().unwrap();
        // Borderless (the growing box): dynamic by default; with "fixed",
        // always at maximum height (the card changes); "dynamic" = default.
        let mut paint_borderless = |dynamic: Option<bool>| {
            let mut e = with_little_text();
            e.design.style = DesignStyle::Borderless;
            e.fine_tuning = FineTuning {
                rules_box_dynamic: dynamic,
                ..FineTuning::default()
            };
            render(
                &mut engine,
                &e,
                0,
                DesignLang::Es,
                &rec,
                CardSize::MTG,
                300,
                RenderTarget::Screen,
            )
            .unwrap()
            .image
            .into_raw()
        };
        let (stock, dynamic, fixed) = (
            paint_borderless(None),
            paint_borderless(Some(true)),
            paint_borderless(Some(false)),
        );
        assert_eq!(stock, dynamic);
        assert_ne!(stock, fixed);

        // Fixed-box frames (extended and classic): fixed by default; with
        // "dynamic" and little text, the box gets shorter and the art grows.
        for style in [DesignStyle::Extended, DesignStyle::Classic] {
            let mut art_height = |dynamic: Option<bool>| {
                let mut e = with_little_text();
                e.design.style = style;
                e.fine_tuning = FineTuning {
                    rules_box_dynamic: dynamic,
                    ..FineTuning::default()
                };
                let c =
                    render_overlay(&mut engine, &e, 0, DesignLang::Es, &rec, CardSize::MTG, 400)
                        .unwrap()
                        .unwrap();
                c.art[3] * 88.0
            };
            let (stock, fixed, dynamic) = (
                art_height(None),
                art_height(Some(false)),
                art_height(Some(true)),
            );
            assert!((stock - fixed).abs() < 0.01, "{style:?}: {stock} {fixed}");
            assert!(dynamic > stock + 1.0, "{style:?}: {stock} {dynamic}");
            // At most what the fine tuning allows (10 mm).
            assert!(dynamic <= stock + 10.01, "{style:?}: {stock} {dynamic}");
        }
    }

    #[test]
    fn box_tint_respects_its_opacity() {
        use crate::design::model::{DesignStyle, RulesBox};
        let s = symbols(&["2", "W"]);
        let text_box = |hex: &str| {
            let mut e = normal();
            e.design.style = DesignStyle::Borderless;
            e.frame.rules_box = RulesBox::Tint { hex: hex.into() };
            paint(&e, 0, 300, &s, RenderTarget::Screen).image.into_raw()
        };
        let (without, mid, whole) = (
            text_box("#ff0000"),
            text_box("#ff000040"),
            text_box("#ff0000ff"),
        );
        // Without its own opacity, the usual one (80 %); with it, its own.
        assert_ne!(without, mid);
        assert_ne!(without, whole);
        assert_ne!(mid, whole);
    }

    // ── Size ──

    #[test]
    fn normal_card_comes_out_at_deck_size() {
        let e = normal();
        let poker = CardSize {
            width_mm: 63.5,
            height_mm: 88.9,
        };
        assert_eq!(size_mm(&e, CardSize::MTG), (63.0, 88.0));
        assert_eq!(size_mm(&e, poker), (63.5, 88.9));
        // "oversized" only counts on large cards.
        let mut e = normal();
        e.design.card.oversized = true;
        assert_eq!(size_mm(&e, CardSize::MTG), (63.0, 88.0));
    }

    #[test]
    fn large_only_if_printed_large() {
        for layout in ["planar", "scheme", "vanguard"] {
            let mut e = with_layout(layout, 1);
            assert_eq!(size_mm(&e, CardSize::MTG), (63.0, 88.0), "{layout}");
            e.design.card.oversized = true;
            assert_eq!(size_mm(&e, CardSize::MTG), large_size_mm(), "{layout}");
        }
    }

    // ── Which layout each face asks for ──

    #[test]
    fn layout_of_each_body() {
        let e = normal();
        let l = |body, m| face_layout(&e, 0, body, m);
        assert_eq!(l(Body::Text, CardLayout::Normal), None);
        assert_eq!(l(Body::Chapters, CardLayout::Saga), Some("saga"));
        assert_eq!(l(Body::Dungeon, CardLayout::Dungeon), Some("dungeon"));
        assert_eq!(l(Body::Text, CardLayout::Emblem), Some("token"));
        assert_eq!(l(Body::Text, CardLayout::DoubleFacedToken), Some("token"));
        for body in [
            Body::Loyalty,
            Body::Levels,
            Body::Case,
            Body::Leveler,
            Body::Station,
        ] {
            assert_eq!(l(body, CardLayout::Normal), Some("tall"), "{body:?}");
        }
        assert_eq!(l(Body::Prototype, CardLayout::Prototype), None);
        // A token is a token even if its body asks for a tall box, but a saga
        // is still a saga.
        let mut token = normal();
        token.design.card.layout = "token".into();
        assert_eq!(
            face_layout(&token, 0, Body::Loyalty, CardLayout::Token),
            Some("token")
        );
        assert_eq!(
            face_layout(&token, 0, Body::Chapters, CardLayout::Token),
            Some("saga")
        );
    }

    // ── Pasting turned pieces ──

    /// A 40 × 20 piece: red on top and blue at the bottom.
    fn piece() -> Pixmap {
        let mut p = Pixmap::new(40, 20).unwrap();
        p.fill(tiny_skia::Color::from_rgba8(0, 0, 255, 255));
        let mut red = tiny_skia::Paint::default();
        red.set_color_rgba8(255, 0, 0, 255);
        p.fill_rect(
            tiny_skia::Rect::from_xywh(0.0, 0.0, 40.0, 10.0).unwrap(),
            &red,
            Transform::identity(),
            None,
        );
        p
    }

    fn is_red(p: &Pixmap, x: u32, y: u32) -> bool {
        let c = p.pixel(x, y).unwrap();
        c.red() > 200 && c.blue() < 50
    }

    fn blue(p: &Pixmap, x: u32, y: u32) -> bool {
        let c = p.pixel(x, y).unwrap();
        c.blue() > 200 && c.red() < 50
    }

    #[test]
    fn turning_left_puts_the_top_on_the_left() {
        let mut d = Pixmap::new(20, 40).unwrap();
        paste(&mut d, &piece(), 0.0, 0.0, 20.0, 40.0, PieceTurn::Left);
        assert!(is_red(&d, 2, 20));
        assert!(blue(&d, 17, 20));
    }

    #[test]
    fn turning_right_puts_the_top_on_the_right() {
        let mut d = Pixmap::new(20, 40).unwrap();
        paste(&mut d, &piece(), 0.0, 0.0, 20.0, 40.0, PieceTurn::Right);
        assert!(blue(&d, 2, 20));
        assert!(is_red(&d, 17, 20));
    }

    #[test]
    fn half_turn_puts_the_top_at_the_bottom() {
        let mut d = Pixmap::new(40, 20).unwrap();
        paste(&mut d, &piece(), 0.0, 0.0, 40.0, 20.0, PieceTurn::Half);
        assert!(blue(&d, 20, 2));
        assert!(is_red(&d, 20, 17));
    }

    #[test]
    fn without_turn_fits_centered_undistorted() {
        // 80 × 80 slot: the piece (2:1) is fitted to 80 × 40 and sits in the middle.
        let mut d = Pixmap::new(80, 80).unwrap();
        paste(&mut d, &piece(), 0.0, 0.0, 80.0, 80.0, PieceTurn::Unchanged);
        assert_eq!(d.pixel(40, 5).unwrap().alpha(), 0, "free band at the top");
        assert!(is_red(&d, 40, 25));
        assert!(blue(&d, 40, 55));
        assert_eq!(
            d.pixel(40, 75).unwrap().alpha(),
            0,
            "free band at the bottom"
        );
    }

    // ── The whole render ──

    #[test]
    fn height_follows_ratio_and_width_has_minimum() {
        let s = symbols(&["2", "W"]);
        let r = paint(&normal(), 0, 126, &s, RenderTarget::Print);
        assert_eq!(r.image.dimensions(), (126, 176));
        let r = paint(&normal(), 0, 3, &s, RenderTarget::Print);
        assert_eq!(r.image.dimensions(), (16, 22));
    }

    #[test]
    fn out_of_range_face_paints_the_last_one() {
        let s = symbols(&["2", "W"]);
        let a = paint(&normal(), 0, 90, &s, RenderTarget::Print);
        let b = paint(&normal(), 7, 90, &s, RenderTarget::Print);
        assert_eq!(a.image, b.image);
        assert_eq!(a.warnings, b.warnings);
    }

    #[test]
    fn meld_without_melded_card_paints_its_face() {
        let s = symbols(&["2", "W"]);
        let e = with_layout("meld", 1);
        let front = paint(&e, 0, 90, &s, RenderTarget::Print);
        let back = paint(&e, 1, 90, &s, RenderTarget::Print);
        assert_eq!(front.image, back.image);
    }

    #[test]
    fn meld_back_is_half_the_melded_card() {
        let s = symbols(&["2", "W"]);
        let mut e = with_layout("meld", 2);
        let front = paint(&e, 0, 90, &s, RenderTarget::Print);
        let top = paint(&e, 1, 90, &s, RenderTarget::Print);
        assert_eq!(top.image.dimensions(), front.image.dimensions());
        assert_ne!(top.image, front.image);
        // The other half of the melded card is a different image.
        e.design.card.meld_top = Some(false);
        let bottom = paint(&e, 1, 90, &s, RenderTarget::Print);
        assert_ne!(bottom.image, top.image);
    }

    #[test]
    fn card_without_faces_paints_without_breaking() {
        let mut e = normal();
        e.design.card.faces.clear();
        e.design.faces.clear();
        let r = paint(&e, 3, 90, &Symbols::empty(), RenderTarget::Print);
        assert_eq!(r.image.dimensions(), (90, 126));
        // Without a cost no symbol is missing (the footer brush does not count).
        assert!(!r
            .warnings
            .iter()
            .any(|a| matches!(a, DesignWarning::MissingSymbols { .. })));
    }

    #[test]
    fn very_long_cost_does_not_break_title() {
        // 24 symbols eat the whole title slot (negative width).
        let mut e = normal();
        e.design.card.faces[0].mana_cost = "{W}".repeat(24);
        let r = paint(&e, 0, 90, &symbols(&["W"]), RenderTarget::Print);
        assert_eq!(r.image.dimensions(), (90, 126));
    }

    #[test]
    fn unknown_layout_warns_and_paints_as_normal() {
        let s = symbols(&["2", "W"]);
        let e = with_layout("inventado", 1);
        let r = paint(&e, 0, 90, &s, RenderTarget::Print);
        assert!(r.warnings.contains(&DesignWarning::UnknownLayout {
            layout: "inventado".into()
        }));
        assert_eq!(
            r.image,
            paint(&normal(), 0, 90, &s, RenderTarget::Print).image
        );
    }

    #[test]
    fn missing_symbols_are_sorted_and_unique() {
        // {2}{W}{W}: the footer brush does not count as a missing symbol.
        let r = paint(&normal(), 0, 90, &Symbols::empty(), RenderTarget::Print);
        let missing: Vec<_> = r
            .warnings
            .iter()
            .filter_map(|a| match a {
                DesignWarning::MissingSymbols { symbols } => Some(symbols.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(missing, vec![vec!["2".to_string(), "W".to_string()]]);
        // With the symbols loaded there is no warning.
        let r = paint(&normal(), 0, 90, &symbols(&["2", "W"]), RenderTarget::Print);
        assert!(!r
            .warnings
            .iter()
            .any(|a| matches!(a, DesignWarning::MissingSymbols { .. })));
    }

    #[test]
    fn split_card_does_not_repeat_warnings() {
        let e = effective(&test_design(), None);
        let r = paint(&e, 0, 90, &Symbols::empty(), RenderTarget::Print);
        for (i, a) in r.warnings.iter().enumerate() {
            assert!(!r.warnings[i + 1..].contains(a), "repeated: {a:?}");
        }
        // The second half has no themed name: one warning, once.
        assert!(r.warnings.contains(&DesignWarning::MissingName {
            face: 1,
            lang: DesignLang::Es
        }));
    }

    #[test]
    fn corners_transparent_on_screen_not_in_print() {
        let s = symbols(&["2", "W"]);
        let p = paint(&normal(), 0, 90, &s, RenderTarget::Screen);
        let i = paint(&normal(), 0, 90, &s, RenderTarget::Print);
        let (w, h) = p.image.dimensions();
        for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
            assert_eq!(p.image.get_pixel(x, y).0[3], 0);
            assert_eq!(i.image.get_pixel(x, y).0[3], 255);
        }
        assert_eq!(p.image.get_pixel(w / 2, h / 2).0[3], 255);
    }

    #[test]
    fn large_plane_comes_out_landscape_at_its_size() {
        let s = symbols(&["2", "W"]);
        let mut e = with_layout("planar", 1);
        e.design.card.oversized = true;
        let r = paint(&e, 0, 89, &s, RenderTarget::Print);
        assert_eq!(r.image.dimensions(), (89, 127));
    }

    /// An MDFC (two printed faces) with face 2 in another style.
    fn mdfc_with_face_2_in_classic() -> (EffectiveDesign, EffectiveDesign) {
        let mut e = with_layout("modal_dfc", 2);
        let mut d = e.design.clone();
        d.style = crate::design::model::DesignStyle::Borderless;
        d.faces[1].settings = Some(FaceSettings {
            style: crate::design::model::DesignStyle::Classic,
            pack_style: None,
            pack_variant: None,
            frame: None,
            emblem: d.emblem.clone(),
            options: d.options.clone(),
        });
        let given = effective(&d, None);
        d.faces[1].settings = None;
        e.design = d;
        (given, effective(&e.design, None))
    }

    #[test]
    fn each_mdfc_face_paints_with_its_style() {
        let s = symbols(&["2", "W"]);
        let (given, without) = mdfc_with_face_2_in_classic();
        assert_eq!(
            given.for_face(1).design.style,
            crate::design::model::DesignStyle::Classic
        );
        assert_eq!(
            given.for_face(0).design.style,
            crate::design::model::DesignStyle::Borderless
        );
        // Face 1 comes out the same as without its own settings; face 2, different.
        let a = paint(&given, 0, 90, &s, RenderTarget::Screen);
        let b = paint(&without, 0, 90, &s, RenderTarget::Screen);
        assert_eq!(a.image, b.image);
        let a = paint(&given, 1, 90, &s, RenderTarget::Screen);
        let b = paint(&without, 1, 90, &s, RenderTarget::Screen);
        assert_ne!(a.image, b.image);
    }

    #[test]
    fn face_settings_do_not_change_other_fingerprint() {
        use crate::design::effective::fingerprint;
        let (given, without) = mdfc_with_face_2_in_classic();
        let h = |e: &EffectiveDesign, c| fingerprint(e, DesignLang::Es, c, "r");
        assert_eq!(h(&given, 0), h(&without, 0));
        assert_ne!(h(&given, 1), h(&without, 1));
        // Without its own settings there is nothing extra in the effective design.
        assert!(without.faces.is_empty());
    }

    #[test]
    fn composite_ignores_face_settings() {
        let mut d = test_design(); // split card: a single printed face
        d.faces[1].settings = Some(FaceSettings {
            style: crate::design::model::DesignStyle::Classic,
            pack_style: None,
            pack_variant: None,
            frame: None,
            emblem: d.emblem.clone(),
            options: d.options.clone(),
        });
        assert!(effective(&d, None).faces.is_empty());
    }

    #[test]
    fn same_design_gives_same_pixels() {
        let s = symbols(&["2", "W"]);
        let e = effective(&test_design(), None);
        let a = paint(&e, 0, 90, &s, RenderTarget::Screen);
        let b = paint(&e, 0, 90, &s, RenderTarget::Screen);
        assert_eq!(a.image, b.image);
    }
}
