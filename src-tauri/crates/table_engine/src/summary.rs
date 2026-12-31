//! **A game's summary** (H1): what place each one finished in, when and by whom they
//! fell, how many rounds and how long it lasted. It is counted from the log (the exact
//! order of eliminations is only there, not in `Elimination`, which records the round)
//! and is used by the "Finish" dialog, the end screen and the history. The screen
//! recalculates nothing.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::action::{Actor, Change};
use crate::ids::{PlayerId, TeamId};
use crate::log::Log;
use crate::model::{ArrowKind, Endpoint, Game, WinMethod};
use crate::Action;

/// Where a player ended up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Placing {
    #[serde(alias = "jugador")]
    pub player: PlayerId,
    /// 1 = won (several can share it: a draw or the same team).
    #[serde(alias = "puesto")]
    pub placing: u32,
    /// The round they fell in, if they did.
    #[serde(alias = "ronda")]
    pub round: Option<u32>,
    /// Who eliminated them, if known.
    #[serde(alias = "por")]
    pub by: Option<PlayerId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameSummary {
    /// From first to last; on a tie, by seat.
    #[serde(alias = "puestos")]
    pub placings: Vec<Placing>,
    #[serde(alias = "rondas")]
    pub rounds: u32,
    #[serde(alias = "turnos")]
    pub turns: u32,
    /// From the first to the last event that still counts.
    #[ts(type = "number")]
    #[serde(alias = "duracionMs")]
    pub duration_ms: u64,
    #[ts(type = "number")]
    #[serde(alias = "empezadaMs")]
    pub started_ms: u64,
    #[ts(type = "number")]
    #[serde(alias = "terminadaMs")]
    pub finished_ms: u64,
    /// In solo play with the ghosts that fight: how the deck held up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pressure: Option<PressureSummary>,
}

/// What the ghosts that fight have done to the player (`Game::faced`). It is a simulated
/// pressure, not a forecast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PressureSummary {
    /// The life lost in the combats with them.
    pub taken: i32,
    /// The damage that was coming and did not arrive: blocked, removed or prevented.
    pub stopped: i32,
    /// The turns in which they attacked the player.
    pub attacks: u32,
    /// The turn since which no life has been lost, if it has been so for at least three.
    pub held_since: Option<u32>,
    /// The ghosts left out of the game, and how many there are.
    pub out: u32,
    pub ghosts: u32,
}

/// In how many turns in a row no life has to be lost to say that the deck holds.
const HOLDS: usize = 3;

fn pressure(p: &Game) -> Option<PressureSummary> {
    p.variants.ghosts?;
    // An attack that is still being answered does not count as stopped.
    let pending = p.turn.ghosts.is_some()
        && p.arrows
            .iter()
            .any(|f| f.kind == ArrowKind::Attack && matches!(f.to, Endpoint::Player(_)));
    let closed = p.faced.len() - usize::from(pending).min(p.faced.len());
    let faced = p.faced.get(..closed).unwrap_or(&[]);
    let first = faced.iter().position(|f| f.coming > 0);
    let after_the_last = faced.iter().rposition(|f| f.taken > 0).map(|i| i + 1);
    let since = first.map(|i| after_the_last.unwrap_or(i));
    let all: Vec<_> = crate::ghosts::all(p).map(|(_, g)| g).collect();
    Some(PressureSummary {
        taken: faced.iter().map(|f| f.taken).sum(),
        stopped: faced.iter().map(|f| (f.coming - f.taken).max(0)).sum(),
        attacks: faced.iter().filter(|f| f.coming > 0).count() as u32,
        held_since: since
            .filter(|i| faced.len() - i >= HOLDS)
            .and_then(|i| faced.get(i))
            .map(|f| f.turn),
        out: all.iter().filter(|g| crate::ghosts::is_out(p, g)).count() as u32,
        ghosts: all.len() as u32,
    })
}

/// Counts the game as it is in the log (finished or not: without a result, those still
/// standing share first place).
pub fn summarize(r: &Log) -> GameSummary {
    let p = r.game();
    let events = r.in_effect();
    let started_ms = events.first().map_or(0, |e| e.t_ms);
    let finished_ms = events.last().map_or(0, |e| e.t_ms);

    // Who fell, in the order they fell.
    let mut order: Vec<PlayerId> = Vec::new();
    for ev in &events {
        let Change::Action { action, .. } = &ev.change else {
            continue;
        };
        let falls = match action {
            Action::Eliminate { player, .. } => Some(*player),
            Action::Concede => match ev.actor {
                Actor::Player(j) => Some(j),
                Actor::Table => None,
            },
            _ => None,
        };
        if let Some(j) = falls {
            if p.player(j).is_some_and(|x| x.eliminated.is_some()) && !order.contains(&j) {
                order.push(j);
            }
        }
    }
    // What the state says is eliminated and the events do not (just in case): earlier.
    let mut loose: Vec<(u32, PlayerId)> = p
        .players
        .iter()
        .filter(|x| x.eliminated.is_some() && !order.contains(&x.id))
        .map(|x| (x.eliminated.as_ref().map_or(0, |e| e.round), x.id))
        .collect();
    loose.sort();
    order.splice(0..0, loose.into_iter().map(|(_, j)| j));

    let standing: Vec<PlayerId> = p
        .players
        .iter()
        .filter(|x| x.eliminated.is_none())
        .map(|x| x.id)
        .collect();
    let (winners, other_wins) = winners(p, &standing);

    // The groups, best to worst: winners, the rest of those still standing and then the
    // eliminated, the last to fall first.
    let mut groups: Vec<Vec<PlayerId>> = vec![winners.clone()];
    let rest: Vec<PlayerId> = standing
        .iter()
        .copied()
        .filter(|j| !winners.contains(j))
        .collect();
    if !rest.is_empty() {
        groups.push(rest);
    }
    for j in order.iter().rev() {
        if !winners.contains(j) {
            groups.push(vec![*j]);
        }
    }

    let mut placings: Vec<Placing> = Vec::new();
    // If someone from outside won (the solo opponent), first place is theirs.
    let mut top = u32::from(other_wins);
    for g in groups.iter().filter(|g| !g.is_empty()) {
        for j in g {
            let out = p.player(*j).and_then(|x| x.eliminated.as_ref());
            placings.push(Placing {
                player: *j,
                placing: top + 1,
                round: out.map(|e| e.round),
                by: out.and_then(|e| e.by),
            });
        }
        top += g.len() as u32;
    }
    // Teammates finish in the same place: the best of theirs.
    let team_of = |j: PlayerId| p.player(j).and_then(|x| x.team);
    let mut best: BTreeMap<TeamId, u32> = BTreeMap::new();
    for x in &placings {
        if let Some(e) = team_of(x.player) {
            let m = best.entry(e).or_insert(x.placing);
            *m = (*m).min(x.placing);
        }
    }
    for x in &mut placings {
        if let Some(m) = team_of(x.player).and_then(|e| best.get(&e)) {
            x.placing = *m;
        }
    }
    let seat = |j: PlayerId| {
        p.players
            .iter()
            .position(|x| x.id == j)
            .unwrap_or(usize::MAX)
    };
    placings.sort_by_key(|x| (x.placing, seat(x.player)));

    GameSummary {
        placings,
        rounds: p.turn.round,
        turns: p.turn.number,
        duration_ms: finished_ms.saturating_sub(started_ms),
        started_ms,
        finished_ms,
        pressure: pressure(p),
    }
}

/// Those in first place: the ones the result says (plus their teammates) or, without a
/// result, those still standing. The second value is `true` if someone not at the table
/// won ("The opponent (I lost)").
fn winners(p: &Game, standing: &[PlayerId]) -> (Vec<PlayerId>, bool) {
    let Some(end) = p.end.as_ref() else {
        return (standing.to_vec(), false);
    };
    if end.winners.is_empty() {
        return if end.how == WinMethod::Draw {
            (standing.to_vec(), false)
        } else {
            (Vec::new(), true)
        };
    }
    let g = p
        .players
        .iter()
        .filter(|x| {
            end.winners.contains(&x.id)
                || x.team.is_some_and(|e| {
                    end.winners
                        .iter()
                        .any(|g| p.player(*g).and_then(|y| y.team) == Some(e))
                })
        })
        .map(|x| x.id)
        .collect();
    (g, false)
}
