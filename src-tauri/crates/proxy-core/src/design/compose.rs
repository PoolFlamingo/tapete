//! **Cartas compuestas** (Fase 5): las que no son una cara normal.
//!
//! - Partidas, Fusionar y Habitación: dos minicartas giradas 90°.
//! - Secuela: la mitad de arriba normal y la de abajo girada a la derecha,
//!   cada una con su ilustración.
//! - Flip: dos medias cartas, la de abajo girada 180°, con el arte en medio.
//! - Batalla: la cara de delante apaisada y girada.
//! - Meld: el dorso es media carta fundida, girada.
//! - Cartas grandes: planos (apaisados), planes y Vanguard.
//!
//! Todas se montan con [`pintar_cara`] sobre lienzos de la medida que toca y
//! se pegan giradas: un solo motor para todo.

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

/// Cómo se gira una pieza al pegarla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PieceTurn {
    Unchanged,
    /// 90° a la izquierda: lo de arriba de la pieza queda a la izquierda.
    Left,
    /// 90° a la derecha: lo de arriba de la pieza queda a la derecha.
    Right,
    Half,
}

impl PieceTurn {
    /// En grados, como los gira `tiny-skia` (y CSS): positivo, a la derecha.
    fn degrees(self) -> f32 {
        match self {
            PieceTurn::Unchanged => 0.0,
            PieceTurn::Left => -90.0,
            PieceTurn::Right => 90.0,
            PieceTurn::Half => 180.0,
        }
    }
}

/// Pega `src` en el rectángulo `(x, y, w, h)` (px) de `dest`, girada y
/// encajada sin deformar, centrada. Devuelve la transformación (para saber
/// dónde queda cada punto de la pieza).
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

/// Dónde queda en `dest` (fracciones) el hueco de la ilustración de una
/// pieza (fracciones de la pieza) pegada con la transformación `t`.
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

/// El lienzo de una compuesta: negro o, para la capa de la vista en directo,
/// transparente (la pantalla pone el negro y la ilustración debajo).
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

/// El estilo de una cara (las condiciones del pack miran esa cara, en el
/// idioma que se pinta).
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

/// El layout de una cara simple según su cuerpo.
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
        return Some("mazmorra");
    }
    // Las clases con su propio layout (arte a un lado, niveles al otro) si
    // el pack lo trae; si no, la caja alta (`estilo_para`).
    if body == Body::Levels && layout_kind == CardLayout::Class {
        return Some("clase");
    }
    let _ = face;
    let token = e.design.card.is_token()
        || matches!(
            layout_kind,
            CardLayout::Emblem | CardLayout::DoubleFacedToken
        );
    if token {
        return Some("ficha");
    }
    // Los cuerpos con secciones necesitan más caja.
    matches!(
        body,
        Body::Loyalty | Body::Levels | Body::Case | Body::Leveler | Body::Station
    )
    .then_some("alto")
}

/// MDFC sin pestaña de la otra cara: no dice nada nuevo cuando es del mismo
/// tipo y no cuesta nada (las dos son Tierra, como las Pathway).
pub(super) fn redundant_tab(card: &CardData, lang: DesignLang, face: usize) -> bool {
    let (Some(own), Some(other)) = (card.faces.get(face), card.faces.get(1 - face.min(1))) else {
        return false;
    };
    other.mana_cost.is_empty() && own.type_line.get(lang).trim() == other.type_line.get(lang).trim()
}

/// Pinta una cara «simple» (con su cuerpo y, en las de doble cara, su
/// indicador) a la medida dada.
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
    // La capa: todo menos la ilustración, sobre transparente.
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

/// Dos minicartas giradas: partidas, Fusionar y Habitación. En vertical, la
/// primera mitad abajo y la segunda arriba (girando la carta a la derecha
/// se leen de izquierda a derecha). Con `capa`, esa mitad va sin ilustración
/// y la pieza dice dónde queda su hueco (la vista en directo).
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
    // Fusionar: la franja común va a la derecha (abajo, en apaisado).
    let strip = if layout_kind == CardLayout::Fuse {
        6.0 * k
    } else {
        0.0
    };
    let margin = 0.8 * k;
    let half_height = (ah - 3.0 * margin) / 2.0;
    let region_w = aw - strip - 2.0 * margin;
    // La minicarta en vertical: su ancho es el alto de la mitad.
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
    // Fusionar: la línea de Fusionar va en la franja, no en cada mitad.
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
        // Las reglas puestas aquí no son «editadas a mano» (salvo que ya lo
        // estuvieran).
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

/// La franja de Fusionar: una pieza apaisada con el recordatorio.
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
    // Un pack sin su franja usa la de la casa.
    let Some(st) = rec
        .pack
        .layout("fusionar")
        .or_else(|| Pack::shared_factory_default().and_then(|p| p.layout("fusionar")))
        .cloned()
    else {
        return Ok(());
    };
    let height_px = canvas.height();
    let [wm, hm] = st.size.unwrap_or([88.0, 6.0]);
    // La pieza va apaisada (88 × 6) y se gira para quedar en vertical.
    let width_px = (height_px as f32 * wm / 88.0).round() as u32;
    let piece_height = (width_px as f32 * hm / wm).round() as u32;
    let mut o = PieceOptions::of(0, Body::Text, width_px, piece_height);
    o.no_footer = true;
    o.no_art = true;
    o.transparent = true;
    // El texto de la franja es la línea de Fusionar de la primera mitad.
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

/// Secuela: la primera mitad arriba, normal; la segunda abajo, girada a la
/// derecha como en las impresas (su título queda en el borde derecho y se lee
/// de arriba abajo; las partidas giran al revés).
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
    // El hueco de la mitad que va sin ilustración (la vista en directo).
    let mut slot = None;
    let (aw, ah) = (width as f32, height as f32);
    let k = ah / 88.0;
    let mut warnings = Vec::new();
    let mut missing = Vec::new();
    // Arriba: un lienzo de 63 × 51.
    let mut av = Vec::new();
    let top = style(rec, e, lang, Some("secuelaArriba"), &mut av)?;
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
    // Abajo: un lienzo vertical que se gira.
    let mut av = Vec::new();
    let bottom = style(rec, e, lang, Some("secuelaAbajo"), &mut av)?;
    let [wb, hb] = bottom.size.unwrap_or([33.0, 63.0]);
    let y0 = height_a as f32;
    let region_h = ah - y0 - 4.6 * k;
    let pw = region_h.round() as u32;
    let ph = (region_h * hb / wb).round() as u32;
    // Con su propia ilustración, como en las impresas (la de la segunda
    // cara del diseño); un pack sin ventana de arte en `secuelaAbajo` la
    // deja fuera.
    let mut o = PieceOptions::of(1, body_of(&e.design.card, 1), pw, ph);
    o.no_footer = true;
    o.transparent = layer == Some(1);
    o.no_art = layer == Some(1);
    let p = paint_face(engine, e, lang, rec, bottom, av, &o)?;
    let t = paste(&mut canvas, &p.px, 0.0, y0, aw, region_h, PieceTurn::Right);
    if layer == Some(1) {
        // Girada, la extensión del difuminado no va hacia abajo: sin ella.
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

/// El pie de la carta entera (para las compuestas), con el layout `pie`.
fn loose_footer(
    engine: &mut Engine,
    e: &EffectiveDesign,
    lang: DesignLang,
    rec: &Resources<'_>,
    canvas: &mut Pixmap,
    missing: &mut Vec<String>,
) -> Result<(), DesignError> {
    // Un pack sin el suyo usa el de la casa.
    let Some(st) = rec
        .pack
        .layout("pie")
        .or_else(|| Pack::shared_factory_default().and_then(|p| p.layout("pie")))
        .cloned()
    else {
        return Ok(());
    };
    let (w, h) = (canvas.width(), canvas.height());
    let mut o = PieceOptions::of(0, Body::Text, w, h);
    o.transparent = true;
    o.no_art = true;
    let mut e2 = e.clone();
    // Solo el pie: sin nombre ni reglas.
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

/// Flip: media carta arriba y la otra girada 180°, con el arte en medio.
/// Las dos mitades se pintan sobre la carta entera (el layout `flip` solo
/// usa la mitad de arriba) y la segunda se gira.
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
    // La ilustración (la de la primera mitad) va en la pieza de arriba.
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

/// Una pieza apaisada (batalla, plano) pintada a lo ancho y girada a la
/// izquierda para la carta en vertical.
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
    // Apaisada: su ancho es el alto de la carta.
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

/// El dorso de una carta meld: media carta fundida (la cara 1 del diseño),
/// girada. La fundida es una carta vertical del tamaño de dos.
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
    // La fundida: tan ancha como alta es la carta y el doble de alta que ancha.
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

/// ¿La cara `cara` se pinta como una cara normal (sin piezas giradas ni
/// medidas grandes)?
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

/// La carta sin la ilustración, sobre transparente, y dónde va la
/// ilustración: la vista previa la mueve ella sola por debajo mientras se
/// arrastra, sin esperar a un render entero por cada paso.
pub struct OverlayLayer {
    pub image: RgbaImage,
    /// El hueco de la ilustración, en fracciones de la carta (x, y, ancho,
    /// alto).
    pub art: [f32; 4],
    /// Cuánto sigue la ilustración por debajo del hueco (extensión del
    /// difuminado), en fracciones del alto de la carta.
    pub extension: f32,
    /// El color del borde de la ilustración: el fondo del hueco en la
    /// pantalla mientras se mueve, si la imagen no lo cubre (zoom bajo 1).
    pub background: [u8; 3],
    /// El radio de las esquinas, en fracciones del ancho y del alto.
    pub radius: [f32; 2],
    /// La cara del diseño cuya ilustración va en el hueco.
    pub face: usize,
    /// Cómo se ve girada la ilustración en el hueco (grados, positivo a la
    /// derecha): 90 en la mitad de abajo de una Secuela, -90 en las partidas.
    pub rotation: f32,
}

/// La [`CapaVista`] de una cara o parte con hueco para la ilustración: en las
/// compuestas y las grandes, la carta entera con ese hueco transparente y
/// dónde queda (girado, si la pieza va girada). `None` si la parte no lleva
/// ilustración propia (la segunda de una flip) o es el dorso de un meld.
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
    // La parte del diseño cuya ilustración se mueve (en las partidas y
    // Secuelas, una de las dos mitades de la única cara impresa).
    let part = face;
    let face = face.min(super::layout_engine::printed_faces(&e.design.card) - 1);
    // Con los ajustes propios de la cara, si los tiene.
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

/// La medida (mm) a la que sale la carta.
pub fn size_mm(e: &EffectiveDesign, card: CardSize) -> (f64, f64) {
    let (layout_kind, _) = card_layout(&e.design.card);
    if layout_kind.is_large() && e.design.card.oversized {
        large_size_mm()
    } else {
        (card.width_mm, card.height_mm)
    }
}

/// Lo que el motor toma del pack antes de pintar (los caracteres que su
/// letra no tiene).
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

/// La carta entera de una cara, pieza a pieza. Con `capa`, esa cara del
/// diseño (o parte, en las partidas y Secuelas) va sin ilustración y con el
/// fondo transparente, y la pieza dice dónde queda su hueco: la vista en
/// directo de las compuestas.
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
            "batalla",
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
            landscape_piece(engine, e, lang, rec, "plano", 0, width, height, None, layer)?
        }
        CardLayout::Scheme | CardLayout::Vanguard => {
            let name = if layout_kind == CardLayout::Scheme {
                "plan"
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

/// Pinta una cara de una carta diseñada.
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
    // Con los ajustes propios de la cara, si los tiene.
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
    missing.retain(|s| !matches!(s.as_str(), "PINCEL" | "ESTRELLA"));
    missing.sort();
    missing.dedup();
    if !missing.is_empty() {
        warnings.push(DesignWarning::MissingSymbols { symbols: missing });
    }
    // Sin repetir (las piezas de una compuesta dan los mismos avisos).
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
    // Las esquinas: las del ajuste fino (en pantalla y al imprimir) o, sin
    // él, las del marco en pantalla y en ángulo recto al imprimir.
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

    /// Una carta normal de una cara (la de prueba es partida).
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
        // Un hechizo por el otro lado sí la lleva, y la huella cambia.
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

    // ── Ajustes finos ──

    /// Las filas (en mm) donde dos renders se diferencian.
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
        // El título, 1 mm abajo: cambia solo arriba.
        let (a, b) = differing_rows(
            &before,
            &given(FineTuning {
                title: 1.0,
                ..FineTuning::default()
            }),
        )
        .unwrap();
        assert!(a > 2.0 && b < 12.0, "título: {a}–{b}");
        // El pie, 1 mm arriba: solo abajo.
        let (a, _) = differing_rows(
            &before,
            &given(FineTuning {
                footer: -1.0,
                ..FineTuning::default()
            }),
        )
        .unwrap();
        assert!(a > 80.0, "pie desde {a}");
        // Las reglas: dentro de la caja.
        let (a, b) = differing_rows(
            &before,
            &given(FineTuning {
                rules: 0.5,
                ..FineTuning::default()
            }),
        )
        .unwrap();
        assert!(a > 55.0 && b < 84.0, "reglas: {a}–{b}");
        // La caja (clara, para que se note sobre el fondo oscuro) más opaca:
        // solo cambia la caja.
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
        assert!(a > 50.0 && b < 84.0, "caja: {a}–{b}");
        // Más radio en la ventana de la ilustración: las esquinas de abajo.
        let (a, b) = differing_rows(
            &before,
            &given(FineTuning {
                art_radius: Some(14.0),
                ..FineTuning::default()
            }),
        )
        .unwrap();
        assert!(a > 68.0 && b < 83.5, "ventana: {a}–{b}");
        // Lo que se pase de los límites se queda en ellos.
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

    /// Un marco con la curva de la ventana pintada en una capa (como los
    /// Original): con un radio propio, en las zonas `repintar` vuelve la
    /// ilustración por encima de esa capa.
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
            // En la esquina de abajo a la izquierda de la ventana (1, 82 mm).
            *img.get_pixel(10, 820)
        };
        // Sin radio propio: la curva de la capa (negro).
        assert_eq!(paint_with(None, false).0[..3], [0, 0, 0]);
        // A 0 mm: la ilustración llega a la esquina.
        assert_eq!(paint_with(Some(0.0), false).0[..3], [220, 30, 30]);
        // En la capa de la vista en directo, ahí queda hueco para la ilustración.
        assert_eq!(paint_with(Some(0.0), true).0[3], 0);
        // Con un radio grande, negro otra vez.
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
        // Sin pedirlo: redondeada en pantalla, en ángulo recto al imprimir.
        assert_eq!(corner(None, RenderTarget::Screen), 0);
        assert_eq!(corner(None, RenderTarget::Print), 255);
        // Con 0 mm, recta en las dos; con 3 mm, redondeada en las dos.
        assert_eq!(corner(Some(0.0), RenderTarget::Screen), 255);
        assert_eq!(corner(Some(3.0), RenderTarget::Print), 0);
    }

    // ── Capa para mover la ilustración ──

    /// Una ilustración de un solo color, para cualquier blob.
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
            // Montada como la monta la pantalla: negro, la ilustración (roja) en
            // su hueco y la capa encima.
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
                // Las esquinas: transparentes en las dos.
                if q[3] == 0 {
                    continue;
                }
                for k in 0..3 {
                    let m = p[k] as f32 * a + background[k] * (1.0 - a);
                    diff += (m - q[k] as f32).abs() as u64;
                }
            }
            let average = diff as f64 / (w * h * 3) as f64;
            assert!(average < 1.0, "{style:?}: diferencia media {average}");
        }
    }

    /// La capa montada como la monta la pantalla (negro, la ilustración, aquí
    /// roja y lisa, en su hueco, y la capa encima) frente a la carta entera:
    /// diferencia media por canal.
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
        // (diseño, parte, giro esperado o sin capa)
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
            assert!(average < 1.5, "{name} {part}: diferencia media {average}");
        }
        // Dónde caen: la primera mitad de una partida, abajo; la segunda,
        // arriba; la de abajo de una Secuela, abajo y de pie.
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
        // El hueco (el encuadre) es el mismo; la extensión va aparte.
        assert_eq!(without.art, given.art);
        assert_eq!(without.art, factory.art);
        assert_eq!(without.extension, 0.0);
        // La del extendido de la casa: 7 mm.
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

    /// La carta normal con poco texto (como las fichas).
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
        // El despejado (la caja que crece): dinámica de serie; con «fija»,
        // siempre del alto máximo (la carta cambia); «dinámica» = de serie.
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

        // Los marcos de caja fija (extendido y clásico): fijos de serie; con
        // «dinámica» y poco texto, la caja baja y la ilustración crece.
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
            // Como mucho lo que dejan los ajustes finos (10 mm).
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
        // Sin opacidad propia, la de siempre (80 %); con ella, la suya.
        assert_ne!(without, mid);
        assert_ne!(without, whole);
        assert_ne!(mid, whole);
    }

    // ── Medida ──

    #[test]
    fn normal_card_comes_out_at_deck_size() {
        let e = normal();
        let poker = CardSize {
            width_mm: 63.5,
            height_mm: 88.9,
        };
        assert_eq!(size_mm(&e, CardSize::MTG), (63.0, 88.0));
        assert_eq!(size_mm(&e, poker), (63.5, 88.9));
        // «oversized» solo cuenta en las cartas grandes.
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

    // ── Qué layout pide cada cara ──

    #[test]
    fn layout_of_each_body() {
        let e = normal();
        let l = |body, m| face_layout(&e, 0, body, m);
        assert_eq!(l(Body::Text, CardLayout::Normal), None);
        assert_eq!(l(Body::Chapters, CardLayout::Saga), Some("saga"));
        assert_eq!(l(Body::Dungeon, CardLayout::Dungeon), Some("mazmorra"));
        assert_eq!(l(Body::Text, CardLayout::Emblem), Some("ficha"));
        assert_eq!(l(Body::Text, CardLayout::DoubleFacedToken), Some("ficha"));
        for body in [
            Body::Loyalty,
            Body::Levels,
            Body::Case,
            Body::Leveler,
            Body::Station,
        ] {
            assert_eq!(l(body, CardLayout::Normal), Some("alto"), "{body:?}");
        }
        assert_eq!(l(Body::Prototype, CardLayout::Prototype), None);
        // Una ficha es ficha aunque su cuerpo pida caja alta, pero una saga
        // sigue siendo saga.
        let mut token = normal();
        token.design.card.layout = "token".into();
        assert_eq!(
            face_layout(&token, 0, Body::Loyalty, CardLayout::Token),
            Some("ficha")
        );
        assert_eq!(
            face_layout(&token, 0, Body::Chapters, CardLayout::Token),
            Some("saga")
        );
    }

    // ── Pegar piezas giradas ──

    /// Una pieza de 40 × 20: arriba roja y abajo azul.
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
        // Hueco de 80 × 80: la pieza (2:1) se dobla a 80 × 40 y queda en medio.
        let mut d = Pixmap::new(80, 80).unwrap();
        paste(&mut d, &piece(), 0.0, 0.0, 80.0, 80.0, PieceTurn::Unchanged);
        assert_eq!(d.pixel(40, 5).unwrap().alpha(), 0, "franja libre arriba");
        assert!(is_red(&d, 40, 25));
        assert!(blue(&d, 40, 55));
        assert_eq!(d.pixel(40, 75).unwrap().alpha(), 0, "franja libre abajo");
    }

    // ── El render entero ──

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
        // La otra mitad de la fundida es otra imagen.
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
        // Sin coste no falta ningún símbolo (el pincel del pie no cuenta).
        assert!(!r
            .warnings
            .iter()
            .any(|a| matches!(a, DesignWarning::MissingSymbols { .. })));
    }

    #[test]
    fn very_long_cost_does_not_break_title() {
        // 24 símbolos se comen todo el hueco del título (ancho negativo).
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
        // {2}{W}{W}: el pincel del pie no cuenta como símbolo que falta.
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
        // Con los símbolos cargados no hay aviso.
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
            assert!(!r.warnings[i + 1..].contains(a), "repetido: {a:?}");
        }
        // La segunda mitad no tiene nombre temático: un aviso, una vez.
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

    /// Una MDFC (dos caras impresas) con la cara 2 en otro estilo.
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
        // La cara 1 sale igual que sin ajustes propios; la 2, distinta.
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
        // Sin ajustes propios no hay nada de más en el diseño efectivo.
        assert!(without.faces.is_empty());
    }

    #[test]
    fn composite_ignores_face_settings() {
        let mut d = test_design(); // partida: una sola cara impresa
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
