//! **Texto enriquecido y maquetación.**
//!
//! - `reglas` y `sabor` pasan el texto de Scryfall a párrafos de trozos:
//!   texto normal, cursiva (recordatorios entre paréntesis, palabras de
//!   habilidad, sabor) y símbolos `{X}`.
//! - `Maquetador` los coloca con `parley`. Los símbolos van como cajas en
//!   línea; los que van seguidos («{2}{U}{U}:») forman **una sola caja** con
//!   la puntuación pegada, para que nunca se partan entre dos líneas.
//! - `caja_de_reglas` apila reglas y sabor (con la raya entre medias) y
//!   `ajustar_reglas` baja la letra hasta que quepa.
//! - `linea_ajustada` es para el título y la línea de tipo: primero se
//!   estrecha a lo ancho y solo después baja el tamaño (§3.7 del plan).

use parley::{
    Alignment, AlignmentOptions, FontFamily, FontStyle, FontWeight, InlineBox, InlineBoxKind,
    Layout, LayoutContext, LineHeight, StyleProperty, VerticalAlign,
};

use super::fonts::Fonts;
use super::Color;

/// Un trozo de un párrafo.
#[derive(Debug, Clone, PartialEq)]
pub enum Fragment {
    Text { text: String, italic: bool },
    Symbol(String),
}

pub type Paragraph = Vec<Fragment>;

/// Marcas internas (de uso privado de Unicode) de los tramos que van de
/// otro color: lo marcado a mano con `[[…]]` (resalte) y las palabras de
/// habilidad del principio de una línea. Las quita `maquetar`, que los pinta
/// del color del pack (o del normal si el pack no trae colores).
const HIGHLIGHT: (char, char) = ('\u{E010}', '\u{E011}');
const ABILITY: (char, char) = ('\u{E012}', '\u{E013}');

/// Añade `t` a `texto` quitando las marcas y apuntando sus tramos.
fn push_marked(
    text: &mut String,
    t: &str,
    open_marks: &mut [Option<usize>; 2],
    spans: &mut [Vec<std::ops::Range<usize>>; 2],
) {
    for c in t.chars() {
        let i = match c {
            c if c == HIGHLIGHT.0 || c == ABILITY.0 => {
                open_marks[usize::from(c == ABILITY.0)] = Some(text.len());
                continue;
            }
            c if c == HIGHLIGHT.1 || c == ABILITY.1 => usize::from(c == ABILITY.1),
            c => {
                text.push(c);
                continue;
            }
        };
        if let Some(ini) = open_marks[i].take() {
            spans[i].push(ini..text.len());
        }
    }
}

/// El párrafo con el texto en mayúsculas (los símbolos, igual).
pub fn uppercased(p: &Paragraph) -> Paragraph {
    p.iter()
        .map(|t| match t {
            Fragment::Text { text, italic } => Fragment::Text {
                text: text.to_uppercase(),
                italic: *italic,
            },
            other => other.clone(),
        })
        .collect()
}

fn push_text(p: &mut Paragraph, text: &str, italic: bool) {
    if text.is_empty() {
        return;
    }
    if let Some(Fragment::Text { text: t, italic: c }) = p.last_mut() {
        if *c == italic {
            t.push_str(text);
            return;
        }
    }
    p.push(Fragment::Text {
        text: text.to_string(),
        italic,
    });
}

/// Una línea con símbolos y paréntesis en cursiva. `base` es la cursiva de
/// fuera de los paréntesis (el sabor va entero en cursiva). `[[…]]` marca un
/// tramo resaltado.
fn line(text: &str, base: bool) -> Paragraph {
    let marked = text
        .replace("[[", &HIGHLIGHT.0.to_string())
        .replace("]]", &HIGHLIGHT.1.to_string());
    let text = marked.as_str();
    let mut p = Paragraph::new();
    let mut level = 0usize;
    let mut rest = text;
    while let Some(i) = rest.find(['{', '(', ')']) {
        let (before, from) = rest.split_at(i);
        push_text(&mut p, before, base || level > 0);
        let c = from.as_bytes()[0];
        match c {
            b'{' => match from.find('}') {
                Some(f) => {
                    p.push(Fragment::Symbol(super::symbols::code(&from[..=f])));
                    rest = &from[f + 1..];
                    continue;
                }
                None => {
                    push_text(&mut p, from, base || level > 0);
                    return p;
                }
            },
            b'(' => {
                level += 1;
                push_text(&mut p, "(", true);
            }
            _ => {
                push_text(&mut p, ")", base || level > 0);
                level = level.saturating_sub(1);
            }
        }
        rest = &from[1..];
    }
    push_text(&mut p, rest, base || level > 0);
    p
}

/// La palabra de habilidad del principio de una línea («Imprimir — …»,
/// «Landfall — …»): corta, sin símbolos ni dos puntos.
fn ability_word(text: &str) -> Option<usize> {
    let i = text.find(" — ")?;
    let before = &text[..i];
    let words = before.split_whitespace().count();
    (words > 0 && words <= 4 && !before.contains(['{', ':', '(', '.', ',', '•'])).then_some(i)
}

/// El texto de reglas, un párrafo por línea.
pub fn rules(text: &str) -> Vec<Paragraph> {
    text.split('\n')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| match ability_word(l) {
            Some(i) => {
                let mut p = Paragraph::new();
                let word = format!("{}{}{}", ABILITY.0, &l[..i], ABILITY.1);
                push_text(&mut p, &word, true);
                for t in line(&l[i..], false) {
                    match t {
                        Fragment::Text { text, italic } => push_text(&mut p, &text, italic),
                        s => p.push(s),
                    }
                }
                p
            }
            None => line(l, false),
        })
        .collect()
}

/// El texto de sabor: todo en cursiva, un párrafo por línea (la atribución
/// «—Autor» de Scryfall ya viene en su línea).
pub fn flavor(text: &str) -> Vec<Paragraph> {
    text.split('\n')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| line(l, true))
        .collect()
}

/// Una línea con símbolos `{X}` y nada más (sin cursivas): el pie, la
/// línea de tipo.
pub fn with_symbols(text: &str) -> Paragraph {
    let mut p = Paragraph::new();
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        let Some(f) = rest[i..].find('}') else {
            break;
        };
        push_text(&mut p, &rest[..i], false);
        p.push(Fragment::Symbol(super::symbols::code(&rest[i..=i + f])));
        rest = &rest[i + f + 1..];
    }
    push_text(&mut p, rest, false);
    p
}

/// Un párrafo de texto llano, sin cursivas ni símbolos.
pub fn plain(text: &str) -> Paragraph {
    vec![Fragment::Text {
        text: text.to_string(),
        italic: false,
    }]
}

/// Alineación de un bloque.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
}

/// Cómo se escribe un bloque. Tamaños en píxeles de la salida.
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub family: String,
    /// 400 normal, 700 negrita (sirve con letras variables).
    pub weight: f32,
    pub size: f32,
    /// Interlínea, en múltiplos del tamaño.
    pub line_spacing: f32,
    pub color: Color,
    pub align: TextAlign,
    /// Versalitas de verdad si la letra las tiene (`smcp`).
    pub small_caps: bool,
    /// El color de lo marcado con `[[…]]` en las reglas (si no, el normal).
    pub highlight: Option<Color>,
    /// El color de las palabras de habilidad (si no, el normal).
    pub ability: Option<Color>,
}

impl TextStyle {
    pub fn with_size(&self, size: f32) -> TextStyle {
        TextStyle {
            size,
            ..self.clone()
        }
    }
}

/// Lado de los símbolos en el texto, en múltiplos del tamaño de la letra.
pub const SYMBOL_SIDE: f32 = 0.80;
/// Separación entre dos símbolos seguidos.
pub const SYMBOL_GAP: f32 = 0.05;
/// Cuánto baja el símbolo por debajo de la línea base.
pub const SYMBOL_DROP: f32 = 0.09;

/// Símbolos seguidos que van juntos, con la puntuación que les sigue.
pub(crate) struct SymbolGroup {
    pub(crate) symbols: Vec<String>,
    pub(crate) side: f32,
    pub(crate) slot: f32,
    pub(crate) tail: Option<Box<TextBlock>>,
}

/// Un párrafo ya maquetado.
pub struct TextBlock {
    pub(crate) layout: Layout<Color>,
    pub(crate) groups: Vec<SymbolGroup>,
    pub width: f32,
    pub height: f32,
    /// Distancia del borde de arriba a la primera línea base.
    pub base: f32,
}

impl TextBlock {
    /// Hasta dónde llega el último renglón (px desde el borde izquierdo).
    pub fn last_line_width(&self) -> f32 {
        self.layout
            .lines()
            .last()
            .map_or(0.0, |l| l.metrics().offset + l.metrics().advance)
    }
}

/// Contexto de maquetación (se reutiliza entre bloques).
#[derive(Default)]
pub struct Typesetter {
    lcx: LayoutContext<Color>,
    /// Caracteres que la letra del pack no tiene y por qué se cambian
    /// (`"—"` → `"-"`). Lo pone cada render con lo que diga el pack.
    pub substitutions: Vec<(String, String)>,
    /// El idioma del texto: elige entre los respaldos de letras (la forma
    /// japonesa o china de un ideograma) y las formas locales de la letra.
    /// En español e inglés no se pone, para que salgan como siempre.
    pub locale: Option<parley::Language>,
}

impl Typesetter {
    pub fn create() -> Typesetter {
        Typesetter::default()
    }

    fn substituted<'t>(&self, t: &'t str) -> std::borrow::Cow<'t, str> {
        if self
            .substitutions
            .iter()
            .all(|(from, _)| !t.contains(from.as_str()))
        {
            return std::borrow::Cow::Borrowed(t);
        }
        let mut s = t.to_string();
        for (from, a) in &self.substitutions {
            s = s.replace(from.as_str(), a);
        }
        std::borrow::Cow::Owned(s)
    }

    /// Maqueta un párrafo con ancho máximo (`None` = una sola línea).
    pub fn typeset(
        &mut self,
        fonts: &mut Fonts,
        paragraph: &Paragraph,
        style: &TextStyle,
        width: Option<f32>,
    ) -> TextBlock {
        // Texto plano y dónde van los grupos de símbolos.
        let mut text = String::new();
        let mut italics: Vec<std::ops::Range<usize>> = Vec::new();
        let mut open_marks: [Option<usize>; 2] = [None, None];
        let mut spans: [Vec<std::ops::Range<usize>>; 2] = [Vec::new(), Vec::new()];
        let mut groups: Vec<(usize, Vec<String>, String)> = Vec::new();
        let mut i = 0;
        while i < paragraph.len() {
            match &paragraph[i] {
                Fragment::Text { text: t, italic } => {
                    let ini = text.len();
                    let t = self.substituted(t);
                    push_marked(&mut text, &t, &mut open_marks, &mut spans);
                    if *italic {
                        italics.push(ini..text.len());
                    }
                    i += 1;
                }
                Fragment::Symbol(_) => {
                    let mut symbols = Vec::new();
                    while let Some(Fragment::Symbol(s)) = paragraph.get(i) {
                        symbols.push(s.clone());
                        i += 1;
                    }
                    // La puntuación pegada («:», «,», «.») va dentro del grupo.
                    let mut tail = String::new();
                    if let Some(Fragment::Text { text: t, italic }) = paragraph.get(i) {
                        let n: usize = t
                            .chars()
                            .take_while(|c| matches!(c, ':' | ',' | '.' | ';' | ')'))
                            .map(char::len_utf8)
                            .sum();
                        if n > 0 {
                            tail = t[..n].to_string();
                            let rest = t[n..].to_string();
                            let italic = *italic;
                            let ini = text.len();
                            groups.push((ini, symbols, tail));
                            let rest = self.substituted(&rest);
                            push_marked(&mut text, &rest, &mut open_marks, &mut spans);
                            if italic {
                                italics.push(ini..text.len());
                            }
                            i += 1;
                            continue;
                        }
                    }
                    groups.push((text.len(), symbols, tail));
                }
            }
        }

        let side = style.size * SYMBOL_SIDE;
        let slot = style.size * SYMBOL_GAP;
        let mut facts = Vec::new();
        let mut boxes = Vec::new();
        for (id, (index, symbols, tail)) in groups.into_iter().enumerate() {
            let n = symbols.len() as f32;
            let tail = (!tail.is_empty())
                .then(|| Box::new(self.typeset(fonts, &plain(&tail), style, None)));
            let tail_width = tail.as_ref().map_or(0.0, |c| c.width + slot);
            let box_width = n * side + (n - 1.0) * slot + tail_width;
            boxes.push(InlineBox {
                id: id as u64,
                kind: InlineBoxKind::InFlow,
                index,
                width: box_width,
                height: side,
                baseline: Some(side - style.size * SYMBOL_DROP),
                vertical_align: VerticalAlign::BASELINE,
            });
            facts.push(SymbolGroup {
                symbols,
                side,
                slot,
                tail,
            });
        }

        let mut b = self.lcx.ranged_builder(&mut fonts.fcx, &text, 1.0, false);
        b.push_default(StyleProperty::FontFamily(FontFamily::named(&style.family)));
        b.push_default(StyleProperty::FontSize(style.size));
        b.push_default(StyleProperty::FontWeight(FontWeight::new(style.weight)));
        b.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(
            style.line_spacing,
        )));
        b.push_default(StyleProperty::Brush(style.color));
        if let Some(l) = &self.locale {
            b.push_default(StyleProperty::Locale(Some(*l)));
        }
        // Cifras de caja alta siempre («3/5», «{2}»): las elzevirianas bajan
        // de la línea y en una carta quedan mal.
        b.push_default(StyleProperty::FontFeatures(parley::FontFeatures::from(
            if style.small_caps {
                "\"lnum\" on, \"smcp\" on"
            } else {
                "\"lnum\" on"
            },
        )));
        for r in italics {
            if !r.is_empty() {
                b.push(StyleProperty::FontStyle(FontStyle::Italic), r);
            }
        }
        // Los tramos de color (si el pack trae colores; si no, normales).
        for (color, ranges) in [style.highlight, style.ability].into_iter().zip(spans) {
            if let Some(c) = color {
                for r in ranges.into_iter().filter(|r| !r.is_empty()) {
                    b.push(StyleProperty::Brush(c), r);
                }
            }
        }
        for c in boxes {
            b.push_inline_box(c);
        }
        let mut layout = b.build(&text);
        layout.break_all_lines(width);
        let align = match style.align {
            TextAlign::Start => Alignment::Start,
            TextAlign::Center => Alignment::Center,
            TextAlign::End => Alignment::End,
        };
        layout.align(align, AlignmentOptions::default());
        let base = layout
            .lines()
            .next()
            .map_or(style.size, |l| l.metrics().baseline);
        TextBlock {
            width: layout.width(),
            height: layout.height(),
            base,
            layout,
            groups: facts,
        }
    }
}

/// Una línea (título, tipo) ajustada a un ancho: primero se estrecha hasta
/// `estrechado_min` y, si no basta, baja el tamaño. Devuelve el bloque, el
/// factor de estrechado y si hubo que bajar el tamaño.
pub fn fitted_line(
    m: &mut Typesetter,
    fonts: &mut Fonts,
    paragraph: &Paragraph,
    style: &TextStyle,
    width: f32,
    min_squeeze: f32,
) -> (TextBlock, f32, bool) {
    fitted_line_with_base(m, fonts, paragraph, style, width, min_squeeze, 1.0)
}

/// Como `linea_ajustada`, pero la línea va siempre estrechada al menos
/// hasta `base` (1 = sin estrechar), quepa o no: el «estrechado mínimo» de la
/// colección, para un título más condensado. Si no cabe, se sigue
/// estrechando hasta `estrechado_min` y después baja el tamaño.
pub fn fitted_line_with_base(
    m: &mut Typesetter,
    fonts: &mut Fonts,
    paragraph: &Paragraph,
    style: &TextStyle,
    width: f32,
    min_squeeze: f32,
    base: f32,
) -> (TextBlock, f32, bool) {
    let base = base.clamp(min_squeeze.min(1.0), 1.0);
    let b = m.typeset(fonts, paragraph, style, None);
    if b.width <= 0.0 || b.width * base <= width {
        return (b, base, false);
    }
    let factor = width / b.width;
    if factor >= min_squeeze {
        return (b, factor, false);
    }
    // Ni estrechando al máximo cabe: se baja el tamaño lo justo.
    let size = style.size * factor / min_squeeze;
    let b = m.typeset(fonts, paragraph, &style.with_size(size), None);
    let factor = (width / b.width).min(base);
    (b, factor, true)
}

/// Reglas y sabor maquetados y apilados.
pub struct TextBox {
    /// Cada bloque con su posición vertical (borde de arriba).
    pub blocks: Vec<(TextBlock, f32)>,
    /// Dónde va la raya entre reglas y sabor, si hay sabor y reglas.
    pub divider: Option<f32>,
    pub height: f32,
    /// Tamaño final de la letra (px).
    pub size: f32,
}

/// Separaciones de la caja de reglas, en múltiplos del tamaño.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    pub paragraph: f32,
    /// Espacio total de la raya del sabor (repartido arriba y abajo).
    pub flavor: f32,
}

impl Default for Spacing {
    fn default() -> Self {
        Spacing {
            paragraph: 0.32,
            flavor: 0.75,
        }
    }
}

/// Maqueta reglas y sabor a un tamaño dado.
pub fn typeset_rules(
    m: &mut Typesetter,
    fonts: &mut Fonts,
    rules: &[Paragraph],
    flavor: &[Paragraph],
    style: &TextStyle,
    width: f32,
    sep: Spacing,
) -> TextBox {
    let mut blocks = Vec::new();
    let mut y = 0.0;
    for (i, p) in rules.iter().enumerate() {
        if i > 0 {
            y += sep.paragraph * style.size;
        }
        let b = m.typeset(fonts, p, style, Some(width));
        let height = b.height;
        blocks.push((b, y));
        y += height;
    }
    let mut divider = None;
    if !flavor.is_empty() {
        if !rules.is_empty() {
            divider = Some(y + sep.flavor * style.size / 2.0);
            y += sep.flavor * style.size;
        }
        for (i, p) in flavor.iter().enumerate() {
            if i > 0 {
                y += sep.paragraph * 0.4 * style.size;
            }
            let b = m.typeset(fonts, p, style, Some(width));
            let height = b.height;
            blocks.push((b, y));
            y += height;
        }
    }
    TextBox {
        blocks,
        divider,
        height: y,
        size: style.size,
    }
}

/// El resultado de ajustar las reglas.
pub struct FitResult {
    pub text_box: TextBox,
    /// Lo que sobra por abajo (px) si ni al mínimo cabe; 0 si cabe.
    pub excess: f32,
}

/// Baja la letra de 0,1 pt en 0,1 pt (`paso`, en px) desde `estilo.tam`
/// hasta `tam_min` hasta que la caja quepa en `alto_max`. Si al mínimo no
/// cabe, aprieta los párrafos y, si aun así no, devuelve lo que sobra.
#[allow(clippy::too_many_arguments)]
pub fn fit_rules(
    m: &mut Typesetter,
    fonts: &mut Fonts,
    rules: &[Paragraph],
    flavor: &[Paragraph],
    style: &TextStyle,
    width: f32,
    max_height: f32,
    min_size: f32,
    step: f32,
) -> FitResult {
    let sep = Spacing::default();
    let text_box = typeset_rules(m, fonts, rules, flavor, style, width, sep);
    if text_box.height <= max_height {
        return FitResult {
            text_box,
            excess: 0.0,
        };
    }
    // Búsqueda binaria sobre los pasos (el alto baja con el tamaño).
    let steps = ((style.size - min_size) / step).floor().max(0.0) as u32;
    let mut lo = 1u32; // primer paso que se prueba
    let mut hi = steps;
    let mut best: Option<TextBox> = None;
    while lo <= hi {
        let mid = (lo + hi) / 2;
        let size = style.size - mid as f32 * step;
        let c = typeset_rules(m, fonts, rules, flavor, &style.with_size(size), width, sep);
        if c.height <= max_height {
            best = Some(c);
            if mid == 0 {
                break;
            }
            hi = mid - 1;
        } else {
            lo = mid + 1;
        }
    }
    if let Some(text_box) = best {
        return FitResult {
            text_box,
            excess: 0.0,
        };
    }
    // Al mínimo: se aprietan los párrafos.
    let tight = Spacing {
        paragraph: 0.12,
        flavor: 0.45,
    };
    let text_box = typeset_rules(
        m,
        fonts,
        rules,
        flavor,
        &style.with_size(min_size),
        width,
        tight,
    );
    let excess = (text_box.height - max_height).max(0.0);
    FitResult { text_box, excess }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str, c: bool) -> Fragment {
        Fragment::Text {
            text: s.into(),
            italic: c,
        }
    }

    #[test]
    fn symbols_and_reminder() {
        let p = rules("{T}: Agrega {G}. (Puedes hacerlo.)");
        assert_eq!(
            p,
            vec![vec![
                Fragment::Symbol("T".into()),
                t(": Agrega ", false),
                Fragment::Symbol("G".into()),
                t(". ", false),
                t("(Puedes hacerlo.)", true),
            ]]
        );
    }

    #[test]
    fn ability_word_in_italics() {
        let p = rules("Imprimir — Cuando entre, roba una carta.\nElige uno —\n• Roba.");
        // Con sus marcas (las quita el maquetador, que la colorea si el pack
        // trae color de habilidad).
        assert_eq!(p[0][0], t("\u{E012}Imprimir\u{E013}", true));
        assert_eq!(p[0][1], t(" — Cuando entre, roba una carta.", false));
        // «Elige uno —» no es palabra de habilidad.
        assert_eq!(p[1], vec![t("Elige uno —", false)]);
        assert_eq!(p.len(), 3);
    }

    #[test]
    fn flavor_is_all_italic() {
        let s = flavor("«Te daré mi destrucción.»\n—Veldanava");
        assert_eq!(s.len(), 2);
        assert!(s
            .iter()
            .flatten()
            .all(|x| matches!(x, Fragment::Text { italic: true, .. })));
    }

    #[test]
    fn footer_with_icons_without_italics() {
        assert_eq!(
            with_symbols("RTS{ESTRELLA}ES (Isekai)"),
            vec![
                t("RTS", false),
                Fragment::Symbol("ESTRELLA".into()),
                t("ES (Isekai)", false)
            ]
        );
    }

    #[test]
    fn unclosed_braces_do_not_break() {
        assert_eq!(rules("Coste {2"), vec![vec![t("Coste {2", false)]]);
    }

    // ── Maquetación ──

    use crate::design::render::Engine;

    fn style(size: f32) -> TextStyle {
        TextStyle {
            family: "Spectral".into(),
            weight: 400.0,
            size,
            line_spacing: 1.06,
            color: [0, 0, 0, 255],
            align: TextAlign::Start,
            small_caps: false,
            highlight: None,
            ability: None,
        }
    }

    #[test]
    fn fitting_line_is_untouched() {
        let mut m = Engine::factory_default().unwrap();
        let (b, f, shrunk) = fitted_line(
            &mut m.m,
            &mut m.fonts,
            &plain("Ocaso"),
            &style(30.0),
            1000.0,
            0.6,
        );
        assert_eq!((f, shrunk), (1.0, false));
        assert!(b.width > 0.0 && b.width < 1000.0);
    }

    #[test]
    fn slightly_long_line_squeezes_without_shrinking() {
        let mut m = Engine::factory_default().unwrap();
        let p = plain("Crepúsculo de Veldora");
        let natural = m.m.typeset(&mut m.fonts, &p, &style(30.0), None).width;
        let (b, f, shrunk) =
            fitted_line(&mut m.m, &mut m.fonts, &p, &style(30.0), natural * 0.8, 0.6);
        assert!(!shrunk);
        assert!((f - 0.8).abs() < 1e-3, "{f}");
        assert!((b.width * f - natural * 0.8).abs() < 0.5);
    }

    #[test]
    fn very_long_line_shrinks_and_fits() {
        let mut m = Engine::factory_default().unwrap();
        let p = plain("Crepúsculo de Veldora, el dragón de la tormenta");
        let e = style(30.0);
        let natural = m.m.typeset(&mut m.fonts, &p, &e, None).width;
        let width = natural * 0.3;
        let (b, f, shrunk) = fitted_line(&mut m.m, &mut m.fonts, &p, &e, width, 0.6);
        assert!(shrunk);
        assert!(f <= 1.0);
        assert!(b.width * f <= width + 0.5, "{} > {width}", b.width * f);
        assert!(b.height < m.m.typeset(&mut m.fonts, &p, &e, None).height);
    }

    #[test]
    fn empty_title_fits_without_squeezing() {
        // Una carta sin nombre temático todavía: no se estrecha ni se avisa.
        let mut m = Engine::factory_default().unwrap();
        let (b, f, shrunk) =
            fitted_line(&mut m.m, &mut m.fonts, &plain(""), &style(30.0), 300.0, 0.6);
        assert_eq!((f, shrunk), (1.0, false));
        assert!(b.width.is_finite() && b.width < 300.0);
    }

    #[test]
    fn flavor_divider_only_between_rules_and_flavor() {
        let mut m = Engine::factory_default().unwrap();
        let e = style(24.0);
        let sep = Spacing::default();
        let r = rules("Vuela.");
        let s = flavor("«Hola.»");
        let both = typeset_rules(&mut m.m, &mut m.fonts, &r, &s, &e, 400.0, sep);
        let divider = both.divider.unwrap();
        // La raya cae entre el último bloque de reglas y el primero del sabor.
        let (b0, y0) = &both.blocks[0];
        assert!(divider > y0 + b0.height && divider < both.blocks[1].1);
        let flavor_only = typeset_rules(&mut m.m, &mut m.fonts, &[], &s, &e, 400.0, sep);
        assert!(flavor_only.divider.is_none());
        assert_eq!(flavor_only.blocks[0].1, 0.0, "sin hueco arriba");
        let rules_only = typeset_rules(&mut m.m, &mut m.fonts, &r, &[], &e, 400.0, sep);
        assert!(rules_only.divider.is_none());
        let nothing_laid = typeset_rules(&mut m.m, &mut m.fonts, &[], &[], &e, 400.0, sep);
        assert_eq!((nothing_laid.height, nothing_laid.blocks.len()), (0.0, 0));
    }

    #[test]
    fn paragraphs_stack_with_their_spacing() {
        let mut m = Engine::factory_default().unwrap();
        let e = style(20.0);
        let r = rules("Vuela.\nPrisa.\nVínculo vital.");
        let c = typeset_rules(
            &mut m.m,
            &mut m.fonts,
            &r,
            &[],
            &e,
            400.0,
            Spacing::default(),
        );
        assert_eq!(c.blocks.len(), 3);
        for w in c.blocks.windows(2) {
            let ((a, ya), (_, yb)) = (&w[0], &w[1]);
            assert!((yb - (ya + a.height + 0.32 * 20.0)).abs() < 1e-3);
        }
        let (u, yu) = c.blocks.last().unwrap();
        assert!((c.height - (yu + u.height)).abs() < 1e-3);
        assert_eq!(c.size, 20.0);
    }

    #[test]
    fn last_line_of_a_wrapped_paragraph_is_shorter_than_box() {
        let mut m = Engine::factory_default().unwrap();
        let p = &rules(&"Roba una carta. ".repeat(10))[0];
        let b = m.m.typeset(&mut m.fonts, p, &style(20.0), Some(300.0));
        assert!(b.height > 40.0, "ocupa varias líneas");
        let end = b.last_line_width();
        assert!(end > 0.0 && end <= 300.0 + 0.5, "{end}");
    }

    #[test]
    fn fitting_rules_shrinks_font_until_they_fit() {
        let mut m = Engine::factory_default().unwrap();
        let e = style(26.0);
        let r = rules(&"Siempre que una criatura entre, roba una carta. ".repeat(5));
        let s = flavor("«Saber es poder.»");
        let natural = typeset_rules(
            &mut m.m,
            &mut m.fonts,
            &r,
            &s,
            &e,
            400.0,
            Spacing::default(),
        )
        .height;
        // Cabe: igual.
        let a = fit_rules(
            &mut m.m,
            &mut m.fonts,
            &r,
            &s,
            &e,
            400.0,
            natural + 1.0,
            10.0,
            0.5,
        );
        assert_eq!((a.text_box.size, a.excess), (26.0, 0.0));
        // Apretado: baja, cabe y medio punto más ya no cabría.
        let max = natural * 0.75;
        let a = fit_rules(&mut m.m, &mut m.fonts, &r, &s, &e, 400.0, max, 10.0, 0.5);
        assert_eq!(a.excess, 0.0);
        assert!(a.text_box.height <= max && a.text_box.size < 26.0 && a.text_box.size >= 10.0);
        let bigger = typeset_rules(
            &mut m.m,
            &mut m.fonts,
            &r,
            &s,
            &e.with_size(a.text_box.size + 0.5),
            400.0,
            Spacing::default(),
        );
        assert!(bigger.height > max);
        // Imposible: al mínimo, apretado y diciendo cuánto sobra.
        let a = fit_rules(&mut m.m, &mut m.fonts, &r, &s, &e, 400.0, 10.0, 14.0, 0.5);
        assert_eq!(a.text_box.size, 14.0);
        assert!((a.excess - (a.text_box.height - 10.0)).abs() < 1e-3 && a.excess > 0.0);
        // Un mínimo por encima del tamaño no hace crecer el texto más de lo pedido.
        let a = fit_rules(
            &mut m.m,
            &mut m.fonts,
            &r,
            &s,
            &e,
            400.0,
            natural + 1.0,
            40.0,
            0.5,
        );
        assert_eq!(a.text_box.size, 26.0);
    }

    #[test]
    fn min_squeeze_applies_even_if_it_fits() {
        let mut m = Engine::factory_default().unwrap();
        let e = style(40.0);
        let p = plain("Corto");
        let (b, f, shrunk) =
            fitted_line_with_base(&mut m.m, &mut m.fonts, &p, &e, 10_000.0, 0.65, 0.9);
        assert_eq!(f, 0.9);
        assert!(!shrunk);
        // Sin base, como siempre: sin estrechar.
        let (_, f, _) = fitted_line(&mut m.m, &mut m.fonts, &p, &e, 10_000.0, 0.65);
        assert_eq!(f, 1.0);
        // Si con la base no cabe, se estrecha más, hasta el límite.
        let just_enough = b.width * 0.8;
        let (_, f, shrunk) =
            fitted_line_with_base(&mut m.m, &mut m.fonts, &p, &e, just_enough, 0.65, 0.9);
        assert!((f - 0.8).abs() < 1e-3, "{f}");
        assert!(!shrunk);
        // Una base más estrecha que el límite se queda en el límite.
        let (_, f, _) = fitted_line_with_base(&mut m.m, &mut m.fonts, &p, &e, 10_000.0, 0.65, 0.3);
        assert_eq!(f, 0.65);
    }
}
