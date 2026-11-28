//! **El resumen de una partida** (H1): en qué puesto acabó cada uno, cuándo
//! y por quién cayó, cuántas rondas y cuánto duró. Se cuenta a partir del
//! registro (el orden exacto de las eliminaciones solo está ahí, no en
//! `Eliminacion`, que apunta la ronda) y lo usan el diálogo de «Terminar», la
//! pantalla del final y el historial. La pantalla no recalcula nada.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::action::{Actor, Change};
use crate::ids::{PlayerId, TeamId};
use crate::log::Log;
use crate::model::{Game, WinMethod};
use crate::Action;

/// Dónde acabó un jugador.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Placing {
    #[serde(rename = "jugador")]
    pub player: PlayerId,
    /// 1 = ganó (varios pueden compartirlo: empate o un mismo equipo).
    #[serde(rename = "puesto")]
    pub placing: u32,
    /// La ronda en que cayó, si cayó.
    #[serde(rename = "ronda")]
    pub round: Option<u32>,
    /// Quién lo eliminó, si se sabe.
    #[serde(rename = "por")]
    pub by: Option<PlayerId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameSummary {
    /// Del primero al último; a igualdad, por asiento.
    #[serde(rename = "puestos")]
    pub placings: Vec<Placing>,
    #[serde(rename = "rondas")]
    pub rounds: u32,
    #[serde(rename = "turnos")]
    pub turns: u32,
    /// Del primer al último evento que sigue contando.
    #[ts(type = "number")]
    #[serde(rename = "duracionMs")]
    pub duration_ms: u64,
    #[ts(type = "number")]
    #[serde(rename = "empezadaMs")]
    pub started_ms: u64,
    #[ts(type = "number")]
    #[serde(rename = "terminadaMs")]
    pub finished_ms: u64,
}

/// Cuenta la partida tal como está en el registro (acabada o no: sin
/// resultado, los que siguen en pie comparten el primer puesto).
pub fn summarize(r: &Log) -> GameSummary {
    let p = r.game();
    let events = r.in_effect();
    let started_ms = events.first().map_or(0, |e| e.t_ms);
    let finished_ms = events.last().map_or(0, |e| e.t_ms);

    // Quién cayó, en el orden en que cayó.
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
    // Lo que el estado dice eliminado y los eventos no (por si acaso): antes.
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

    // Los grupos, del mejor al peor: ganadores, el resto de los que siguen
    // en pie y luego los eliminados, el último en caer primero.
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
    // Si ganó alguien de fuera (el rival del solitario), el primer puesto es suyo.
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
    // Los compañeros de equipo acaban en el mismo puesto: el mejor de ellos.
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
    }
}

/// Los del primer puesto: los que dice el resultado (más sus compañeros de
/// equipo) o, sin resultado, los que siguen en pie. El segundo valor es
/// `true` si ganó alguien que no está en la mesa («El rival (perdí)»).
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
