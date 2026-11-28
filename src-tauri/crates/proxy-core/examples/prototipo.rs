//! **Prototipo de la Fase 0** (Paso 0.3 del plan de la 2.0): compone tres
//! cartas (despejado, extendido y paisaje) con marcos SVG provisionales y
//! varias combinaciones de letras, y mide tiempos de render.
//!
//! No es código de la app: es la puerta visual antes de construir el motor
//! de verdad (Fase 2), que tomará de aquí lo aprobado.
//!
//! `cargo run --release -p proxy-core --example prototipo -- <letras> <simbolos> <artes> <salida>`

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_arguments)]

use std::path::{Path, PathBuf};
use std::time::Instant;

use proxy_core::design::fonts::Fonts;
use proxy_core::design::paint::{paint_block, paint_text_box, TextPaint};
use proxy_core::design::symbols::Symbols;
use proxy_core::design::text::{
    self, fit_rules, fitted_line, Paragraph, TextAlign, TextStyle, Typesetter,
};
use proxy_core::design::{Color, MM_PER_PT};
use resvg::usvg;
use tiny_skia::{IntSize, Pixmap, PixmapPaint, Transform};

// ── Combinaciones de letras ────────────────────────────────────────────────

struct Combo {
    id: &'static str,
    name: &'static str,
    title: (&'static str, f32),
    rules: &'static str,
    /// Altura de mayúscula / cuerpo de cada letra (para igualar tamaños).
    title_cap: f32,
    rules_cap: f32,
    files: &'static [&'static str],
}

const COMBOS: &[Combo] = &[
    Combo {
        id: "a",
        name: "A · Vollkorn + Crimson Pro",
        title: ("Vollkorn", 700.0),
        rules: "Crimson Pro",
        title_cap: 0.676,
        rules_cap: 0.573,
        files: &[
            "Vollkorn[wght].ttf",
            "CrimsonPro[wght].ttf",
            "CrimsonPro-Italic[wght].ttf",
        ],
    },
    Combo {
        id: "b",
        name: "B · Spectral + Spectral",
        title: ("Spectral", 700.0),
        rules: "Spectral",
        title_cap: 0.66,
        rules_cap: 0.66,
        files: &[
            "Spectral-Bold.ttf",
            "Spectral-Regular.ttf",
            "Spectral-Italic.ttf",
        ],
    },
    Combo {
        id: "c",
        name: "C · Libre Baskerville + Source Serif",
        title: ("Libre Baskerville", 700.0),
        rules: "Source Serif 4",
        title_cap: 0.77,
        rules_cap: 0.67,
        files: &[
            "LibreBaskerville[wght].ttf",
            "SourceSerif4[opsz,wght].ttf",
            "SourceSerif4-Italic[opsz,wght].ttf",
        ],
    },
];

const FOOTER_FONT: &str = "Montserrat";

// ── Paletas de marco ───────────────────────────────────────────────────────

#[derive(Clone, Copy)]
struct PaletteColors {
    light: &'static str,
    mid: &'static str,
    dark: &'static str,
    /// Tinte de la caja de reglas (RGB).
    tint: (u8, u8, u8),
}

const GOLD: PaletteColors = PaletteColors {
    light: "#f6dc8a",
    mid: "#d9ab3c",
    dark: "#8a6417",
    tint: (46, 36, 18),
};
const BLUE: PaletteColors = PaletteColors {
    light: "#6fb2ec",
    mid: "#1f6fb5",
    dark: "#0b3e72",
    tint: (8, 28, 52),
};
const WHITE: PaletteColors = PaletteColors {
    light: "#ffffff",
    mid: "#d9d6cf",
    dark: "#8d8a82",
    tint: (40, 40, 40),
};

// ── Lienzo ─────────────────────────────────────────────────────────────────

struct Canvas {
    px: Pixmap,
    /// Píxeles por milímetro.
    k: f32,
}

impl Canvas {
    fn create(width_px: u32) -> Canvas {
        let k = width_px as f32 / 63.0;
        let height = (88.0 * k).round() as u32;
        let mut px = Pixmap::new(width_px, height).unwrap();
        px.fill(tiny_skia::Color::BLACK);
        Canvas { px, k }
    }
    fn mm(&self, v: f32) -> f32 {
        v * self.k
    }
    fn pt(&self, pt: f32) -> f32 {
        pt * MM_PER_PT * self.k
    }
    /// Cuerpo en px para que la mayúscula mida `cap_mm`.
    fn cap(&self, cap_mm: f32, ratio: f32) -> f32 {
        cap_mm / ratio * self.k
    }

    /// Pinta un SVG con unidades en mm (viewBox 0 0 63 88).
    fn svg(&mut self, svg: &str) {
        let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).unwrap();
        let s = self.k * 63.0 / tree.size().width();
        resvg::render(&tree, Transform::from_scale(s, s), &mut self.px.as_mut());
    }

    /// La ilustración cubriendo `(x, y, w, h)` en mm.
    fn art(&mut self, path: &Path, x: f32, y: f32, w: f32, h: f32) {
        let img = image::open(path).unwrap().to_rgba8();
        let (tw, th) = (self.mm(w).round() as u32, self.mm(h).round() as u32);
        let scale = (tw as f32 / img.width() as f32).max(th as f32 / img.height() as f32);
        let (rw, rh) = (
            (img.width() as f32 * scale).round() as u32,
            (img.height() as f32 * scale).round() as u32,
        );
        let r = image::imageops::resize(&img, rw, rh, image::imageops::FilterType::Lanczos3);
        let cx = (rw - tw.min(rw)) / 2;
        let rec = image::imageops::crop_imm(&r, cx, 0, tw.min(rw), th.min(rh)).to_image();
        let pm = Pixmap::from_vec(
            premultiply(rec.as_raw()),
            IntSize::from_wh(rec.width(), rec.height()).unwrap(),
        )
        .unwrap();
        self.px.draw_pixmap(
            self.mm(x).round() as i32,
            self.mm(y).round() as i32,
            pm.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }

    fn image(&mut self, path: &Path, x: f32, y: f32, w: f32, h: f32) {
        let img = image::open(path).unwrap().to_rgba8();
        let scale = (self.mm(w) / img.width() as f32).min(self.mm(h) / img.height() as f32);
        let (rw, rh) = (
            (img.width() as f32 * scale).round() as u32,
            (img.height() as f32 * scale).round() as u32,
        );
        let r = image::imageops::resize(&img, rw, rh, image::imageops::FilterType::Lanczos3);
        let pm =
            Pixmap::from_vec(premultiply(r.as_raw()), IntSize::from_wh(rw, rh).unwrap()).unwrap();
        let dx = (self.mm(w) - rw as f32) / 2.0;
        let dy = (self.mm(h) - rh as f32) / 2.0;
        self.px.draw_pixmap(
            (self.mm(x) + dx).round() as i32,
            (self.mm(y) + dy).round() as i32,
            pm.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
}

fn mm(k: f32, v: f32) -> f32 {
    v * k
}

fn premultiply(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let a = p[3] as u16;
            [
                (p[0] as u16 * a / 255) as u8,
                (p[1] as u16 * a / 255) as u8,
                (p[2] as u16 * a / 255) as u8,
                p[3],
            ]
        })
        .collect()
}

// ── Utilidades de texto ────────────────────────────────────────────────────

struct Ctx {
    fonts: Fonts,
    m: Typesetter,
    symbols: Symbols,
    combo: &'static Combo,
}

impl Ctx {
    fn style(&self, family: &str, weight: f32, size: f32, color: Color) -> TextStyle {
        TextStyle {
            family: family.into(),
            weight,
            size,
            line_spacing: 1.06,
            color,
            align: TextAlign::Start,
            small_caps: false,
            highlight: None,
            ability: None,
        }
    }

    /// Una línea centrada en vertical en `cy` (mm), desde `x` (mm), con
    /// estrechado si no cabe en `ancho` (mm). Con sombra opcional.
    fn line(
        &mut self,
        l: &mut Canvas,
        p: &Paragraph,
        e: &TextStyle,
        x: f32,
        cy: f32,
        width: f32,
        align: TextAlign,
        shadow: bool,
    ) -> f32 {
        let (b, f, _) = fitted_line(&mut self.m, &mut self.fonts, p, e, l.mm(width), 0.65);
        let w = b.width * f;
        let x0 = match align {
            TextAlign::Start => l.mm(x),
            TextAlign::Center => l.mm(x) + (l.mm(width) - w) / 2.0,
            TextAlign::End => l.mm(x + width) - w,
        };
        let y0 = l.mm(cy) - b.base + e.size * 0.34;
        if shadow {
            let d = (e.size * 0.05).max(1.0);
            paint_block(
                &mut l.px.as_mut(),
                &b,
                x0 + d,
                y0 + d,
                TextPaint {
                    x_scale: f,
                    color: Some([0, 0, 0, 170]),
                },
                &self.symbols,
            );
        }
        paint_block(
            &mut l.px.as_mut(),
            &b,
            x0,
            y0,
            TextPaint {
                x_scale: f,
                color: None,
            },
            &self.symbols,
        );
        w / l.k
    }

    /// El coste de maná, alineado a la derecha en `x_fin`; devuelve dónde empieza.
    fn cost(&self, l: &mut Canvas, cost: &str, end_x: f32, cy: f32, side: f32) -> f32 {
        let symbols: Vec<&str> = cost
            .split('}')
            .filter(|s| !s.is_empty())
            .map(|s| s.trim_start_matches('{'))
            .collect();
        let slot = 0.12;
        let total = symbols.len() as f32 * side + (symbols.len().max(1) - 1) as f32 * slot;
        let mut x = end_x - total;
        let x0 = x;
        for s in symbols {
            // Sombra bajo cada símbolo, como en las cartas impresas.
            proxy_core::design::symbols::circle(
                &mut l.px.as_mut(),
                mm(l.k, x + side / 2.0 - 0.12),
                mm(l.k, cy + 0.18),
                mm(l.k, side / 2.0),
                [0, 0, 0, 200],
            );
            self.symbols.paint(
                s,
                &mut l.px.as_mut(),
                mm(l.k, x),
                mm(l.k, cy - side / 2.0),
                mm(l.k, side),
            );
            x += side + slot;
        }
        x0
    }

    fn footer(&mut self, l: &mut Canvas, lines: &[(f32, f32, &str)], color: Color) {
        for (x, cy, t) in lines {
            let e = self.style(FOOTER_FONT, 500.0, l.pt(4.5), color);
            let p = text::with_symbols(t);
            self.line(l, &p, &e, *x, *cy, 52.0, TextAlign::Start, false);
        }
    }
}

// ── Carta de prueba ────────────────────────────────────────────────────────

struct DrawnCard {
    name: &'static str,
    original: &'static str,
    cost: &'static str,
    card_type: &'static str,
    rules: &'static str,
    flavor: &'static str,
    pt: Option<&'static str>,
}

const VELDANAVA: DrawnCard = DrawnCard {
    name: "Veldanava, Dragón de la Creación",
    original: "Progenitus",
    cost: "{W}{W}{U}{U}{B}{B}{R}{R}{G}{G}",
    card_type: "Criatura legendaria — Avatar Hidra",
    rules: "Protección contra todo.\nSi Veldanava, Dragón de la Creación fuera a ir a un cementerio desde cualquier lugar, revela a Veldanava, Dragón de la Creación y barájalo en la biblioteca de su propietario en su lugar.",
    flavor: "“Te daré mi destrucción y la llamaré una bendición.”",
    pt: Some("10/10"),
};

const MILIM: DrawnCard = DrawnCard {
    name: "Milim, Señora Demonio Dragonoide",
    original: "Arcades, the Strategist",
    cost: "{1}{G}{W}{U}",
    card_type: "Criatura legendaria — Dragón anciano",
    rules: "Vuela, vigilancia.\nSiempre que una criatura con defensor entre al campo de batalla bajo tu control, roba una carta.\nCada criatura que controlas con defensor asigna una cantidad de daño de combate igual a su resistencia en vez de su fuerza, y puede atacar como si no tuviera defensor.",
    flavor: "",
    pt: Some("3/5"),
};

// ── Despejado ──────────────────────────────────────────────────────────────

fn borderless(
    cx: &mut Ctx,
    l: &mut Canvas,
    c: &DrawnCard,
    art: &Path,
    emblem: &Path,
    pal: PaletteColors,
) {
    let white = [255, 255, 255, 255];
    l.art(art, 0.0, 0.0, 63.0, 83.0);

    // Reglas: la caja crece hasta la altura estándar y luego baja la letra.
    let text_x = 5.95;
    let text_width = 56.15 - text_x;
    let background = 83.0;
    let pad_top = 0.95;
    let pad_bottom = 0.75;
    let max_rules = 27.4; // caja de reglas estándar (sin la barra de tipo)
    let min_rules = 12.0;
    let e = cx.style(
        cx.combo.rules,
        400.0,
        l.cap(1.78, cx.combo.rules_cap),
        white,
    );
    let r = text::rules(c.rules);
    let s = text::flavor(c.flavor);
    let fitted = fit_rules(
        &mut cx.m,
        &mut cx.fonts,
        &r,
        &s,
        &e,
        l.mm(text_width),
        l.mm(max_rules - pad_top - pad_bottom),
        l.pt(6.0),
        l.pt(0.1),
    );
    let text_height = fitted.text_box.height / l.k;
    let box_height = (text_height + pad_top + pad_bottom).clamp(min_rules, max_rules);
    let rules_y = background - box_height;
    let type_y = rules_y - 6.0;

    let (tr, tg, tb) = pal.tint;
    let legendary = c.card_type.contains("legendaria");
    let crown = if legendary {
        format!(
            r##"<path d="M7.6,4.5 C9.6,4.5 10.2,2.75 12.3,2.75 C13.8,2.75 14.2,3.45 15.5,3.45 L24.3,3.45 C25.9,3.45 26.3,2.05 28.2,2.05 C29.5,2.05 30.1,0.95 31.5,0.95 C32.9,0.95 33.5,2.05 34.8,2.05 C36.7,2.05 37.1,3.45 38.7,3.45 L47.5,3.45 C48.8,3.45 49.2,2.75 50.7,2.75 C52.8,2.75 53.4,4.5 55.4,4.5 Z" fill="url(#marco)" stroke="#000" stroke-opacity="0.6" stroke-width="0.12"/>
            <path d="M10.6,4.3 C11.3,4.2 11.6,3.25 12.4,3.25 C13.6,3.25 14.1,3.95 15.5,3.95 L24.5,3.95 C26.2,3.95 26.8,2.55 28.4,2.55 C29.6,2.55 30.3,1.5 31.5,1.5 C32.7,1.5 33.4,2.55 34.6,2.55 C36.2,2.55 36.8,3.95 38.5,3.95 L47.5,3.95 C48.9,3.95 49.4,3.25 50.6,3.25 C51.4,3.25 51.7,4.2 52.4,4.3 Z" fill="{o}" opacity="0.75"/>"##,
            o = pal.dark
        )
    } else {
        String::new()
    };
    let pt = c.pt.map_or(String::new(), |_| {
        r##"<rect x="47.8" y="79.65" width="10.2" height="4.45" rx="1.1" fill="url(#marco)" stroke="#000" stroke-opacity="0.6" stroke-width="0.12"/>
           <rect x="48.35" y="80.15" width="9.1" height="3.45" rx="0.75" fill="url(#panelfr)"/>"##
            .to_string()
    });
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 63 88" width="63" height="88">
<defs>
 <linearGradient id="marco" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="{claro}"/><stop offset="0.45" stop-color="{medio}"/><stop offset="1" stop-color="{oscuro}"/></linearGradient>
 <linearGradient id="panel" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="{oscuro}"/><stop offset="1" stop-color="rgb({tr},{tg},{tb})"/></linearGradient>
 <linearGradient id="panelfr" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="{claro}"/><stop offset="1" stop-color="{medio}"/></linearGradient>
</defs>
<!-- máscara del arte: esquinas de abajo redondeadas, pie en negro -->
<path fill-rule="evenodd" fill="#000" d="M0,0 H63 V88 H0 Z M0,0 H63 V77 A6,6 0 0 1 57,83 H6 A6,6 0 0 1 0,77 Z"/>
{crown}
<!-- barra del título -->
<rect x="2.0" y="3.9" width="57.0" height="5.55" rx="1.6" fill="url(#marco)" stroke="#000" stroke-opacity="0.55" stroke-width="0.12"/>
<rect x="3.1" y="4.3" width="54.8" height="4.75" rx="1.1" fill="url(#panel)"/>
<rect x="3.1" y="4.3" width="54.8" height="4.75" rx="1.1" fill="none" stroke="#000" stroke-opacity="0.5" stroke-width="0.1"/>
<!-- caja de reglas, translúcida y teñida -->
<rect x="4.45" y="{yr}" width="52.8" height="{hr}" fill="rgb({tr},{tg},{tb})" fill-opacity="0.80" stroke="url(#marco)" stroke-width="0.38"/>
<!-- barra de tipo -->
<rect x="3.55" y="{yt}" width="54.6" height="6.0" rx="1.25" fill="url(#marco)" stroke="#000" stroke-opacity="0.55" stroke-width="0.12"/>
<rect x="4.15" y="{yt2}" width="53.4" height="5.2" rx="0.9" fill="rgb({tr},{tg},{tb})" fill-opacity="0.94"/>
{pt}
</svg>"##,
        claro = pal.light,
        medio = pal.mid,
        oscuro = pal.dark,
        yr = rules_y,
        hr = box_height,
        yt = type_y,
        yt2 = type_y + 0.4,
    );
    l.svg(&svg);

    // Título y coste.
    let title_cy = 6.68;
    let cost_x = cx.cost(l, c.cost, 57.1, title_cy, 2.35);
    let (fam, weight) = cx.combo.title;
    let title_style = cx.style(fam, weight, l.cap(2.15, cx.combo.title_cap), white);
    cx.line(
        l,
        &text::plain(c.name),
        &title_style,
        4.55,
        title_cy,
        cost_x - 4.55 - 0.7,
        TextAlign::Start,
        true,
    );

    // Tipo y emblema.
    let type_cy = type_y + 3.0;
    let type_style = cx.style(fam, weight, l.cap(1.95, cx.combo.title_cap), white);
    cx.line(
        l,
        &text::plain(c.card_type),
        &type_style,
        5.95,
        type_cy,
        51.1 - 5.95,
        TextAlign::Start,
        true,
    );
    l.image(emblem, 52.1, type_cy - 1.6, 4.7, 3.2);

    // Reglas.
    paint_text_box(
        &mut l.px.as_mut(),
        &fitted.text_box,
        mm(l.k, text_x),
        mm(l.k, rules_y + pad_top),
        mm(l.k, text_width),
        [255, 255, 255, 110],
        &cx.symbols,
    );

    // Fuerza/resistencia.
    if let Some(pt) = c.pt {
        let e = cx.style(
            fam,
            weight,
            l.cap(2.5, cx.combo.title_cap),
            [25, 20, 10, 255],
        );
        cx.line(
            l,
            &text::plain(pt),
            &e,
            48.35,
            81.88,
            9.1,
            TextAlign::Center,
            false,
        );
    }

    // Pie.
    let gray = [235, 235, 235, 255];
    cx.footer(
        l,
        &[
            (2.1, 84.35, "0002"),
            (11.9, 84.35, "S"),
            (14.3, 84.35, c.original),
            (2.1, 85.95, "RTS{ESTRELLA}ES"),
            (11.9, 85.95, "{PINCEL} S.J."),
        ],
        gray,
    );
}

// ── Extendido ──────────────────────────────────────────────────────────────

fn extended(
    cx: &mut Ctx,
    l: &mut Canvas,
    c: &DrawnCard,
    art: &Path,
    emblem: &Path,
    pal: PaletteColors,
) {
    l.art(art, 0.0, 0.0, 63.0, 52.5);
    let ink = [24, 20, 14, 255];
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 63 88" width="63" height="88">
<defs>
 <linearGradient id="marco" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="{claro}"/><stop offset="0.45" stop-color="{medio}"/><stop offset="1" stop-color="{oscuro}"/></linearGradient>
 <linearGradient id="lateral" x1="0" y1="0" x2="1" y2="1">
  <stop offset="0" stop-color="{claro}"/><stop offset="0.3" stop-color="{medio}"/><stop offset="0.55" stop-color="{claro}"/><stop offset="1" stop-color="{oscuro}"/></linearGradient>
 <linearGradient id="crema" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#f7efda"/><stop offset="1" stop-color="#eadcb8"/></linearGradient>
</defs>
<!-- marco inferior -->
<rect x="0" y="51.4" width="63" height="36.6" fill="#000"/>
<rect x="2.1" y="51.5" width="58.8" height="31.6" rx="1.0" fill="url(#lateral)"/>
<rect x="3.55" y="56.25" width="55.75" height="26.6" fill="url(#crema)" stroke="{oscuro}" stroke-width="0.25"/>
<!-- barra de tipo -->
<rect x="2.35" y="51.45" width="58.3" height="4.75" rx="1.4" fill="url(#marco)"/>
<rect x="2.95" y="51.85" width="57.1" height="3.95" rx="1.0" fill="#141414"/>
<!-- título -->
<rect x="2.05" y="2.65" width="59.0" height="6.3" rx="1.8" fill="url(#marco)" stroke="#000" stroke-opacity="0.5" stroke-width="0.12"/>
<rect x="3.55" y="3.55" width="56.0" height="4.6" rx="1.2" fill="url(#crema)" stroke="{oscuro}" stroke-width="0.12"/>
<!-- cinta del nombre original -->
<path d="M6.8,8.9 H56.5 L55.2,11.6 H8.1 Z" fill="url(#marco)"/>
<path d="M7.6,8.95 H55.7 L54.6,11.2 H8.7 Z" fill="#141414"/>
<!-- fuerza/resistencia -->
<rect x="50.5" y="81.2" width="9.8" height="4.25" rx="1.1" fill="url(#marco)" stroke="#000" stroke-opacity="0.5" stroke-width="0.12"/>
<rect x="51.05" y="81.7" width="8.7" height="3.25" rx="0.75" fill="url(#crema)"/>
</svg>"##,
        claro = pal.light,
        medio = pal.mid,
        oscuro = pal.dark,
    );
    l.svg(&svg);

    let (fam, weight) = cx.combo.title;
    let cost_x = cx.cost(l, c.cost, 58.9, 5.85, 2.3);
    let title_style = cx.style(fam, weight, l.cap(2.15, cx.combo.title_cap), ink);
    cx.line(
        l,
        &text::plain(c.name),
        &title_style,
        4.6,
        5.85,
        cost_x - 4.6 - 0.6,
        TextAlign::Start,
        false,
    );
    let ec = cx.style(
        cx.combo.rules,
        400.0,
        l.cap(1.3, cx.combo.rules_cap),
        [240, 240, 240, 255],
    );
    let ribbon: Paragraph = vec![text::Fragment::Text {
        text: c.original.into(),
        italic: true,
    }];
    cx.line(l, &ribbon, &ec, 8.7, 10.05, 46.0, TextAlign::Center, false);

    let type_style = cx.style(
        fam,
        weight,
        l.cap(1.85, cx.combo.title_cap),
        [255, 255, 255, 255],
    );
    cx.line(
        l,
        &text::plain(c.card_type),
        &type_style,
        4.5,
        53.85,
        49.0,
        TextAlign::Start,
        false,
    );
    l.image(emblem, 54.4, 52.35, 4.6, 3.0);

    let text_x = 5.9;
    let text_width = 57.6 - text_x;
    let e = cx.style(cx.combo.rules, 400.0, l.cap(1.72, cx.combo.rules_cap), ink);
    let r = text::rules(c.rules);
    let s = text::flavor(c.flavor);
    let fitted = fit_rules(
        &mut cx.m,
        &mut cx.fonts,
        &r,
        &s,
        &e,
        l.mm(text_width),
        l.mm(26.6 - 1.4 - 2.6),
        l.pt(6.0),
        l.pt(0.1),
    );
    // Centrado en vertical en la caja, como las cartas impresas.
    let free = (26.6 - 1.4 - 2.6) - fitted.text_box.height / l.k;
    paint_text_box(
        &mut l.px.as_mut(),
        &fitted.text_box,
        mm(l.k, text_x),
        mm(l.k, 56.25 + 1.0 + free / 2.0),
        mm(l.k, text_width),
        [60, 50, 30, 160],
        &cx.symbols,
    );
    if let Some(pt) = c.pt {
        let e = cx.style(fam, weight, l.cap(2.4, cx.combo.title_cap), ink);
        cx.line(
            l,
            &text::plain(pt),
            &e,
            51.05,
            83.33,
            8.7,
            TextAlign::Center,
            false,
        );
    }
    cx.footer(
        l,
        &[(
            3.3,
            84.45,
            "2024  ·  MTG  ·  ES  ·  {PINCEL}  Bandai Namco (Isekai Memories)",
        )],
        [235, 235, 235, 255],
    );
}

// ── Paisaje ────────────────────────────────────────────────────────────────

fn full_art(cx: &mut Ctx, l: &mut Canvas, art: &Path, emblem: &Path) {
    l.art(art, 0.0, 0.0, 63.0, 81.4);
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 63 88" width="63" height="88">
<defs>
 <linearGradient id="barra" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#5a5a5a"/><stop offset="0.5" stop-color="#2a2a2a"/><stop offset="1" stop-color="#3c3c3c"/></linearGradient>
 <linearGradient id="bisel" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#ffffff"/><stop offset="0.5" stop-color="#bdbdbd"/><stop offset="1" stop-color="#f0f0f0"/></linearGradient>
</defs>
<path fill-rule="evenodd" fill="#000" d="M0,0 H63 V88 H0 Z M0,0 H63 V77.4 A4,4 0 0 1 59,81.4 H4 A4,4 0 0 1 0,77.4 Z"/>
<rect x="8.6" y="73.9" width="51.1" height="6.0" rx="0.9" fill="url(#bisel)"/>
<rect x="9.1" y="74.35" width="50.1" height="5.1" rx="0.6" fill="url(#barra)"/>
<circle cx="5.95" cy="76.9" r="4.15" fill="url(#bisel)"/>
<circle cx="5.95" cy="76.9" r="3.6" fill="#1e1e1e"/>
</svg>"##;
    l.svg(svg);
    cx.symbols.paint(
        "W",
        &mut l.px.as_mut(),
        mm(l.k, 5.95 - 2.7),
        mm(l.k, 76.9 - 2.7),
        mm(l.k, 5.4),
    );
    let (fam, weight) = cx.combo.title;
    let e = cx.style(
        fam,
        weight,
        l.cap(2.1, cx.combo.title_cap),
        [245, 245, 245, 255],
    );
    cx.line(
        l,
        &text::plain("Reino Orco de Orbic"),
        &e,
        10.5,
        76.9,
        42.0,
        TextAlign::Center,
        true,
    );
    l.image(emblem, 53.4, 75.4, 4.6, 3.0);
    cx.footer(
        l,
        &[
            (4.05, 82.9, "0076"),
            (11.9, 82.9, "S"),
            (14.3, 82.9, "Plains"),
            (4.05, 84.5, "RTS • ES"),
            (11.9, 84.5, "{PINCEL} S.J."),
        ],
        [235, 235, 235, 255],
    );
}

// ── Principal ──────────────────────────────────────────────────────────────

fn load_symbols(dir: &Path) -> Symbols {
    let mut s = Symbols::empty();
    for f in std::fs::read_dir(dir).unwrap().flatten() {
        let p = f.path();
        if p.extension().is_some_and(|e| e == "svg") {
            let name = p.file_stem().unwrap().to_string_lossy().replace('_', "/");
            let _ = s.load(&name, &std::fs::read(&p).unwrap());
        }
    }
    // Los iconos del pie, propios.
    s.load("ESTRELLA", br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><path fill="#ebebeb" d="M50 8 L61 38 L93 38 L67 57 L77 89 L50 70 L23 89 L33 57 L7 38 L39 38 Z"/></svg>"##).unwrap();
    s.load("PINCEL", br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><path fill="#ebebeb" d="M2 46 C14 32 34 30 46 42 L94 22 C100 20 102 30 96 32 L52 58 C46 76 22 82 2 70 C12 64 14 54 2 46 Z"/></svg>"##).unwrap();
    s
}

fn main() {
    let args: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let (fonts_dir, symbols_dir, arts, output) = (&args[0], &args[1], &args[2], &args[3]);
    std::fs::create_dir_all(output).unwrap();
    let emblem = arts.join("emblema.png");

    for combo in COMBOS {
        let mut fonts = Fonts::empty();
        for f in combo.files.iter().chain(["Montserrat[wght].ttf"].iter()) {
            fonts
                .load(std::fs::read(fonts_dir.join(f)).unwrap())
                .unwrap();
        }
        let mut cx = Ctx {
            fonts,
            m: Typesetter::create(),
            symbols: load_symbols(symbols_dir),
            combo,
        };
        for (width, suffix) in [(1060u32, ""), (2232, "-900ppp")] {
            let mut l = Canvas::create(width);
            borderless(
                &mut cx,
                &mut l,
                &VELDANAVA,
                &arts.join("veldanava.png"),
                &emblem,
                GOLD,
            );
            l.px.save_png(output.join(format!("{}-veldanava{suffix}.png", combo.id)))
                .unwrap();
            let mut l = Canvas::create(width);
            extended(
                &mut cx,
                &mut l,
                &MILIM,
                &arts.join("milim.png"),
                &emblem,
                GOLD,
            );
            l.px.save_png(output.join(format!("{}-milim{suffix}.png", combo.id)))
                .unwrap();
            let mut l = Canvas::create(width);
            full_art(&mut cx, &mut l, &arts.join("reino.png"), &emblem);
            l.px.save_png(output.join(format!("{}-reino{suffix}.png", combo.id)))
                .unwrap();
        }
        println!("{} listo", combo.name);

        // Tiempos (solo con la primera combinación).
        if combo.id == "a" {
            for width in [600u32, 2232] {
                let t = Instant::now();
                let n = 5;
                for _ in 0..n {
                    let mut l = Canvas::create(width);
                    borderless(
                        &mut cx,
                        &mut l,
                        &VELDANAVA,
                        &arts.join("veldanava.png"),
                        &emblem,
                        GOLD,
                    );
                }
                println!("despejado a {width} px: {:?} por carta", t.elapsed() / n);
            }
            // Solo el texto (sin decodificar el arte), que es lo que mide el plan.
            for width in [600u32, 2232] {
                let l = Canvas::create(width);
                let e = cx.style(
                    combo.rules,
                    400.0,
                    l.cap(1.78, combo.rules_cap),
                    [255, 255, 255, 255],
                );
                let r = text::rules(VELDANAVA.rules);
                let s = text::flavor(VELDANAVA.flavor);
                let t = Instant::now();
                let mut canvas = Canvas::create(width);
                for _ in 0..10 {
                    let fitted = fit_rules(
                        &mut cx.m,
                        &mut cx.fonts,
                        &r,
                        &s,
                        &e,
                        l.mm(50.2),
                        l.mm(25.7),
                        l.pt(6.0),
                        l.pt(0.1),
                    );
                    paint_text_box(
                        &mut canvas.px.as_mut(),
                        &fitted.text_box,
                        10.0,
                        10.0,
                        l.mm(50.2),
                        [255, 255, 255, 110],
                        &cx.symbols,
                    );
                }
                println!("caja de reglas a {width} px: {:?}", t.elapsed() / 10);
            }
            let _ = &VELDANAVA;
        }
        let _ = WHITE;
        let _ = BLUE;
    }
}
