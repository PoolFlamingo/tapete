//! **The deck list as text**, to take it to another website or to the client: the
//! "Export" formats of Moxfield (for Moxfield, Arena, MTGO and plain text).
//!
//! It comes from the deck's cards (what gets printed), grouping copies of the same
//! printing. The sections (commander, companion, sideboard) are not stored by each card:
//! they are taken from the list the user wrote, by name. Tokens and blank slots do not
//! go.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{parse, LineKind, Section};
use crate::model::{counted, CardMarker, CardSource, Deck, DeckCard};

/// What it is exported to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ListFormat {
    /// `1 Sol Ring (CMM) 410`; the sideboard after `SIDEBOARD:`.
    Moxfield,
    /// With Arena's headers (`Commander`, `Deck`, `Sideboard`…).
    Arena,
    /// `1 Sol Ring`; the sideboard (and the commander) after a blank line.
    Mtgo,
    /// `1 Sol Ring`, all in a row except the sideboard.
    #[serde(alias = "texto")]
    Text,
}

/// A line of the list: copies of the same printing in the same section.
#[derive(Debug, Clone, PartialEq)]
struct TextLine {
    section: Section,
    name: String,
    /// The front face, for double-faced ones (Arena and MTGO ask for it that way).
    front: String,
    set: Option<String>,
    number: Option<String>,
    copies: u32,
}

/// The deck list in that format (with a trailing newline).
pub fn export_list(deck: &Deck, format: ListFormat) -> String {
    let text_lines = merge(deck);
    let from = |s: &[Section]| -> Vec<&TextLine> {
        text_lines
            .iter()
            .filter(|l| s.contains(&l.section))
            .collect()
    };
    let top = from(&[Section::Commander, Section::Companion]);
    let main_deck = from(&[Section::Main]);
    let sideboard = from(&[Section::Sideboard]);
    let mut out = String::new();
    let mut block = |header: Option<&str>, ls: &[&TextLine], f: &dyn Fn(&TextLine) -> String| {
        if ls.is_empty() {
            return;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        if let Some(c) = header {
            out.push_str(c);
            out.push('\n');
        }
        for l in ls {
            out.push_str(&f(l));
            out.push('\n');
        }
    };
    match format {
        ListFormat::Moxfield => {
            let mut main = top.clone();
            main.extend(&main_deck);
            block(None, &main, &|l| with_printing(l, &l.name));
            block(Some("SIDEBOARD:"), &sideboard, &|l| {
                with_printing(l, &l.name)
            });
        }
        ListFormat::Arena => {
            let commander = from(&[Section::Commander]);
            let teammate = from(&[Section::Companion]);
            block(Some("Commander"), &commander, &|l| {
                with_printing(l, &l.front)
            });
            block(Some("Companion"), &teammate, &|l| {
                with_printing(l, &l.front)
            });
            block(Some("Deck"), &main_deck, &|l| with_printing(l, &l.front));
            block(Some("Sideboard"), &sideboard, &|l| {
                with_printing(l, &l.front)
            });
        }
        ListFormat::Mtgo => {
            // In MTGO the commander goes in the sideboard.
            let mut excluded = top.clone();
            excluded.extend(&sideboard);
            block(None, &main_deck, &|l| format!("{} {}", l.copies, l.front));
            block(None, &excluded, &|l| format!("{} {}", l.copies, l.front));
        }
        ListFormat::Text => {
            let mut main = top.clone();
            main.extend(&main_deck);
            block(None, &main, &|l| format!("{} {}", l.copies, l.name));
            block(None, &sideboard, &|l| format!("{} {}", l.copies, l.name));
        }
    }
    out
}

fn with_printing(l: &TextLine, name: &str) -> String {
    match (&l.set, &l.number) {
        (Some(s), Some(n)) => format!("{} {name} ({}) {n}", l.copies, s.to_uppercase()),
        (Some(s), None) => format!("{} {name} ({})", l.copies, s.to_uppercase()),
        _ => format!("{} {name}", l.copies),
    }
}

/// The deck's cards as lines, in the order they appear.
fn merge(deck: &Deck) -> Vec<TextLine> {
    let sections = sections_of(&deck.decklist_text);
    // By the marks: without the optional ones or the extra variants; the sideboard ones, to
    // the sideboard.
    let (inside, _) = counted(&deck.cards);
    let mut out: Vec<TextLine> = Vec::new();
    for c in &deck.cards {
        let sideboard = c.mark == Some(CardMarker::Sideboard);
        if !goes_in_list(c) || (!sideboard && !inside.iter().any(|d| std::ptr::eq(*d, c))) {
            continue;
        }
        let name = c.meta.name.trim();
        if name.is_empty() {
            continue;
        }
        let section = if sideboard {
            Section::Sideboard
        } else {
            section_of(&sections, name)
        };
        if matches!(section, Section::Tokens | Section::Maybeboard) {
            continue;
        }
        let set = c.meta.set.clone().filter(|s| !s.is_empty());
        let number = c.meta.collector_number.clone().filter(|n| !n.is_empty());
        match out
            .iter_mut()
            .find(|l| l.section == section && l.name == name && l.set == set && l.number == number)
        {
            Some(l) => l.copies += 1,
            None => out.push(TextLine {
                section,
                name: name.to_string(),
                front: if c.meta.is_dfc {
                    name.split(" // ").next().unwrap_or(name).to_string()
                } else {
                    name.to_string()
                },
                set,
                number,
                copies: 1,
            }),
        }
    }
    out
}

/// Tokens and blank slots are not cards of the main deck.
fn goes_in_list(c: &DeckCard) -> bool {
    match &c.source {
        CardSource::Token { .. } | CardSource::Blank => false,
        // A custom one linked to a token from another source (Cockatrice) is a token; the other
        // custom ones, by their type if they have one.
        CardSource::Custom { external, .. } => {
            external.is_none() && !is_token(c.meta.type_line.as_deref())
        }
        CardSource::Scryfall { .. } => !is_token(c.meta.type_line.as_deref()),
    }
}

fn is_token(card_type: Option<&str>) -> bool {
    card_type.is_some_and(|t| {
        let t = t.to_lowercase();
        t.starts_with("token") || t.contains(" token") || t.starts_with("emblem")
    })
}

/// The section of each name according to the written list (the first time it appears).
/// With both faces, also by the front one.
pub fn sections_of(text: &str) -> Vec<(String, Section)> {
    let mut v: Vec<(String, Section)> = Vec::new();
    for l in parse(text).lines {
        if l.kind != LineKind::Card {
            continue;
        }
        let n = l.name.to_lowercase();
        if !v.iter().any(|(k, _)| *k == n) {
            v.push((n, l.section));
        }
    }
    v
}

pub fn section_of(sections: &[(String, Section)], name: &str) -> Section {
    let n = name.to_lowercase();
    let front = n.split(" // ").next().unwrap_or(&n).to_string();
    sections
        .iter()
        .find(|(k, _)| *k == n || *k == front || k.split(" // ").next() == Some(&front))
        .map_or(Section::Main, |(_, s)| *s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BackSpec, CardEdits, CardMeta, PrintSettings};

    fn card(name: &str, set: &str, num: &str) -> DeckCard {
        DeckCard {
            id: format!("{name}-{set}-{num}"),
            source: CardSource::Scryfall {
                scryfall_id: "x".into(),
            },
            front: None,
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta {
                name: name.into(),
                set: Some(set.into()),
                collector_number: Some(num.into()),
                type_line: Some("Creature".into()),
                ..CardMeta::default()
            },
            design: None,
            mark: None,
            own_data: None,
        }
    }

    fn deck() -> Deck {
        let mut token = card("Treasure", "tmh2", "21");
        token.source = CardSource::Token {
            scryfall_id: "t".into(),
        };
        let mut delver = card("Delver of Secrets // Insectile Aberration", "isd", "51");
        delver.meta.is_dfc = true;
        let mut own = card("Kelp", "", "");
        own.source = CardSource::Custom {
            scryfall_id: None,
            external: Some(crate::model::ExternalRef {
                source: crate::model::CardSourceKind::Cockatrice,
                id: "kelp".into(),
            }),
        };
        Deck {
            id: "d".into(),
            name: "Yusri".into(),
            decklist_text: "Commander\n1 Yusri, Fortune's Flame\n\nDeck\n2 Sol Ring\n1 Delver of Secrets\n\nSideboard\n1 Pyroblast\n".into(),
            cards: vec![
                card("Yusri, Fortune's Flame", "mh2", "218"),
                card("Sol Ring", "cmm", "410"),
                card("Sol Ring", "cmm", "410"),
                delver,
                card("Pyroblast", "ice", "213"),
                token,
                own,
                DeckCard {
                    source: CardSource::Blank,
                    ..card("", "", "")
                },
            ],
            settings: PrintSettings::default(),
            default_back: None,
            schema_version: 1,
        }
    }

    #[test]
    fn for_moxfield() {
        assert_eq!(
            export_list(&deck(), ListFormat::Moxfield),
            "1 Yusri, Fortune's Flame (MH2) 218\n2 Sol Ring (CMM) 410\n1 Delver of Secrets // Insectile Aberration (ISD) 51\n\nSIDEBOARD:\n1 Pyroblast (ICE) 213\n"
        );
    }

    #[test]
    fn for_arena() {
        assert_eq!(
            export_list(&deck(), ListFormat::Arena),
            "Commander\n1 Yusri, Fortune's Flame (MH2) 218\n\nDeck\n2 Sol Ring (CMM) 410\n1 Delver of Secrets (ISD) 51\n\nSideboard\n1 Pyroblast (ICE) 213\n"
        );
    }

    #[test]
    fn mtgo_puts_commander_in_sideboard() {
        assert_eq!(
            export_list(&deck(), ListFormat::Mtgo),
            "2 Sol Ring\n1 Delver of Secrets\n\n1 Yusri, Fortune's Flame\n1 Pyroblast\n"
        );
    }

    #[test]
    fn as_plain_text() {
        assert_eq!(
            export_list(&deck(), ListFormat::Text),
            "1 Yusri, Fortune's Flame\n2 Sol Ring\n1 Delver of Secrets // Insectile Aberration\n\n1 Pyroblast\n"
        );
    }

    #[test]
    fn a_card_not_in_list_goes_to_deck() {
        let mut d = deck();
        d.decklist_text.clear();
        let t = export_list(&d, ListFormat::Arena);
        assert!(
            t.starts_with("Deck\n1 Yusri, Fortune's Flame (MH2) 218\n"),
            "{t}"
        );
        assert!(!t.contains("Sideboard"));
    }

    #[test]
    fn marks_take_precedence() {
        let mut d = deck();
        // A variant of Sol Ring (which is already there unmarked), an optional one and a
        // sideboard one.
        let mut variant = card("Sol Ring", "sld", "1011");
        variant.mark = Some(CardMarker::Variant);
        let mut optional = card("Counterspell", "mh2", "267");
        optional.mark = Some(CardMarker::Optional);
        let mut excluded = card("Blasphemous Act", "cm2", "85");
        excluded.mark = Some(CardMarker::Sideboard);
        d.cards.extend([variant, optional, excluded]);
        assert_eq!(
            export_list(&d, ListFormat::Arena),
            "Commander\n1 Yusri, Fortune's Flame (MH2) 218\n\nDeck\n2 Sol Ring (CMM) 410\n1 Delver of Secrets (ISD) 51\n\nSideboard\n1 Pyroblast (ICE) 213\n1 Blasphemous Act (CM2) 85\n"
        );
    }

    #[test]
    fn different_printings_go_on_separate_lines() {
        let mut d = deck();
        d.cards[2].meta.collector_number = Some("411".into());
        let t = export_list(&d, ListFormat::Moxfield);
        assert!(
            t.contains("1 Sol Ring (CMM) 410\n1 Sol Ring (CMM) 411\n"),
            "{t}"
        );
    }
}
