//! **The curve**: what a ghost draws, plays and spends each turn.
//!
//! Its library is only how many cards of each kind are left, taken from the average of ten real
//! decks (`assets/ghosts/curve.json`, redone by `scripts/ghost-curve.py`). A card is drawn each
//! turn from what is really left, so there are land droughts and floods as at any table, which a
//! chart of odds per turn would not give.

use std::sync::OnceLock;

use serde::Deserialize;

use super::{creatures, GhostBoard, GhostCreature, GhostTurn, Kinds, Pressure, MAX_PLAYED};
use crate::format::Format;
use crate::ids::CardId;
use crate::model::{Game, Zone, ZoneRef};
use crate::random::{Rng, SplitMix64};
use crate::sparring::Intensity;

/// The cards it starts with.
const HAND: usize = 7;
/// The hand it keeps when its turn ends.
const HAND_LIMIT: u32 = 7;
/// A hand with fewer lands than this, or more than the other, is changed once (the first one is
/// free in Commander).
const GOOD_LANDS: std::ops::RangeInclusive<u8> = 2..=5;
/// Until this turn, mana before creatures.
const RAMP_UNTIL: u32 = 4;
const ROCK_COST: u8 = 2;
/// What a card that is not a creature nor mana costs on average.
const OTHER_COST: u8 = 3;
/// Of a hundred of those cards, how many put small creatures on the table and how many draw, in
/// the same ten decks: without this a third of their deck did nothing at all.
const MAKE_CREATURES: u64 = 10;
const DRAW: u64 = 27;
/// How many creatures and how many cards, on average.
const MADE_AT_ONCE: usize = 2;
const DRAWN_AT_ONCE: usize = 2;
/// In Commander a deck never runs out of creatures: from this turn on, and every so many, one that
/// has none in its hand and few on the table casts its commander, again if it had died.
const COMMANDER_FROM: u32 = 5;
const COMMANDER_EVERY: u32 = 3;
const COMMANDER_COST: usize = 5;
const FEW: usize = 3;
/// With the sparring on, from this turn on it keeps mana to answer with some turns: half of it,
/// up to this much.
const HOLDS_FROM: u32 = 2;
const MOST_HELD: u8 = 5;

/// How many turns in a hundred it keeps mana, by the intensity of the sparring.
fn holds_up(i: Intensity) -> u64 {
    match i {
        Intensity::Off => 0,
        Intensity::Gentle => 25,
        Intensity::Realistic => 45,
        Intensity::Ruthless => 65,
    }
}

#[derive(Deserialize)]
struct Measured {
    average: Kinds,
}

fn measured() -> Kinds {
    static READ: OnceLock<Kinds> = OnceLock::new();
    *READ.get_or_init(|| {
        serde_json::from_str::<Measured>(include_str!("../../assets/ghosts/curve.json"))
            .map(|m| m.average)
            .unwrap_or_default()
    })
}

/// The 99 cards of the library, by pressure. The lands never change: what changes is what is
/// done with them.
pub fn deck(pressure: Pressure) -> Kinds {
    let average = measured();
    match pressure {
        Pressure::Realistic => average,
        Pressure::Gentle => Kinds {
            rocks: 3,
            mana_creatures: 1,
            creatures: [2, 5, 5, 3, 1, 1, 0],
            other: 43,
            ..average
        },
        Pressure::Ruthless => Kinds {
            rocks: 8,
            mana_creatures: 4,
            creatures: [1, 6, 8, 7, 4, 2, 1],
            other: 23,
            ..average
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Land,
    Rock,
    ManaCreature,
    /// 0 is cost 1.
    Creature(usize),
    Other,
}

fn count(k: &mut Kinds, kind: Kind) -> Option<&mut u8> {
    Some(match kind {
        Kind::Land => &mut k.lands,
        Kind::Rock => &mut k.rocks,
        Kind::ManaCreature => &mut k.mana_creatures,
        Kind::Creature(i) => k.creatures.get_mut(i)?,
        Kind::Other => &mut k.other,
    })
}

const KINDS: [Kind; 11] = [
    Kind::Land,
    Kind::Rock,
    Kind::ManaCreature,
    Kind::Creature(0),
    Kind::Creature(1),
    Kind::Creature(2),
    Kind::Creature(3),
    Kind::Creature(4),
    Kind::Creature(5),
    Kind::Creature(6),
    Kind::Other,
];

/// Takes one of a kind, if there is any.
fn take(k: &mut Kinds, kind: Kind) -> bool {
    match count(k, kind) {
        Some(n) if *n > 0 => {
            *n -= 1;
            true
        }
        _ => false,
    }
}

fn put(k: &mut Kinds, kind: Kind) {
    if let Some(n) = count(k, kind) {
        *n = n.saturating_add(1);
    }
}

/// Draws a card: each one that is left has the same chance.
fn draw(library: &mut Kinds, hand: &mut Kinds, random: &mut Rng) {
    let mut i = random.below(u64::from(library.total()));
    for kind in KINDS {
        let n = count(library, kind).map_or(0, |n| u64::from(*n));
        if i < n {
            take(library, kind);
            put(hand, kind);
            return;
        }
        i -= n;
    }
}

/// The creatures it can pay, the most expensive first, and again with what is left.
fn play_creatures(
    hand: &mut Kinds,
    mana: &mut u8,
    played: &mut Vec<GhostCreature>,
    random: &mut Rng,
) {
    while let Some(i) = (0..7usize.min(usize::from(*mana)))
        .rev()
        .find(|i| hand.creatures.get(*i).is_some_and(|n| *n > 0))
    {
        if played.len() >= MAX_PLAYED {
            return;
        }
        let cost = i as u8 + 1;
        take(hand, Kind::Creature(i));
        *mana -= cost;
        played.extend(creatures::of_cost(cost, random).cloned());
    }
}

fn casts_its_commander(p: &Game, b: &GhostBoard, hand: &Kinds) -> bool {
    p.format == Format::Commander
        && b.turns >= COMMANDER_FROM
        && (b.turns - COMMANDER_FROM).is_multiple_of(COMMANDER_EVERY)
        && hand.creatures.iter().all(|n| *n == 0)
        && p.zone(&ZoneRef::from(b.seat, Zone::Battlefield)).len() < FEW
}

/// The opening hand and what is left in the library.
fn opening(pressure: Pressure, random: &mut Rng) -> (Kinds, Kinds) {
    let mut out = (Kinds::default(), deck(pressure));
    for _ in 0..2 {
        out = (Kinds::default(), deck(pressure));
        for _ in 0..HAND {
            draw(&mut out.1, &mut out.0, random);
        }
        if GOOD_LANDS.contains(&out.0.lands) {
            break;
        }
    }
    out
}

/// The randomness of a ghost's turn: only of the game, so that redoing gives the same.
pub(super) fn randomness(b: &GhostBoard, turn: u32) -> Rng {
    let mut mixed = SplitMix64::new(u64::from(b.seed) << 32 | u64::from(turn));
    Rng::new(mixed.next_u64() ^ u64::from(b.seat.0))
}

/// A ghost that is out: its cards go with it.
pub(super) fn is_gone(b: &GhostBoard) -> GhostTurn {
    GhostTurn {
        seat: b.seat,
        out: true,
        land: false,
        rocks: 0,
        spent: 0,
        hand: b.hand,
        library: b.library,
        creatures: Vec::new(),
        tapped: Vec::new(),
    }
}

/// Its creatures that make mana this turn: on its battlefield (or about to go back to it) and there since before.
fn that_make_mana(p: &Game, b: &GhostBoard) -> Vec<CardId> {
    p.cards
        .values()
        .filter(|c| match c.return_to {
            Some(j) => j == b.seat,
            None => c.controller == b.seat,
        })
        .filter(|c| !c.face_down && !c.phased_out && c.origin.info.is_creature)
        .filter(|c| !c.origin.info.mana.is_empty())
        // What does not untap by hand may be tapped: it does not count.
        .filter(|c| !(c.tapped && c.does_not_untap))
        .filter(|c| {
            p.zones.iter().any(|(z, v)| {
                matches!(
                    z,
                    ZoneRef::Owned {
                        zone: Zone::Battlefield,
                        ..
                    }
                ) && v.contains(&c.id)
            })
        })
        .map(|c| c.id)
        .collect()
}

/// A ghost's turn: it untaps, draws, plays a land if it has one and spends its mana.
pub(super) fn turn(p: &Game, b: &GhostBoard, pressure: Pressure) -> GhostTurn {
    let mut random = randomness(b, p.turn.number);
    let (mut hand, mut library) = if b.turns == 0 {
        opening(pressure, &mut random)
    } else {
        (b.hand, b.library)
    };
    draw(&mut library, &mut hand, &mut random);
    if casts_its_commander(p, b, &hand) {
        put(&mut hand, Kind::Creature(COMMANDER_COST - 1));
    }
    let land = take(&mut hand, Kind::Land);
    let from_creatures = that_make_mana(p, b);
    let fixed = b
        .lands
        .saturating_add(u8::from(land))
        .saturating_add(b.rocks);
    let total = fixed.saturating_add(from_creatures.len().min(99) as u8);
    // The sparring and the battlefield spend the same mana: what it does not keep, it cannot
    // answer with (`GhostBoard::free_mana`).
    let odds = holds_up(p.sparring.intensity);
    let kept = if odds > 0 && b.turns >= HOLDS_FROM && random.below(100) < odds {
        total.div_ceil(2).min(MOST_HELD).min(fixed)
    } else {
        0
    };
    let mut mana = total - kept;
    let mut made = mana;
    let mut rocks = 0u8;
    let mut played: Vec<GhostCreature> = Vec::new();

    let ramp = |hand: &mut Kinds,
                mana: &mut u8,
                made: &mut u8,
                rocks: &mut u8,
                played: &mut Vec<GhostCreature>,
                random: &mut Rng| {
        while *mana >= ROCK_COST && take(hand, Kind::Rock) {
            // It enters untapped: it already gives one back.
            *mana -= ROCK_COST - 1;
            *made = made.saturating_add(1);
            *rocks += 1;
        }
        while *mana > 0 && hand.mana_creatures > 0 && played.len() < MAX_PLAYED {
            let Some(c) = creatures::that_makes_mana(*mana, random) else {
                break;
            };
            take(hand, Kind::ManaCreature);
            *mana -= c.cost.min(*mana);
            played.push(c.clone());
        }
    };
    if b.turns < RAMP_UNTIL {
        ramp(
            &mut hand,
            &mut mana,
            &mut made,
            &mut rocks,
            &mut played,
            &mut random,
        );
    }
    play_creatures(&mut hand, &mut mana, &mut played, &mut random);
    if b.turns >= RAMP_UNTIL {
        ramp(
            &mut hand,
            &mut mana,
            &mut made,
            &mut rocks,
            &mut played,
            &mut random,
        );
    }
    while mana >= OTHER_COST && take(&mut hand, Kind::Other) {
        mana -= OTHER_COST;
        let what = random.below(100);
        if what < MAKE_CREATURES {
            if let Some(c) = creatures::of_cost(1, &mut random) {
                let room = MAX_PLAYED.saturating_sub(played.len());
                played.extend(std::iter::repeat_n(c.clone(), MADE_AT_ONCE.min(room)));
            }
        } else if what < MAKE_CREATURES + DRAW {
            for _ in 0..DRAWN_AT_ONCE {
                draw(&mut library, &mut hand, &mut random);
            }
            play_creatures(&mut hand, &mut mana, &mut played, &mut random);
        }
    }
    // What does not fit in the hand: first what it needs the least, then the cheapest creatures.
    let least = [Kind::Other, Kind::Rock, Kind::Land, Kind::ManaCreature];
    for kind in least.into_iter().chain((0..7).map(Kind::Creature)) {
        while hand.total() > HAND_LIMIT && take(&mut hand, kind) {}
    }
    let spent = made - mana;
    // It taps its creatures only for what the lands and the rocks do not reach.
    let from_them = usize::from(spent.saturating_sub(fixed.saturating_add(rocks)));
    GhostTurn {
        seat: b.seat,
        out: false,
        land,
        rocks,
        spent,
        hand,
        library,
        creatures: played,
        tapped: from_creatures.into_iter().take(from_them).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_deck_has_ninety_nine_cards() {
        for x in [Pressure::Gentle, Pressure::Realistic, Pressure::Ruthless] {
            assert_eq!(deck(x).total(), 99, "{x:?}");
            assert_eq!(deck(x).lands, measured().lands);
        }
        assert!(measured().lands > 30);
    }

    #[test]
    fn a_hand_without_lands_is_changed_once() {
        let mut bad = 0;
        for seed in 0..2_000 {
            let (hand, library) = opening(Pressure::Realistic, &mut Rng::new(seed));
            assert_eq!(hand.total(), 7);
            assert_eq!(library.total(), 92);
            bad += u32::from(!GOOD_LANDS.contains(&hand.lands));
        }
        // One in five hands is bad; twice in a row, one in twenty-five.
        assert!((20..160).contains(&bad), "{bad}");
    }
}
