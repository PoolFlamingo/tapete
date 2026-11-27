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
    pub fn new_card(al_mejor_de: u8) -> Result<Match, MatchError> {
        if !DURATIONS.contains(&al_mejor_de) {
            return Err(MatchError::Duration);
        }
        Ok(Match {
            best_of: al_mejor_de,
            closed: Vec::new(),
        })
    }

    /// Las partidas que hacen falta para ganar: la mitad más una.
    pub fn needed(&self) -> u8 {
        self.best_of / 2 + 1
    }

    /// El marcador de `n` jugadores con las cerradas y, si hay, la de ahora.
    pub fn score(&self, n: usize, actual: Option<&[PlayerId]>) -> Vec<u8> {
        let mut m = vec![0u8; n];
        for g in self.closed.iter().map(Vec::as_slice).chain(actual) {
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
    pub fn state(&self, n: usize, actual: Option<&[PlayerId]>) -> MatchState {
        let marcador = self.score(n, actual);
        let jugadas = (self.closed.len() + usize::from(actual.is_some())).min(255) as u8;
        let necesarias = self.needed();
        let ganadores: Vec<PlayerId> = marcador
            .iter()
            .enumerate()
            .filter(|(_, v)| **v >= necesarias)
            .map(|(i, _)| PlayerId(i as u8))
            .collect();
        let terminado = !ganadores.is_empty() || jugadas >= self.best_of;
        MatchState {
            best_of: self.best_of,
            score: marcador,
            plays: jugadas,
            needed: necesarias,
            finished: terminado,
            winners: ganadores,
        }
    }

    /// Cierra la partida de ahora con su resultado: empieza a contar.
    pub fn close(&mut self, ganadores: Vec<PlayerId>) {
        self.closed.push(ganadores);
    }

    /// Quién empieza la partida siguiente: el primero de los que perdieron la
    /// anterior (en torneo elige quien perdió). `None`: se decide al azar.
    pub fn next_first(n: usize, ultimos: &[PlayerId]) -> Option<PlayerId> {
        if ultimos.is_empty() {
            return None;
        }
        (0..n)
            .map(|i| PlayerId(i as u8))
            .find(|j| !ultimos.contains(j))
    }
}

/// Cambia cartas entre el mazo y el banquillo de un deck: salen `sale` (del
/// mazo) y entran `entra` (del banquillo), por el id de carta del deck. El
/// tamaño del mazo no cambia. No toca nada si algo no encaja.
pub fn swap(deck: &mut TableDeck, sale: &[String], entra: &[String]) -> Result<(), MatchError> {
    if sale.len() != entra.len() {
        return Err(MatchError::Size);
    }
    let mut vistas: Vec<&str> = Vec::with_capacity(sale.len() + entra.len());
    for id in sale.iter().chain(entra) {
        if vistas.contains(&id.as_str()) {
            return Err(MatchError::Duplicate(id.clone()));
        }
        vistas.push(id);
    }
    let esta = |id: &String, en: TableSection| {
        deck.cards
            .iter()
            .any(|c| &c.deck_card == id && c.section == en)
    };
    for id in sale {
        if !esta(id, TableSection::Deck) {
            return Err(MatchError::NotInDeck(id.clone()));
        }
    }
    for id in entra {
        if !esta(id, TableSection::Sideboard) {
            return Err(MatchError::NotInSideboard(id.clone()));
        }
    }
    for c in &mut deck.cards {
        if sale.contains(&c.deck_card) {
            c.section = TableSection::Sideboard;
        } else if entra.contains(&c.deck_card) {
            c.section = TableSection::Deck;
        }
    }
    Ok(())
}
