//! **Card list reader.**
//!
//! It accepts what fabricard accepts: plain text (`Sol Ring`, `2x Sol Ring`), the MTG
//! Arena format (`4 Lightning Bolt (M10) 146`), the Moxfield (`*F*`, `*E*`, `*CMDR*`)
//! and Archidekt (`1x Sol Ring (cmm) 410 [Commander{top}] ^Tag^`) exports, and the usual
//! sections (Deck, Commander, Sideboard, Companion, Maybeboard, `SB:`).
//!
//! It guesses nothing: each line comes out with its type and, if it is not understood,
//! with the reason (`LineError`) to mark it on screen.

mod export_list;

pub use export_list::{export_list, section_of, sections_of, ListFormat};

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The deck section a card belongs to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Section {
    #[default]
    Main,
    Commander,
    Sideboard,
    Companion,
    Maybeboard,
    Tokens,
}

impl Section {
    /// What gets printed by default: everything except the maybeboard.
    pub fn included_by_default(self) -> bool {
        self != Section::Maybeboard
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LineKind {
    Card,
    Section,
    Comment,
    Empty,
    Invalid,
}

/// Why a line is not understood (the screen has a text for each one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LineError {
    /// `0 Sol Ring`.
    ZeroQuantity,
    /// `x3 Sol Ring`, `3xx Sol Ring`…
    BadQuantity,
    /// More than 999 copies.
    TooMany,
    /// There is only a quantity or marks, without a name.
    EmptyName,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ParsedLine {
    /// Line number, starting at 1.
    pub line_no: u32,
    pub raw: String,
    pub kind: LineKind,
    pub qty: u32,
    pub name: String,
    /// Set code in lowercase (`cmm`).
    pub set: Option<String>,
    pub collector: Option<String>,
    pub foil: bool,
    pub section: Section,
    /// `false` for the maybeboard and what is marked `{noDeck}` in Archidekt.
    pub included: bool,
    pub error: Option<LineError>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ParsedDecklist {
    pub lines: Vec<ParsedLine>,
    /// Sum of the quantities of the included cards.
    pub card_count: u32,
    pub invalid_count: u32,
}

const MAX_COPIES: u32 = 999;

static RE_QUANTITY: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^(\d+)\s*[xX]?\s+(\S.*)$").ok());
static RE_BAD_QUANTITY: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^(?:[xX]\d+|\d+[xX]{2,}|\d+[xX]?)(?:\s|$)").ok());
static RE_SET: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"^(?P<name>.*?)\s+\((?P<set>[A-Za-z0-9]{2,8})\)(?:\s+(?P<num>\S+))?$").ok()
});
static RE_MARKS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)\s*\*(?:F|E|CMDR|Foil|Etched)\*").ok());

fn header_section(text: &str) -> Option<Section> {
    let t = text.trim().trim_end_matches(':').trim().to_lowercase();
    // "Commander (1)", "Sideboard (15)": Moxfield and others add the count.
    let t = match t.find('(') {
        Some(i) if t.ends_with(')') => t[..i].trim().to_string(),
        _ => t,
    };
    match t.as_str() {
        "deck" | "main" | "mainboard" | "main deck" | "maindeck" | "creatures" | "lands"
        | "spells" | "about" => Some(Section::Main),
        "commander" | "commanders" => Some(Section::Commander),
        "sideboard" | "side" | "sb" => Some(Section::Sideboard),
        "companion" | "companions" => Some(Section::Companion),
        "maybeboard" | "maybe" | "considering" => Some(Section::Maybeboard),
        "tokens" | "token" => Some(Section::Tokens),
        _ => None,
    }
}

/// Normalizes the name: typographic quotes, repeated spaces.
fn clean_name(s: &str) -> String {
    let s = s.replace(['’', '‘', '`'], "'").replace(['“', '”'], "\"");
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Removes and returns the Archidekt categories (`[Commander{top}]`) and tags
/// (`^Have,#37d67a^`) at the end of the line.
fn strip_archidekt(s: &str) -> (String, Option<String>) {
    let mut rest = s.trim_end().to_string();
    // `^…^` at the end.
    if rest.ends_with('^') {
        if let Some(i) = rest[..rest.len() - 1].rfind('^') {
            rest = rest[..i].trim_end().to_string();
        }
    }
    let mut category = None;
    if rest.ends_with(']') {
        if let Some(i) = rest.rfind('[') {
            category = Some(rest[i + 1..rest.len() - 1].to_string());
            rest = rest[..i].trim_end().to_string();
        }
    }
    (rest, category)
}

fn text_line(line_no: u32, raw: &str, section: &mut Section, in_about: &mut bool) -> ParsedLine {
    let mut p = ParsedLine {
        line_no,
        raw: raw.to_string(),
        kind: LineKind::Empty,
        qty: 0,
        name: String::new(),
        set: None,
        collector: None,
        foil: false,
        section: *section,
        included: false,
        error: None,
    };
    let t = raw.trim();
    if t.is_empty() {
        *in_about = false;
        return p;
    }
    // Some sites put the header as a comment when copying the list as text
    // ("#SIDEBOARD", "// Sideboard (15)"): if what follows is a header, it counts as such;
    // if not, it is a comment.
    let comment = t.starts_with("//") || t.starts_with('#');
    let header = if comment {
        t.trim_start_matches(['/', '#']).trim()
    } else {
        t
    };
    if let Some(s) = header_section(header) {
        *section = s;
        *in_about = header.trim_end_matches(':').eq_ignore_ascii_case("about");
        p.kind = LineKind::Section;
        p.section = s;
        return p;
    }
    if comment {
        p.kind = LineKind::Comment;
        return p;
    }
    // MTG Arena: "About" / "Name My deck".
    if *in_about && t.len() > 5 && t[..5].eq_ignore_ascii_case("name ") {
        p.kind = LineKind::Comment;
        return p;
    }

    let mut body = t.to_string();
    let mut line_section = *section;
    if body.len() >= 3 && body[..3].eq_ignore_ascii_case("sb:") {
        line_section = Section::Sideboard;
        body = body[3..].trim_start().to_string();
    }
    p.section = line_section;

    let (without_archidekt, category) = strip_archidekt(&body);
    body = without_archidekt;
    let mut included_one = line_section.included_by_default();
    if let Some(c) = &category {
        let c = c.to_lowercase();
        if c.contains("{nodeck}") || c.starts_with("maybeboard") {
            included_one = false;
            if c.starts_with("maybeboard") {
                p.section = Section::Maybeboard;
            }
        } else if c.starts_with("commander") {
            p.section = Section::Commander;
        } else if c.starts_with("sideboard") {
            p.section = Section::Sideboard;
        }
    }

    if let Some(re) = RE_MARKS.as_ref() {
        if re.is_match(&body) {
            p.foil = true;
            body = re.replace_all(&body, "").trim().to_string();
        }
    }

    // Quantity.
    let (qty, rest) = match RE_QUANTITY.as_ref().and_then(|re| re.captures(&body)) {
        Some(c) => {
            let n: u64 = c[1].parse().unwrap_or(u64::MAX);
            (n, c[2].to_string())
        }
        None => {
            if RE_BAD_QUANTITY
                .as_ref()
                .is_some_and(|re| re.is_match(&body))
            {
                p.kind = LineKind::Invalid;
                p.error = Some(
                    if body.split_whitespace().count() <= 1
                        && body
                            .chars()
                            .all(|c| c.is_ascii_digit() || c == 'x' || c == 'X')
                    {
                        LineError::EmptyName
                    } else {
                        LineError::BadQuantity
                    },
                );
                return p;
            }
            (1, body.clone())
        }
    };
    if qty == 0 {
        p.kind = LineKind::Invalid;
        p.error = Some(LineError::ZeroQuantity);
        return p;
    }
    if qty > u64::from(MAX_COPIES) {
        p.kind = LineKind::Invalid;
        p.error = Some(LineError::TooMany);
        return p;
    }

    // Set and number.
    let (name, set, num) = match RE_SET.as_ref().and_then(|re| re.captures(&rest)) {
        Some(c) => (
            c["name"].to_string(),
            Some(c["set"].to_lowercase()),
            c.name("num").map(|m| m.as_str().to_string()),
        ),
        None => (rest.clone(), None, None),
    };
    let name = clean_name(&name);
    if name.is_empty() {
        p.kind = LineKind::Invalid;
        p.error = Some(LineError::EmptyName);
        return p;
    }

    p.kind = LineKind::Card;
    p.qty = qty as u32;
    p.name = name;
    p.set = set;
    p.collector = num;
    p.included = included_one;
    p
}

/// Reads a whole list.
pub fn parse(text: &str) -> ParsedDecklist {
    let mut section = Section::Main;
    let mut in_about = false;
    let lines: Vec<ParsedLine> = text
        .lines()
        .enumerate()
        .map(|(i, l)| text_line(i as u32 + 1, l, &mut section, &mut in_about))
        .collect();
    let card_count = lines
        .iter()
        .filter(|l| l.kind == LineKind::Card && l.included)
        .map(|l| l.qty)
        .sum();
    let invalid_count = lines.iter().filter(|l| l.kind == LineKind::Invalid).count() as u32;
    ParsedDecklist {
        lines,
        card_count,
        invalid_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (line, quantity, name, set, number)
    fn card(l: &str) -> (u32, String, Option<String>, Option<String>) {
        let p = parse(l);
        let x = &p.lines[0];
        assert_eq!(x.kind, LineKind::Card, "«{l}» → {x:?}");
        (x.qty, x.name.clone(), x.set.clone(), x.collector.clone())
    }

    fn s(v: &str) -> Option<String> {
        Some(v.to_string())
    }

    #[test]
    fn headers_written_as_comments() {
        for header in [
            "SIDEBOARD",
            "#SIDEBOARD",
            "# Sideboard:",
            "//Sideboard (15)",
            "// SIDEBOARD",
        ] {
            let p = parse(&format!("4 Island\n{header}\n2 Duress"));
            assert_eq!(p.lines[1].kind, LineKind::Section, "«{header}»");
            assert_eq!(p.lines[2].section, Section::Sideboard, "«{header}»");
            assert_eq!(p.lines[0].section, Section::Main);
        }
        let p = parse("#Commander\n1 Atraxa, Praetors' Voice\n# mi nota\n// mi mazo\n1 Sol Ring");
        assert_eq!(p.lines[1].section, Section::Commander);
        assert_eq!(p.lines[2].kind, LineKind::Comment);
        assert_eq!(p.lines[3].kind, LineKind::Comment);
        // Comments do not change section.
        assert_eq!(p.lines[4].section, Section::Commander);
    }

    #[test]
    fn about_after_hash() {
        let p = parse("# About\nName Mi mazo\n\nDeck\n1 Island");
        assert_eq!(p.lines[0].kind, LineKind::Section);
        assert_eq!(p.lines[1].kind, LineKind::Comment);
        assert_eq!(p.lines[4].kind, LineKind::Card);
    }

    #[test]
    fn fabricard_screen_formats() {
        assert_eq!(card("Sol Ring"), (1, "Sol Ring".into(), None, None));
        assert_eq!(card("2x Sol Ring"), (2, "Sol Ring".into(), None, None));
        assert_eq!(
            card("1 Sol Ring (CMM) 410"),
            (1, "Sol Ring".into(), s("cmm"), s("410"))
        );
        assert_eq!(card("Bird (teoc)"), (1, "Bird".into(), s("teoc"), None));
    }

    /// Expected (line, quantity, name, set, number).
    type Case<'a> = (&'a str, u32, &'a str, Option<&'a str>, Option<&'a str>);

    #[test]
    fn arena_moxfield_and_archidekt_formats() {
        let cases: &[Case] = &[
            (
                "4 Lightning Bolt (M10) 146",
                4,
                "Lightning Bolt",
                Some("m10"),
                Some("146"),
            ),
            (
                "1 Fire // Ice (MH2) 290 *F*",
                1,
                "Fire // Ice",
                Some("mh2"),
                Some("290"),
            ),
            (
                "1x Sol Ring (cmm) 410 [Commander{top}]",
                1,
                "Sol Ring",
                Some("cmm"),
                Some("410"),
            ),
            (
                "1x Sol Ring (cmm) 410 [Ramp] ^Have,#37d67a^",
                1,
                "Sol Ring",
                Some("cmm"),
                Some("410"),
            ),
            ("2X Counterspell", 2, "Counterspell", None, None),
            ("3 x Island", 3, "Island", None, None),
            (
                "10 Island (UNF) 236",
                10,
                "Island",
                Some("unf"),
                Some("236"),
            ),
            (
                "1 Delver of Secrets // Insectile Aberration (ISD) 51",
                1,
                "Delver of Secrets // Insectile Aberration",
                Some("isd"),
                Some("51"),
            ),
            (
                "1 Sol Ring (SLD) 2063★",
                1,
                "Sol Ring",
                Some("sld"),
                Some("2063★"),
            ),
            (
                "1 Llanowar Elves (PLST) DOM-168",
                1,
                "Llanowar Elves",
                Some("plst"),
                Some("DOM-168"),
            ),
            (
                "1 Atraxa, Praetors' Voice *CMDR*",
                1,
                "Atraxa, Praetors' Voice",
                None,
                None,
            ),
            ("1 Lim-Dûl's Vault", 1, "Lim-Dûl's Vault", None, None),
            ("1 Lim-Dûl’s Vault", 1, "Lim-Dûl's Vault", None, None),
            (
                "   2    Serra   Ascendant   ",
                2,
                "Serra Ascendant",
                None,
                None,
            ),
            ("1 The One Ring", 1, "The One Ring", None, None),
            (
                "1 Jace, the Mind Sculptor (A25) 62 *E*",
                1,
                "Jace, the Mind Sculptor",
                Some("a25"),
                Some("62"),
            ),
            (
                "1 Forest (THB) 254p",
                1,
                "Forest",
                Some("thb"),
                Some("254p"),
            ),
            (
                "1 Ancestral Recall (VMA) 1 *F*",
                1,
                "Ancestral Recall",
                Some("vma"),
                Some("1"),
            ),
            (
                "1 Kongming, \"Sleeping Dragon\"",
                1,
                "Kongming, \"Sleeping Dragon\"",
                None,
                None,
            ),
            (
                "1 Hymn to Tourach (FEM) 38a",
                1,
                "Hymn to Tourach",
                Some("fem"),
                Some("38a"),
            ),
            ("999 Relentless Rats", 999, "Relentless Rats", None, None),
            (
                "1 Who // What // When // Where // Why",
                1,
                "Who // What // When // Where // Why",
                None,
                None,
            ),
            (
                "1 Treasure (TCMM) 21",
                1,
                "Treasure",
                Some("tcmm"),
                Some("21"),
            ),
            ("1 Goblin (TFDN)", 1, "Goblin", Some("tfdn"), None),
            (
                "1 Sol Ring (cmm)  410",
                1,
                "Sol Ring",
                Some("cmm"),
                Some("410"),
            ),
            (
                "1 Phyrexian Arena (ONE) 104 *F*  ",
                1,
                "Phyrexian Arena",
                Some("one"),
                Some("104"),
            ),
        ];
        for (l, q, n, st, num) in cases {
            assert_eq!(
                card(l),
                (
                    *q,
                    n.to_string(),
                    st.map(String::from),
                    num.map(String::from)
                ),
                "«{l}»"
            );
        }
    }

    #[test]
    fn foil_mark_is_recorded() {
        let p = parse("1 Fire // Ice (MH2) 290 *F*");
        assert!(p.lines[0].foil);
        assert!(!parse("1 Sol Ring").lines[0].foil);
    }

    #[test]
    fn unreadable_lines() {
        let cases = [
            ("0 Sol Ring", LineError::ZeroQuantity),
            ("x3 Sol Ring", LineError::BadQuantity),
            ("3xx Sol Ring", LineError::BadQuantity),
            ("1000 Island", LineError::TooMany),
            ("4", LineError::EmptyName),
            ("4x", LineError::EmptyName),
        ];
        for (l, e) in cases {
            let p = parse(l);
            assert_eq!(p.lines[0].kind, LineKind::Invalid, "«{l}»");
            assert_eq!(p.lines[0].error, Some(e), "«{l}»");
        }
        assert_eq!(parse("0 Sol Ring\n1 Island").invalid_count, 1);
    }

    #[test]
    fn sections_comments_and_blanks() {
        let p = parse(
            "// mi mazo\nCommander\n1 Atraxa, Praetors' Voice\n\nDeck\n4 Island\nSideboard\n2 Duress\nMaybeboard\n1 Sol Ring\n# nota",
        );
        let k: Vec<LineKind> = p.lines.iter().map(|l| l.kind).collect();
        let (c, s, k_, e) = (
            LineKind::Comment,
            LineKind::Section,
            LineKind::Card,
            LineKind::Empty,
        );
        assert_eq!(k, vec![c, s, k_, e, s, k_, s, k_, s, k_, c]);
        assert_eq!(p.lines[2].section, Section::Commander);
        assert_eq!(p.lines[7].section, Section::Sideboard);
        assert!(p.lines[7].included);
        assert_eq!(p.lines[9].section, Section::Maybeboard);
        assert!(!p.lines[9].included);
        assert_eq!(p.card_count, 1 + 4 + 2);
    }

    #[test]
    fn headers_with_count_and_colon() {
        let p = parse("Commander (1)\n1 Atraxa\nSideboard:\n1 Duress");
        assert_eq!(p.lines[0].kind, LineKind::Section);
        assert_eq!(p.lines[1].section, Section::Commander);
        assert_eq!(p.lines[3].section, Section::Sideboard);
    }

    #[test]
    fn old_arena_sb_prefix() {
        let p = parse("SB: 2 Duress\n4 Island");
        assert_eq!(p.lines[0].section, Section::Sideboard);
        assert_eq!(p.lines[0].qty, 2);
        assert_eq!(p.lines[1].section, Section::Main);
    }

    #[test]
    fn arena_about_is_not_a_card() {
        let p = parse("About\nName Mono Red\n\nDeck\n20 Mountain");
        assert_eq!(p.lines[1].kind, LineKind::Comment);
        assert_eq!(p.card_count, 20);
    }

    #[test]
    fn archidekt_maybeboard_and_nodeck_are_excluded() {
        let p = parse("1x Sol Ring (cmm) 410 [Maybeboard{noDeck}{noPrice}]\n1x Island [Land{noDeck}]\n1x Atraxa [Commander{top}]");
        assert!(!p.lines[0].included);
        assert_eq!(p.lines[0].section, Section::Maybeboard);
        assert!(!p.lines[1].included);
        assert_eq!(p.lines[2].section, Section::Commander);
        assert_eq!(p.card_count, 1);
    }

    #[test]
    fn line_numbers_start_at_one_and_keep_text() {
        let p = parse("Sol Ring\r\n\r\n2 Island");
        assert_eq!(p.lines[0].line_no, 1);
        assert_eq!(p.lines[2].line_no, 3);
        assert_eq!(p.lines[2].raw, "2 Island");
    }
}
