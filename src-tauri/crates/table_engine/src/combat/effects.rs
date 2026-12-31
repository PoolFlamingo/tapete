//! **The catalogue of global combat effects** (`assets/combat/effects.json`): known cards
//! that, while they are on the battlefield, change combat for others. Arcades makes walls
//! deal damage by toughness, Furnace of Rath doubles damage, Blazing Archon cannot be
//! attacked… The text of the rest of the battlefield is not read (it would be fragile):
//! what is not here is marked by hand, on the creature (keyword counters) or on the player
//! (`Player.combat_effects`).
//!
//! An entry is found by the card's English name, which the app puts when setting up the
//! table (`CardInfo.combat_effect`, `effect_key`): `origin.name` may be in another language
//! or be that of a proxy.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::traits::{PlayerEffect, Trait};
use super::{base_traits, on_battlefield};
use crate::ids::{CardId, PlayerId};
use crate::linked::{self, pt, Applied};
use crate::model::{Card, Game};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    /// The controller of the card (and their creatures).
    Own,
    All,
    /// The opponents of the controller.
    Opponents,
}

/// Which creatures (for `grants`) or which sources of damage (for `player`) an entry
/// applies to. At most one condition; without any, all.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    /// A trait in canonical form (`Defender`).
    #[serde(rename = "trait")]
    pub has: Option<String>,
    /// A type or subtype of its type line (`Wall`).
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub toughness_greater_than_power: Option<bool>,
    pub power_or_toughness_at_most: Option<i32>,
    /// `W`, `U`, `B`, `R` or `G`.
    pub color: Option<char>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// The English name, as Scryfall gives it.
    pub name: String,
    pub scope: Scope,
    #[serde(default)]
    pub filter: Option<Filter>,
    /// Traits for the creatures within reach (`combat::traits::Trait`).
    #[serde(default)]
    pub grants: Vec<String>,
    /// Effects for the players within reach (`combat::traits::PlayerEffect`).
    #[serde(default)]
    pub player: Vec<String>,
}

/// The catalogue, read once.
pub fn catalogue() -> &'static [Entry] {
    static CATALOGUE: OnceLock<Vec<Entry>> = OnceLock::new();
    CATALOGUE.get_or_init(|| {
        serde_json::from_str(include_str!("../../assets/combat/effects.json")).unwrap_or_default()
    })
}

/// The key of a card in the catalogue (its name as the catalogue writes it), if it is there.
pub fn effect_key(english_name: &str) -> Option<String> {
    let name = english_name.trim();
    catalogue()
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case(name))
        .map(|e| e.name.clone())
}

fn entry(key: &str) -> Option<&'static Entry> {
    catalogue().iter().find(|e| e.name == key)
}

/// The cards of the battlefield whose effect counts now (face up and not phased out), with
/// their entry.
fn sources(p: &Game) -> impl Iterator<Item = (&Card, &'static Entry)> {
    p.cards.values().filter_map(move |c| {
        if c.face_down || c.phased_out || !on_battlefield(p, c.id) {
            return None;
        }
        let e = entry(c.origin.info.combat_effect.as_deref()?)?;
        Some((c, e))
    })
}

/// Whether `player` is within reach of an effect of a card controlled by `owner`.
fn reaches(p: &Game, scope: Scope, owner: PlayerId, player: PlayerId) -> bool {
    match scope {
        Scope::Own => owner == player,
        Scope::All => true,
        Scope::Opponents => p.is_opponent(owner, player),
    }
}

/// Whether a card meets a filter (the traits looked at are its own, by hand and from what
/// it carries: not the global ones, so that one effect does not depend on another).
pub fn meets(p: &Game, c: &Card, f: Option<&Filter>, applied: &Applied) -> bool {
    let Some(f) = f else { return true };
    if let Some(t) = f.has.as_deref().and_then(Trait::parse) {
        if !base_traits(p, c).contains(&t) {
            return false;
        }
    }
    if let Some(kind) = &f.kind {
        let line = c
            .origin
            .info
            .kind
            .as_deref()
            .unwrap_or_default()
            .to_lowercase();
        if c.face_down || !line.contains(&kind.to_lowercase()) {
            return false;
        }
    }
    let (power, toughness) = pt(c, applied).unwrap_or((0, 0));
    if f.toughness_greater_than_power == Some(true) && toughness <= power {
        return false;
    }
    if let Some(n) = f.power_or_toughness_at_most {
        if power > n && toughness > n {
            return false;
        }
    }
    if let Some(color) = f.color {
        if c.face_down || !c.origin.info.colors.contains(&color) {
            return false;
        }
    }
    true
}

/// The traits that the catalogue gives to a creature now.
pub fn global_traits(p: &Game, c: &Card, applied: &Applied) -> BTreeSet<Trait> {
    let mut out = BTreeSet::new();
    for (source, e) in sources(p) {
        if e.grants.is_empty()
            || !reaches(p, e.scope, source.controller, c.controller)
            || !meets(p, c, e.filter.as_ref(), applied)
        {
            continue;
        }
        out.extend(e.grants.iter().filter_map(|g| Trait::parse(g)));
    }
    out
}

/// What a card has from another one without anybody linking anything: the combat assistance
/// already knows it (`CardView.given`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GivenTraits {
    pub source: CardId,
    pub traits: Vec<String>,
}

/// **What the assistance counts by itself, to show it on the cards**: the abilities that the
/// catalogue and the Auras and Equipment give to each creature. Nothing without the assistance.
pub fn given(p: &Game, applied: &Applied) -> BTreeMap<CardId, Vec<GivenTraits>> {
    let mut out: BTreeMap<CardId, Vec<GivenTraits>> = BTreeMap::new();
    if !p.variants.combat {
        return out;
    }
    let sources: Vec<_> = sources(p).filter(|(_, e)| !e.grants.is_empty()).collect();
    let there = p
        .zones
        .iter()
        .filter(|(z, _)| z.is_battlefield())
        .flat_map(|(_, v)| v)
        .filter_map(|id| p.cards.get(id));
    for c in there {
        let mut add = |to: CardId, source: CardId, traits: &[String]| {
            out.entry(to).or_default().push(GivenTraits {
                source,
                traits: traits.to_vec(),
            });
        };
        if let Some(to) = c.attached_to {
            let grants = &c.origin.info.grants;
            if !c.face_down
                && !c.phased_out
                && !grants.is_empty()
                && !applied.loses_abilities(to)
                && on_battlefield(p, to)
            {
                add(to, c.id, grants);
            }
        }
        if sources.is_empty() || !linked::can_fight(c) || applied.loses_abilities(c.id) {
            continue;
        }
        for (source, e) in &sources {
            if reaches(p, e.scope, source.controller, c.controller)
                && meets(p, c, e.filter.as_ref(), applied)
            {
                add(c.id, source.id, &e.grants);
            }
        }
    }
    for v in out.values_mut() {
        v.sort_by_key(|g| g.source);
    }
    out
}

/// A player's effects on combat now: those of the catalogue (with the filter that says which
/// of their sources it applies to), those marked on the player and the linked ones. Repeated ones count
/// (Furnace of Rath and Dictate of the Twin Gods together quadruple).
pub fn player_effects(p: &Game, player: PlayerId) -> Vec<(PlayerEffect, Option<Filter>)> {
    let mut out = Vec::new();
    for (source, e) in sources(p) {
        if !reaches(p, e.scope, source.controller, player) {
            continue;
        }
        for x in e.player.iter().filter_map(|x| PlayerEffect::parse(x)) {
            out.push((x, e.filter.clone()));
        }
    }
    if let Some(j) = p.player(player) {
        out.extend(
            j.combat_effects
                .iter()
                .filter_map(|x| PlayerEffect::parse(x))
                .map(|x| (x, None)),
        );
    }
    out.extend(
        linked::player_effects(p, player)
            .into_iter()
            .map(|x| (x, None)),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_parses() {
        assert!(!catalogue().is_empty(), "the catalogue did not read");
        for e in catalogue() {
            for g in &e.grants {
                assert!(Trait::parse(g).is_some(), "{}: {g}", e.name);
            }
            for x in &e.player {
                assert!(PlayerEffect::parse(x).is_some(), "{}: {x}", e.name);
            }
            if let Some(t) = e.filter.as_ref().and_then(|f| f.has.as_deref()) {
                assert!(Trait::parse(t).is_some(), "{}: {t}", e.name);
            }
            assert!(e.grants.len() + e.player.len() > 0, "{}", e.name);
        }
    }

    #[test]
    fn finds_by_the_english_name_in_any_case() {
        assert_eq!(
            effect_key("arcades, the strategist").as_deref(),
            Some("Arcades, the Strategist")
        );
        assert_eq!(effect_key("Arcades, la estratega"), None);
    }
}
