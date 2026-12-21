//! **How much**: a number or something counted ("+1/+1 for each artifact you control").
//!
//! 🛑 Only what everyone can see is counted (a hand, only how many cards it has): the number
//! is painted on the card, for everyone.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::filter::{self, CardFilter, Whose};
use crate::ids::{CardId, PlayerId};
use crate::model::{Game, Zone, ZoneRef};

const MAX: i64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum Amount {
    Fixed {
        n: i32,
    },
    /// `each` for each one counted, plus `plus` ("1 plus the number of…").
    Per {
        each: i32,
        count: Count,
        #[serde(default)]
        plus: i32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum Count {
    /// Cards of the battlefield, the graveyards or exile (face up in the last two).
    Cards { zone: Zone, filter: CardFilter },
    /// How many cards they have in hand.
    Hand { whose: Whose },
    /// The counters of a kind on the source.
    Counters { kind: String },
}

impl Amount {
    pub fn fixed(n: i32) -> Self {
        Amount::Fixed { n }
    }

    pub fn value(&self, p: &Game, me: PlayerId, source: Option<CardId>) -> i32 {
        match self {
            Amount::Fixed { n } => *n,
            Amount::Per { each, count, plus } => {
                let n = count.value(p, me, source).min(MAX as u64) as i64;
                (i64::from(*each) * n + i64::from(*plus)).clamp(-MAX, MAX) as i32
            }
        }
    }

    pub fn is_sound(&self) -> bool {
        let fits = |n: i32| i64::from(n).abs() <= MAX;
        match self {
            Amount::Fixed { n } => fits(*n),
            Amount::Per { each, count, plus } => {
                fits(*each)
                    && fits(*plus)
                    && match count {
                        Count::Cards { zone, filter } => {
                            matches!(zone, Zone::Battlefield | Zone::Graveyard | Zone::Exile)
                                && filter.is_sound()
                                && !filter.looks_at_pt()
                        }
                        Count::Hand { .. } => true,
                        Count::Counters { kind } => {
                            !kind.trim().is_empty() && kind.chars().count() <= 30
                        }
                    }
            }
        }
    }
}

impl Count {
    fn value(&self, p: &Game, me: PlayerId, source: Option<CardId>) -> u64 {
        match self {
            Count::Cards { zone, filter } if *zone == Zone::Battlefield => {
                filter::count_on_battlefield(p, filter, me, source)
            }
            Count::Cards { zone, filter } => filter::count_in(p, *zone, filter, me, source),
            Count::Hand { whose } => p
                .players
                .iter()
                .filter(|j| whose.reaches(p, me, j.id))
                .map(|j| p.zone(&ZoneRef::from(j.id, Zone::Hand)).len() as u64)
                .sum(),
            Count::Counters { kind } => source
                .and_then(|id| p.cards.get(&id))
                .and_then(|c| c.counters.get(kind))
                .map_or(0, |n| (*n).max(0) as u64),
        }
    }
}
