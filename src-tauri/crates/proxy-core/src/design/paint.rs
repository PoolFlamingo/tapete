//! **Pasar texto maquetado a píxeles.** Cada glifo se dibuja con su contorno
//! (`skrifa`, sin *hinting*, también en letras variables) y se rellena con
//! `tiny-skia` con antialias. Los símbolos se pintan con `resvg`.

use parley::PositionedLayoutItem;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::types::F2Dot14;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use tiny_skia::{FillRule, Paint, PathBuilder, PixmapMut, Stroke, Transform};

use super::symbols::Symbols;
use super::text::{TextBlock, TextBox, SYMBOL_DROP};
use super::Color;

/// Cómo se pinta un bloque.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextPaint {
    /// Estrechado horizontal (1 = sin estrechar), como en los títulos largos.
    pub x_scale: f32,
    /// Color que sustituye al del texto (para sombras).
    pub color: Option<Color>,
}

impl Default for TextPaint {
    fn default() -> Self {
        TextPaint {
            x_scale: 1.0,
            color: None,
        }
    }
}

struct Pen<'a> {
    pb: &'a mut PathBuilder,
    x: f32,
    y: f32,
    sx: f32,
    /// Inclinación de la cursiva sintética (tangente).
    slant: f32,
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + (x + y * self.slant) * self.sx, self.y - y)
    }
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (a, b) = self.p(x, y);
        self.pb.move_to(a, b);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (a, b) = self.p(x, y);
        self.pb.line_to(a, b);
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let (a, b) = self.p(cx0, cy0);
        let (c, d) = self.p(x, y);
        self.pb.quad_to(a, b, c, d);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (a, b) = self.p(cx0, cy0);
        let (c, d) = self.p(cx1, cy1);
        let (e, f) = self.p(x, y);
        self.pb.cubic_to(a, b, c, d, e, f);
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

fn solid_paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], c[3]);
    p.anti_alias = true;
    p
}

/// Pinta un bloque con su esquina de arriba a la izquierda en `(x, y)`.
/// Devuelve los símbolos que faltaban (pintados en gris).
pub fn paint_block(
    canvas: &mut PixmapMut,
    block: &TextBlock,
    x: f32,
    y: f32,
    text_paint: TextPaint,
    symbols: &Symbols,
) -> Vec<String> {
    let mut missing = Vec::new();
    let sx = text_paint.x_scale;
    for line in block.layout.lines() {
        for item in line.items() {
            match item {
                PositionedLayoutItem::GlyphRun(gr) => {
                    let run = gr.run();
                    let data = run.font();
                    let Ok(font) = FontRef::from_index(data.data.as_ref(), data.index) else {
                        continue;
                    };
                    let outlines = font.outline_glyphs();
                    let coords: Vec<F2Dot14> = run
                        .normalized_coords()
                        .iter()
                        .map(|c| F2Dot14::from_bits(c.to_bits()))
                        .collect();
                    let size = run.font_size();
                    let synthesis = run.synthesis();
                    let slant = synthesis
                        .skew()
                        .map_or(0.0, |degrees| degrees.to_radians().tan());
                    let mut pb = PathBuilder::new();
                    for g in gr.positioned_glyphs() {
                        // Los emoji van en color, capa a capa; en la sombra,
                        // de un solo color.
                        if super::emoji::paint_glyph(
                            canvas,
                            &font,
                            g.id,
                            x + g.x * sx,
                            y + g.y,
                            size,
                            sx,
                            gr.style().brush,
                            text_paint.color,
                        ) {
                            continue;
                        }
                        let Some(outline) = outlines.get(GlyphId::new(g.id)) else {
                            continue;
                        };
                        let mut pen = Pen {
                            pb: &mut pb,
                            x: x + g.x * sx,
                            y: y + g.y,
                            sx,
                            slant,
                        };
                        let settings =
                            DrawSettings::unhinted(Size::new(size), LocationRef::new(&coords));
                        let _ = outline.draw(settings, &mut pen);
                    }
                    let Some(path) = pb.finish() else {
                        continue;
                    };
                    let color = text_paint.color.unwrap_or(gr.style().brush);
                    let paint = solid_paint(color);
                    canvas.fill_path(
                        &path,
                        &paint,
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                    if synthesis.embolden() {
                        let stroke = Stroke {
                            width: size * 0.035,
                            ..Stroke::default()
                        };
                        canvas.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                    }
                }
                PositionedLayoutItem::InlineBox(text_box) => {
                    let Some(group) = block.groups.get(text_box.id as usize) else {
                        continue;
                    };
                    let mut cx = x + text_box.x * sx;
                    let cy = y + text_box.y;
                    for s in &group.symbols {
                        if text_paint.color.is_none() {
                            if !symbols.paint(s, canvas, cx, cy, group.side) {
                                missing.push(s.clone());
                            }
                        } else {
                            // En la sombra, el símbolo es un círculo del color de la sombra.
                            super::symbols::circle(
                                canvas,
                                cx + group.side / 2.0,
                                cy + group.side / 2.0,
                                group.side / 2.0,
                                text_paint.color.unwrap_or([0, 0, 0, 255]),
                            );
                        }
                        cx += (group.side + group.slot) * sx;
                    }
                    if let Some(tail) = &group.tail {
                        // La base de la cola coincide con la de la línea.
                        let line_baseline =
                            cy + group.side - group.side / SIDE_PER_SIZE * SYMBOL_DROP;
                        missing.extend(paint_block(
                            canvas,
                            tail,
                            cx,
                            line_baseline - tail.base,
                            text_paint,
                            symbols,
                        ));
                    }
                }
            }
        }
    }
    missing
}

const SIDE_PER_SIZE: f32 = super::text::SYMBOL_SIDE;

/// Pinta una caja de reglas en `(x, y)`, con la raya del sabor de `ancho`.
pub fn paint_text_box(
    canvas: &mut PixmapMut,
    text_box: &TextBox,
    x: f32,
    y: f32,
    width: f32,
    divider_color: Color,
    symbols: &Symbols,
) -> Vec<String> {
    let mut missing = Vec::new();
    for (b, by) in &text_box.blocks {
        missing.extend(paint_block(
            canvas,
            b,
            x,
            y + by,
            TextPaint::default(),
            symbols,
        ));
    }
    if let Some(r) = text_box.divider {
        let thickness = (text_box.size * 0.06).max(1.0);
        let margin = width * 0.02;
        if let Some(rect) = tiny_skia::Rect::from_xywh(
            x + margin,
            y + r - thickness / 2.0,
            width - 2.0 * margin,
            thickness,
        ) {
            canvas.fill_rect(
                rect,
                &solid_paint(divider_color),
                Transform::identity(),
                None,
            );
        }
    }
    missing
}

/// Ancho que ocupa un bloque pintado con estrechado `escala_x`.
pub fn painted_width(block: &TextBlock, x_scale: f32) -> f32 {
    block.width * x_scale
}

/// Lo usa el diseño para saber si una letra tiene un glifo (p. ej. «★»).
pub fn has_glyph(data: &[u8], c: char) -> bool {
    FontRef::new(data)
        .map(|f| f.charmap().map(c).is_some())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::render::Engine;
    use crate::design::text::{self, TextAlign, TextStyle};
    use tiny_skia::Pixmap;

    fn style() -> TextStyle {
        TextStyle {
            family: "Spectral".into(),
            weight: 400.0,
            size: 30.0,
            line_spacing: 1.06,
            color: [0, 0, 0, 255],
            align: TextAlign::Start,
            small_caps: false,
            highlight: None,
            ability: None,
        }
    }

    fn block(m: &mut Engine, t: &str) -> TextBlock {
        let p = text::with_symbols(t);
        m.m.typeset(&mut m.fonts, &p, &style(), None)
    }

    fn symbols(codes: &[&str]) -> Symbols {
        let mut s = Symbols::empty();
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><circle cx="50" cy="50" r="48" fill="#00ff00"/></svg>"##;
        for c in codes {
            s.load(c, svg).unwrap();
        }
        s
    }

    /// El rectángulo (x0, y0, x1, y1) de lo pintado, si hay algo.
    fn painted_bounds(p: &Pixmap) -> Option<(u32, u32, u32, u32)> {
        let mut r: Option<(u32, u32, u32, u32)> = None;
        for y in 0..p.height() {
            for x in 0..p.width() {
                if p.pixel(x, y).is_some_and(|c| c.alpha() > 0) {
                    r = Some(match r {
                        None => (x, y, x, y),
                        Some((a, b, c, d)) => (a.min(x), b.min(y), c.max(x), d.max(y)),
                    });
                }
            }
        }
        r
    }

    fn paint(
        b: &TextBlock,
        x: f32,
        y: f32,
        text_paint: TextPaint,
        s: &Symbols,
    ) -> (Pixmap, Vec<String>) {
        let mut p = Pixmap::new(600, 120).unwrap();
        let missing = paint_block(&mut p.as_mut(), b, x, y, text_paint, s);
        (p, missing)
    }

    #[test]
    fn marked_words_take_their_color_and_otherwise_unchanged() {
        let mut m = Engine::factory_default().unwrap();
        let rules = text::rules("Two-Headed Coin — When it enters, [[draw]] a card.");
        let p = &rules[0];
        // Sin colores en el pack: lo mismo que sin marcas, letra a letra.
        let without = m.m.typeset(&mut m.fonts, p, &style(), Some(2000.0));
        let plain = text::rules("Two-Headed Coin — When it enters, draw a card.");
        let normal = m.m.typeset(&mut m.fonts, &plain[0], &style(), Some(2000.0));
        assert_eq!(without.width, normal.width);
        assert_eq!(without.height, normal.height);
        let (a, _) = paint(&without, 0.0, 10.0, TextPaint::default(), &symbols(&[]));
        assert!(a.pixels().iter().all(|c| c.blue() == 0 || c.alpha() == 0));
        // Con colores: hay píxeles azules (resalte) y amarillos (habilidad).
        let given = TextStyle {
            highlight: Some([0, 0, 255, 255]),
            ability: Some([255, 200, 0, 255]),
            ..style()
        };
        let b = m.m.typeset(&mut m.fonts, p, &given, Some(2000.0));
        assert_eq!(b.width, normal.width);
        let (pm, _) = paint(&b, 0.0, 10.0, TextPaint::default(), &symbols(&[]));
        let has = |f: &dyn Fn(&tiny_skia::PremultipliedColorU8) -> bool| pm.pixels().iter().any(f);
        assert!(has(&|c| c.blue() > 200 && c.red() == 0));
        assert!(has(&|c| c.red() > 200 && c.green() > 150 && c.blue() == 0));
    }

    #[test]
    fn characters_missing_in_font_are_replaced() {
        let mut m = Engine::factory_default().unwrap();
        let hyphen = block(&mut m, "Criatura - Dragón");
        m.m.substitutions = vec![("—".into(), "-".into())];
        let divider = block(&mut m, "Criatura — Dragón");
        assert_eq!(divider.width, hyphen.width);
        m.m.substitutions.clear();
        assert_ne!(block(&mut m, "Criatura — Dragón").width, hyphen.width);
    }

    #[test]
    fn emoji_paint_in_color_and_take_space() {
        let mut m = Engine::factory_default().unwrap();
        let without = block(&mut m, "Homologada por el gremio.");
        let given = block(&mut m, "Homologada por el gremio. 👍");
        assert!(given.width > without.width + 10.0, "el emoji no ocupa nada");
        let (p, _) = paint(&given, 0.0, 40.0, TextPaint::default(), &Symbols::empty());
        // El pulgar de Noto es amarillo (el texto va en negro).
        assert!(
            p.pixels()
                .iter()
                .any(|c| c.alpha() == 255 && c.red() > 200 && c.green() > 150 && c.blue() < 100),
            "no hay píxeles de color"
        );
    }

    /// Los glifos de un bloque (0 es el `.notdef`: un cuadrado).
    fn glyphs(b: &TextBlock) -> Vec<u32> {
        let mut v = Vec::new();
        for l in b.layout.lines() {
            for it in l.items() {
                if let PositionedLayoutItem::GlyphRun(gr) = it {
                    v.extend(gr.glyphs().map(|g| g.id));
                }
            }
        }
        v
    }

    #[test]
    fn font_without_cyrillic_or_romanian_uses_house_ones() {
        let mut m = Engine::factory_default().unwrap();
        m.fonts
            .load(include_bytes!("../../assets/fuentes/Caladea-Regular.ttf").to_vec())
            .unwrap();
        let caladea = TextStyle {
            family: "Caladea".into(),
            ..style()
        };
        for t in ["Привет, світ", "Țară și pășune", "Źdźbło łąki"] {
            let b =
                m.m.typeset(&mut m.fonts, &text::with_symbols(t), &caladea, None);
            let g = glyphs(&b);
            assert!(
                !g.is_empty() && g.iter().all(|g| *g != 0),
                "«{t}» sale con cuadrados"
            );
        }
    }

    #[test]
    fn flag_keeps_its_colors() {
        let mut m = Engine::factory_default().unwrap();
        let b = block(&mut m, "🇪🇸");
        let (p, _) = paint(&b, 0.0, 40.0, TextPaint::default(), &Symbols::empty());
        let has = |f: &dyn Fn(&tiny_skia::PremultipliedColorU8) -> bool| p.pixels().iter().any(f);
        assert!(has(&|c| c.alpha() == 255
            && c.red() > 150
            && c.green() < 60
            && c.blue() < 60));
        assert!(has(&|c| c.alpha() == 255
            && c.red() > 200
            && c.green() > 150
            && c.blue() < 80));
    }

    #[test]
    fn zwj_emoji_with_skin_tone_paints_and_shadow_is_one_color() {
        let mut m = Engine::factory_default().unwrap();
        let b = block(&mut m, "🧙🏽‍♀️ ❤️");
        let (p, _) = paint(&b, 0.0, 40.0, TextPaint::default(), &Symbols::empty());
        assert!(painted_bounds(&p).is_some());
        let shadow = TextPaint {
            color: Some([10, 20, 30, 255]),
            ..TextPaint::default()
        };
        let (s, _) = paint(&b, 0.0, 40.0, shadow, &Symbols::empty());
        assert!(painted_bounds(&s).is_some());
        assert!(s
            .pixels()
            .iter()
            .filter(|c| c.alpha() == 255)
            .all(|c| c.red() <= 10 && c.green() <= 20 && c.blue() <= 30));
    }

    #[test]
    fn block_paints_where_asked() {
        let mut m = Engine::factory_default().unwrap();
        let b = block(&mut m, "Ocaso");
        let (p, missing) = paint(&b, 50.0, 20.0, TextPaint::default(), &Symbols::empty());
        assert!(missing.is_empty());
        let (x0, y0, x1, y1) = painted_bounds(&p).unwrap();
        assert!(x0 >= 49, "empieza en x = {x0}");
        assert!(y0 >= 19, "empieza en y = {y0}");
        assert!(x1 as f32 <= 50.0 + b.width + 2.0);
        assert!(y1 as f32 <= 20.0 + b.height + 2.0);
        // El color es el del estilo (negro).
        let opaque: Vec<_> = p.pixels().iter().filter(|c| c.alpha() == 255).collect();
        assert!(!opaque.is_empty());
        assert!(opaque
            .iter()
            .all(|c| c.red() == 0 && c.green() == 0 && c.blue() == 0));
    }

    #[test]
    fn squeeze_makes_text_narrower() {
        let mut m = Engine::factory_default().unwrap();
        let b = block(&mut m, "Crepúsculo de Veldora");
        let s = Symbols::empty();
        let (normal, _) = paint(&b, 0.0, 10.0, TextPaint::default(), &s);
        let (narrow, _) = paint(
            &b,
            0.0,
            10.0,
            TextPaint {
                x_scale: 0.6,
                color: None,
            },
            &s,
        );
        let width = |p: &Pixmap| painted_bounds(p).map_or(0, |(a, _, c, _)| c - a);
        let (a, e) = (width(&normal) as f32, width(&narrow) as f32);
        assert!((e / a - 0.6).abs() < 0.05, "{e} / {a}");
        assert_eq!(painted_width(&b, 0.6), b.width * 0.6);
        assert_eq!(painted_width(&b, 1.0), b.width);
    }

    #[test]
    fn missing_symbols_are_returned_and_present_ones_not() {
        let mut m = Engine::factory_default().unwrap();
        let b = block(&mut m, "Agrega {G}{W}.");
        let (_, missing) = paint(&b, 0.0, 10.0, TextPaint::default(), &symbols(&["G"]));
        assert_eq!(missing, ["W"]);
        let (p, missing) = paint(&b, 0.0, 10.0, TextPaint::default(), &symbols(&["G", "W"]));
        assert!(missing.is_empty());
        // Los símbolos se ven (verde del SVG de prueba).
        let green = p.pixels().iter().any(|c| c.green() > 200 && c.red() < 50);
        assert!(green);
    }

    #[test]
    fn tail_after_a_symbol_is_painted_too() {
        // «{T}:» lleva los dos puntos pegados al símbolo (la cola del grupo).
        let mut m = Engine::factory_default().unwrap();
        let b = block(&mut m, "{T}: roba.");
        let (p, missing) = paint(&b, 0.0, 10.0, TextPaint::default(), &Symbols::empty());
        assert_eq!(missing, ["T"]);
        assert!(painted_bounds(&p).is_some());
    }

    #[test]
    fn shadow_paints_in_one_color_and_misses_no_symbols() {
        let mut m = Engine::factory_default().unwrap();
        let b = block(&mut m, "Agrega {G}.");
        let shadow = TextPaint {
            x_scale: 1.0,
            color: Some([255, 0, 0, 255]),
        };
        let (p, missing) = paint(&b, 0.0, 10.0, shadow, &Symbols::empty());
        assert!(missing.is_empty(), "en la sombra el símbolo es un círculo");
        let opaque: Vec<_> = p.pixels().iter().filter(|c| c.alpha() == 255).collect();
        assert!(!opaque.is_empty());
        assert!(opaque
            .iter()
            .all(|c| c.red() == 255 && c.green() == 0 && c.blue() == 0));
    }

    #[test]
    fn box_paints_blocks_and_flavor_divider() {
        let mut m = Engine::factory_default().unwrap();
        let text_box = text::typeset_rules(
            &mut m.m,
            &mut m.fonts,
            &text::rules("Vuela."),
            &text::flavor("«Hola.»"),
            &style(),
            500.0,
            text::Spacing::default(),
        );
        let r = text_box.divider.unwrap();
        let mut p = Pixmap::new(600, 160).unwrap();
        let missing = paint_text_box(
            &mut p.as_mut(),
            &text_box,
            20.0,
            10.0,
            500.0,
            [0, 0, 255, 255],
            &Symbols::empty(),
        );
        assert!(missing.is_empty());
        // La raya azul, centrada a lo ancho y con su margen.
        let row = (10.0 + r).round() as u32;
        let blue = |x: u32| {
            p.pixel(x, row)
                .is_some_and(|c| c.blue() > 200 && c.red() < 50)
        };
        assert!(blue(270));
        assert!(!blue(22), "margen a la izquierda");
        assert!(!blue(518), "margen a la derecha");
    }

    #[test]
    fn box_without_flavor_has_no_divider() {
        let mut m = Engine::factory_default().unwrap();
        let text_box = text::typeset_rules(
            &mut m.m,
            &mut m.fonts,
            &text::rules("Vuela."),
            &[],
            &style(),
            500.0,
            text::Spacing::default(),
        );
        assert!(text_box.divider.is_none());
        let mut p = Pixmap::new(600, 160).unwrap();
        paint_text_box(
            &mut p.as_mut(),
            &text_box,
            0.0,
            0.0,
            500.0,
            [0, 0, 255, 255],
            &Symbols::empty(),
        );
        assert!(!p.pixels().iter().any(|c| c.blue() > 200 && c.red() < 50));
    }

    #[test]
    fn tells_whether_a_font_has_a_glyph() {
        let spectral = include_bytes!("../../assets/fuentes/Spectral-Regular.ttf");
        assert!(has_glyph(spectral, 'A'));
        assert!(has_glyph(spectral, 'ñ'));
        // Un carácter de uso privado no está.
        assert!(!has_glyph(spectral, '\u{E000}'));
        // Unos bytes que no son una letra no revientan.
        assert!(!has_glyph(b"no soy una letra", 'A'));
    }
}
