//! **Rich text and layout.**
//!
//! - `rules` and `flavor` turn Scryfall text into paragraphs of fragments:
//!   normal text, italics (reminders in parentheses, ability
//!   words, flavor) and `{X}` symbols.
//! - `Typesetter` places them with `parley`. Symbols go as inline
//!   boxes; consecutive ones ("{2}{U}{U}:") form **a single box** with
//!   the punctuation attached, so that they are never split between two lines.
//! - `typeset_rules` stacks rules and flavor (with the divider in between) and
//!   `fit_rules` shrinks the font until it fits.
//! - `fitted_line` is for the title and the type line: it is first
//!   squeezed horizontally and only then the size is reduced (§3.7 of the plan).

use parley::{
    Alignment, AlignmentOptions, FontFamily, FontStyle, FontWeight, InlineBox, InlineBoxKind,
    Layout, LayoutContext, LineHeight, StyleProperty, VerticalAlign,
};

use super::fonts::Fonts;
use super::Color;

/// A fragment of a paragraph.
#[derive(Debug, Clone, PartialEq)]
pub enum Fragment {
    Text { text: String, italic: bool },
    Symbol(String),
}

pub type Paragraph = Vec<Fragment>;

/// Internal marks (Unicode private use) of the spans that go in
/// another color: what is marked by hand with `[[…]]` (highlight) and the ability
/// words at the start of a line. `typeset` removes them and paints them
/// in the pack's color (or the normal one if the pack does not bring colors).
const HIGHLIGHT: (char, char) = ('\u{E010}', '\u{E011}');
const ABILITY: (char, char) = ('\u{E012}', '\u{E013}');

/// Appends `t` to `text` removing the marks and noting their spans.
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

/// The paragraph with the text in uppercase (symbols, unchanged).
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

/// A line with symbols and parentheses in italics. `base` is the italics
/// outside the parentheses (flavor goes all in italics). `[[…]]` marks a
/// highlighted span.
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

/// The ability word at the start of a line ("Imprimir — …",
/// "Landfall — …"): short, without symbols or colon.
fn ability_word(text: &str) -> Option<usize> {
    let i = text.find(" — ")?;
    let before = &text[..i];
    let words = before.split_whitespace().count();
    (words > 0 && words <= 4 && !before.contains(['{', ':', '(', '.', ',', '•'])).then_some(i)
}

/// The rules text, one paragraph per line.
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

/// The flavor text: all in italics, one paragraph per line (Scryfall's "—Author"
/// attribution already comes on its own line).
pub fn flavor(text: &str) -> Vec<Paragraph> {
    text.split('\n')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| line(l, true))
        .collect()
}

/// A line with `{X}` symbols and nothing else (no italics): the footer, the
/// type line.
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

/// A paragraph of plain text, without italics or symbols.
pub fn plain(text: &str) -> Paragraph {
    vec![Fragment::Text {
        text: text.to_string(),
        italic: false,
    }]
}

/// Alignment of a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
}

/// How a block is written. Sizes in output pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub family: String,
    /// 400 normal, 700 bold (works with variable fonts).
    pub weight: f32,
    pub size: f32,
    /// Line spacing, in multiples of the size.
    pub line_spacing: f32,
    pub color: Color,
    pub align: TextAlign,
    /// Real small caps if the font has them (`smcp`).
    pub small_caps: bool,
    /// The color of what is marked with `[[…]]` in the rules (if not, the normal one).
    pub highlight: Option<Color>,
    /// The color of the ability words (if not, the normal one).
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

/// Side of the symbols in the text, in multiples of the font size.
pub const SYMBOL_SIDE: f32 = 0.80;
/// Separation between two consecutive symbols.
pub const SYMBOL_GAP: f32 = 0.05;
/// How far the symbol drops below the baseline.
pub const SYMBOL_DROP: f32 = 0.09;

/// Consecutive symbols that go together, with the punctuation that follows them.
pub(crate) struct SymbolGroup {
    pub(crate) symbols: Vec<String>,
    pub(crate) side: f32,
    pub(crate) slot: f32,
    pub(crate) tail: Option<Box<TextBlock>>,
}

/// An already laid out paragraph.
pub struct TextBlock {
    pub(crate) layout: Layout<Color>,
    pub(crate) groups: Vec<SymbolGroup>,
    pub width: f32,
    pub height: f32,
    /// Distance from the top edge to the first baseline.
    pub base: f32,
}

impl TextBlock {
    /// How far the last line reaches (px from the left edge).
    pub fn last_line_width(&self) -> f32 {
        self.layout
            .lines()
            .last()
            .map_or(0.0, |l| l.metrics().offset + l.metrics().advance)
    }
}

/// Layout context (reused between blocks).
#[derive(Default)]
pub struct Typesetter {
    lcx: LayoutContext<Color>,
    /// Characters the pack font does not have and what they are replaced with
    /// (`"—"` → `"-"`). Each render sets it with whatever the pack says.
    pub substitutions: Vec<(String, String)>,
    /// The language of the text: it chooses among the font fallbacks (the
    /// Japanese or Chinese form of an ideograph) and the local forms of the font.
    /// In Spanish and English it is not set, so that they come out as always.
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

    /// Lays out a paragraph with a maximum width (`None` = a single line).
    pub fn typeset(
        &mut self,
        fonts: &mut Fonts,
        paragraph: &Paragraph,
        style: &TextStyle,
        width: Option<f32>,
    ) -> TextBlock {
        // Plain text and where the symbol groups go.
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
                    // Attached punctuation (":", ",", ".") goes inside the group.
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
        // Always lining figures ("3/5", "{2}"): oldstyle ones drop
        // below the line and look bad on a card.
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
        // The color spans (if the pack brings colors; if not, normal ones).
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

/// A line (title, type) fitted to a width: first it is squeezed down to
/// `min_squeeze` and, if that is not enough, the size is reduced. Returns the block, the
/// squeeze factor and whether the size had to be reduced.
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

/// Like `fitted_line`, but the line is always squeezed at least
/// down to `base` (1 = no squeezing), whether it fits or not: the collection's "minimum
/// squeeze", for a more condensed title. If it does not fit, it keeps being
/// squeezed down to `min_squeeze` and then the size is reduced.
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
    // Not even squeezed to the maximum does it fit: the size is reduced just enough.
    let size = style.size * factor / min_squeeze;
    let b = m.typeset(fonts, paragraph, &style.with_size(size), None);
    let factor = (width / b.width).min(base);
    (b, factor, true)
}

/// Rules and flavor laid out and stacked.
pub struct TextBox {
    /// Each block with its vertical position (top edge).
    pub blocks: Vec<(TextBlock, f32)>,
    /// Where the divider between rules and flavor goes, if there are flavor and rules.
    pub divider: Option<f32>,
    pub height: f32,
    /// Final font size (px).
    pub size: f32,
}

/// Separations of the rules box, in multiples of the size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    pub paragraph: f32,
    /// Total space of the flavor divider (split above and below).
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

/// Lays out rules and flavor at a given size.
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

/// The result of fitting the rules.
pub struct FitResult {
    pub text_box: TextBox,
    /// What overflows at the bottom (px) if it does not fit even at the minimum; 0 if it fits.
    pub excess: f32,
}

/// Shrinks the font in 0.1 pt steps (`step`, in px) from `style.size`
/// down to `min_size` until the box fits in `max_height`. If it does not fit at the
/// minimum, it tightens the paragraphs and, if still not, returns what overflows.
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
    // Binary search over the steps (the height decreases with the size).
    let steps = ((style.size - min_size) / step).floor().max(0.0) as u32;
    let mut lo = 1u32; // first step that is tried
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
    // At the minimum: the paragraphs are tightened.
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
        // With its marks (the typesetter removes them, and colors it if the pack
        // brings an ability color).
        assert_eq!(p[0][0], t("\u{E012}Imprimir\u{E013}", true));
        assert_eq!(p[0][1], t(" — Cuando entre, roba una carta.", false));
        // "Elige uno —" is not an ability word.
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

    // ── Layout ──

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
        // A card without a themed name yet: neither squeezed nor warned.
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
        // The divider falls between the last rules block and the first flavor one.
        let (b0, y0) = &both.blocks[0];
        assert!(divider > y0 + b0.height && divider < both.blocks[1].1);
        let flavor_only = typeset_rules(&mut m.m, &mut m.fonts, &[], &s, &e, 400.0, sep);
        assert!(flavor_only.divider.is_none());
        assert_eq!(flavor_only.blocks[0].1, 0.0, "no gap at the top");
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
        assert!(b.height > 40.0, "takes up several lines");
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
        // It fits: unchanged.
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
        // Tight: it shrinks, fits and half a point more would no longer fit.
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
        // Impossible: at the minimum, tightened and saying how much overflows.
        let a = fit_rules(&mut m.m, &mut m.fonts, &r, &s, &e, 400.0, 10.0, 14.0, 0.5);
        assert_eq!(a.text_box.size, 14.0);
        assert!((a.excess - (a.text_box.height - 10.0)).abs() < 1e-3 && a.excess > 0.0);
        // A minimum above the size does not make the text grow more than asked.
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
        // Without a base, as always: no squeezing.
        let (_, f, _) = fitted_line(&mut m.m, &mut m.fonts, &p, &e, 10_000.0, 0.65);
        assert_eq!(f, 1.0);
        // If it does not fit with the base, it is squeezed more, up to the limit.
        let just_enough = b.width * 0.8;
        let (_, f, shrunk) =
            fitted_line_with_base(&mut m.m, &mut m.fonts, &p, &e, just_enough, 0.65, 0.9);
        assert!((f - 0.8).abs() < 1e-3, "{f}");
        assert!(!shrunk);
        // A base narrower than the limit stays at the limit.
        let (_, f, _) = fitted_line_with_base(&mut m.m, &mut m.fonts, &p, &e, 10_000.0, 0.65, 0.3);
        assert_eq!(f, 0.65);
    }
}
