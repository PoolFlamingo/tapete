//! **The combat assistance** (catalogue 12): only in games with `Variants.combat`.
//!
//! The engine still judges nothing: who blocks whom are arrows (`ArrowKind::Block`) and an
//! illegal block is only warned about. What this module does is the account a player would
//! do by hand: with the attack and block arrows, the cards and what they have (`traits_of`),
//! the damage, life, poison, commander damage and counters of each combat, and which
//! creatures would die (`propose`). The screen paints that proposal, the defender corrects it
//! if needed and confirms it with `Action::ResolveCombat`, which is applied as one event.
//!
//! - `traits`: the vocabulary (keywords, marks and player effects, as text).
//! - `effects`: the catalogue of cards with global effects (Arcades, Furnace of Rath…).
//! - `propose`: the computation.

pub mod effects;
pub mod propose;
pub mod traits;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{CardId, PlayerId};
use crate::model::{Card, Endpoint, Game};
use traits::{traits_of_strings, Trait};

pub use propose::{fight_of, propose, CombatView, CombatWarning, Fight};

/// What a confirmed combat changes (`Action::ResolveCombat`). The proposal of `propose`, or
/// the one the defender corrected.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CombatOutcome {
    /// What each defending player or ghost receives.
    pub hits: Vec<Hit>,
    /// The life each player gains (lifelink).
    pub gains: Vec<(PlayerId, i32)>,
    /// Counters to add to a card (`-1/-1` from wither and infect, a negative `loyalty` or
    /// `defense` for the damage to a planeswalker or a battle).
    pub counters: Vec<(CardId, String, i32)>,
    /// The creatures, planeswalkers and battles that would die. The engine moves nothing: it
    /// keeps them in `Game.combat_deaths` for their controller to send them to the graveyard.
    pub dies: Vec<CardId>,
}

/// What a player or a ghost receives in a combat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Hit {
    pub to: Endpoint,
    /// The life lost (positive) apart from the commanders' damage, which already takes life
    /// off by itself.
    pub life: i32,
    /// The poison counters received (infect, toxic, poisonous).
    pub poison: i32,
    pub commander: Vec<CommanderHit>,
}

/// The damage of a commander: it adds to its counter and, unless it is infect damage (which
/// gives poison instead), takes off as much life.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CommanderHit {
    pub card: CardId,
    pub damage: i32,
    pub takes_life: bool,
}

/// Whether a card is on the battlefield.
pub fn on_battlefield(p: &Game, id: CardId) -> bool {
    p.location(id).is_some_and(|(z, _)| z.is_battlefield())
}

/// A printed number as the screen reads it (`Number.parseInt`): the integer at the start
/// (`"1+*"` is 1, `"*"` is not known).
fn leading_number(s: Option<&str>) -> Option<i32> {
    let s = s?.trim();
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => (-1, r),
        None => (1, s.strip_prefix('+').unwrap_or(s)),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<i32>().ok().map(|n| sign * n)
}

/// What the `+X/+Y` and `-X/-Y` counters add (temporary ones too), as `pt.ts::counterBonus`.
fn counter_bonus(c: &Card) -> (i32, i32) {
    let mut out = (0i32, 0i32);
    for (kind, n) in &c.counters {
        let k = kind.strip_prefix('~').unwrap_or(kind);
        let Some((a, b)) = k.split_once('/') else {
            continue;
        };
        let signed = |x: &str| -> Option<i32> {
            let (sign, digits) = match x.chars().next()? {
                '+' => (1, x.get(1..)?),
                '-' => (-1, x.get(1..)?),
                _ => return None,
            };
            if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            digits.parse::<i32>().ok().map(|v| sign * v)
        };
        if let (Some(f), Some(r)) = (signed(a), signed(b)) {
            out.0 = out.0.saturating_add(f.saturating_mul(*n));
            out.1 = out.1.saturating_add(r.saturating_mul(*n));
        }
    }
    out
}

/// The power and toughness a card shows: the same rules as the screen's `ptOf` (`pt.ts`),
/// except that a face-down card is a 2/2 (as `sparring::threat::toughness`). The fixed one
/// overrides everything; an unknown base with modifiers counts as 0. `None` if it has neither
/// power and toughness nor anything that changes them.
///
/// The sparring keeps its own `threat::toughness` (which does not know `"1+*"`): its 500-game
/// calibration was measured with it.
pub fn pt(c: &Card) -> Option<(i32, i32)> {
    if let Some(f) = c.pt.fixed {
        return Some(f);
    }
    let (base_power, base_toughness) = if c.face_down {
        (Some(2), Some(2))
    } else {
        (
            leading_number(c.origin.info.power.as_deref()),
            leading_number(c.origin.info.toughness.as_deref()),
        )
    };
    let (cf, cr) = counter_bonus(c);
    let df = cf + c.pt.others.0 + c.pt.until_end_of_turn.0;
    let dr = cr + c.pt.others.1 + c.pt.until_end_of_turn.1;
    if base_power.is_none() && base_toughness.is_none() && df == 0 && dr == 0 {
        return None;
    }
    Some((
        base_power.unwrap_or(0).saturating_add(df),
        base_toughness.unwrap_or(0).saturating_add(dr),
    ))
}

/// The traits of a card without the catalogue's global ones: its own (of the face it shows;
/// none if it is face down), the keyword counters put by hand (temporary ones too) and what
/// the Auras and Equipment attached to it give.
pub fn base_traits(p: &Game, c: &Card) -> BTreeSet<Trait> {
    let mut out = traits_of_strings(c.keywords.iter().map(String::as_str));
    if !c.face_down {
        if let Some(own) = c.origin.info.combat_traits.get(usize::from(c.face)) {
            out.extend(traits_of_strings(own.iter().map(String::as_str)));
        }
    }
    for a in p.cards.values() {
        if a.attached_to == Some(c.id) && !a.face_down && !a.phased_out && on_battlefield(p, a.id) {
            out.extend(traits_of_strings(
                a.origin.info.grants.iter().map(String::as_str),
            ));
        }
    }
    out
}

/// Everything a card has in combat now: `base_traits` and what the catalogue gives it.
pub fn traits_of(p: &Game, c: &Card) -> BTreeSet<Trait> {
    let mut out = base_traits(p, c);
    out.extend(effects::global_traits(p, c));
    out
}

/// The damage a creature assigns in combat: its toughness if it has `Damage by toughness`,
/// otherwise its power; never below 0.
pub fn damage_power(traits: &BTreeSet<Trait>, power: i32, toughness: i32) -> i32 {
    let n = if traits.contains(&Trait::DamageByToughness) {
        toughness
    } else {
        power
    };
    n.max(0)
}
