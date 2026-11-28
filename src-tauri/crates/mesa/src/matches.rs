//! **The match**: several games in a row with a score ("best of 1, 3 or 5") and
//! swapping cards between the deck and the sideboard.
//!
//! It is not part of the `Game`: the game is a single one, and that way `Action` and
//! `Change` do not change. Whoever runs the session (the app) keeps it and this is just
//! the arithmetic, pure. The score is computed from the results already closed plus
//! that of the current game, if it has already ended: that way undoing a "Finish game"
//! leaves no extra points.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::PlayerId;
use crate::setup::{TableDeck, TableSection};

/// The lengths on offer.
pub const DURATIONS: [u8; 3] = [1, 3, 5];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Match {
    /// 1, 3 or 5.
    #[serde(rename = "alMejorDe")]
    pub best_of: u8,
    /// Who won each already closed game, in order (empty = draw).
    #[serde(rename = "cerradas")]
    pub closed: Vec<Vec<PlayerId>>,
}

/// How a match is going.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MatchState {
    #[serde(rename = "alMejorDe")]
    pub best_of: u8,
    /// Games won by each player, by seat.
    #[serde(rename = "marcador")]
    pub score: Vec<u8>,
    /// Games finished, with the current one if it is already over.
    #[serde(rename = "jugadas")]
    pub plays: u8,
    /// How many are needed to win it.
    #[serde(rename = "necesarias")]
    pub needed: u8,
    /// The match is decided (or there are no games left).
    #[serde(rename = "terminado")]
    pub finished: bool,
    /// Who has won it (several in teams; empty = no winner).
    #[serde(rename = "ganadores")]
    pub winners: Vec<PlayerId>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MatchError {
    #[error("invalid length")]
    Duration,
    #[error("leaving and entering cards must be as many")]
    Size,
    #[error("card {0} is not in the deck")]
    NotInDeck(String),
    #[error("card {0} is not in the sideboard")]
    NotInSideboard(String),
    #[error("card {0} is repeated")]
    Duplicate(String),
}

impl Match {
    pub fn new_card(best_of: u8) -> Result<Match, MatchError> {
        if !DURATIONS.contains(&best_of) {
            return Err(MatchError::Duration);
        }
        Ok(Match {
            best_of,
            closed: Vec::new(),
        })
    }

    /// The games needed to win: half plus one.
    pub fn needed(&self) -> u8 {
        self.best_of / 2 + 1
    }

    /// The score of `n` players with the closed games and, if any, the current one.
    pub fn score(&self, n: usize, current: Option<&[PlayerId]>) -> Vec<u8> {
        let mut m = vec![0u8; n];
        for g in self.closed.iter().map(Vec::as_slice).chain(current) {
            for j in g {
                if let Some(v) = m.get_mut(usize::from(j.0)) {
                    *v = v.saturating_add(1);
                }
            }
        }
        m
    }

    /// How it is going. `current`: who won the current game, if it has already ended (empty
    /// = draw); `None`, still in play.
    pub fn state(&self, n: usize, current: Option<&[PlayerId]>) -> MatchState {
        let score = self.score(n, current);
        let plays = (self.closed.len() + usize::from(current.is_some())).min(255) as u8;
        let needed = self.needed();
        let winners: Vec<PlayerId> = score
            .iter()
            .enumerate()
            .filter(|(_, v)| **v >= needed)
            .map(|(i, _)| PlayerId(i as u8))
            .collect();
        let finished = !winners.is_empty() || plays >= self.best_of;
        MatchState {
            best_of: self.best_of,
            score,
            plays,
            needed,
            finished,
            winners,
        }
    }

    /// Closes the current game with its result: it starts to count.
    pub fn close(&mut self, winners: Vec<PlayerId>) {
        self.closed.push(winners);
    }

    /// Who starts the next game: the first of those who lost the previous one (in a
    /// tournament the loser chooses). `None`: decided at random.
    pub fn next_first(n: usize, latest: &[PlayerId]) -> Option<PlayerId> {
        if latest.is_empty() {
            return None;
        }
        (0..n)
            .map(|i| PlayerId(i as u8))
            .find(|j| !latest.contains(j))
    }
}

/// Swaps cards between a deck and its sideboard: `leaves` go out (from the deck) and
/// `enters` come in (from the sideboard), by the deck's card id. The deck's size does
/// not change. Touches nothing if something does not fit.
pub fn swap(deck: &mut TableDeck, leaves: &[String], enters: &[String]) -> Result<(), MatchError> {
    if leaves.len() != enters.len() {
        return Err(MatchError::Size);
    }
    let mut views: Vec<&str> = Vec::with_capacity(leaves.len() + enters.len());
    for id in leaves.iter().chain(enters) {
        if views.contains(&id.as_str()) {
            return Err(MatchError::Duplicate(id.clone()));
        }
        views.push(id);
    }
    let this = |id: &String, within: TableSection| {
        deck.cards
            .iter()
            .any(|c| &c.deck_card == id && c.section == within)
    };
    for id in leaves {
        if !this(id, TableSection::Deck) {
            return Err(MatchError::NotInDeck(id.clone()));
        }
    }
    for id in enters {
        if !this(id, TableSection::Sideboard) {
            return Err(MatchError::NotInSideboard(id.clone()));
        }
    }
    for c in &mut deck.cards {
        if leaves.contains(&c.deck_card) {
            c.section = TableSection::Sideboard;
        } else if enters.contains(&c.deck_card) {
            c.section = TableSection::Deck;
        }
    }
    Ok(())
}
