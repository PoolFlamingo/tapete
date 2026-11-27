//! **El sparring**: el rival fantasma del solitario, que reacciona a algunas
//! jugadas con contrahechizos, eliminaciones y barridos (como el de
//! Playgroup: tablas, no IA).
//!
//! - Aquí, sus datos: lo que se guarda en la partida (`Partida.sparring`), se
//!   deshace y se repite como todo lo demás.
//! - `reacciones.rs`: cuándo y cómo reacciona (`reaccionar`).
//! - `amenaza.rs`: cuánto pesa cada carta como amenaza.
//! - `cartas.rs`: las cartas del fantasma (`assets/sparring/cartas.json`).
//!
//! La reacción llega como `Cambio::Sparring` con `Actor::Mesa` (la mete la
//! sesión de la app tras cada evento del jugador) y el jugador la decide con
//! `Accion::DecidirSparring`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::CardId;

pub mod cards;
mod reactions;
pub mod threat;

pub use reactions::{factor, react, type_key};

/// Cuánto molesta el fantasma. De fábrica, apagado.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Intensity {
    #[default]
    #[serde(rename = "apagado")]
    Off,
    #[serde(rename = "suave")]
    Gentle,
    #[serde(rename = "realista")]
    Realistic,
    #[serde(rename = "despiadado")]
    Ruthless,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SparringState {
    #[serde(rename = "intensidad")]
    pub intensity: Intensity,
    #[serde(rename = "reacciones")]
    pub reactions: Vec<LoggedReaction>,
}

/// Una reacción de esta partida y lo que decidió el jugador.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LoggedReaction {
    #[serde(rename = "ronda")]
    pub round: u32,
    #[serde(rename = "reaccion")]
    pub reaction: SparringReaction,
    pub decision: Option<Decision>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReactionKind {
    #[serde(rename = "eliminar")]
    Eliminate,
    #[serde(rename = "contrarrestar")]
    CounterSpell,
    #[serde(rename = "barrer")]
    Wipe,
    #[serde(rename = "devolver")]
    Bounce,
    #[serde(rename = "sacrificio")]
    Sacrifice,
}

/// Lo que hace el fantasma: con qué carta y a qué.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SparringReaction {
    /// El `seq` del evento que la trajo.
    #[ts(type = "number")]
    pub id: u64,
    #[serde(rename = "tipo")]
    pub kind: ReactionKind,
    #[serde(rename = "objetivo")]
    pub target: Vec<CardId>,
    #[serde(rename = "carta")]
    pub card: PhantomCard,
    /// Lo eliminado va al exilio y no al cementerio («Farewell»).
    #[serde(rename = "exilia")]
    pub exiles: bool,
    #[serde(rename = "porQue")]
    pub reason: Explanation,
    pub base: Vec<Explanation>,
}

/// La carta con la que reacciona el fantasma.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PhantomCard {
    #[serde(rename = "nombre")]
    pub name: String,
    pub scryfall_id: String,
    #[serde(rename = "coste")]
    pub cost: String,
}

/// Un porqué como clave + parámetros: el texto lo pone la pantalla.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Explanation {
    #[serde(rename = "clave")]
    pub key: String,
    pub params: BTreeMap<String, String>,
}

/// Qué decide el jugador ante una reacción.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Decision {
    /// «Resolverla»: se aplica.
    #[serde(rename = "aceptar")]
    Accept,
    /// «Tengo respuesta»: se queda sin efecto.
    #[serde(rename = "teniaRespuesta")]
    HadAnswer,
    /// «No aplica»: se quita.
    #[serde(rename = "noAplica")]
    NotApplicable,
}
