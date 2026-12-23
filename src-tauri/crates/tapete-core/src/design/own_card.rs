//! **A card written by hand**: one that nobody has yet (leaked, not released, invented). The person
//! says which card it is ([`OwnSheet`]: name, cost, type, text, power and toughness…) and from that
//! comes the same snapshot Scryfall would give (`CardData`), with what follows from it already
//! worked out: mana value, colors, color identity, keywords and layout. That way statistics, design
//! engine and game table read it like any other card.
//!
//! It also reads the text of a card, as a spoiler or the OCR gives it ([`parse`], [`from_lines`]).
//! What is not understood is left in the rules text, never thrown away.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::draft::translated_type_line;
use super::language_types::english_type_line;
use super::model::{ByLang, CardData, CardDesign, DesignLang, FaceData, FaceDesign, FaceTexts};
use super::structure::clean;

/// How many faces the card has and how they are related.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OwnLayout {
    #[default]
    Normal,
    /// Two printed sides: the second one is reached by transforming.
    Transform,
    /// Two printed sides: either can be played.
    ModalDfc,
    Adventure,
    Split,
}

impl OwnLayout {
    fn code(self) -> &'static str {
        match self {
            OwnLayout::Normal => "normal",
            OwnLayout::Transform => "transform",
            OwnLayout::ModalDfc => "modal_dfc",
            OwnLayout::Adventure => "adventure",
            OwnLayout::Split => "split",
        }
    }

    fn of(code: &str) -> Self {
        match code {
            "transform" => OwnLayout::Transform,
            "modal_dfc" => OwnLayout::ModalDfc,
            "adventure" => OwnLayout::Adventure,
            "split" => OwnLayout::Split,
            _ => OwnLayout::Normal,
        }
    }

    pub fn faces(self) -> usize {
        if self == OwnLayout::Normal {
            1
        } else {
            2
        }
    }
}

/// One face, as it is written: everything is text and everything may be empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct OwnFace {
    pub name: String,
    /// With or without braces: `{1}{G}{W}{U}` or `1GWU`.
    pub mana_cost: String,
    /// In English or in any design language (`english_type_line`).
    pub type_line: String,
    pub rules: String,
    pub power: String,
    pub toughness: String,
    pub loyalty: String,
    pub defense: String,
    /// Only counts without a mana cost (a token, the back of a transforming card).
    pub colors: Vec<String>,
}

/// The card as the person writes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct OwnSheet {
    pub layout: OwnLayout,
    /// Scryfall's code; empty, common.
    pub rarity: String,
    pub faces: Vec<OwnFace>,
}

const COLORS: [&str; 5] = ["W", "U", "B", "R", "G"];
const RARITIES: [&str; 5] = ["common", "uncommon", "rare", "mythic", "special"];

// ── Mana cost ──────────────────────────────────────────────────────────────

/// A cost with its braces: `1GWU`, `{1}{g}{w}{u}`, `2 W/U W/U` and `XX(2/R)` all come out as the
/// cards write them. `None` if something in it is not a mana symbol.
pub fn normalize_cost(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            continue;
        }
        let symbol = if let Some(close) = match c {
            '{' => Some('}'),
            '(' => Some(')'),
            '[' => Some(']'),
            _ => None,
        } {
            let mut s = String::new();
            loop {
                match chars.next()? {
                    x if x == close => break,
                    x => s.push(x),
                }
            }
            s
        } else {
            // A loose symbol: a whole number or a letter, and what is joined to it with a slash.
            let mut s = String::from(c);
            if c.is_ascii_digit() {
                while let Some(d) = chars.next_if(char::is_ascii_digit) {
                    s.push(d);
                }
            }
            while chars.next_if_eq(&'/').is_some() {
                s.push('/');
                s.push(chars.next()?);
            }
            s
        };
        let symbol = symbol.trim().to_uppercase();
        if !is_mana(&symbol) {
            return None;
        }
        out.push('{');
        out.push_str(&in_printed_order(&symbol));
        out.push('}');
    }
    Some(out)
}

/// The hybrid symbols, with their two colors as the cards print them (the shortest way around the
/// color wheel): there is no other drawing, so `U/G` would come out as an empty circle.
const HYBRIDS: [&str; 10] = [
    "W/U", "W/B", "U/B", "U/R", "B/R", "B/G", "R/G", "R/W", "G/W", "G/U",
];

/// A mana symbol as it is printed: the hybrids in their order, the generic or colorless half first
/// and the Phyrexian mark last.
fn in_printed_order(symbol: &str) -> String {
    let mut parts: Vec<&str> = symbol.split('/').collect();
    parts.sort_by_key(|p| match *p {
        "P" => 2,
        p if COLORS.contains(&p) => 1,
        _ => 0,
    });
    if let Some(i) = parts.iter().position(|p| COLORS.contains(p)) {
        if let Some([a, b]) = parts.get(i..i + 2) {
            let turned = format!("{b}/{a}");
            if HYBRIDS.contains(&turned.as_str()) {
                parts.swap(i, i + 1);
            }
        }
    }
    parts.join("/")
}

/// A rules text with its symbols as the cards write them: `{u/g}` is `{G/U}` and `{t}`, `{T}`.
fn with_printed_symbols(text: &str) -> String {
    let Some(r) = SYMBOL.as_ref() else {
        return text.to_string();
    };
    r.replace_all(text, |c: &regex::Captures| {
        let symbol = c[1].trim().to_uppercase();
        if is_mana(&symbol) {
            format!("{{{}}}", in_printed_order(&symbol))
        } else if matches!(symbol.as_str(), "T" | "Q" | "E") {
            format!("{{{symbol}}}")
        } else {
            c[0].to_string()
        }
    })
    .into_owned()
}

fn is_mana(symbol: &str) -> bool {
    !symbol.is_empty()
        && symbol.split('/').all(|p| {
            matches!(
                p,
                "W" | "U" | "B" | "R" | "G" | "C" | "S" | "P" | "X" | "Y" | "Z"
            ) || (p.len() <= 3 && !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        })
}

static SYMBOL: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\{([^{}]+)\}").ok());

fn symbols(text: &str) -> Vec<&str> {
    SYMBOL
        .as_ref()
        .into_iter()
        .flat_map(|r| r.captures_iter(text))
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect()
}

/// The mana value of a cost with its braces.
fn mana_value(cost: &str) -> f64 {
    symbols(cost)
        .into_iter()
        .map(|s| {
            s.split('/')
                .map(|p| match p {
                    "X" | "Y" | "Z" => 0.0,
                    n => n.parse::<f64>().unwrap_or(1.0),
                })
                .fold(0.0, f64::max)
        })
        .sum()
}

/// The colors of the mana symbols of a text, in WUBRG order.
fn colors_in(text: &str) -> Vec<String> {
    let found = symbols(text);
    COLORS
        .iter()
        .filter(|c| found.iter().any(|s| s.split('/').any(|p| p == **c)))
        .map(|c| c.to_string())
        .collect()
}

fn union(lists: impl IntoIterator<Item = Vec<String>>) -> Vec<String> {
    let all: Vec<String> = lists.into_iter().flatten().collect();
    COLORS
        .iter()
        .filter(|c| all.iter().any(|x| x == *c))
        .map(|c| c.to_string())
        .collect()
}

// ── What follows from the text ─────────────────────────────────────────────

const BASIC_TYPES: [(&str, &str); 5] = [
    ("Plains", "W"),
    ("Island", "U"),
    ("Swamp", "B"),
    ("Mountain", "R"),
    ("Forest", "G"),
];

/// The colors of the basic land types of a type line.
fn basic_land_colors(type_line: &str) -> Vec<String> {
    BASIC_TYPES
        .iter()
        .filter(|(t, _)| type_line.split_whitespace().any(|w| w == *t))
        .map(|(_, c)| c.to_string())
        .collect()
}

/// Without the reminder text in brackets.
fn without_reminder(text: &str) -> String {
    let mut depth = 0u32;
    text.chars()
        .filter(|c| match c {
            '(' => {
                depth += 1;
                false
            }
            ')' => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => depth == 0,
        })
        .collect()
}

static ADDS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)\badds? ([^.\n]*)").ok());

/// The mana a card produces, as in Scryfall's `produced_mana`: from «Add …» in its English text and
/// from its basic land types.
pub fn produced_mana(d: &CardData) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for f in &d.faces {
        found.extend(basic_land_colors(&f.type_line.en));
        let text = without_reminder(&f.rules.en);
        for c in ADDS
            .as_ref()
            .into_iter()
            .flat_map(|r| r.captures_iter(&text))
        {
            let Some(what) = c.get(1).map(|m| m.as_str()) else {
                continue;
            };
            let lower = what.to_lowercase();
            if lower.contains("mana") && (lower.contains("any color") || lower.contains("any one"))
            {
                found.extend(COLORS.iter().map(|c| c.to_string()));
            }
            found.extend(
                symbols(what)
                    .iter()
                    .flat_map(|s| s.split('/'))
                    .map(String::from),
            );
        }
    }
    ["W", "U", "B", "R", "G", "C"]
        .iter()
        .filter(|c| found.iter().any(|x| x == *c))
        .map(|c| c.to_string())
        .collect()
}

/// Keyword abilities that open a line of their own («Flying, vigilance», «Ward {2}»).
const KEYWORDS: &[&str] = &[
    "Affinity",
    "Afflict",
    "Annihilator",
    "Bargain",
    "Bestow",
    "Blitz",
    "Bushido",
    "Buyback",
    "Cascade",
    "Casualty",
    "Changeling",
    "Cleave",
    "Companion",
    "Convoke",
    "Crew",
    "Cumulative upkeep",
    "Cycling",
    "Dash",
    "Deathtouch",
    "Defender",
    "Delve",
    "Demonstrate",
    "Devoid",
    "Devour",
    "Disguise",
    "Disturb",
    "Double strike",
    "Dredge",
    "Echo",
    "Embalm",
    "Emerge",
    "Enchant",
    "Encore",
    "Enlist",
    "Equip",
    "Escape",
    "Eternalize",
    "Evoke",
    "Evolve",
    "Exalted",
    "Exploit",
    "Extort",
    "Fabricate",
    "Fading",
    "Fear",
    "First strike",
    "Flanking",
    "Flash",
    "Flashback",
    "Flying",
    "Foretell",
    "Freerunning",
    "Haste",
    "Hexproof",
    "Horsemanship",
    "Improvise",
    "Indestructible",
    "Infect",
    "Intimidate",
    "Jump-start",
    "Kicker",
    "Landcycling",
    "Lifelink",
    "Living weapon",
    "Madness",
    "Melee",
    "Menace",
    "Mentor",
    "Modular",
    "Morph",
    "Multikicker",
    "Mutate",
    "Myriad",
    "Ninjutsu",
    "Offspring",
    "Outlast",
    "Overload",
    "Partner",
    "Persist",
    "Phasing",
    "Plot",
    "Protection",
    "Prototype",
    "Prowess",
    "Rampage",
    "Reach",
    "Reconfigure",
    "Riot",
    "Saddle",
    "Shadow",
    "Shroud",
    "Skulk",
    "Storm",
    "Sunburst",
    "Suspend",
    "Toxic",
    "Training",
    "Trample",
    "Undying",
    "Unearth",
    "Vanishing",
    "Vigilance",
    "Ward",
    "Wither",
];

/// Keyword actions, wherever they are in the text.
const ACTIONS: &[&str] = &[
    "Amass",
    "Connive",
    "Discover",
    "Explore",
    "Fateseal",
    "Goad",
    "Investigate",
    "Manifest",
    "Mill",
    "Populate",
    "Proliferate",
    "Scry",
    "Support",
    "Surveil",
];

fn starts_with_word(text: &str, word: &str) -> bool {
    text.get(..word.len())
        .is_some_and(|s| s.eq_ignore_ascii_case(word))
        && !text[word.len()..]
            .chars()
            .next()
            .is_some_and(char::is_alphanumeric)
}

/// The keywords of an English rules text: those of the lines that are only keywords and the keyword
/// actions. «Creatures you control have flying» gives none.
fn keywords_of(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |k: &str| {
        if !out.iter().any(|x| x == k) {
            out.push(k.to_string());
        }
    };
    let text = without_reminder(text);
    for line in text.lines() {
        let line = line.trim().trim_end_matches('.');
        let of = |part: &str| KEYWORDS.iter().find(|k| starts_with_word(part, k)).copied();
        let parts: Vec<&str> = line.split([',', ';']).map(str::trim).collect();
        // A keyword with its cost or number is short; a sentence that starts with one is not.
        let found: Option<Vec<&str>> = parts
            .iter()
            .map(|p| of(p).filter(|_| p.split_whitespace().count() <= 6))
            .collect();
        for k in found.unwrap_or_default() {
            add(k);
        }
    }
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    for k in ACTIONS {
        if words.iter().any(|w| {
            w.eq_ignore_ascii_case(k)
                || w.strip_suffix('s')
                    .is_some_and(|w| w.eq_ignore_ascii_case(k))
        }) {
            add(k);
        }
    }
    out.sort();
    out
}

// ── From the sheet to the card and back ────────────────────────────────────

fn some(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The snapshot of a card written by hand. Its text is the same in every language until another is
/// written in its design; the type line is translated with the offline tables.
pub fn build(sheet: &OwnSheet, now: i64) -> CardData {
    let empty = OwnFace::default();
    let faces: Vec<FaceData> = (0..sheet.layout.faces())
        .map(|i| face_data(sheet.faces.get(i).unwrap_or(&empty)))
        .collect();
    let front = &faces[0];
    let has = |t: &str| front.type_line.en.split_whitespace().any(|w| w == t);
    let layout = match sheet.layout {
        OwnLayout::Normal if has("Token") => "token",
        OwnLayout::Normal if has("Emblem") => "emblem",
        OwnLayout::Normal if has("Saga") => "saga",
        OwnLayout::Normal if has("Class") => "class",
        OwnLayout::Normal if has("Case") => "case",
        l => l.code(),
    };
    let one_side = matches!(sheet.layout, OwnLayout::Split);
    let cmc = faces
        .iter()
        .take(if one_side { 2 } else { 1 })
        .map(|f| mana_value(&f.mana_cost))
        .sum();
    let rules = faces
        .iter()
        .map(|f| f.rules.en.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    CardData {
        layout: layout.into(),
        keywords: keywords_of(&rules),
        rarity: RARITIES
            .iter()
            .find(|r| **r == sheet.rarity)
            .unwrap_or(&"common")
            .to_string(),
        colors: if one_side {
            union(faces.iter().map(|f| f.colors.clone()))
        } else {
            front.colors.clone()
        },
        color_identity: union(faces.iter().flat_map(|f| {
            [
                f.colors.clone(),
                colors_in(&f.mana_cost),
                colors_in(&without_reminder(&f.rules.en)),
                basic_land_colors(&f.type_line.en),
            ]
        })),
        cmc,
        faces,
        fetched_at: now,
        ..CardData::default()
    }
}

fn face_data(f: &OwnFace) -> FaceData {
    let written = one_line(&f.type_line);
    let en = english_type_line(&written).unwrap_or_else(|| written.clone());
    let es = translated_type_line(&en, DesignLang::Es).unwrap_or_else(|| en.clone());
    let rules = with_printed_symbols(&clean(f.rules.trim()));
    let mana_cost = normalize_cost(&f.mana_cost).unwrap_or_default();
    let from_cost = colors_in(&mana_cost);
    let colors = if without_reminder(&rules)
        .lines()
        .any(|l| l.trim().eq_ignore_ascii_case("devoid"))
    {
        Vec::new()
    } else if mana_cost.is_empty() {
        union([f.colors.clone()])
    } else {
        from_cost
    };
    FaceData {
        name: one_line(&f.name),
        mana_cost,
        type_line: ByLang {
            es,
            en,
            others: Default::default(),
        },
        rules: ByLang {
            es: rules.clone(),
            en: rules,
            others: Default::default(),
        },
        colors,
        power: some(&f.power),
        toughness: some(&f.toughness),
        loyalty: some(&f.loyalty),
        defense: some(&f.defense),
        ..FaceData::default()
    }
}

/// The sheet of a card written by hand, to go on writing it.
pub fn sheet_of(d: &CardData) -> OwnSheet {
    let o = |s: &Option<String>| s.clone().unwrap_or_default();
    OwnSheet {
        layout: OwnLayout::of(&d.layout),
        rarity: d.rarity.clone(),
        faces: d
            .faces
            .iter()
            .map(|f| OwnFace {
                name: f.name.clone(),
                mana_cost: f.mana_cost.clone(),
                type_line: f.type_line.en.clone(),
                rules: f.rules.en.clone(),
                power: o(&f.power),
                toughness: o(&f.toughness),
                loyalty: o(&f.loyalty),
                defense: o(&f.defense),
                colors: f.colors.clone(),
            })
            .collect(),
    }
}

/// A sheet with only the name.
pub fn only_name(name: &str) -> OwnSheet {
    OwnSheet {
        faces: vec![OwnFace {
            name: name.into(),
            ..OwnFace::default()
        }],
        ..OwnSheet::default()
    }
}

/// Whether nothing but its name has been written yet: which kind of card it is is not known.
pub fn is_blank(d: &CardData) -> bool {
    d.faces.iter().all(|f| f.type_line.en.is_empty())
}

/// Puts the texts of `lang` in a card written by hand: its own text (there is no printing to look
/// for) and the type line from the offline tables.
pub fn add_language(d: &mut CardData, lang: DesignLang) {
    if matches!(lang, DesignLang::Es | DesignLang::En) {
        return;
    }
    for f in &mut d.faces {
        if !f.rules.has(lang) {
            f.rules.others.insert(lang, f.rules.en.clone());
        }
        if !f.type_line.has(lang) {
            let t = translated_type_line(&f.type_line.en, lang)
                .unwrap_or_else(|| f.type_line.en.clone());
            f.type_line.others.insert(lang, t);
        }
    }
}

/// Changes the card a design is of (its sheet was rewritten, or it came out and has its official
/// data) without losing the design: art, frame, settings and every text written in it. Only the
/// names nobody had changed follow the new ones.
pub fn replace_data(design: &mut CardDesign, data: CardData) {
    let old = std::mem::replace(&mut design.card, data);
    let new = &design.card;
    design
        .faces
        .resize_with(new.faces.len().max(1), FaceDesign::default);
    for (i, f) in design.faces.iter_mut().enumerate() {
        let Some(now) = new.faces.get(i) else {
            continue;
        };
        let before = old.faces.get(i);
        for lang in DesignLang::ALL {
            if !f.texts.has(lang) {
                continue;
            }
            let texts: &mut FaceTexts = f.texts.get_mut(lang);
            let untouched = texts.name.trim().is_empty()
                || before.is_some_and(|b| {
                    texts.name == b.name || b.printed_name(lang) == Some(texts.name.as_str())
                });
            if untouched {
                texts.name = now.printed_name(lang).unwrap_or(&now.name).to_string();
            }
        }
    }
}

// ── Reading a card's text ──────────────────────────────────────────────────

static PT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"^[\[(]?\s*([0-9Xx*+.\-]{1,4})\s*/\s*([0-9Xx*+.\-]{1,4})\s*[\])]?$").ok()
});
static TYPE_WITH_PT: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^(.*\D)\s+([0-9X*]{1,3})\s*/\s*([0-9X*]{1,3})$").ok());
static LABEL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(name|mana cost|cost|type|types|card type|text|rules text|oracle text|p/t|pt|power/toughness|loyalty|defense|rarity|nombre|coste(?: de man[aá])?|tipo|texto|f/r|lealtad|defensa|rareza)\s*:\s*(.*)$",
    )
    .ok()
});
static TAP: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(^|\n|, )T(:|,)").ok());

fn pt_of(line: &str) -> Option<(String, String)> {
    let c = PT.as_ref()?.captures(line.trim())?;
    let part = |i| Some(c.get(i)?.as_str().to_uppercase());
    Some((part(1)?, part(2)?))
}

fn rarity_of(line: &str) -> Option<&'static str> {
    match line
        .trim_matches(|c: char| !c.is_alphabetic())
        .to_lowercase()
        .as_str()
    {
        "common" | "común" | "comun" => Some("common"),
        "uncommon" | "infrecuente" => Some("uncommon"),
        "rare" | "rara" => Some("rare"),
        "mythic" | "mythic rare" | "mítica" | "rara mítica" => Some("mythic"),
        _ => None,
    }
}

/// The name and the cost of a line that may have both («Captain Hanno 1GWU»). Without braces, the
/// last word is a cost only if it could not be part of the name: in capitals, and not a lone `X`.
fn name_and_cost(line: &str) -> (String, Option<String>) {
    if let Some(i) = line.find('{') {
        if let Some(cost) = normalize_cost(&line[i..]) {
            return (one_line(&line[..i]), Some(cost));
        }
    }
    if let Some((name, last)) = line.trim().rsplit_once(char::is_whitespace) {
        let looks = last != "X"
            && last.chars().any(|c| "WUBRGCX".contains(c))
            && !last.chars().any(char::is_lowercase);
        if let Some(cost) = normalize_cost(last).filter(|_| looks) {
            return (one_line(name), Some(cost));
        }
    }
    (one_line(line), None)
}

/// A line that is nothing but a cost. A number alone is one too: `3`.
fn only_cost(line: &str) -> Option<String> {
    let capital = !line.chars().any(char::is_lowercase) || line.contains('{');
    normalize_cost(line).filter(|c| capital && !c.is_empty())
}

/// A type line, with what some spoilers put after it.
struct TypeLine {
    line: String,
    pt: Option<(String, String)>,
    rarity: Option<&'static str>,
}

fn type_of(line: &str) -> Option<TypeLine> {
    // «Creature — Merfolk (Rare)»
    let (bare, rarity) = match line.rsplit_once(['(', '[']) {
        Some((a, b)) if rarity_of(b).is_some() => (a.trim(), rarity_of(b)),
        _ => (line.trim(), None),
    };
    let whole = english_type_line(bare)?;
    // «Creature — Merfolk 3/3»: the figures are not a subtype.
    let figures = TYPE_WITH_PT.as_ref().and_then(|r| {
        let c = r.captures(bare)?;
        let part = |i| c.get(i).map(|m| m.as_str().to_string());
        Some((english_type_line(&part(1)?)?, (part(2)?, part(3)?)))
    });
    let (line, pt) = match figures {
        Some((t, x)) => (t, Some(x)),
        None => (whole, None),
    };
    Some(TypeLine { line, pt, rarity })
}

fn parse_face(text: &str) -> (OwnFace, Option<&'static str>) {
    let mut f = OwnFace::default();
    let mut rarity = None;
    let mut rules: Vec<String> = Vec::new();
    let set_pt = |f: &mut OwnFace, (p, t): (String, String)| {
        f.power = p;
        f.toughness = t;
    };
    for raw in text.lines() {
        let mut line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let label = LABEL.as_ref().and_then(|r| r.captures(line));
        let label = label.and_then(|c| {
            Some((
                c.get(1)?.as_str().to_lowercase(),
                c.get(2).map_or("", |m| m.as_str()).trim(),
            ))
        });
        if let Some((k, value)) = label {
            line = value;
            let known = match k.as_str() {
                "name" | "nombre" => {
                    let (name, cost) = name_and_cost(value);
                    f.name = name;
                    f.mana_cost = cost.unwrap_or(f.mana_cost);
                    true
                }
                "mana cost" | "cost" => {
                    f.mana_cost = normalize_cost(value).unwrap_or(f.mana_cost);
                    true
                }
                k if k.starts_with("coste") => {
                    f.mana_cost = normalize_cost(value).unwrap_or(f.mana_cost);
                    true
                }
                "loyalty" | "lealtad" => {
                    f.loyalty = value.into();
                    true
                }
                "defense" | "defensa" => {
                    f.defense = value.into();
                    true
                }
                "rarity" | "rareza" => {
                    rarity = rarity_of(value).or(rarity);
                    true
                }
                _ => false,
            };
            if known || line.is_empty() {
                continue;
            }
        }
        if let Some(r) = rarity_of(line) {
            rarity = Some(r);
            continue;
        }
        if let Some(x) = pt_of(line) {
            set_pt(&mut f, x);
            continue;
        }
        if f.type_line.is_empty() {
            if let Some(t) = type_of(line) {
                f.type_line = t.line;
                rarity = t.rarity.or(rarity);
                if let Some(x) = t.pt {
                    set_pt(&mut f, x);
                }
                continue;
            }
            // Before the type line: the name and the cost, together or apart.
            if f.mana_cost.is_empty() {
                if let Some(cost) = only_cost(line) {
                    f.mana_cost = cost;
                    continue;
                }
            }
            if f.name.is_empty() {
                let (name, cost) = name_and_cost(line);
                f.name = name;
                if let Some(cost) = cost {
                    f.mana_cost = cost;
                }
                continue;
            }
        }
        rules.push(line.to_string());
    }
    // The loyalty of a planeswalker or the defense of a battle, alone on the last line.
    let last_number = rules
        .last()
        .filter(|l| l.len() <= 2 && l.chars().all(|c| c.is_ascii_digit() || c == 'X'))
        .cloned();
    if let Some(n) = last_number {
        let slot = if f.type_line.contains("Planeswalker") {
            Some(&mut f.loyalty)
        } else if f.type_line.contains("Battle") {
            Some(&mut f.defense)
        } else {
            None
        };
        if let Some(slot) = slot.filter(|s| s.is_empty()) {
            *slot = n;
            rules.pop();
        }
    }
    let rules = rules.join("\n");
    f.rules = match TAP.as_ref() {
        Some(r) => r.replace_all(&rules, "${1}{T}${2}").into_owned(),
        None => rules,
    };
    (f, rarity)
}

/// Whether a line separates the two faces of a card.
fn separates(line: &str) -> bool {
    let l = line.trim();
    l == "//"
        || (l.chars().count() >= 3 && l.chars().all(|c| matches!(c, '-' | '—' | '–' | '_' | '=')))
}

/// Distributes the text of a card, as a spoiler gives it, over the sheet: name, cost, type, rules,
/// power and toughness (or loyalty, or defense) and rarity. Two faces go separated by `//` or a line
/// of dashes.
pub fn parse(text: &str) -> OwnSheet {
    let mut parts: Vec<String> = vec![String::new()];
    for line in text.lines() {
        if separates(line) {
            parts.push(String::new());
        } else if let Some(p) = parts.last_mut() {
            p.push_str(line);
            p.push('\n');
        }
    }
    let mut rarity = None;
    let mut faces: Vec<OwnFace> = Vec::new();
    for p in parts.iter().filter(|p| !p.trim().is_empty()) {
        let (f, r) = parse_face(p);
        rarity = rarity.or(r);
        // Only a face that says which card it is: otherwise the line was a rule in the text.
        match faces.last_mut() {
            Some(before) if f.type_line.is_empty() => {
                let more = [f.name, f.rules].join("\n");
                before.rules = format!("{}\n{}", before.rules, more.trim())
                    .trim()
                    .to_string();
            }
            _ => faces.push(f),
        }
    }
    faces.truncate(2);
    if faces.is_empty() {
        faces.push(OwnFace::default());
    }
    let spell = |f: &OwnFace| f.type_line.contains("Instant") || f.type_line.contains("Sorcery");
    let layout = match &faces[..] {
        [_, b] if b.type_line.contains("Adventure") => OwnLayout::Adventure,
        [a, b] if spell(a) && spell(b) => OwnLayout::Split,
        [_, b] if !b.mana_cost.is_empty() => OwnLayout::ModalDfc,
        [_, _] => OwnLayout::Transform,
        _ => OwnLayout::Normal,
    };
    OwnSheet {
        layout,
        rarity: rarity.unwrap_or("").into(),
        faces,
    }
}

/// A piece of a line the OCR read: its text, where it starts (in proportion to the width), the
/// height of its center and that of its letters (both in proportion to the card's).
#[derive(Debug, Clone, Copy)]
pub struct ReadLine<'a> {
    pub text: &'a str,
    pub x: f32,
    pub y: f32,
    pub height: f32,
}

/// From this height on, what is read is the footer: number, set, artist.
const FOOTER: f32 = 0.92;
/// Above this height a line is the title, never the type: «Land Tax» is a name.
const TITLE: f32 = 0.25;

/// What is read at the same height, from left to right.
struct Row<'a> {
    pieces: Vec<&'a str>,
    y: f32,
    height: f32,
}

/// The OCR gives the pieces of a line apart, in any order: here they are rows, from top to bottom.
fn rows<'a>(lines: &[ReadLine<'a>]) -> Vec<Row<'a>> {
    let mut sorted: Vec<&ReadLine> = lines.iter().filter(|l| !l.text.trim().is_empty()).collect();
    sorted.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut out: Vec<Vec<&ReadLine>> = Vec::new();
    for l in sorted {
        // The figures are in a box of their own, at the height of the last line of the text.
        let alone = |l: &ReadLine| pt_of(l.text).is_some();
        match out.last_mut().filter(|row| {
            row.last().is_some_and(|b| {
                l.y - b.y < 0.5 * l.height.min(b.height).max(0.015) && !alone(l) && !alone(b)
            })
        }) {
            Some(row) => row.push(l),
            None => out.push(vec![l]),
        }
    }
    out.into_iter()
        .map(|mut row| {
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            let n = row.len() as f32;
            Row {
                y: row.iter().map(|l| l.y).sum::<f32>() / n,
                height: row.iter().map(|l| l.height).fold(0.0, f32::max),
                pieces: row.iter().map(|l| l.text.trim()).collect(),
            }
        })
        .collect()
}

fn letters(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphabetic()).count()
}

/// The type line as the OCR reads it: the dash is lost now and then or comes out as something else,
/// and the set symbol, as a loose character or a few capitals at the end («Legendary Creature ?
/// Merfolk Shaman COR»).
fn type_read(row: &Row) -> Option<TypeLine> {
    let text = row.pieces.join(" ");
    let mut words: Vec<&str> = text.split_whitespace().collect();
    // What is not letters between the types and the subtypes was the dash.
    let mut dashed = false;
    for i in 1..words.len() {
        if !dashed && letters(words[i]) == 0 && english_type_line(&words[..i].join(" ")).is_some() {
            words[i] = "—";
            dashed = true;
        }
    }
    while words.last().is_some_and(|w| {
        !w.contains('/')
            && (letters(w) < 2 || w.chars().all(|c| !c.is_alphabetic() || c.is_uppercase()))
    }) {
        words.pop();
    }
    if let Some(t) = type_of(&words.join(" ")) {
        return Some(t);
    }
    if row.y < TITLE {
        return None;
    }
    // Without the dash, it is put after the longest start that is a type; the subtypes begin with a
    // capital (a rule about «Creature tokens» does not).
    (1..words.len()).rev().find_map(|i| {
        let (types, subtypes) = words.split_at(i);
        let look_right = subtypes.len() <= 5
            && subtypes[0].starts_with(char::is_uppercase)
            && subtypes
                .iter()
                .all(|w| w.chars().all(|c| c.is_alphabetic() || "-'’".contains(c)));
        if !look_right {
            return None;
        }
        type_of(&format!("{} — {}", types.join(" "), subtypes.join(" ")))
    })
}

/// The name among the rows above the type line. The mana symbols are read as a word of their own
/// («OcO») or joined to it, at the end: the name is the longest piece of the row.
fn name_read(rows: &[Row]) -> Option<String> {
    let row = rows
        .iter()
        .find(|r| r.pieces.iter().any(|p| letters(p) >= 3))?;
    let piece = row.pieces.iter().max_by_key(|p| letters(p))?;
    let mut words: Vec<&str> = piece.split_whitespace().collect();
    let is_cost = |w: &str| w.chars().all(|c| !c.is_alphabetic() || "OoCcQ".contains(c));
    while words.len() > 1 && words.last().is_some_and(|w| is_cost(w)) {
        words.pop();
    }
    while words.len() > 1
        && words
            .first()
            .is_some_and(|w| letters(w) == 0 && w.len() < 2)
    {
        words.remove(0);
    }
    Some(words.join(" "))
}

/// An `O` read inside a word in lower case («yOu»).
static INNER_O: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(\p{Ll})O(\p{Ll})").ok());

/// The rules text of the rows between the type line and the footer: the lines of a paragraph are
/// joined again, by how far apart they are. The flavor text in quotes is left out.
fn rules_read(rows: &[&Row]) -> String {
    // The usual distance between two lines of a paragraph: the lower middle one, never more than
    // what the letters say (with one-line paragraphs all of them would be gaps).
    let middle = |mut v: Vec<f32>| {
        v.sort_by(f32::total_cmp);
        v.get(v.len().saturating_sub(1) / 2).copied()
    };
    let by_letters = middle(rows.iter().map(|r| r.height).collect()).unwrap_or(0.0) * 1.35;
    let step = middle(rows.windows(2).map(|w| w[1].y - w[0].y).collect())
        .map_or(by_letters, |d| d.min(by_letters));
    let mut paragraphs: Vec<String> = Vec::new();
    let mut last_y = None;
    for r in rows {
        let text = r.pieces.join(" ");
        let gap = last_y.map_or(0.0, |y| r.y - y);
        last_y = Some(r.y);
        let ended = paragraphs
            .last()
            .is_none_or(|p| p.ends_with(['.', ')', '"', '”']));
        let option = text.starts_with(['•', '·', '*']);
        if (ended || gap > step * 1.3) && text.starts_with(['"', '“', '«']) {
            break;
        }
        match paragraphs
            .last_mut()
            .filter(|_| !option && gap <= step * if ended { 1.15 } else { 1.5 })
        {
            Some(p) => {
                p.push(' ');
                p.push_str(&text);
            }
            None => paragraphs.push(text),
        }
    }
    let text = paragraphs.join("\n");
    match INNER_O.as_ref() {
        Some(r) => r.replace_all(&text, "${1}o${2}").into_owned(),
        None => text,
    }
}

/// What the lines read in a photo say: the first row is the name, the type line splits art and
/// text, and the rest is the rules text. The mana cost is never there: its symbols are drawings.
pub fn from_lines(lines: &[ReadLine]) -> OwnSheet {
    let rows = rows(lines);
    let found = rows
        .iter()
        .enumerate()
        .find_map(|(i, r)| Some((i, type_read(r)?)));
    let type_at = found.as_ref().map(|(i, _)| *i);
    let mut f = OwnFace {
        name: name_read(&rows[..type_at.unwrap_or(rows.len())]).unwrap_or_default(),
        ..OwnFace::default()
    };
    if let Some((i, t)) = found {
        f.type_line = t.line;
        let mut text: Vec<&Row> = Vec::new();
        let mut figures = t.pt;
        for r in &rows[i + 1..] {
            // The figures may be a little below the start of the footer.
            if let Some(pt) = pt_of(&r.pieces.join(" ")) {
                figures = Some(pt);
            } else if r.y < FOOTER && r.pieces.iter().any(|p| letters(p) >= 4 || p.contains('+')) {
                // Fewer letters are noise: a watermark, the edge of the frame.
                text.push(r);
            }
        }
        if let Some((p, t)) = figures {
            f.power = p;
            f.toughness = t;
        }
        f.rules = rules_read(&text);
    }
    OwnSheet {
        faces: vec![f],
        ..OwnSheet::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HANNO: &str = "Captain Hanno Corolean {1}{G}{W}{U}
Legendary Creature — Merfolk Pirate
Vigilance, ward {2}
Whenever you attack, scry 1. Other Merfolk you control get +1/+1.
3/4";

    fn hanno() -> CardData {
        build(&parse(HANNO), 7)
    }

    #[test]
    fn costs_come_out_with_braces() {
        let n = |s: &str| normalize_cost(s);
        assert_eq!(n("1GWU").as_deref(), Some("{1}{G}{W}{U}"));
        assert_eq!(n("{1}{g} {w}{u}").as_deref(), Some("{1}{G}{W}{U}"));
        assert_eq!(
            n("12 W/U (2/r) g/p").as_deref(),
            Some("{12}{W/U}{2/R}{G/P}")
        );
        // The hybrids, in the only order that has a drawing.
        assert_eq!(
            n("{U/G}{G/U}{W/R}{B/W}{P/G}{R/2}{G/B/P}{U/C}").as_deref(),
            Some("{G/U}{G/U}{R/W}{W/B}{G/P}{2/R}{B/G/P}{C/U}")
        );
        assert_eq!(
            with_printed_symbols("{t}, pay {u/g}: Add {x} {chaos} {E}."),
            "{T}, pay {G/U}: Add {X} {chaos} {E}."
        );
        assert_eq!(n("XXR").as_deref(), Some("{X}{X}{R}"));
        assert_eq!(n("").as_deref(), Some(""));
        for bad in ["Flying", "{1", "3/3Q", "1,2", "{}", "W/"] {
            assert_eq!(n(bad), None, "{bad}");
        }
        assert_eq!(mana_value("{X}{2/R}{G/P}{12}{C}"), 16.0);
    }

    #[test]
    fn a_spoiler_becomes_a_card() {
        let s = parse(HANNO);
        let f = &s.faces[0];
        assert_eq!(f.name, "Captain Hanno Corolean");
        assert_eq!(f.mana_cost, "{1}{G}{W}{U}");
        assert_eq!(f.type_line, "Legendary Creature — Merfolk Pirate");
        assert_eq!((f.power.as_str(), f.toughness.as_str()), ("3", "4"));
        assert!(f.rules.starts_with("Vigilance, ward {2}\nWhenever"));

        let d = hanno();
        assert!(d.is_own() && d.is_legendary() && !d.is_token() && !is_blank(&d));
        assert_eq!(d.key(), "own:captain hanno corolean");
        assert_eq!(d.cmc, 4.0);
        assert_eq!(d.colors, ["W", "U", "G"]);
        assert_eq!(d.color_identity, ["W", "U", "G"]);
        assert_eq!(d.keywords, ["Scry", "Vigilance", "Ward"]);
        assert_eq!(d.type_line().as_deref(), Some(f.type_line.as_str()));
        assert!(d.faces[0]
            .type_line
            .es
            .starts_with("Criatura legendaria — "));
        // Written again, the same card.
        assert_eq!(build(&sheet_of(&d), 7), d);
    }

    #[test]
    fn other_ways_of_writing_it() {
        let f = |t: &str| parse(t).faces.remove(0);
        let a = f("Reef Warden\n2UU\nCreature - merfolk wizard 2/3 \nFlash\nT: Add U.");
        assert_eq!(a.name, "Reef Warden");
        assert_eq!(a.mana_cost, "{2}{U}{U}");
        assert_eq!(a.type_line, "Creature — Merfolk Wizard");
        assert_eq!((a.power.as_str(), a.toughness.as_str()), ("2", "3"));
        assert_eq!(a.rules, "Flash\n{T}: Add U.");
        let b = f("Name: Tide\nMana cost: 1U\nType: Instant\nText: Draw a card.\nRarity: Rare");
        assert_eq!((b.name.as_str(), b.mana_cost.as_str()), ("Tide", "{1}{U}"));
        assert_eq!(
            (b.type_line.as_str(), b.rules.as_str()),
            ("Instant", "Draw a card.")
        );
        assert_eq!(
            parse("Tide 1U\nInstant (Rare)\nDraw a card.").rarity,
            "rare"
        );
        // In Spanish the type is translated and the text stays as written.
        let c = f("Capitana Hanno 1GWU\nCriatura legendaria — Tritón\nVigilancia\n3/3");
        assert_eq!(c.type_line, "Legendary Creature — Merfolk");
        assert_eq!(c.rules, "Vigilancia");
        // A name that ends like a cost, and one of only numbers.
        assert_eq!(f("Weapon X\nArtifact").name, "Weapon X");
        assert_eq!(f("Vault 13\nLand").name, "Vault 13");
        let w = f("Jace 2UU\nLegendary Planeswalker — Jace\n+1: Draw a card.\n4");
        assert_eq!(
            (w.loyalty.as_str(), w.rules.as_str()),
            ("4", "+1: Draw a card.")
        );
        // Nothing is thrown away.
        let loose = f("Something\nthat is not a card");
        assert_eq!(loose.name, "Something");
        assert_eq!(loose.rules, "that is not a card");
        assert_eq!(parse("").faces.len(), 1);
    }

    #[test]
    fn two_faces() {
        let s = parse(
            "Sea Scout {1}{U}\nCreature — Merfolk\n1/1\n//\nSea Captain\nCreature — Merfolk Pirate\n4/4",
        );
        assert_eq!(s.layout, OwnLayout::Transform);
        let d = build(&s, 0);
        assert_eq!(d.name(), "Sea Scout // Sea Captain");
        assert_eq!((d.layout.as_str(), d.cmc), ("transform", 2.0));
        assert_eq!(build(&sheet_of(&d), 0), d);
        let s = parse("Fire 1R\nInstant\n//\nIce 1U\nInstant\nDraw a card.");
        assert_eq!(s.layout, OwnLayout::Split);
        let d = build(&s, 0);
        assert_eq!((d.cmc, d.colors.len()), (4.0, 2));
        let s = parse("Bear 1G\nCreature — Bear\n2/2\n---\nHunt G\nSorcery — Adventure\nFight.");
        assert_eq!(s.layout, OwnLayout::Adventure);
    }

    #[test]
    fn lands_tokens_and_what_they_give() {
        let d = build(
            &parse("Tidal Reef\nLand — Island\n{T}: Add {G} or {W}.\n({T}: Add {R}.)"),
            0,
        );
        assert_eq!(produced_mana(&d), ["W", "U", "G"]);
        assert_eq!(d.color_identity, ["W", "U", "G"]);
        assert!(d.colors.is_empty());
        let any = build(&parse("Orb\nArtifact\n{T}: Add one mana of any color."), 0);
        assert_eq!(produced_mana(&any).len(), 5);
        assert!(any.color_identity.is_empty());
        let mut token = parse("Merfolk\nToken Creature — Merfolk\n1/1");
        token.faces[0].colors = vec!["U".into()];
        let d = build(&token, 0);
        assert!(d.is_token());
        assert_eq!(
            (d.layout.as_str(), d.colors.as_slice()),
            ("token", &["U".to_string()][..])
        );
    }

    #[test]
    fn only_its_own_keywords() {
        assert_eq!(
            keywords_of("Flying, haste (It can attack.)\nEquip {2}"),
            ["Equip", "Flying", "Haste"]
        );
        assert!(keywords_of("Creatures you control have flying.").is_empty());
        assert!(keywords_of("Flashing lights").is_empty());
        assert_eq!(keywords_of("When it enters, mill two cards."), ["Mill"]);
    }

    #[test]
    fn the_name_alone_is_a_blank_card() {
        let d = build(&only_name("Bala, Hammer of Halsia"), 0);
        assert!(is_blank(&d) && d.type_line().is_none());
        assert_eq!(d.name(), "Bala, Hammer of Halsia");
        // No type: no sheet is lost on writing it later.
        assert_eq!(sheet_of(&d).faces[0].name, "Bala, Hammer of Halsia");
    }

    #[test]
    fn a_photo_gives_name_type_text_and_figures() {
        let l = |text, y| ReadLine {
            text,
            x: 0.1,
            y,
            height: 0.02,
        };
        let s = from_lines(&[
            l("Captain Hanno Corolean", 0.06),
            l("Legendary Creature - Merfolk Pirate", 0.58),
            l("Vigilance, ward 2.", 0.64),
            l("Whenever you attack, other Merfolk", 0.70),
            l("you control get +1/+1.", 0.73),
            l("3/4", 0.915),
            l("0012 R NAU EN Some Artist", 0.95),
        ]);
        let f = &s.faces[0];
        assert_eq!(f.name, "Captain Hanno Corolean");
        assert_eq!(f.type_line, "Legendary Creature — Merfolk Pirate");
        assert_eq!(
            f.rules,
            "Vigilance, ward 2.\nWhenever you attack, other Merfolk you control get +1/+1."
        );
        assert_eq!((f.power.as_str(), f.toughness.as_str()), ("3", "4"));
        // Without a type line only the name is trusted.
        let s = from_lines(&[l("Bala", 0.05), l("gibberish", 0.5)]);
        assert_eq!(
            (s.faces[0].name.as_str(), s.faces[0].rules.as_str()),
            ("Bala", "")
        );
        assert_eq!(from_lines(&[]).faces.len(), 1);
    }

    /// What the OCR gives of a real card: the cost read as a word before the name, the type line
    /// without its dash and with the set symbol, and the noise of the art.
    #[test]
    fn a_real_photo() {
        let l = |text, y, height| ReadLine {
            text,
            x: 0.1,
            y,
            height,
        };
        let s = from_lines(&[
            l("OcO", 0.0753, 0.0395),
            l("Kumena, Tyrant of Orazca", 0.0778, 0.0322),
            l("CS", 0.2313, 0.0140),
            l("7h", 0.2326, 0.0115),
            l("Legendary Creature Merfolk Shaman 0", 0.5888, 0.0270),
            l("Tap another untapped Merfolk you", 0.6490, 0.0275),
            l("control: Kumena, Tyrant of Orazca can't", 0.6795, 0.0262),
            l("be blocked this turn.", 0.7111, 0.0235),
            l("Tap three untapped Merfolk you control:", 0.7571, 0.0266),
            l("Draw a card.", 0.7887, 0.0210),
            l("Tap five untapped Merfolk you control:", 0.8333, 0.0264),
            l("Put a +1/+1 counter on each Merfolk", 0.8647, 0.0213),
            l("you control.", 0.8981, 0.0376),
            l("M 0274", 0.9417, 0.0140),
            l("LCC EN TYLER JACOBSON", 0.9593, 0.0133),
            l("2/4", 0.9167, 0.0314),
        ]);
        let f = &s.faces[0];
        assert_eq!(f.name, "Kumena, Tyrant of Orazca");
        assert_eq!(f.type_line, "Legendary Creature — Merfolk Shaman");
        assert_eq!(
            f.rules,
            "Tap another untapped Merfolk you control: Kumena, Tyrant of Orazca can't be blocked this turn.\nTap three untapped Merfolk you control: Draw a card.\nTap five untapped Merfolk you control: Put a +1/+1 counter on each Merfolk you control."
        );
        assert_eq!((f.power.as_str(), f.toughness.as_str()), ("2", "4"));

        // The pieces of a row arrive apart and in any order; the flavor text is left out.
        let at = |text, x, y| ReadLine {
            text,
            x,
            y,
            height: 0.025,
        };
        let s = from_lines(&[
            at("OL", 0.85, 0.080),
            at("- Jace, Vryn's Prodigy", 0.1, 0.076),
            at("draw a card, then", 0.1, 0.698),
            at("Legendary Creature", 0.1, 0.589),
            at("When yOu do,", 0.1, 0.665),
            at("\"People's thoughts just come to me.", 0.1, 0.838),
            at("discard it.", 0.6, 0.701),
            at("0/2", 0.85, 0.917),
            at("Human Wizard (M)", 0.5, 0.590),
        ]);
        let f = &s.faces[0];
        assert_eq!(f.name, "Jace, Vryn's Prodigy");
        assert_eq!(f.type_line, "Legendary Creature — Human Wizard");
        assert_eq!(f.rules, "When you do, draw a card, then discard it.");
        assert_eq!((f.power.as_str(), f.toughness.as_str()), ("0", "2"));

        // The name of a card is not its type, nor a rule about creatures.
        let s = from_lines(&[
            l("Land Tax 1O", 0.06, 0.03),
            l("Enchantment", 0.58, 0.03),
            l("Creature tokens you control have haste.", 0.65, 0.03),
        ]);
        let f = &s.faces[0];
        assert_eq!(
            (f.name.as_str(), f.type_line.as_str()),
            ("Land Tax", "Enchantment")
        );
        assert_eq!(f.rules, "Creature tokens you control have haste.");
    }

    #[test]
    fn rewriting_the_card_keeps_the_design() {
        let mut design: CardDesign =
            serde_json::from_str(include_str!("../../tests/compatibility/design-2.5.9.json"))
                .unwrap();
        let written = design.faces[0].texts.es.name.clone();
        let english = design.card.faces[0].name.clone();
        design.faces[0].texts.en.name = english;
        replace_data(&mut design, hanno());
        assert_eq!(design.faces.len(), 1);
        // The name nobody had changed follows the card; the written one stays.
        assert_eq!(design.faces[0].texts.en.name, "Captain Hanno Corolean");
        assert_eq!(design.faces[0].texts.es.name, written);
    }

    #[test]
    fn a_language_without_printing_has_its_own_text() {
        let mut d = hanno();
        assert!(!d.has_language(DesignLang::Fr));
        add_language(&mut d, DesignLang::Fr);
        assert!(d.has_language(DesignLang::Fr) && !d.is_textless_in(DesignLang::Fr));
        assert!(d.faces[0]
            .type_line
            .get(DesignLang::Fr)
            .starts_with("Créature légendaire"));
    }
}
