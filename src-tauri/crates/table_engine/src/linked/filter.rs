//! **Which cards a group is** ("other Elf creatures you control", "attacking creatures").
//!
//! 🛑 A face-down card is a colorless creature with no name or types, for the filter too: a
//! group of Elves that reached it would say what it is.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Applied;
use crate::combat::traits::Trait;
use crate::combat::{base_traits, on_battlefield as is_there};
use crate::ids::{CardId, PlayerId};
use crate::model::{ArrowKind, Card, Endpoint, Game, Zone, ZoneRef, TEMP_PREFIX};

/// Whose cards (or which players), seen from whoever controls the effect.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Whose {
    #[default]
    Mine,
    Opponents,
    All,
}

impl Whose {
    pub fn reaches(self, p: &Game, me: PlayerId, other: PlayerId) -> bool {
        match self {
            Whose::Mine => me == other,
            Whose::Opponents => p.is_opponent(me, other),
            Whose::All => true,
        }
    }
}

/// Everything asked for has to be met; what is not asked for is not looked at.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CardFilter {
    pub whose: Whose,
    /// "Other": not the source.
    pub other: bool,
    /// Types or subtypes it has to have, all of them (`Artifact`, `Creature`, `Elf`).
    pub types: Vec<String>,
    /// At least one of these.
    pub any_type: Vec<String>,
    /// None of these.
    pub not_types: Vec<String>,
    /// `W`, `U`, `B`, `R`, `G` or `C` (colorless).
    pub color: Option<char>,
    /// A keyword or combat mark (`Defender`).
    pub keyword: Option<String>,
    pub token: Option<bool>,
    pub tapped: Option<bool>,
    pub legendary: bool,
    pub commander: bool,
    pub attacking: bool,
    /// With some counter on it.
    pub with_counter: bool,
    /// With counters, equipped, or enchanted by an Aura of its controller.
    pub modified: bool,
    pub min_power: Option<i32>,
    pub max_power: Option<i32>,
    /// Catalogue 19, like the two below: what is not asked for is not written, so earlier games
    /// keep their fingerprint.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub min_toughness: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub max_toughness: Option<i32>,
    /// "With power **or** toughness 1 or less": one of the two is enough.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub power_or_toughness: bool,
}

impl CardFilter {
    pub fn looks_at_pt(&self) -> bool {
        self.asks_power() || self.asks_toughness()
    }

    fn asks_power(&self) -> bool {
        self.min_power.is_some() || self.max_power.is_some()
    }

    fn asks_toughness(&self) -> bool {
        self.min_toughness.is_some() || self.max_toughness.is_some()
    }

    fn pt_fits(&self, power: i32, toughness: i32) -> bool {
        let within = |n: i32, min: Option<i32>, max: Option<i32>| {
            min.is_none_or(|m| n >= m) && max.is_none_or(|m| n <= m)
        };
        let power = within(power, self.min_power, self.max_power);
        let toughness = within(toughness, self.min_toughness, self.max_toughness);
        // Of one that is not asked for, nothing is said: it cannot be the one that is enough.
        if self.power_or_toughness && self.asks_power() && self.asks_toughness() {
            power || toughness
        } else {
            power && toughness
        }
    }

    pub fn is_sound(&self) -> bool {
        [&self.types, &self.any_type, &self.not_types]
            .iter()
            .all(|v| {
                v.len() <= 6
                    && v.iter()
                        .all(|t| !t.trim().is_empty() && t.chars().count() <= 30)
            })
            && self.color.is_none_or(|c| "WUBRGC".contains(c))
            && self
                .keyword
                .as_deref()
                .is_none_or(|k| k.chars().count() <= 30 && Trait::parse(k).is_some())
    }
}

/// The words of the type line of the face it shows.
fn type_words(c: &Card) -> Vec<String> {
    let line = c.origin.info.kind.as_deref().unwrap_or_default();
    let faces: Vec<&str> = line.split(" // ").collect();
    faces
        .get(usize::from(c.face))
        .or(faces.first())
        .unwrap_or(&"")
        .split(|x: char| x.is_whitespace() || x == '—')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The card types and supertypes: what is not one of these is a subtype.
const TYPES: [&str; 14] = [
    "artifact",
    "basic",
    "battle",
    "creature",
    "enchantment",
    "instant",
    "kindred",
    "land",
    "legendary",
    "planeswalker",
    "snow",
    "sorcery",
    "token",
    "tribal",
];

/// The subtypes that are not of creatures but often asked for: a changeling is not one.
const NOT_CREATURE_TYPES: [&str; 16] = [
    "aura",
    "clue",
    "curse",
    "desert",
    "equipment",
    "food",
    "forest",
    "gate",
    "island",
    "mountain",
    "plains",
    "saga",
    "shrine",
    "swamp",
    "treasure",
    "vehicle",
];

fn has_type(c: &Card, words: &[String], kind: &str) -> bool {
    let k = kind.trim().to_lowercase();
    if c.face_down {
        return k == "creature";
    }
    if words.contains(&k) {
        return true;
    }
    // Whatever has a power and toughness fixed by hand is an animated land or artifact.
    if k == "creature" {
        return c.pt.fixed.is_some();
    }
    let changeling = c
        .origin
        .info
        .keywords
        .iter()
        .chain(c.keywords.iter())
        .any(|x| {
            x.trim_start_matches(TEMP_PREFIX)
                .eq_ignore_ascii_case("changeling")
        });
    changeling && !TYPES.contains(&k.as_str()) && !NOT_CREATURE_TYPES.contains(&k.as_str())
}

/// The types that have a power and toughness. A Vehicle or a Spacecraft is not always a creature,
/// but it carries its numbers and the table has nothing that says when it is crewed.
const WITH_PT: [&str; 3] = ["creature", "vehicle", "spacecraft"];

/// Whether a card can have power and toughness as it is now. 🛑 "Other Merfolk you control" are
/// not only creatures: a kindred Equipment is a Merfolk too, and a +1/+1 does nothing to it.
/// Of a card with no type line nothing is known, so nothing is taken from it.
pub(super) fn can_have_pt(c: &Card) -> bool {
    if c.face_down || c.pt.fixed.is_some() || (c.face == 0 && c.origin.info.is_creature) {
        return true;
    }
    let words = type_words(c);
    words.is_empty() || words.iter().any(|w| WITH_PT.contains(&w.as_str()))
}

/// Whether a card meets the filter. `first`: what the effects of the first pass give, only for
/// power and toughness (`linked::applied`).
fn meets(
    p: &Game,
    c: &Card,
    f: &CardFilter,
    me: PlayerId,
    source: Option<CardId>,
    whose: PlayerId,
    first: Option<&Applied>,
) -> bool {
    if !f.whose.reaches(p, me, whose) || (f.other && source == Some(c.id)) {
        return false;
    }
    let words = type_words(c);
    let is = |k: &String| has_type(c, &words, k);
    if !f.types.iter().all(is)
        || (!f.any_type.is_empty() && !f.any_type.iter().any(is))
        || f.not_types.iter().any(is)
    {
        return false;
    }
    if let Some(color) = f.color {
        let colors: &[char] = if c.face_down {
            &[]
        } else {
            &c.origin.info.colors
        };
        let ok = if color == 'C' {
            colors.is_empty()
        } else {
            colors.contains(&color)
        };
        if !ok {
            return false;
        }
    }
    if let Some(t) = f.keyword.as_deref().and_then(Trait::parse) {
        if !base_traits(p, c).contains(&t) {
            return false;
        }
    }
    if f.token.is_some_and(|x| x != c.is_token)
        || f.tapped.is_some_and(|x| x != c.tapped)
        || (f.legendary && (c.face_down || !words.iter().any(|w| w == "legendary")))
        || (f.commander && (c.face_down || !c.is_a_commander()))
    {
        return false;
    }
    if f.attacking
        && !p
            .arrows
            .iter()
            .any(|a| a.kind == ArrowKind::Attack && a.from == Endpoint::Card(c.id))
    {
        return false;
    }
    if f.with_counter && c.counters.is_empty() {
        return false;
    }
    if f.modified && !is_modified(p, c) {
        return false;
    }
    if f.looks_at_pt() {
        let nothing = Applied::default();
        let Some((power, toughness)) = super::pt(c, first.unwrap_or(&nothing)) else {
            return false;
        };
        if !f.pt_fits(power, toughness) {
            return false;
        }
    }
    true
}

fn is_modified(p: &Game, c: &Card) -> bool {
    !c.counters.is_empty()
        || p.cards.values().any(|a| {
            a.attached_to == Some(c.id) && !a.face_down && {
                let w = type_words(a);
                let has = |k: &str| w.iter().any(|x| x == k);
                has("equipment") || (has("aura") && a.controller == c.controller)
            }
        })
}

fn cards_on_battlefield(p: &Game) -> impl Iterator<Item = &Card> {
    p.zones
        .iter()
        .filter(|(z, _)| z.is_battlefield())
        .flat_map(|(_, v)| v.iter())
        .filter_map(|id| p.cards.get(id))
}

/// The battlefield cards that meet the filter.
pub fn on_battlefield(
    p: &Game,
    f: &CardFilter,
    me: PlayerId,
    source: Option<CardId>,
    first: &Applied,
) -> Vec<CardId> {
    cards_on_battlefield(p)
        .filter(|c| meets(p, c, f, me, source, c.controller, Some(first)))
        .map(|c| c.id)
        .collect()
}

/// How many there are (a pile of tokens counts as all of them). What is phased out is not there.
pub fn count_on_battlefield(p: &Game, f: &CardFilter, me: PlayerId, source: Option<CardId>) -> u64 {
    cards_on_battlefield(p)
        .filter(|c| !c.phased_out && is_there(p, c.id))
        .filter(|c| meets(p, c, f, me, source, c.controller, None))
        .map(|c| u64::from(c.amount))
        .sum()
}

/// How many cards of the graveyards or of exile meet the filter; there "whose" is the owner's,
/// and a face-down card is not counted.
pub fn count_in(p: &Game, zone: Zone, f: &CardFilter, me: PlayerId, source: Option<CardId>) -> u64 {
    p.players
        .iter()
        .flat_map(|j| p.zone(&ZoneRef::from(j.id, zone)))
        .filter_map(|id| p.cards.get(id))
        .filter(|c| !c.face_down && meets(p, c, f, me, source, c.owner, None))
        .count() as u64
}
