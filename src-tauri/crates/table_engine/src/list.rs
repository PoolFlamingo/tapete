//! **Game lists.** A deck can have more cards than are played (design variants of the
//! same card, alternatives to try other synergies…): a list picks, among them, the ones
//! that go into the game. In Commander, the commander (one specific copy: whichever
//! design variant you want) and the 99.
//!
//! Here only the data and its check, pure: the format's size, extra copies (except
//! basic lands and cards that allow it) and the commander's color identity. The app
//! gathers each card's data (from Scryfall or from the design) and stores the lists.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::format::Format;

/// A deck's game list. The ids are those of the deck's copies (`DeckCard.id`): that
/// way you choose which design variant is played.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameList {
    pub id: String,
    #[serde(alias = "nombre")]
    pub name: String,
    /// One, or several (partner, background…): as many as the table wants. Empty outside Commander.
    #[serde(alias = "comandantes")]
    pub commanders: Vec<String>,
    /// The other cards that are played (without the commanders).
    #[serde(alias = "cartas")]
    pub cards: Vec<String>,
}

/// What needs to be known about a deck copy to choose it and check the list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ListCard {
    /// The copy's id in the deck.
    pub id: String,
    /// The card's name (in English: copies are counted by it).
    #[serde(alias = "nombre")]
    pub name: String,
    #[serde(alias = "tipo")]
    pub kind: Option<String>,
    /// The color identity (`W`, `U`, `B`, `R`, `G`).
    #[serde(alias = "identidad")]
    pub color_identity: Vec<char>,
    /// Legendary creature, background or "can be your commander".
    #[serde(alias = "puedeSerComandante")]
    pub can_be_commander: bool,
    /// Partner, "Friends forever", "Choose a Background", background or "Doctor's
    /// companion": can be a commander together with another.
    #[serde(alias = "conPareja")]
    pub with_partner: bool,
    /// Only its name is known (`CardInfo::unidentified`): it may lead the deck, and of its
    /// colors nothing can be said.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unidentified: bool,
    /// Experimental (written by hand) or not found when loading the list: it is chosen like any
    /// other, but only a game with `TableConfig::unidentified` plays it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub experimental: bool,
    /// Basic land or "A deck can have any number of cards named…".
    #[serde(alias = "sinLimite")]
    pub unlimited: bool,
    /// The fingerprint of the copy's thumbnail (the app sets it; to paint it).
    #[serde(alias = "imagen")]
    pub image: Option<String>,
    /// Whether the copy is marked in the deck (`variant`, `optional`, `sideboard`).
    #[serde(alias = "marca")]
    pub mark: Option<String>,
}

/// What can be wrong with a list. The screen writes it with `t()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(remote = "Self", tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum ListWarning {
    /// Not the number of cards the format asks for (`until`: `None` = no maximum).
    #[serde(alias = "tamano")]
    Size {
        #[serde(alias = "hay")]
        has: u32,
        #[serde(rename = "fromSide", alias = "desde")]
        from_side: u32,
        #[serde(alias = "hasta")]
        until: Option<u32>,
    },
    #[serde(alias = "sinComandante")]
    NoCommander,
    #[serde(alias = "demasiadosComandantes")]
    /// More than the two the official rules allow. Only a warning: some groups play more (the
    /// four Ninja Turtles).
    TooManyCommanders,
    #[serde(alias = "noPuedeSerComandante")]
    CannotBeCommander {
        #[serde(alias = "nombre")]
        name: String,
    },
    /// Several commanders and one of them without partner or background.
    #[serde(alias = "sinPareja")]
    NoPartner,
    /// More copies than the format allows.
    #[serde(alias = "repetida")]
    Duplicate {
        #[serde(alias = "nombre")]
        name: String,
        #[serde(alias = "veces")]
        times: u32,
    },
    /// Outside the commander's color identity.
    #[serde(alias = "fueraDeIdentidad")]
    OutsideColorIdentity {
        #[serde(alias = "nombre")]
        name: String,
    },
    /// Copies in the list that are no longer in the deck (they are ignored).
    #[serde(alias = "yaNoEstan")]
    NoLongerThere { n: u32 },
}
crate::legacy_tags!(ListWarning, [("tipo", "type")]);

impl ListWarning {
    /// Whether it prevents starting the game. Color identity and how many commanders only
    /// warn: data may be missing (an unlinked custom card) and at home you play however
    /// you like.
    pub fn prevents(&self) -> bool {
        matches!(
            self,
            ListWarning::Size { .. } | ListWarning::NoCommander | ListWarning::Duplicate { .. }
        )
    }
}

/// The deck construction rules of a format that are checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeckRules {
    pub from_side: u32,
    pub until: Option<u32>,
    /// Copies of the same card (`None` = as many as wanted).
    pub copies: Option<u32>,
    pub commander: bool,
}

impl DeckRules {
    pub fn from(format: Format) -> Option<DeckRules> {
        match format {
            Format::Commander => Some(DeckRules {
                from_side: 100,
                until: Some(100),
                copies: Some(1),
                commander: true,
            }),
            Format::Constructed => Some(DeckRules {
                from_side: 60,
                until: None,
                copies: Some(4),
                commander: false,
            }),
            Format::Limited => Some(DeckRules {
                from_side: 40,
                until: None,
                copies: None,
                commander: false,
            }),
            Format::Free => None,
        }
    }

    /// Whether a deck with `n` cards that count needs a list: it has more than fit.
    pub fn requires_list(&self, n: u32) -> bool {
        self.until.is_some_and(|h| n > h)
    }
}

/// Checks a list against the deck's cards and the format.
pub fn check(cards: &[ListCard], list: &GameList, format: Format) -> Vec<ListWarning> {
    let mut notices = Vec::new();
    let by_id: BTreeMap<&str, &ListCard> = cards.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut missing = 0u32;
    let mut take = |ids: &[String]| -> Vec<&ListCard> {
        let mut views = BTreeSet::new();
        ids.iter()
            .filter(|id| views.insert(id.as_str()))
            .filter_map(|id| {
                let c = by_id.get(id.as_str()).copied();
                if c.is_none() {
                    missing += 1;
                }
                c
            })
            .collect()
    };
    let commanders = take(&list.commanders);
    let rest = take(&list.cards);
    if missing > 0 {
        notices.push(ListWarning::NoLongerThere { n: missing });
    }
    let Some(rules) = DeckRules::from(format) else {
        return notices;
    };

    // The size.
    let has = (commanders.len() + rest.len()) as u32;
    if has < rules.from_side || rules.until.is_some_and(|h| has > h) {
        notices.push(ListWarning::Size {
            has,
            from_side: rules.from_side,
            until: rules.until,
        });
    }

    // The commanders.
    if rules.commander {
        match commanders.len() {
            0 => notices.push(ListWarning::NoCommander),
            1 | 2 => {}
            _ => notices.push(ListWarning::TooManyCommanders),
        }
        for c in &commanders {
            if !c.can_be_commander {
                notices.push(ListWarning::CannotBeCommander {
                    name: c.name.clone(),
                });
            }
        }
        if commanders.len() >= 2 && commanders.iter().any(|c| !c.with_partner) {
            notices.push(ListWarning::NoPartner);
        }
    }

    // Extra copies, by name (design variants are the same card).
    if let Some(max) = rules.copies {
        let mut times: BTreeMap<&str, u32> = BTreeMap::new();
        for c in commanders.iter().chain(rest.iter()) {
            if !c.unlimited {
                *times.entry(c.name.as_str()).or_default() += 1;
            }
        }
        for (name, n) in times {
            if n > max {
                notices.push(ListWarning::Duplicate {
                    name: name.to_string(),
                    times: n,
                });
            }
        }
    }

    // The color identity (that of an unidentified commander could be any).
    if rules.commander && !commanders.is_empty() && !commanders.iter().any(|c| c.unidentified) {
        let color_identity: BTreeSet<char> = commanders
            .iter()
            .flat_map(|c| c.color_identity.iter().copied())
            .collect();
        let mut out = BTreeSet::new();
        for c in &rest {
            if c.color_identity.iter().any(|x| !color_identity.contains(x)) {
                out.insert(c.name.clone());
            }
        }
        notices.extend(
            out.into_iter()
                .map(|name| ListWarning::OutsideColorIdentity { name }),
        );
    }
    notices
}

/// Whether the rules text allows any number of copies.
pub fn unlimited_by_text(oracle: &str) -> bool {
    let t = oracle.to_lowercase();
    t.contains("a deck can have any number of cards named") || t.contains("a deck can have up to")
}

/// Whether a card can be a commander, and whether it can be one together with another.
pub fn commander_by_text(kind: &str, oracle: &str, keywords: &[String]) -> (bool, bool) {
    let kind = kind.to_lowercase();
    let front = kind.split(" // ").next().unwrap_or(&kind);
    let t = oracle.to_lowercase();
    let background = front.contains("background");
    let can = (front.contains("legendary") && front.contains("creature"))
        || background
        || t.contains("can be your commander");
    let partner = background
        || keywords.iter().any(|k| {
            let k = k.to_lowercase();
            k.starts_with("partner") || k == "friends forever" || k == "doctor's companion"
        })
        || t.contains("partner")
        || t.contains("choose a background")
        || t.contains("friends forever")
        || t.contains("doctor's companion");
    (can, partner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str, name: &str, color_identity: &str) -> ListCard {
        ListCard {
            id: id.into(),
            name: name.into(),
            kind: Some("Creature".into()),
            color_identity: color_identity.chars().collect(),
            can_be_commander: false,
            with_partner: false,
            unidentified: false,
            experimental: false,
            unlimited: false,
            image: None,
            mark: None,
        }
    }

    /// A 110-card deck: a commander in two design variants, 105 different cards and 3
    /// forests.
    fn deck() -> Vec<ListCard> {
        let mut v = Vec::new();
        for (id, _) in [("cmd-a", 0), ("cmd-b", 1)] {
            let mut c = card(id, "Kruphix", "UG");
            c.can_be_commander = true;
            v.push(c);
        }
        for i in 0..105 {
            v.push(card(&format!("c{i}"), &format!("Carta {i}"), "G"));
        }
        for i in 0..3 {
            let mut c = card(&format!("b{i}"), "Forest", "");
            c.unlimited = true;
            v.push(c);
        }
        v
    }

    fn list(commanders: &[&str], cards: Vec<String>) -> GameList {
        GameList {
            id: "l".into(),
            name: "Prueba".into(),
            commanders: commanders.iter().map(|s| s.to_string()).collect(),
            cards,
        }
    }

    #[test]
    fn one_commander_variant_and_99_is_valid() {
        let mut cards: Vec<String> = (0..96).map(|i| format!("c{i}")).collect();
        cards.extend((0..3).map(|i| format!("b{i}")));
        let notices = check(&deck(), &list(&["cmd-b"], cards), Format::Commander);
        assert!(notices.is_empty(), "{notices:?}");
    }

    #[test]
    fn too_many_no_commander_and_duplicates() {
        let cards: Vec<String> = (0..105).map(|i| format!("c{i}")).collect();
        let notices = check(&deck(), &list(&[], cards), Format::Commander);
        assert!(notices.contains(&ListWarning::NoCommander));
        assert!(notices.contains(&ListWarning::Size {
            has: 105,
            from_side: 100,
            until: Some(100)
        }));
        // The two variants of the commander are the same card.
        let mut cards: Vec<String> = (0..98).map(|i| format!("c{i}")).collect();
        cards.push("cmd-a".into());
        let notices = check(&deck(), &list(&["cmd-b"], cards), Format::Commander);
        assert_eq!(
            notices,
            vec![ListWarning::Duplicate {
                name: "Kruphix".into(),
                times: 2
            }]
        );
        assert!(notices.iter().all(ListWarning::prevents));
    }

    #[test]
    fn as_many_commanders_as_wanted_only_warns() {
        let mut d = deck();
        for (id, color) in [("leo", ""), ("don", ""), ("raph", "R"), ("mikey", "G")] {
            let mut c = card(id, id, color);
            c.can_be_commander = true;
            c.with_partner = true;
            d.push(c);
        }
        d.push(card("roja", "Shock", "R"));
        let mut cards: Vec<String> = (0..95).map(|i| format!("c{i}")).collect();
        cards.push("roja".into());
        let four = list(&["leo", "don", "raph", "mikey"], cards);
        // Their identities count together, and the commanders are part of the 100.
        let notices = check(&d, &four, Format::Commander);
        assert_eq!(notices, vec![ListWarning::TooManyCommanders]);
        assert!(!notices[0].prevents());
        // Two of them are within the rules; one without partner is told, however many there are.
        let mut two = four.clone();
        two.cards.extend(two.commanders.drain(..2));
        assert_eq!(check(&d, &two, Format::Commander), vec![]);
        for c in d.iter_mut().filter(|c| c.id == "mikey") {
            c.with_partner = false;
        }
        let notices = check(&d, &four, Format::Commander);
        assert!(notices.contains(&ListWarning::NoPartner));
        assert!(!notices.iter().any(ListWarning::prevents));
    }

    #[test]
    fn identity_only_warns() {
        let mut d = deck();
        d.push(card("roja", "Shock", "R"));
        let mut cards: Vec<String> = (0..98).map(|i| format!("c{i}")).collect();
        cards.push("roja".into());
        let notices = check(&d, &list(&["cmd-a"], cards), Format::Commander);
        assert_eq!(
            notices,
            vec![ListWarning::OutsideColorIdentity {
                name: "Shock".into()
            }]
        );
        assert!(!notices[0].prevents());
    }

    #[test]
    fn an_unidentified_commander_says_nothing_of_the_colors() {
        let mut d = deck();
        let mut c = card("nuevo", "Frodo of Tomorrow", "");
        c.can_be_commander = true;
        c.with_partner = true;
        c.unidentified = true;
        d.push(c);
        d.push(card("roja", "Shock", "R"));
        let mut cards: Vec<String> = (0..98).map(|i| format!("c{i}")).collect();
        cards.push("roja".into());
        let l = list(&["nuevo"], cards);
        assert_eq!(check(&d, &l, Format::Commander), vec![]);
    }

    #[test]
    fn missing_cards_are_counted_apart() {
        let mut cards: Vec<String> = (0..99).map(|i| format!("c{i}")).collect();
        cards.push("borrada".into());
        let notices = check(&deck(), &list(&["cmd-a"], cards), Format::Commander);
        assert_eq!(notices, vec![ListWarning::NoLongerThere { n: 1 }]);
    }

    #[test]
    fn sixty_card_decks_allow_four_copies() {
        let mut d = deck();
        for i in 0..5 {
            d.push(card(&format!("bolt{i}"), "Lightning Bolt", "R"));
        }
        let mut cards: Vec<String> = (0..55).map(|i| format!("c{i}")).collect();
        cards.extend((0..5).map(|i| format!("bolt{i}")));
        let notices = check(&d, &list(&[], cards), Format::Constructed);
        assert_eq!(
            notices,
            vec![ListWarning::Duplicate {
                name: "Lightning Bolt".into(),
                times: 5
            }]
        );
    }

    #[test]
    fn who_can_be_commander() {
        assert_eq!(
            commander_by_text("Legendary Creature — God", "", &[]),
            (true, false)
        );
        assert_eq!(
            commander_by_text("Legendary Creature — Human", "Partner", &["Partner".into()]),
            (true, true)
        );
        assert_eq!(
            commander_by_text("Legendary Enchantment — Background", "", &[]),
            (true, true)
        );
        assert_eq!(
            commander_by_text(
                "Legendary Planeswalker — Teferi",
                "Teferi can be your commander.",
                &[]
            ),
            (true, false)
        );
        assert_eq!(commander_by_text("Creature — Elf", "", &[]), (false, false));
        assert!(unlimited_by_text(
            "A deck can have any number of cards named Relentless Rats."
        ));
        assert!(!DeckRules::from(Format::Commander).is_some_and(|c| c.requires_list(100)));
        assert!(DeckRules::from(Format::Commander).is_some_and(|c| c.requires_list(110)));
    }
}
