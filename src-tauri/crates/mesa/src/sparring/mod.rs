//! **Sparring**: the ghost opponent of solo play, which reacts to some plays with
//! counterspells, removal and wipes (like Playgroup's: tables, not AI).
//!
//! - Here, its data: what is stored in the game (`Game.sparring`), undone and replayed
//!   like everything else.
//! - `reactions.rs`: when and how it reacts (`react`).
//! - `threat.rs`: how much each card weighs as a threat.
//! - `cards.rs`: the ghost's cards (`assets/sparring/cartas.json`).
//!
//! The reaction arrives as `Change::Sparring` with `Actor::Table` (the app's session
//! inserts it after each player event) and the player decides it with
//! `Action::DecideSparring`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::CardId;

pub mod cards;
mod reactions;
pub mod threat;

pub use reactions::{factor, react, type_key};

/// How much the ghost bothers. Off by default.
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

/// A reaction in this game and what the player decided.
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

/// What the ghost does: with which card and to what.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SparringReaction {
    /// The `seq` of the event that brought it.
    #[ts(type = "number")]
    pub id: u64,
    #[serde(rename = "tipo")]
    pub kind: ReactionKind,
    #[serde(rename = "objetivo")]
    pub target: Vec<CardId>,
    #[serde(rename = "carta")]
    pub card: PhantomCard,
    /// What is removed goes to exile and not to the graveyard ("Farewell").
    #[serde(rename = "exilia")]
    pub exiles: bool,
    #[serde(rename = "porQue")]
    pub reason: Explanation,
    pub base: Vec<Explanation>,
}

/// The card the ghost reacts with.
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

/// A why as key + parameters: the screen provides the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Explanation {
    #[serde(rename = "clave")]
    pub key: String,
    pub params: BTreeMap<String, String>,
}

/// What the player decides about a reaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Decision {
    /// "Resolve it": it is applied.
    #[serde(rename = "aceptar")]
    Accept,
    /// "I have a response": it has no effect.
    #[serde(rename = "teniaRespuesta")]
    HadAnswer,
    /// "Does not apply": it is removed.
    #[serde(rename = "noAplica")]
    NotApplicable,
}
