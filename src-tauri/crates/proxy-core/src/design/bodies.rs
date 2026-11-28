//! **Lo que va dentro de la caja de reglas** según el cuerpo de la cara
//! (Fase 5): texto normal, o secciones con su insignia a la izquierda
//! (lealtad, capítulo, nivel, prototipo), su cabecera (nivel de clase,
//! «Resolver») y su fuerza/resistencia a la derecha (leveler, estación), o
//! las dos columnas de una aventura.
//!
//! Igual que el texto normal, todo se maqueta a un tamaño de letra y se baja
//! de 0,1 pt en 0,1 pt hasta que cabe (`ajustar`).

use tiny_skia::{Paint, Rect, Transform};

use super::fonts::Fonts;
use super::layout_engine::Body;
use super::model::DesignLang;
use super::paint::{paint_block, paint_text_box, TextPaint};
use super::render::DrawnCard;
use super::structure::{self, to_roman};
use super::text::{
    self, fit_rules, typeset_rules, Fragment, Paragraph, Spacing, TextBlock, TextBox, TextStyle,
    Typesetter,
};
use super::Color;

/// La marca de la izquierda de una sección.
#[derive(Debug, Clone, PartialEq)]
pub enum Badge {
    /// `+1`, `−2`, `0`.
    Loyalty(String),
    /// Los números de un capítulo.
    Chapters(Vec<u32>),
    /// Un rango de nivel (`NIVEL` / `2-6`) o un umbral de estación (`8+`).
    Level { label: String, value: String },
    /// El recuadro del prototipo: coste y fuerza/resistencia.
    Prototype { cost: String, pt: String },
}

impl Badge {
    /// Ancho de la columna (mm).
    fn width(&self) -> f32 {
        match self {
            Badge::Loyalty(_) => 6.4,
            Badge::Chapters(_) => 4.8,
            Badge::Level { .. } => 6.4,
            Badge::Prototype { .. } => 9.6,
        }
    }
    /// Alto mínimo de la sección (mm).
    fn min_height(&self) -> f32 {
        match self {
            Badge::Loyalty(_) => 4.6,
            Badge::Chapters(n) => n.len() as f32 * 3.9 + 0.4,
            Badge::Level { .. } => 5.2,
            Badge::Prototype { .. } => 7.8,
        }
    }
}

/// Una sección de la caja de reglas.
#[derive(Debug, Clone, Default)]
pub struct BoxSection {
    pub left: Option<Badge>,
    pub header: Option<Paragraph>,
    pub paragraphs: Vec<Paragraph>,
    /// Fuerza/resistencia del tramo (leveler, estación).
    pub pt: Option<String>,
    /// Lleva banda de fondo (las secciones alternas).
    pub band: bool,
}

/// El contenido de la caja.
pub enum Content {
    Text {
        rules: Vec<Paragraph>,
        flavor: Vec<Paragraph>,
    },
    Sections {
        sections: Vec<BoxSection>,
        flavor: Vec<Paragraph>,
        /// Se reparte el alto que sobra entre las secciones (sagas, clases).
        distribute: bool,
        /// Raya entre secciones.
        dividers: bool,
    },
    /// Aventura (o presagio): el libro a la izquierda y la criatura a la
    /// derecha. Preparar: al revés, el hechizo a la derecha.
    Adventure {
        header: Paragraph,
        card_type: Paragraph,
        /// El texto del libro (la otra cara).
        left: Vec<Paragraph>,
        /// El texto de la carta.
        right: Vec<Paragraph>,
        flavor: Vec<Paragraph>,
        book_on_right: bool,
    },
}

/// Una sección ya maquetada (px).
pub struct LaidSection {
    pub y: f32,
    pub height: f32,
    pub text_x: f32,
    pub text_width: f32,
    pub head: Option<TextBlock>,
    pub body: TextBox,
    pub text_height: f32,
    /// Lleva su caja de fuerza/resistencia a la derecha.
    pub has_pt: bool,
}

/// El contenido maquetado a un tamaño (px).
#[allow(clippy::large_enum_variant)]
pub enum LaidContent {
    Text(TextBox),
    Sections {
        items: Vec<LaidSection>,
        flavor: Option<(TextBox, f32)>,
        height: f32,
        size: f32,
    },
    Adventure {
        /// El ancho del libro y dónde empieza.
        left_width: f32,
        book_x: f32,
        /// Dónde empieza el texto de la carta y su ancho.
        right_x: f32,
        right_width: f32,
        book_on_right: bool,
        name: TextBlock,
        card_type: TextBlock,
        left: TextBox,
        right: TextBox,
        left_height: f32,
        height: f32,
        size: f32,
    },
}

impl LaidContent {
    pub fn height(&self) -> f32 {
        match self {
            LaidContent::Text(c) => c.height,
            LaidContent::Sections { height, .. } | LaidContent::Adventure { height, .. } => *height,
        }
    }
    pub fn size(&self) -> f32 {
        match self {
            LaidContent::Text(c) => c.size,
            LaidContent::Sections { size, .. } | LaidContent::Adventure { size, .. } => *size,
        }
    }
    /// Hasta dónde llega a lo ancho el último renglón (px desde la izquierda
    /// de la caja), para no pisar la fuerza/resistencia.
    pub fn last_line_end(&self) -> f32 {
        let last = |c: &TextBox| c.blocks.last().map_or(0.0, |(b, _)| b.last_line_width());
        match self {
            LaidContent::Text(c) => last(c),
            LaidContent::Sections { items, flavor, .. } => match flavor {
                Some((c, _)) => last(c),
                // Una franja con su F/R llega siempre a la derecha.
                None => items.last().map_or(0.0, |s| {
                    if s.has_pt {
                        f32::MAX
                    } else {
                        s.text_x + last(&s.body)
                    }
                }),
            },
            LaidContent::Adventure {
                right_x,
                right,
                book_on_right: false,
                ..
            } => right_x + last(right),
            // El libro a la derecha llega hasta el borde: la última línea
            // que cuenta es la más a la derecha de las dos columnas.
            LaidContent::Adventure {
                right_x,
                right,
                book_x,
                left,
                ..
            } => (right_x + last(right)).max(book_x + last(left)),
        }
    }
}

fn bold(e: &TextStyle) -> TextStyle {
    TextStyle {
        weight: 700.0,
        ..e.clone()
    }
}

/// Maqueta el contenido a un tamaño de letra.
#[allow(clippy::too_many_arguments)]
pub fn typeset(
    c: &Content,
    m: &mut Typesetter,
    fonts: &mut Fonts,
    st: &TextStyle,
    width: f32,
    size: f32,
    sep: Spacing,
    k: f32,
) -> LaidContent {
    let e = st.with_size(size);
    match c {
        Content::Text { rules, flavor } => {
            LaidContent::Text(typeset_rules(m, fonts, rules, flavor, &e, width, sep))
        }
        Content::Sections {
            sections, flavor, ..
        } => {
            let pad = 0.24 * size;
            let slot = 0.8 * k;
            let head_style = bold(&e);
            let mut y = 0.0;
            let mut items = Vec::new();
            for s in sections {
                let left = s.left.as_ref().map_or(0.0, |i| i.width() * k + slot);
                let right = if s.pt.is_some() { 7.0 * k + slot } else { 0.0 };
                let w = (width - left - right).max(4.0 * k);
                let head = s
                    .header
                    .as_ref()
                    .map(|p| m.typeset(fonts, p, &head_style, Some(w)));
                let body = typeset_rules(m, fonts, &s.paragraphs, &[], &e, w, sep);
                let between = if head.is_some() && !s.paragraphs.is_empty() {
                    0.12 * size
                } else {
                    0.0
                };
                let text_height = head.as_ref().map_or(0.0, |b| b.height) + between + body.height;
                let minimum = s
                    .left
                    .as_ref()
                    .map_or(0.0, |i| i.min_height() * k)
                    .max(if s.pt.is_some() { 4.4 * k } else { 0.0 });
                let height = (text_height + 2.0 * pad).max(minimum);
                items.push(LaidSection {
                    y,
                    height,
                    text_x: left,
                    text_width: w,
                    head,
                    body,
                    text_height,
                    has_pt: s.pt.is_some(),
                });
                y += height;
            }
            let flavor = if flavor.is_empty() {
                None
            } else {
                y += sep.flavor * size;
                let c = typeset_rules(m, fonts, &[], flavor, &e, width, sep);
                let y0 = y;
                y += c.height;
                Some((c, y0))
            };
            LaidContent::Sections {
                items,
                flavor,
                height: y,
                size,
            }
        }
        Content::Adventure {
            header,
            card_type,
            left,
            right,
            flavor,
            book_on_right,
        } => {
            let pad = 0.9 * k;
            let left_width = width * 0.48;
            let slot = 1.2 * k;
            let (book_x, right_x) = if *book_on_right {
                (width - left_width, 0.0)
            } else {
                (0.0, left_width + slot)
            };
            let right_width = width - left_width - slot;
            let left_w = left_width - 2.0 * pad;
            let name = m.typeset(fonts, header, &bold(&e), Some(left_w));
            let type_block = m.typeset(fonts, card_type, &e.with_size(size * 0.92), Some(left_w));
            let left_box = typeset_rules(m, fonts, left, &[], &e, left_w, sep);
            let right_box = typeset_rules(m, fonts, right, flavor, &e, right_width, sep);
            let left_height =
                2.0 * pad + name.height + type_block.height + 0.25 * size + left_box.height;
            LaidContent::Adventure {
                left_width,
                book_x,
                right_x,
                right_width,
                book_on_right: *book_on_right,
                height: left_height.max(right_box.height),
                name,
                card_type: type_block,
                left: left_box,
                right: right_box,
                left_height,
                size,
            }
        }
    }
}

/// Baja la letra hasta que el contenido quepa en `alto_max` (igual que
/// `ajustar_reglas`, que es lo que hace el texto normal).
#[allow(clippy::too_many_arguments)]
pub fn fit(
    c: &Content,
    m: &mut Typesetter,
    fonts: &mut Fonts,
    st: &TextStyle,
    width: f32,
    max_height: f32,
    min_size: f32,
    step: f32,
    k: f32,
) -> (LaidContent, f32) {
    if let Content::Text { rules, flavor } = c {
        let a = fit_rules(
            m, fonts, rules, flavor, st, width, max_height, min_size, step,
        );
        return (LaidContent::Text(a.text_box), a.excess);
    }
    let sep = Spacing::default();
    let h = typeset(c, m, fonts, st, width, st.size, sep, k);
    if h.height() <= max_height {
        return (h, 0.0);
    }
    let steps = ((st.size - min_size) / step).floor().max(0.0) as u32;
    let (mut lo, mut hi) = (1u32, steps);
    let mut best = None;
    while lo <= hi {
        let mid = (lo + hi) / 2;
        let size = st.size - mid as f32 * step;
        let h = typeset(c, m, fonts, st, width, size, sep, k);
        if h.height() <= max_height {
            best = Some(h);
            hi = mid - 1;
        } else {
            lo = mid + 1;
        }
    }
    if let Some(h) = best {
        return (h, 0.0);
    }
    let tight = Spacing {
        paragraph: 0.12,
        flavor: 0.45,
    };
    let h = typeset(c, m, fonts, st, width, min_size, tight, k);
    let excess = (h.height() - max_height).max(0.0);
    (h, excess)
}

// ── Del texto de la carta al contenido ─────────────────────────────────────

fn paragraphs(lines: &[String]) -> Vec<Paragraph> {
    lines.iter().flat_map(|l| text::rules(l)).collect()
}

/// El contenido de la caja según el cuerpo de la cara. Lo que no sigue el
/// patrón esperado queda como texto normal.
pub fn content_for(
    body: Body,
    rules_text: &str,
    flavor: Vec<Paragraph>,
    lang: DesignLang,
) -> Content {
    let clean_lines = structure::clean(rules_text);
    let plain_text = |flavor| Content::Text {
        rules: text::rules(&clean_lines),
        flavor,
    };
    match body {
        Body::Text | Body::Dungeon => plain_text(flavor),
        Body::Loyalty => {
            let h = structure::planeswalker(&clean_lines);
            if h.iter().all(|x| x.cost.is_none()) {
                return plain_text(flavor);
            }
            let sections = h
                .into_iter()
                .enumerate()
                .map(|(i, x)| BoxSection {
                    left: x.cost.map(Badge::Loyalty),
                    header: None,
                    paragraphs: text::rules(&x.text),
                    pt: None,
                    band: i % 2 == 1,
                })
                .collect();
            Content::Sections {
                sections,
                flavor,
                distribute: true,
                dividers: false,
            }
        }
        Body::Chapters => {
            let s = structure::saga(&clean_lines);
            if s.chapters.is_empty() {
                return plain_text(flavor);
            }
            let mut sections = Vec::new();
            if !s.intro.is_empty() {
                sections.push(BoxSection {
                    paragraphs: paragraphs(&s.intro),
                    ..BoxSection::default()
                });
            }
            for c in s.chapters {
                sections.push(BoxSection {
                    left: Some(Badge::Chapters(c.numbers)),
                    paragraphs: text::rules(&c.text),
                    ..BoxSection::default()
                });
            }
            Content::Sections {
                sections,
                flavor,
                distribute: true,
                dividers: true,
            }
        }
        Body::Levels | Body::Case => {
            let t = if body == Body::Levels {
                structure::class_tiers(&clean_lines)
            } else {
                structure::case_tiers(&clean_lines)
            };
            if t.len() < 2 {
                return plain_text(flavor);
            }
            let sections = t
                .into_iter()
                .enumerate()
                .map(|(i, x)| BoxSection {
                    left: None,
                    header: x.header.map(|c| text::with_symbols(&c)),
                    paragraphs: paragraphs(&x.text),
                    pt: None,
                    band: i % 2 == 1,
                })
                .collect();
            Content::Sections {
                sections,
                flavor,
                distribute: true,
                dividers: true,
            }
        }
        Body::Leveler | Body::Station => {
            let t = if body == Body::Leveler {
                structure::leveler(&clean_lines)
            } else {
                structure::station_tiers(&clean_lines)
            };
            if t.len() < 2 {
                return plain_text(flavor);
            }
            let label = if body == Body::Leveler {
                super::engine_texts::level_word(lang).to_string()
            } else {
                String::new()
            };
            let sections = t
                .into_iter()
                .enumerate()
                .map(|(i, x)| BoxSection {
                    left: x.header.map(|value| Badge::Level {
                        label: label.clone(),
                        value,
                    }),
                    header: None,
                    paragraphs: paragraphs(&x.text),
                    pt: x.pt,
                    band: i % 2 == 1,
                })
                .collect();
            Content::Sections {
                sections,
                flavor,
                distribute: false,
                dividers: true,
            }
        }
        Body::Prototype => match structure::prototype(&clean_lines) {
            Some(p) => {
                let mut sections = vec![BoxSection {
                    left: Some(Badge::Prototype {
                        cost: p.cost,
                        pt: p.pt,
                    }),
                    paragraphs: p.reminder.map(|r| text::rules(&r)).unwrap_or_default(),
                    band: true,
                    ..BoxSection::default()
                }];
                if !p.rest.is_empty() {
                    sections.push(BoxSection {
                        paragraphs: paragraphs(&p.rest),
                        ..BoxSection::default()
                    });
                }
                Content::Sections {
                    sections,
                    flavor,
                    distribute: false,
                    dividers: false,
                }
            }
            None => plain_text(flavor),
        },
    }
}

/// El contenido de una aventura: la cara 1 en el libro y la 0 a la derecha
/// (con `libro_derecha`, como las de Preparar: la 0 a la izquierda).
pub fn adventure(
    book_on_right: bool,
    name: &str,
    cost: &str,
    card_type: &str,
    adventure_rules: &str,
    creature_rules: &str,
    flavor: Vec<Paragraph>,
) -> Content {
    let mut head = vec![Fragment::Text {
        text: format!("{name}  "),
        italic: false,
    }];
    head.extend(text::with_symbols(cost));
    Content::Adventure {
        header: head,
        card_type: vec![Fragment::Text {
            text: card_type.to_string(),
            italic: true,
        }],
        left: text::rules(&structure::clean(adventure_rules)),
        right: text::rules(&structure::clean(creature_rules)),
        flavor,
        book_on_right,
    }
}

// ── Pintar ─────────────────────────────────────────────────────────────────

fn rect(x: f32, y: f32, w: f32, h: f32) -> Option<Rect> {
    Rect::from_xywh(x, y, w.max(0.5), h.max(0.5))
}

fn solid_paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], c[3]);
    p.anti_alias = true;
    p
}

impl DrawnCard<'_> {
    /// Pinta el contenido maquetado en su caja (`x, y, w, h` en mm). `h` es
    /// el alto disponible: las secciones que reparten lo llenan.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_content(
        &mut self,
        c: &Content,
        laid: &LaidContent,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        ink: Color,
    ) {
        let divider = [ink[0], ink[1], ink[2], 110];
        let (px, py, pw, ph) = (self.l.x(x), self.l.y(y), self.l.x(w), self.l.y(h));
        match (c, laid) {
            (_, LaidContent::Text(text_box)) => {
                let symbols = self.rec.symbols;
                self.missing.extend(paint_text_box(
                    &mut self.l.px.as_mut(),
                    text_box,
                    px,
                    py,
                    pw,
                    divider,
                    symbols,
                ));
            }
            (
                Content::Sections {
                    sections,
                    distribute,
                    dividers,
                    ..
                },
                LaidContent::Sections {
                    items,
                    flavor,
                    height,
                    ..
                },
            ) => {
                let n = items.len().max(1) as f32;
                let flavor_height = flavor.as_ref().map_or(0.0, |(c, _)| c.height);
                let extra = if *distribute {
                    ((ph - height).max(0.0)) / n
                } else {
                    0.0
                };
                let mut current_y = py;
                for (i, (s, it)) in sections.iter().zip(items).enumerate() {
                    let section_height = it.height + extra;
                    if s.band {
                        if let Some(r) = rect(
                            px - 0.5 * self.l.kx,
                            current_y,
                            pw + self.l.kx,
                            section_height,
                        ) {
                            self.l.px.fill_rect(
                                r,
                                &solid_paint([ink[0], ink[1], ink[2], 22]),
                                Transform::identity(),
                                None,
                            );
                        }
                    }
                    if *dividers && i > 0 {
                        let g = (0.14 * self.l.kx).max(1.0);
                        if let Some(r) = rect(px, current_y - g / 2.0, pw, g) {
                            self.l.px.fill_rect(
                                r,
                                &solid_paint(divider),
                                Transform::identity(),
                                None,
                            );
                        }
                    }
                    let text_y = current_y + (section_height - it.text_height) / 2.0;
                    let mut yy = text_y;
                    if let Some(head) = &it.head {
                        self.missing.extend(paint_block(
                            &mut self.l.px.as_mut(),
                            head,
                            px + it.text_x,
                            yy,
                            TextPaint::default(),
                            self.rec.symbols,
                        ));
                        yy += head.height
                            + if s.paragraphs.is_empty() {
                                0.0
                            } else {
                                0.12 * laid.size()
                            };
                    }
                    let symbols = self.rec.symbols;
                    self.missing.extend(paint_text_box(
                        &mut self.l.px.as_mut(),
                        &it.body,
                        px + it.text_x,
                        yy,
                        it.text_width,
                        divider,
                        symbols,
                    ));
                    let cy_mm = (current_y + section_height / 2.0) / self.l.ky;
                    if let Some(badge) = &s.left {
                        self.badge(
                            badge,
                            x + badge.width() / 2.0,
                            cy_mm,
                            section_height / self.l.ky,
                        );
                    }
                    if let Some(pt) = &s.pt {
                        self.tier_pt_box(pt, x + w - 3.5, cy_mm);
                    }
                    current_y += section_height;
                }
                if let Some((text_box, _)) = flavor {
                    let ys = py + ph.max(*height) - flavor_height;
                    let g = (text_box.size * 0.06).max(1.0);
                    let divider_y = ys - Spacing::default().flavor * text_box.size / 2.0;
                    if let Some(r) = rect(px + pw * 0.02, divider_y - g / 2.0, pw * 0.96, g) {
                        self.l
                            .px
                            .fill_rect(r, &solid_paint(divider), Transform::identity(), None);
                    }
                    let symbols = self.rec.symbols;
                    self.missing.extend(paint_text_box(
                        &mut self.l.px.as_mut(),
                        text_box,
                        px,
                        ys,
                        pw,
                        divider,
                        symbols,
                    ));
                }
            }
            (
                Content::Adventure { .. },
                LaidContent::Adventure {
                    left_width,
                    book_x,
                    right_x,
                    right_width,
                    book_on_right,
                    name,
                    card_type,
                    left,
                    right,
                    left_height,
                    size,
                    ..
                },
            ) => {
                let pad = 0.9 * self.l.kx;
                // A la izquierda, el libro llena la caja; a la derecha (Preparar)
                // se queda por encima de la F/R, que va en esa esquina.
                let book_height = if *book_on_right {
                    left_height.max(ph - 5.2 * self.l.ky)
                } else {
                    left_height.max(ph)
                };
                // El libro: una página clara con borde.
                let svg = format!(
                    r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="0.6" fill="{fondo}" fill-opacity="0.16" stroke="{borde}" stroke-opacity="0.7" stroke-width="0.22"/>"##,
                    x = x + book_x / self.l.kx,
                    y = y,
                    w = left_width / self.l.kx,
                    h = book_height / self.l.ky,
                    fondo = super::render::hex(ink),
                    borde = super::render::hex(ink),
                );
                self.draw_shape(&svg);
                let mut yy = py + pad;
                let bx = px + book_x;
                for b in [name, card_type] {
                    self.missing.extend(paint_block(
                        &mut self.l.px.as_mut(),
                        b,
                        bx + pad,
                        yy,
                        TextPaint::default(),
                        self.rec.symbols,
                    ));
                    yy += b.height;
                }
                yy += 0.25 * size;
                let symbols = self.rec.symbols;
                self.missing.extend(paint_text_box(
                    &mut self.l.px.as_mut(),
                    left,
                    bx + pad,
                    yy,
                    left_width - 2.0 * pad,
                    divider,
                    symbols,
                ));
                self.missing.extend(paint_text_box(
                    &mut self.l.px.as_mut(),
                    right,
                    px + right_x,
                    py,
                    right_width.min(pw - right_x),
                    divider,
                    symbols,
                ));
            }
            _ => {}
        }
    }

    /// Una insignia centrada en `(cx, cy)` (mm), en una sección de `alto` mm.
    fn badge(&mut self, badge: &Badge, cx: f32, cy: f32, height: f32) {
        let mid = self.vars.get("medio").cloned().unwrap_or_default();
        // La piel del pack, si la trae; si no, negro con el borde del color.
        let skin = self.rec.pack.def.badges.clone().unwrap_or_default();
        // Las de nivel pueden llevar la suya encima.
        let own = match badge {
            Badge::Level { .. } => skin.level.clone().unwrap_or_default(),
            _ => super::pack::BadgeSkin::default(),
        };
        let background =
            (own.background.or(skin.background.clone())).unwrap_or_else(|| "#151515".into());
        let mid = own.border.or(skin.border.clone()).unwrap_or(mid);
        let ink = own
            .text
            .or(skin.text.clone())
            .as_deref()
            .and_then(super::pack::rgba)
            .unwrap_or([255, 255, 255, 255]);
        match badge {
            Badge::Loyalty(cost) => {
                let (w, h) = (5.8, 4.2);
                let (x0, x1, y0, y1) = (cx - w / 2.0, cx + w / 2.0, cy - h / 2.0, cy + h / 2.0);
                let d = if cost.starts_with('+') {
                    format!(
                        "M{x0},{a} L{cx},{y0} L{x1},{a} L{x1},{y1} L{x0},{y1} Z",
                        a = y0 + 1.1
                    )
                } else if cost.starts_with('−') {
                    format!(
                        "M{x0},{y0} L{x1},{y0} L{x1},{b} L{cx},{y1} L{x0},{b} Z",
                        b = y1 - 1.1
                    )
                } else {
                    format!("M{x0},{y0} L{x1},{y0} L{x1},{y1} L{x0},{y1} Z")
                };
                match &skin.loyalty_png {
                    Some(path) => {
                        let scaling = self.rec.pack.def.scaling;
                        self.pack_png(
                            path,
                            super::pack::Area { x: x0, y: y0, w, h },
                            scaling,
                            super::pack::LayerBlend::Normal,
                            1.0,
                        );
                    }
                    None => self.draw_shape(&format!(
                        r##"<path d="{d}" fill="{background}" stroke="{mid}" stroke-width="0.32" stroke-linejoin="round"/>"##
                    )),
                }
                self.centered_text(cost, "fr", 1.75, ink, cx, cy, w - 0.6);
            }
            Badge::Chapters(nums) => {
                let (w, h, sep) = (4.3, 3.5, 0.4);
                let total = nums.len() as f32 * h + (nums.len().saturating_sub(1)) as f32 * sep;
                let mut y = cy - total / 2.0;
                let _ = height;
                for n in nums {
                    let (x0, x1, ym, y1) = (cx - w / 2.0, cx + w / 2.0, y + h / 2.0, y + h);
                    let d = format!(
                        "M{x0},{ym} L{a},{y} L{b},{y} L{x1},{ym} L{b},{y1} L{a},{y1} Z",
                        a = cx - w / 4.0,
                        b = cx + w / 4.0
                    );
                    self.draw_shape(&format!(
                        r##"<path d="{d}" fill="{background}" stroke="{mid}" stroke-width="0.3" stroke-linejoin="round"/>"##
                    ));
                    self.centered_text(&to_roman(*n), "fr", 1.3, ink, cx, ym, w - 0.8);
                    y += h + sep;
                }
            }
            Badge::Level { label, value } => {
                let (w, h) = (6.0, 4.6);
                let (x0, x1, y0, y1) = (cx - w / 2.0, cx + w / 2.0, cy - h / 2.0, cy + h / 2.0);
                let d = format!(
                    "M{x0},{y0} L{a},{y0} L{x1},{cy} L{a},{y1} L{x0},{y1} Z",
                    a = x1 - 1.2
                );
                self.draw_shape(&format!(
                    r##"<path d="{d}" fill="{background}" stroke="{mid}" stroke-width="0.3" stroke-linejoin="round"/>"##
                ));
                if label.is_empty() {
                    self.centered_text(value, "fr", 1.6, ink, cx - 0.5, cy, w - 1.6);
                } else {
                    self.centered_text(label, "fr", 0.8, ink, cx - 0.5, cy - 1.05, w - 1.6);
                    self.centered_text(value, "fr", 1.45, ink, cx - 0.5, cy + 0.75, w - 1.6);
                }
            }
            Badge::Prototype { cost, pt } => {
                let (w, h) = (9.0, 7.2);
                let (x0, y0) = (cx - w / 2.0, cy - h / 2.0);
                self.draw_shape(&format!(
                    r##"<rect x="{x0}" y="{y0}" width="{w}" height="{h}" rx="0.8" fill="{background}" stroke="{mid}" stroke-width="0.3"/>"##
                ));
                self.symbols_in_row(cost, cx, y0 + 2.0, 2.3, w - 1.0);
                self.tier_pt_box(pt, cx, y0 + h - 1.95);
            }
        }
    }

    /// La caja pequeña de fuerza/resistencia de un tramo, centrada en (cx, cy).
    fn tier_pt_box(&mut self, pt: &str, cx: f32, cy: f32) {
        let (w, h) = (6.4, 3.2);
        // La del pack, a lo que da la columna de la F/R del tramo.
        if self.pack_pt_box(pt, cx, cy, 7.0, 3.6) {
            return;
        }
        self.draw_shape(&format!(
            r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="0.6" fill="url(#panelfr)" stroke="#000" stroke-opacity="0.6" stroke-width="0.15"/>"##,
            x = cx - w / 2.0,
            y = cy - h / 2.0
        ));
        let ink = self
            .vars
            .get("tintaFr")
            .and_then(|t| super::pack::rgba(t))
            .unwrap_or([255, 255, 255, 255]);
        self.centered_text(pt, "fr", 1.6, ink, cx, cy, w - 0.6);
    }

    /// La caja de fuerza/resistencia del propio estilo (su capa PNG con su
    /// hueco de texto), encogida a `w`×`h` mm y centrada en `(cx, cy)`: así
    /// los tramos llevan la misma caja que la carta. `false` si el estilo no
    /// la trae de imagen (los marcos de la casa la dibujan en SVG).
    fn pack_pt_box(&mut self, pt: &str, cx: f32, cy: f32, w: f32, h: f32) -> bool {
        use super::pack::{AreaExpr, NumExpr};
        let Some(slot) = self.style.slots.get("fr").cloned() else {
            return false;
        };
        let ev = |v: &NumExpr, nums: &std::collections::BTreeMap<&str, f32>| v.evaluate(nums).ok();
        let (Some(hx), Some(hy), Some(hw), Some(hh)) = (
            ev(&slot.x, &self.nums),
            ev(&slot.y, &self.nums),
            ev(&slot.w, &self.nums),
            ev(&slot.h, &self.nums),
        ) else {
            return false;
        };
        if hw <= 0.0 || hh <= 0.0 {
            return false;
        }
        let facts = super::pack::Facts {
            pt: true,
            ..self.facts.clone()
        };
        let Some(mut layer) = self
            .style
            .layers
            .iter()
            .find(|c| {
                c.png.is_some()
                    && c.from.is_none()
                    && c.when.pt == Some(true)
                    && c.when.holds(&facts)
            })
            .cloned()
        else {
            return false;
        };
        let Some(Ok(z)) = layer.en.as_ref().map(|z| z.evaluate(&self.nums)) else {
            return false;
        };
        // La caja de la carta, a escala: su hueco de texto queda en (cx, cy).
        let k = (w / hw).min(h / hh);
        let (ox, oy) = (hx + hw / 2.0, hy + hh / 2.0);
        layer.en = Some(AreaExpr {
            x: NumExpr::Num(cx + (z.x - ox) * k),
            y: NumExpr::Num(cy + (z.y - oy) * k),
            w: NumExpr::Num(z.w * k),
            h: NumExpr::Num(z.h * k),
        });
        layer.slices = None;
        self.png_layer(&layer);
        let ink = self.color(&slot);
        // Las cajas muy apaisadas (pixel art) quedan bajas: la letra no baja
        // de 1,4 mm de mayúscula mientras quepa en la caja.
        let cap = (slot.cap_height.unwrap_or(2.3) * k)
            .max(1.4)
            .min(hh * k * 0.6);
        self.centered_text(pt, "fr", cap, ink, cx, cy, hw * k * 0.9);
        true
    }
}

/// Grosor de las paredes del plano de una mazmorra (mm).
const WALL_THICKNESS: f32 = 1.05;
/// Ancho de una puerta (mm).
const DOOR_WIDTH: f32 = 3.0;
/// Margen del texto dentro de una sala, aparte de la pared (mm).
const ROOM_MARGIN: f32 = 0.7;
/// Lado de las losas del suelo (mm).
const TILE: f32 = 2.2;

/// El texto de una sala maquetado a un tamaño.
struct RoomText {
    name: TextBlock,
    rules: TextBox,
    /// Nombre y texto en un solo renglón, uno al lado del otro.
    inline: Option<TextBlock>,
}

impl RoomText {
    /// Alto que necesita (px).
    fn height(&self, slot: f32) -> f32 {
        match &self.inline {
            Some(t) => self.name.height.max(t.height),
            None => self.name.height + slot + self.rules.height,
        }
    }
}

impl DrawnCard<'_> {
    /// El plano de una mazmorra dentro de la caja (mm), como en las cartas
    /// impresas: salas pegadas unas a otras, paredes del color del marco,
    /// suelo de losas y una puerta (con su flecha) en cada pared que se
    /// cruza; la entrada y la salida quedan abiertas en la pared de fuera.
    /// Todas las salas llevan el mismo tamaño de letra: el mayor con el que
    /// caben (cada fila mide lo que piden sus salas y se reparte lo que sobra).
    /// Si no caben, las salas con poco texto van en un renglón («Dungeon
    /// Level  Scry 1.», como en la carta) antes de bajar la letra.
    pub(super) fn paint_dungeon(
        &mut self,
        note: &[String],
        rooms: &[structure::Room],
        text_box: super::render::MmRect,
        st: &TextStyle,
        ink: Color,
    ) {
        let floor_plan = structure::dungeon_floor_plan(rooms);
        if floor_plan.rows == 0 {
            return;
        }
        let (kx, ky) = (self.l.kx, self.l.ky);
        let center = TextStyle {
            align: text::TextAlign::Center,
            ..st.clone()
        };
        // La nota (Undercity) va encima del plano, en cursiva.
        let mut map = text_box;
        if !note.is_empty() {
            let paragraphs: Vec<Paragraph> = note
                .iter()
                .map(|l| {
                    vec![Fragment::Text {
                        text: l.clone(),
                        italic: true,
                    }]
                })
                .collect();
            let c = typeset_rules(
                &mut self.engine.m,
                &mut self.engine.fonts,
                &paragraphs,
                &[],
                &center.with_size(center.size * 0.9),
                (text_box.w - 2.0 * ROOM_MARGIN) * kx,
                Spacing::default(),
            );
            let height = c.height / ky + 0.8;
            self.missing.extend(paint_text_box(
                &mut self.l.px.as_mut(),
                &c,
                (text_box.x + ROOM_MARGIN) * kx,
                (text_box.y + 0.3) * ky,
                (text_box.w - 2.0 * ROOM_MARGIN) * kx,
                ink,
                self.rec.symbols,
            ));
            map.y += height;
            map.h -= height;
        }
        let n = rooms.len();
        let spots = &floor_plan.spots;
        // Lo que se come la pared de cada lado: entera la de fuera, la mitad
        // la que se comparte.
        let side = |exterior: bool| if exterior { WALL_THICKNESS } else { WALL_THICKNESS / 2.0 } + ROOM_MARGIN;
        let usable_width: Vec<f32> = spots
            .iter()
            .map(|s| (map.w * (s.x1 - s.x0) - side(s.x0 <= 0.0) - side(s.x1 >= 1.0)).max(2.0) * kx)
            .collect();
        let rules: Vec<Vec<Paragraph>> = rooms.iter().map(|s| text::rules(&s.text)).collect();
        let typeset = |c: &mut DrawnCard<'_>, size: f32, inline: bool| -> Vec<RoomText> {
            let name_style = bold(&center).with_size(size * 1.12);
            let rules_style = center.with_size(size);
            (0..n)
                .map(|i| {
                    let name_paragraph = vec![Fragment::Text {
                        text: rooms[i].name.clone(),
                        italic: false,
                    }];
                    let name = c.engine.m.typeset(
                        &mut c.engine.fonts,
                        &name_paragraph,
                        &name_style,
                        Some(usable_width[i]),
                    );
                    let text_box = typeset_rules(
                        &mut c.engine.m,
                        &mut c.engine.fonts,
                        &rules[i],
                        &[],
                        &rules_style,
                        usable_width[i],
                        Spacing::default(),
                    );
                    let inline = (inline && rules[i].len() == 1)
                        .then(|| {
                            let start = TextStyle {
                                align: text::TextAlign::Start,
                                ..rules_style.clone()
                            };
                            let only = TextStyle {
                                align: text::TextAlign::Start,
                                ..name_style.clone()
                            };
                            let a = c.engine.m.typeset(
                                &mut c.engine.fonts,
                                &name_paragraph,
                                &only,
                                None,
                            );
                            let b =
                                c.engine
                                    .m
                                    .typeset(&mut c.engine.fonts, &rules[i][0], &start, None);
                            (a.width + size * 0.9 + b.width <= usable_width[i]).then_some((a, b))
                        })
                        .flatten();
                    match inline {
                        Some((a, b)) => RoomText {
                            name: a,
                            rules: text_box,
                            inline: Some(b),
                        },
                        None => RoomText {
                            name,
                            rules: text_box,
                            inline: None,
                        },
                    }
                })
                .collect()
        };
        // El alto de cada fila (mm) para unos textos.
        let heights = |texts: &[RoomText], size: f32| -> Vec<f32> {
            let mut h = vec![0.0f32; floor_plan.rows];
            let asks = |i: usize| {
                let s = spots[i];
                texts[i].height(size * 0.25) / ky
                    + side(s.first_row == 0)
                    + side(s.last_row + 1 == floor_plan.rows)
            };
            for (i, s) in spots.iter().enumerate() {
                if s.first_row == s.last_row {
                    h[s.first_row] = h[s.first_row].max(asks(i));
                }
            }
            let minimum = size * 1.4 / ky + 2.0 * side(false);
            for v in &mut h {
                *v = v.max(minimum);
            }
            // Las salas de varias filas: si no les basta, se reparte lo que
            // falta entre sus filas.
            for (i, s) in spots.iter().enumerate() {
                if s.first_row == s.last_row {
                    continue;
                }
                let available: f32 = h[s.first_row..=s.last_row].iter().sum();
                let missing = asks(i) - available;
                if missing > 0.0 {
                    let k = (s.last_row - s.first_row + 1) as f32;
                    for v in &mut h[s.first_row..=s.last_row] {
                        *v += missing / k;
                    }
                }
            }
            h
        };
        let fits = |h: &[f32]| h.iter().sum::<f32>() <= map.h;
        let initial_size = center.size;
        let min_size = (initial_size * 0.55).max(4.0);
        let mut chosen = None;
        for inline in [false, true] {
            let t = typeset(self, initial_size, inline);
            let h = heights(&t, initial_size);
            if fits(&h) {
                chosen = Some((t, h, initial_size));
                break;
            }
        }
        if chosen.is_none() {
            // Búsqueda binaria sobre el tamaño, de 0,1 pt en 0,1 pt.
            let step = 0.1 * super::MM_PER_PT * kx;
            let steps = ((initial_size - min_size) / step).floor().max(1.0) as u32;
            let (mut lo, mut hi) = (1u32, steps);
            while lo <= hi {
                let mid = (lo + hi) / 2;
                let size = initial_size - mid as f32 * step;
                let t = typeset(self, size, true);
                let h = heights(&t, size);
                if fits(&h) {
                    chosen = Some((t, h, size));
                    hi = mid - 1;
                } else {
                    lo = mid + 1;
                }
            }
        }
        let (texts, mut row_heights, size) = match chosen {
            Some(e) => e,
            None => {
                let t = typeset(self, min_size, true);
                let h = heights(&t, min_size);
                let warning = super::model::DesignWarning::TextDoesNotFit {
                    slot: "reglas".into(),
                    excess: f64::from(h.iter().sum::<f32>() - map.h),
                };
                if !self.warnings.contains(&warning) {
                    self.warnings.push(warning);
                }
                (t, h, min_size)
            }
        };
        // Lo que sobra, repartido en proporción: las filas de un renglón
        // siguen siendo pasillos y las salas grandes, grandes.
        let total: f32 = row_heights.iter().sum();
        if total > 0.0 {
            let k = map.h / total;
            for v in &mut row_heights {
                *v *= k;
            }
        }
        let mut ys = vec![map.y];
        for h in &row_heights {
            ys.push(ys[ys.len() - 1] + h);
        }
        let x_at = |f: f32| map.x + f * map.w;

        // ── Suelo, roca, paredes y puertas.
        let t = super::render::hex(ink);
        let light_floor = super::render::luminance(ink) < 0.5;
        let wall_color = self
            .vars
            .get(if light_floor { "oscuro" } else { "medio" })
            .cloned()
            .unwrap_or_else(|| "#2c2c2c".into());
        let mut svg = format!(
            r#"<pattern id="losas" patternUnits="userSpaceOnUse" x="{x}" y="{y}" width="{TILE}" height="{TILE}"><path d="M{TILE},0 V{TILE} H0" fill="none" stroke="{t}" stroke-opacity="0.10" stroke-width="0.07"/></pattern><rect x="{x}" y="{y}" width="{w}" height="{h}" fill="url(#losas)"/>"#,
            x = map.x,
            y = map.y,
            w = map.w,
            h = map.h,
        );
        let mut draw_wall = |x0: f32, y0: f32, x1: f32, y1: f32| {
            if x1 - x0 > 0.01 && y1 - y0 > 0.01 {
                svg.push_str(&format!(
                    r##"<rect x="{x0}" y="{y0}" width="{w}" height="{h}" fill="{wall_color}" stroke="#000" stroke-opacity="0.45" stroke-width="0.1"/>"##,
                    w = x1 - x0,
                    h = y1 - y0,
                ));
            }
        };
        // Roca: lo que ninguna sala ocupa.
        for r in 0..floor_plan.rows {
            let occupied: Vec<(f32, f32)> = spots
                .iter()
                .filter(|s| s.first_row <= r && s.last_row >= r)
                .map(|s| (s.x0, s.x1))
                .collect();
            for (a, b) in structure::free_spans(&occupied) {
                draw_wall(x_at(a), ys[r], x_at(b), ys[r + 1]);
            }
        }
        let e = WALL_THICKNESS / 2.0;
        // Paredes entre filas, sin las salas que siguen abajo ni las puertas.
        for r in 0..floor_plan.rows.saturating_sub(1) {
            let mut open_spans: Vec<(f32, f32)> = spots
                .iter()
                .filter(|s| s.first_row <= r && s.last_row > r)
                .map(|s| (s.x0, s.x1))
                .collect();
            for p in floor_plan.doors.iter().filter(|p| p.row == r) {
                let m = DOOR_WIDTH / 2.0 / map.w;
                open_spans.push((p.x - m, p.x + m));
            }
            for (a, b) in structure::free_spans(&open_spans) {
                let (xa, xb) = ((x_at(a) - e).max(map.x), (x_at(b) + e).min(map.x + map.w));
                draw_wall(xa, ys[r + 1] - e, xb, ys[r + 1] + e);
            }
        }
        // Paredes entre salas de la misma fila.
        for s in spots {
            for x in [s.x0, s.x1] {
                if x > 0.001 && x < 0.999 {
                    draw_wall(
                        x_at(x) - e,
                        ys[s.first_row],
                        x_at(x) + e,
                        ys[s.last_row + 1],
                    );
                }
            }
        }
        // La pared de fuera, abierta en la entrada y en la salida.
        let (x0, y0, x1, y1) = (map.x, map.y, map.x + map.w, map.y + map.h);
        let with_doors = !floor_plan.doors.is_empty();
        let openings = |row: usize, last: bool| -> Vec<(f32, f32)> {
            if !with_doors {
                return Vec::new();
            }
            spots
                .iter()
                .enumerate()
                .filter(|(i, s)| {
                    if last {
                        s.last_row == row && rooms[*i].leads_to.is_empty()
                    } else {
                        s.first_row == row && *i == 0
                    }
                })
                .map(|(_, s)| {
                    let c = (s.x0 + s.x1) / 2.0;
                    let m = DOOR_WIDTH / 2.0 / map.w;
                    (c - m, c + m)
                })
                .collect()
        };
        for (a, b) in structure::free_spans(&openings(0, false)) {
            draw_wall(x_at(a), y0, x_at(b), y0 + WALL_THICKNESS);
        }
        for (a, b) in structure::free_spans(&openings(floor_plan.rows - 1, true)) {
            draw_wall(x_at(a), y1 - WALL_THICKNESS, x_at(b), y1);
        }
        draw_wall(x0, y0, x0 + WALL_THICKNESS, y1);
        draw_wall(x1 - WALL_THICKNESS, y0, x1, y1);
        // Las puertas: una flecha hacia la sala de abajo.
        for p in &floor_plan.doors {
            let (cx, cy) = (x_at(p.x), ys[p.row + 1]);
            svg.push_str(&format!(
                r##"<path d="M{a},{b} L{c},{b} L{cx},{d} Z" fill="#f4f4f4" stroke="#000" stroke-opacity="0.8" stroke-width="0.14" stroke-linejoin="round"/>"##,
                a = cx - 0.95,
                b = cy - 0.5,
                c = cx + 0.95,
                d = cy + 0.65,
            ));
        }
        self.draw_shape(&svg);

        // ── Los textos, centrados en cada sala.
        for (i, s) in spots.iter().enumerate() {
            let ix = x_at(s.x0) + side(s.x0 <= 0.0);
            let iy = ys[s.first_row] + side(s.first_row == 0);
            let iw = usable_width[i] / kx;
            let ih = ys[s.last_row + 1] - side(s.last_row + 1 == floor_plan.rows) - iy;
            let tx = &texts[i];
            let height = tx.height(size * 0.25) / ky;
            let y = iy + ((ih - height) / 2.0).max(0.0);
            match &tx.inline {
                Some(rules) => {
                    let width = (tx.name.width + size * 0.9 + rules.width) / kx;
                    let x = ix + (iw - width) / 2.0;
                    // Las dos líneas base a la misma altura.
                    let base = tx.name.base.max(rules.base);
                    let top = y * ky + (height * ky - tx.name.height.max(rules.height)) / 2.0;
                    self.missing.extend(paint_block(
                        &mut self.l.px.as_mut(),
                        &tx.name,
                        x * kx,
                        top + base - tx.name.base,
                        TextPaint::default(),
                        self.rec.symbols,
                    ));
                    self.missing.extend(paint_block(
                        &mut self.l.px.as_mut(),
                        rules,
                        x * kx + tx.name.width + size * 0.9,
                        top + base - rules.base,
                        TextPaint::default(),
                        self.rec.symbols,
                    ));
                }
                None => {
                    self.missing.extend(paint_block(
                        &mut self.l.px.as_mut(),
                        &tx.name,
                        ix * kx,
                        y * ky,
                        TextPaint::default(),
                        self.rec.symbols,
                    ));
                    self.missing.extend(paint_text_box(
                        &mut self.l.px.as_mut(),
                        &tx.rules,
                        ix * kx,
                        y * ky + tx.name.height + size * 0.25,
                        usable_width[i],
                        ink,
                        self.rec.symbols,
                    ));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::render::Engine;

    /// Píxeles por milímetro de las pruebas.
    const K: f32 = 10.0;
    const WIDTH: f32 = 500.0;

    fn style() -> TextStyle {
        TextStyle {
            family: "Spectral".into(),
            weight: 400.0,
            size: 26.0,
            line_spacing: 1.06,
            color: [0, 0, 0, 255],
            align: text::TextAlign::Start,
            small_caps: false,
            highlight: None,
            ability: None,
        }
    }

    fn lay_out(c: &Content) -> LaidContent {
        let mut m = Engine::factory_default().unwrap();
        let e = style();
        typeset(
            c,
            &mut m.m,
            &mut m.fonts,
            &e,
            WIDTH,
            e.size,
            Spacing::default(),
            K,
        )
    }

    fn fit_to(c: &Content, max_height: f32, min_size: f32) -> (LaidContent, f32) {
        let mut m = Engine::factory_default().unwrap();
        fit(
            c,
            &mut m.m,
            &mut m.fonts,
            &style(),
            WIDTH,
            max_height,
            min_size,
            0.5,
            K,
        )
    }

    fn section(left: Option<Badge>, text: &str, pt: Option<&str>) -> BoxSection {
        BoxSection {
            left,
            paragraphs: text::rules(text),
            pt: pt.map(Into::into),
            ..BoxSection::default()
        }
    }

    fn sections(s: Vec<BoxSection>, flavor: &str) -> Content {
        Content::Sections {
            sections: s,
            flavor: text::flavor(flavor),
            distribute: false,
            dividers: true,
        }
    }

    fn loyalty() -> Content {
        sections(
            vec![
                section(
                    Some(Badge::Loyalty("+1".into())),
                    "Roba una carta.",
                    None,
                ),
                section(
                    Some(Badge::Loyalty("−3".into())),
                    "Destruye la criatura objetivo. Su controlador gana 3 vidas y roba una carta por cada criatura que controle.",
                    None,
                ),
            ],
            "",
        )
    }

    fn items(h: &LaidContent) -> &[LaidSection] {
        match h {
            LaidContent::Sections { items, .. } => items,
            _ => panic!("se esperaban secciones"),
        }
    }

    // ── Insignias ──

    #[test]
    fn badges_have_their_column_and_min_height() {
        assert_eq!(Badge::Loyalty("+1".into()).width(), 6.4);
        assert_eq!(
            Badge::Prototype {
                cost: "{1}".into(),
                pt: "1/1".into()
            }
            .width(),
            9.6
        );
        // Un capítulo doble necesita sitio para las dos marcas.
        let one = Badge::Chapters(vec![1]).min_height();
        let two = Badge::Chapters(vec![1, 2]).min_height();
        assert!((one - 4.3).abs() < 1e-4);
        assert!((two - 8.2).abs() < 1e-4);
    }

    // ── Maquetar ──

    #[test]
    fn sections_stack_with_badge_on_the_left() {
        let h = lay_out(&loyalty());
        let it = items(&h);
        assert_eq!(it.len(), 2);
        let left = 6.4 * K + 0.8 * K;
        for s in it {
            assert!((s.text_x - left).abs() < 1e-3);
            assert!((s.text_width - (WIDTH - left)).abs() < 1e-3);
            assert!(s.height >= 4.6 * K, "alto mínimo de la insignia");
            assert!(s.height >= s.text_height);
            assert!(!s.has_pt);
        }
        assert_eq!(it[0].y, 0.0);
        assert!((it[1].y - it[0].height).abs() < 1e-3);
        // El texto largo ocupa más que el corto.
        assert!(it[1].text_height > it[0].text_height);
        assert!((h.height() - (it[0].height + it[1].height)).abs() < 1e-3);
        assert_eq!(h.size(), style().size);
    }

    #[test]
    fn section_without_badge_uses_full_width() {
        let h = lay_out(&sections(vec![section(None, "Vuela.", None)], ""));
        let s = &items(&h)[0];
        assert_eq!(s.text_x, 0.0);
        assert_eq!(s.text_width, WIDTH);
    }

    #[test]
    fn tier_with_pt_leaves_room_on_the_right() {
        let h = lay_out(&sections(
            vec![
                section(None, "Subir de nivel {W}.", None),
                section(
                    Some(Badge::Level {
                        label: "NIVEL".into(),
                        value: "2-6".into(),
                    }),
                    "Daña primero.",
                    Some("3/3"),
                ),
            ],
            "",
        ));
        let s = &items(&h)[1];
        assert!(s.has_pt);
        let expected = WIDTH - (6.4 * K + 0.8 * K) - (7.0 * K + 0.8 * K);
        assert!((s.text_width - expected).abs() < 1e-3);
        assert!(s.height >= 5.2 * K);
        // La última franja lleva F/R: el último renglón «llega» a la derecha.
        assert_eq!(h.last_line_end(), f32::MAX);
    }

    #[test]
    fn with_flavor_the_last_line_is_flavor() {
        let h = lay_out(&sections(
            vec![section(None, "Daña primero.", Some("3/3"))],
            "«Corto.»",
        ));
        let end = h.last_line_end();
        assert!(end > 0.0 && end < WIDTH / 2.0, "{end}");
        match &h {
            LaidContent::Sections { flavor, height, .. } => {
                let (c, y) = flavor.as_ref().unwrap();
                assert!((y + c.height - height).abs() < 1e-3, "el sabor va al final");
                assert!(*y > items(&h)[0].height, "con su separación");
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn last_line_end_in_text_and_sections() {
        let short = Content::Text {
            rules: text::rules("Vuela."),
            flavor: Vec::new(),
        };
        let long_text = Content::Text {
            rules: text::rules("Vuela, prisa, vínculo vital."),
            flavor: Vec::new(),
        };
        let (a, b) = (
            lay_out(&short).last_line_end(),
            lay_out(&long_text).last_line_end(),
        );
        assert!(a > 0.0 && a < b && b <= WIDTH);
        // Sin texto, no llega a ningún sitio.
        let empty = Content::Text {
            rules: Vec::new(),
            flavor: Vec::new(),
        };
        assert_eq!(lay_out(&empty).last_line_end(), 0.0);
        // En secciones sin F/R se cuenta desde la columna de la insignia.
        let h = lay_out(&loyalty());
        let last = &items(&h)[1];
        assert!(h.last_line_end() > last.text_x);
        assert!(h.last_line_end() <= WIDTH);
    }

    #[test]
    fn adventure_goes_in_two_columns() {
        let c = adventure(
            false,
            "Robo en la torre",
            "{1}{U}",
            "Conjuro — Aventura",
            "Roba dos cartas.",
            "Vuela.",
            Vec::new(),
        );
        let h = lay_out(&c);
        match &h {
            LaidContent::Adventure {
                left_width,
                right_x,
                height,
                left_height,
                right,
                ..
            } => {
                assert!((left_width - WIDTH * 0.48).abs() < 1e-3);
                assert!((right_x - (left_width + 1.2 * K)).abs() < 1e-3);
                assert_eq!(*height, left_height.max(right.height));
                // El último renglón es el de la columna derecha.
                assert!(h.last_line_end() > *right_x);
            }
            _ => panic!("se esperaba aventura"),
        }
    }

    #[test]
    fn prepare_puts_the_spell_on_the_right() {
        let c = adventure(
            true,
            "Relámpago",
            "{R}",
            "Instantáneo",
            "Hace 3 puntos de daño a cualquier objetivo.",
            "Daña primero.",
            Vec::new(),
        );
        match lay_out(&c) {
            LaidContent::Adventure {
                left_width,
                book_x,
                right_x,
                right_width,
                ..
            } => {
                assert_eq!(right_x, 0.0);
                assert!((book_x + left_width - WIDTH).abs() < 1e-3);
                // Las dos columnas no se pisan.
                assert!(right_x + right_width <= book_x + 1e-3);
            }
            _ => panic!("se esperaba aventura"),
        }
    }

    #[test]
    fn adventure_header_has_name_and_cost() {
        let Content::Adventure {
            header, card_type, ..
        } = adventure(false, "Robo", "{1}{U}", "Conjuro", "", "", Vec::new())
        else {
            panic!("se esperaba aventura");
        };
        assert_eq!(
            header,
            vec![
                Fragment::Text {
                    text: "Robo  ".into(),
                    italic: false
                },
                Fragment::Symbol("1".into()),
                Fragment::Symbol("U".into()),
            ]
        );
        assert!(matches!(&card_type[0], Fragment::Text { italic: true, .. }));
    }

    // ── Ajustar ──

    #[test]
    fn what_fits_is_untouched() {
        let (h, excess) = fit_to(&loyalty(), 10_000.0, 12.0);
        assert_eq!(excess, 0.0);
        assert_eq!(h.size(), style().size);
    }

    #[test]
    fn overflow_shrinks_font_just_enough() {
        let natural = lay_out(&loyalty()).height();
        let max_height = natural * 0.85;
        let (h, excess) = fit_to(&loyalty(), max_height, 8.0);
        assert_eq!(excess, 0.0);
        assert!(h.height() <= max_height);
        assert!(h.size() < style().size && h.size() >= 8.0);
        // Medio punto más ya no cabría (se busca el mayor tamaño que cabe).
        let mut m = Engine::factory_default().unwrap();
        let bigger = typeset(
            &loyalty(),
            &mut m.m,
            &mut m.fonts,
            &style(),
            WIDTH,
            h.size() + 0.5,
            Spacing::default(),
            K,
        );
        assert!(bigger.height() > max_height);
    }

    #[test]
    fn overflow_at_minimum_reports_excess() {
        let (h, excess) = fit_to(&loyalty(), 5.0, 14.0);
        assert!((h.size() - 14.0).abs() < 1e-4);
        assert!(excess > 0.0);
        assert!((excess - (h.height() - 5.0)).abs() < 1e-3);
    }

    #[test]
    fn plain_text_fits_the_same() {
        let c = Content::Text {
            rules: text::rules(&"Roba una carta y luego descarta una carta. ".repeat(6)),
            flavor: text::flavor("«Saber es poder.»"),
        };
        let natural = lay_out(&c).height();
        let (h, excess) = fit_to(&c, natural * 0.8, 8.0);
        assert_eq!(excess, 0.0);
        assert!(h.size() < style().size);
        assert!(matches!(h, LaidContent::Text(_)));
        let (_, excess) = fit_to(&c, 3.0, 20.0);
        assert!(excess > 0.0);
    }

    // ── Del texto de la carta al contenido ──

    fn content_kind(c: &Content) -> &'static str {
        match c {
            Content::Text { .. } => "texto",
            Content::Sections { .. } => "secciones",
            Content::Adventure { .. } => "aventura",
        }
    }

    #[test]
    fn planeswalker_goes_by_abilities_with_alternate_bands() {
        let c = content_for(
            Body::Loyalty,
            "Las criaturas tienen +1/+0.\n+1: Roba una carta.\n−2: Destruye una criatura.",
            Vec::new(),
            DesignLang::Es,
        );
        let Content::Sections {
            sections,
            distribute,
            dividers,
            ..
        } = &c
        else {
            panic!("se esperaban secciones");
        };
        assert!(*distribute && !*dividers);
        assert_eq!(sections.len(), 3);
        assert_eq!(sections[0].left, None, "la estática no lleva escudo");
        assert_eq!(sections[1].left, Some(Badge::Loyalty("+1".into())));
        assert_eq!(
            sections.iter().map(|s| s.band).collect::<Vec<_>>(),
            [false, true, false]
        );
        // Sin ninguna habilidad de lealtad, texto normal.
        let c = content_for(Body::Loyalty, "Vuela.", Vec::new(), DesignLang::Es);
        assert_eq!(content_kind(&c), "texto");
    }

    #[test]
    fn saga_goes_by_chapters_with_intro() {
        let c = content_for(
            Body::Chapters,
            "(En cuanto esta Saga entre…)\nI, II — Roba una carta.\nIII — Gana 3 vidas.",
            Vec::new(),
            DesignLang::Es,
        );
        let Content::Sections { sections, .. } = &c else {
            panic!("se esperaban secciones");
        };
        assert_eq!(sections.len(), 3);
        assert_eq!(sections[0].left, None);
        assert_eq!(sections[1].left, Some(Badge::Chapters(vec![1, 2])));
        assert_eq!(sections[2].left, Some(Badge::Chapters(vec![3])));
        let c = content_for(Body::Chapters, "Sin capítulos.", Vec::new(), DesignLang::Es);
        assert_eq!(content_kind(&c), "texto");
    }

    #[test]
    fn leveler_uses_its_language_word() {
        let rules =
            "Subir de nivel {W}.\nNIVEL 2-6\n3/3\nDaña primero.\nNIVEL 7+\n4/4\nDaña dos veces.";
        for (lang, word) in DesignLang::TODOS
            .iter()
            .map(|l| (*l, super::super::engine_texts::level_word(*l)))
        {
            let c = content_for(Body::Leveler, rules, Vec::new(), lang);
            let Content::Sections {
                sections,
                distribute,
                ..
            } = &c
            else {
                panic!("se esperaban secciones");
            };
            assert!(!*distribute);
            assert_eq!(
                sections[1].left,
                Some(Badge::Level {
                    label: word.into(),
                    value: "2-6".into()
                })
            );
            assert_eq!(sections[1].pt.as_deref(), Some("3/3"));
        }
        // La estación va sin palabra.
        let c = content_for(
            Body::Station,
            "When this enters…\nStation (Tap another creature…)\n8+ | Flying\n12+ | 5/5",
            Vec::new(),
            DesignLang::En,
        );
        let Content::Sections { sections, .. } = &c else {
            panic!("se esperaban secciones");
        };
        assert!(matches!(
            &sections[1].left,
            Some(Badge::Level { label: etiqueta, value: valor }) if etiqueta.is_empty() && valor == "8+"
        ));
        // Los rangos de cualquier idioma se reconocen («等级2-6», «Lv 7+»).
        for rules in [
            "升级{W}\n等级2-6\n3/3\n先攻\n等级7+\n4/4\n连击",
            "Lvアップ {W}\nLv 2-6\n3/3\n先制攻撃\nLv 7+\n4/4\n二段攻撃",
            "Stufe aufsteigen {W}\nSTUFE 2-6\n3/3\nErstschlag\nSTUFE 7+\n4/4\nDoppelschlag",
        ] {
            let c = content_for(Body::Leveler, rules, Vec::new(), DesignLang::Fr);
            let Content::Sections { sections, .. } = &c else {
                panic!("se esperaban secciones en «{rules}»");
            };
            assert_eq!(sections.len(), 3, "{rules}");
            assert_eq!(sections[2].pt.as_deref(), Some("4/4"));
        }
    }

    #[test]
    fn prototype_has_its_box_and_the_rest_apart() {
        let c = content_for(
            Body::Prototype,
            "Prototype {1}{B}{B} — 3/3 (You may cast…)\nMenace, lifelink",
            Vec::new(),
            DesignLang::En,
        );
        let Content::Sections { sections, .. } = &c else {
            panic!("se esperaban secciones");
        };
        assert_eq!(sections.len(), 2);
        assert_eq!(
            sections[0].left,
            Some(Badge::Prototype {
                cost: "{1}{B}{B}".into(),
                pt: "3/3".into()
            })
        );
        assert!(sections[0].band);
        let c = content_for(Body::Prototype, "Flying", Vec::new(), DesignLang::En);
        assert_eq!(content_kind(&c), "texto");
    }

    #[test]
    fn class_with_a_single_tier_is_plain_text() {
        let c = content_for(
            Body::Levels,
            "Te cuesta {1} menos.",
            Vec::new(),
            DesignLang::Es,
        );
        assert_eq!(content_kind(&c), "texto");
        let c = content_for(
            Body::Levels,
            "Te cuesta {1} menos.\n{1}{U}: Nivel 2\nCuando…",
            Vec::new(),
            DesignLang::Es,
        );
        let Content::Sections { sections, .. } = &c else {
            panic!("se esperaban secciones");
        };
        assert!(sections[1].header.is_some());
    }

    #[test]
    fn text_and_dungeon_are_plain_text_with_flavor() {
        for body in [Body::Text, Body::Dungeon] {
            let c = content_for(
                body,
                "Vuela.\nPrisa.",
                text::flavor("«Hola.»"),
                DesignLang::Es,
            );
            let Content::Text { rules, flavor } = &c else {
                panic!("se esperaba texto");
            };
            assert_eq!(rules.len(), 2);
            assert_eq!(flavor.len(), 1);
        }
    }
}
