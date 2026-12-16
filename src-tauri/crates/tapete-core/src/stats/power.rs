//! **How strong a deck plays**, out of 10: a guide of our own, with its margin and what it is made of.
//! The bracket comes from the rules and this never changes it; what it adds is «bracket 4 by the
//! rules, plays like a 3».
//!
//! 🛑 All the figures are here. They are ours (nobody publishes theirs), set so that the average
//! decks of the samples, some preconstructed ones and some competitive ones fall where players put
//! them (`tests/power.rs`): change one and look at those.

use serde::Serialize;
use ts_rs::TS;

use super::combos::{CombosState, DeckCombos};
use super::goldfish::{self, Clock, MAX_TURNS};
use super::{stats_with_combos, DeckKind, DeckStats, StatInput};

/// Points by the turn the first opponent is out. Wizards expects to be playing around nine turns in
/// bracket 1, eight in 2, seven in 3 and five in 4.
const BY_TURN: [(f64, f64); 8] = [
    (4.0, 10.0),
    (5.0, 9.3),
    (6.0, 8.0),
    (7.0, 6.0),
    (8.0, 3.6),
    (9.0, 2.0),
    (10.0, 1.5),
    (13.0, 1.0),
];
/// Share of the nonland cards that answer something (removal, counterspells, wipes).
const BY_INTERACTION: [(f64, f64); 5] = [
    (0.0, 1.0),
    (0.08, 3.0),
    (0.16, 6.0),
    (0.24, 9.0),
    (0.30, 10.0),
];
/// Ramp, with the fast mana of the Game Changers counted three times.
const BY_MANA: [(f64, f64); 5] = [
    (0.0, 1.0),
    (8.0, 3.0),
    (14.0, 5.5),
    (22.0, 9.0),
    (28.0, 10.0),
];
const BY_TUTORS: [(f64, f64); 4] = [(0.0, 1.0), (3.0, 4.0), (7.0, 8.5), (10.0, 10.0)];
const BY_DRAW: [(f64, f64); 3] = [(0.0, 1.0), (10.0, 5.0), (25.0, 10.0)];
const BY_COST: [(f64, f64); 5] = [(1.6, 10.0), (2.0, 9.0), (2.6, 6.5), (3.2, 4.0), (4.0, 1.5)];
/// How much each one weighs.
const WEIGHTS: [(PowerPart, f64); 6] = [
    (PowerPart::Clock, 0.50),
    (PowerPart::Interaction, 0.15),
    (PowerPart::Mana, 0.10),
    (PowerPart::Tutors, 0.10),
    (PowerPart::Draw, 0.10),
    (PowerPart::Cost, 0.05),
];
/// From which score it plays like each bracket.
const BANDS: [(f64, u8); 5] = [(9.0, 5), (7.0, 4), (5.0, 3), (3.0, 2), (0.0, 1)];
const MARGIN: (f64, f64) = (0.3, 2.0);
/// More than this share of cards without data and nothing is sure.
const MAX_UNKNOWN: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PowerPart {
    Clock,
    Interaction,
    Mana,
    Tutors,
    Draw,
    Cost,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PowerScore {
    pub part: PowerPart,
    /// 1 to 10.
    pub score: f64,
    /// Of the total (0 to 1).
    pub weight: f64,
}

/// How much to trust the bracket and the score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BracketConfidence {
    Firm,
    /// Something could move it to the one next to it.
    Borderline,
    /// There is something important that is not known.
    Low,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BracketReport {
    /// The same as in the statistics.
    pub level: u8,
    /// The bracket it plays like (1 to 5).
    pub plays_like: u8,
    pub score: f64,
    pub margin: f64,
    pub confidence: BracketConfidence,
    pub parts: Vec<PowerScore>,
    pub clock: Clock,
}

/// Between the two points it falls (the first or the last one, outside them).
fn on_line(points: &[(f64, f64)], x: f64) -> f64 {
    let last = points.last().map_or(0.0, |p| p.1);
    let Some(i) = points.iter().position(|p| x < p.0) else {
        return last;
    };
    if i == 0 {
        return points[0].1;
    }
    let ((x0, y0), (x1, y1)) = (points[i - 1], points[i]);
    y0 + (y1 - y0) * (x - x0) / (x1 - x0)
}

fn tenth(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

fn band(score: f64) -> u8 {
    BANDS
        .iter()
        .find(|(from, _)| score >= *from)
        .map_or(1, |b| b.1)
}

fn part_scores(s: &DeckStats, clock: &Clock) -> Vec<PowerScore> {
    let of = |key: &str| {
        s.roles
            .iter()
            .find(|r| r.key == key)
            .map_or(0.0, |r| f64::from(r.count))
    };
    let spells = f64::from(s.nonlands.max(1));
    let fast = s.bracket.as_ref().map_or(0, |b| b.fast_mana.len()) as f64;
    // A bit of the best draws too: two decks with the same middle game are not the same if one can
    // win on turn 3.
    let turn = |t: Option<u32>| f64::from(t.unwrap_or(MAX_TURNS));
    let first = turn(clock.first_out) * 0.75 + turn(clock.first_out_fast) * 0.25;
    WEIGHTS
        .iter()
        .map(|(part, weight)| PowerScore {
            part: *part,
            weight: *weight,
            score: tenth(match part {
                PowerPart::Clock => on_line(&BY_TURN, first),
                PowerPart::Interaction => on_line(
                    &BY_INTERACTION,
                    (of("removal") + of("wipe") + of("counter")) / spells,
                ),
                PowerPart::Mana => on_line(&BY_MANA, of("ramp") + fast * 2.0),
                PowerPart::Tutors => on_line(&BY_TUTORS, of("tutor")),
                PowerPart::Draw => on_line(&BY_DRAW, of("draw")),
                PowerPart::Cost => on_line(&BY_COST, s.average_cmc),
            }),
        })
        .collect()
}

/// The whole report of a Commander deck: it plays it, so it takes a moment. `None` if there is not
/// enough deck.
pub fn report(input: &[StatInput], combos: &DeckCombos) -> Option<BracketReport> {
    let s = stats_with_combos(input, Some(DeckKind::Commander), combos);
    let bracket = s.bracket.as_ref()?;
    let clock = goldfish::clock(input, combos)?;
    let parts = part_scores(&s, &clock);
    let score = tenth(parts.iter().map(|p| p.score * p.weight).sum::<f64>()).clamp(1.0, 10.0);
    let unknown = f64::from(s.unknown) / f64::from(s.deck_size.max(1));
    let unchecked = bracket.combos_state == CombosState::Unchecked;
    let margin = tenth(
        (MARGIN.0
            + f64::from(clock.spread) * 0.1
            + f64::from(clock.unknown_power) * 0.03
            + unknown * 10.0
            + if unchecked { 0.5 } else { 0.0 })
        .clamp(MARGIN.0, MARGIN.1),
    );
    let confidence = if unchecked || unknown > MAX_UNKNOWN {
        BracketConfidence::Low
    } else if bracket.level_with_doubtful != bracket.level {
        BracketConfidence::Borderline
    } else {
        BracketConfidence::Firm
    };
    Some(BracketReport {
        level: bracket.level,
        plays_like: band(score),
        score,
        margin,
        confidence,
        parts,
        clock,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_points_between_two_figures() {
        assert_eq!(on_line(&BY_TURN, 2.0), 10.0);
        assert_eq!(on_line(&BY_TURN, 7.0), 6.0);
        assert_eq!(on_line(&BY_TURN, 7.5), 4.8);
        assert_eq!(on_line(&BY_TURN, 20.0), 1.0);
        let total: f64 = WEIGHTS.iter().map(|w| w.1).sum();
        assert!((total - 1.0).abs() < 1e-9);
        assert_eq!([1.0, 3.0, 6.9, 7.0, 9.5].map(band), [1, 2, 3, 4, 5]);
    }
}
