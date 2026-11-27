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
    let eventos = r.in_effect();
    let empezada_ms = eventos.first().map_or(0, |e| e.t_ms);
    let terminada_ms = eventos.last().map_or(0, |e| e.t_ms);

    // Quién cayó, en el orden en que cayó.
    let mut orden: Vec<PlayerId> = Vec::new();
    for ev in &eventos {
        let Change::Action { action: accion, .. } = &ev.change else {
            continue;
        };
        let cae = match accion {
            Action::Eliminate {
                player: jugador, ..
            } => Some(*jugador),
            Action::Concede => match ev.actor {
                Actor::Player(j) => Some(j),
                Actor::Table => None,
            },
            _ => None,
        };
        if let Some(j) = cae {
            if p.player(j).is_some_and(|x| x.eliminated.is_some()) && !orden.contains(&j) {
                orden.push(j);
            }
        }
    }
    // Lo que el estado dice eliminado y los eventos no (por si acaso): antes.
    let mut sueltos: Vec<(u32, PlayerId)> = p
        .players
        .iter()
        .filter(|x| x.eliminated.is_some() && !orden.contains(&x.id))
        .map(|x| (x.eliminated.as_ref().map_or(0, |e| e.round), x.id))
        .collect();
    sueltos.sort();
    orden.splice(0..0, sueltos.into_iter().map(|(_, j)| j));

    let en_pie: Vec<PlayerId> = p
        .players
        .iter()
        .filter(|x| x.eliminated.is_none())
        .map(|x| x.id)
        .collect();
    let (ganadores, gana_otro) = winners(p, &en_pie);

    // Los grupos, del mejor al peor: ganadores, el resto de los que siguen
    // en pie y luego los eliminados, el último en caer primero.
    let mut grupos: Vec<Vec<PlayerId>> = vec![ganadores.clone()];
    let resto: Vec<PlayerId> = en_pie
        .iter()
        .copied()
        .filter(|j| !ganadores.contains(j))
        .collect();
    if !resto.is_empty() {
        grupos.push(resto);
    }
    for j in orden.iter().rev() {
        if !ganadores.contains(j) {
            grupos.push(vec![*j]);
        }
    }

    let mut puestos: Vec<Placing> = Vec::new();
    // Si ganó alguien de fuera (el rival del solitario), el primer puesto es suyo.
    let mut arriba = u32::from(gana_otro);
    for g in grupos.iter().filter(|g| !g.is_empty()) {
        for j in g {
            let fuera = p.player(*j).and_then(|x| x.eliminated.as_ref());
            puestos.push(Placing {
                player: *j,
                placing: arriba + 1,
                round: fuera.map(|e| e.round),
                by: fuera.and_then(|e| e.by),
            });
        }
        arriba += g.len() as u32;
    }
    // Los compañeros de equipo acaban en el mismo puesto: el mejor de ellos.
    let equipo_de = |j: PlayerId| p.player(j).and_then(|x| x.team);
    let mut mejor: BTreeMap<TeamId, u32> = BTreeMap::new();
    for x in &puestos {
        if let Some(e) = equipo_de(x.player) {
            let m = mejor.entry(e).or_insert(x.placing);
            *m = (*m).min(x.placing);
        }
    }
    for x in &mut puestos {
        if let Some(m) = equipo_de(x.player).and_then(|e| mejor.get(&e)) {
            x.placing = *m;
        }
    }
    let asiento = |j: PlayerId| {
        p.players
            .iter()
            .position(|x| x.id == j)
            .unwrap_or(usize::MAX)
    };
    puestos.sort_by_key(|x| (x.placing, asiento(x.player)));

    GameSummary {
        placings: puestos,
        rounds: p.turn.round,
        turns: p.turn.number,
        duration_ms: terminada_ms.saturating_sub(empezada_ms),
        started_ms: empezada_ms,
        finished_ms: terminada_ms,
    }
}

/// Los del primer puesto: los que dice el resultado (más sus compañeros de
/// equipo) o, sin resultado, los que siguen en pie. El segundo valor es
/// `true` si ganó alguien que no está en la mesa («El rival (perdí)»).
fn winners(p: &Game, en_pie: &[PlayerId]) -> (Vec<PlayerId>, bool) {
    let Some(fin) = p.end.as_ref() else {
        return (en_pie.to_vec(), false);
    };
    if fin.winners.is_empty() {
        return if fin.how == WinMethod::Draw {
            (en_pie.to_vec(), false)
        } else {
            (Vec::new(), true)
        };
    }
    let g = p
        .players
        .iter()
        .filter(|x| {
            fin.winners.contains(&x.id)
                || x.team.is_some_and(|e| {
                    fin.winners
                        .iter()
                        .any(|g| p.player(*g).and_then(|y| y.team) == Some(e))
                })
        })
        .map(|x| x.id)
        .collect();
    (g, false)
}
