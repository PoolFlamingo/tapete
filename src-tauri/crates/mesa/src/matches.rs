//! **El encuentro**: varias partidas seguidas con un marcador («al mejor de
//! 1, 3 o 5») y el cambio de cartas entre el mazo y el banquillo.
//!
//! No es parte de la `Partida`: la partida es una sola, y así `Accion` y
//! `Cambio` no cambian. Lo guarda quien lleva la sesión (la app) y esto son
//! solo las cuentas, puras. El marcador se calcula de los resultados ya
//! cerrados más el de la partida en curso, si ya terminó: así deshacer un
//! «Terminar partida» no deja puntos de más.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::PlayerId;
use crate::setup::{TableDeck, TableSection};

/// Las duraciones que se ofrecen.
pub const DURATIONS: [u8; 3] = [1, 3, 5];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Match {
    /// 1, 3 o 5.
    #[serde(rename = "alMejorDe")]
    pub best_of: u8,
    /// Quién ganó cada partida ya cerrada, en orden (vacío = tablas).
    #[serde(rename = "cerradas")]
    pub closed: Vec<Vec<PlayerId>>,
}

/// Cómo va un encuentro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MatchState {
    #[serde(rename = "alMejorDe")]
    pub best_of: u8,
    /// Partidas ganadas por cada jugador, por asiento.
    #[serde(rename = "marcador")]
    pub score: Vec<u8>,
    /// Partidas terminadas, con la de ahora si ya acabó.
    #[serde(rename = "jugadas")]
    pub plays: u8,
    /// Cuántas hacen falta para ganarlo.
    #[serde(rename = "necesarias")]
    pub needed: u8,
    /// El encuentro está decidido (o no quedan partidas).
    #[serde(rename = "terminado")]
    pub finished: bool,
    /// Quién lo ha ganado (varios en equipos; vacío = sin ganador).
    #[serde(rename = "ganadores")]
    pub winners: Vec<PlayerId>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MatchError {
    #[error("duración no válida")]
    Duration,
    #[error("sale y entra deben tener las mismas cartas")]
    Size,
    #[error("la carta {0} no está en el mazo")]
    NotInDeck(String),
    #[error("la carta {0} no está en el banquillo")]
    NotInSideboard(String),
    #[error("la carta {0} está repetida")]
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

    /// Las partidas que hacen falta para ganar: la mitad más una.
    pub fn needed(&self) -> u8 {
        self.best_of / 2 + 1
    }

    /// El marcador de `n` jugadores con las cerradas y, si hay, la de ahora.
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

    /// Cómo va. `actual`: quién ganó la partida en curso, si ya terminó
    /// (vacío = tablas); `None`, sigue en juego.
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

    /// Cierra la partida de ahora con su resultado: empieza a contar.
    pub fn close(&mut self, winners: Vec<PlayerId>) {
        self.closed.push(winners);
    }

    /// Quién empieza la partida siguiente: el primero de los que perdieron la
    /// anterior (en torneo elige quien perdió). `None`: se decide al azar.
    pub fn next_first(n: usize, latest: &[PlayerId]) -> Option<PlayerId> {
        if latest.is_empty() {
            return None;
        }
        (0..n)
            .map(|i| PlayerId(i as u8))
            .find(|j| !latest.contains(j))
    }
}

/// Cambia cartas entre el mazo y el banquillo de un deck: salen `sale` (del
/// mazo) y entran `entra` (del banquillo), por el id de carta del deck. El
/// tamaño del mazo no cambia. No toca nada si algo no encaja.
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
