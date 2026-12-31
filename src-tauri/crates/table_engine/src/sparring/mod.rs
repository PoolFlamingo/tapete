//! **Sparring**: the ghost opponent of solo play, which reacts to some plays with
//! counterspells, removal and wipes (like Playgroup's: tables, not AI).
//!
//! - Here, its data: what is stored in the game (`Game.sparring`), undone and replayed
//!   like everything else.
//! - `reactions.rs`: when and how it reacts (`react`).
//! - `threat.rs`: how much each card weighs as a threat.
//! - `cards.rs`: the ghost's cards (`assets/sparring/cards.json`).
//!
//! The reaction arrives as `Change::Sparring` with `Actor::Table` (the app's session
//! inserts it after each player event) and the player decides it with
//! `Action::DecideSparring`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{CardId, PlayerId};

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
    #[serde(alias = "apagado")]
    Off,
    #[serde(alias = "suave")]
    Gentle,
    #[serde(alias = "realista")]
    Realistic,
    #[serde(alias = "despiadado")]
    Ruthless,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SparringState {
    #[serde(alias = "intensidad")]
    pub intensity: Intensity,
    #[serde(alias = "reacciones")]
    pub reactions: Vec<LoggedReaction>,
}

/// A reaction in this game and what the player decided.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LoggedReaction {
    #[serde(alias = "ronda")]
    pub round: u32,
    #[serde(alias = "reaccion")]
    pub reaction: SparringReaction,
    pub decision: Option<Decision>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReactionKind {
    #[serde(alias = "eliminar")]
    Eliminate,
    #[serde(alias = "contrarrestar")]
    CounterSpell,
    #[serde(alias = "barrer")]
    Wipe,
    #[serde(alias = "devolver")]
    Bounce,
    #[serde(alias = "sacrificio")]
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
    #[serde(alias = "tipo")]
    pub kind: ReactionKind,
    #[serde(alias = "objetivo")]
    pub target: Vec<CardId>,
    #[serde(alias = "carta")]
    pub card: PhantomCard,
    /// What is removed goes to exile and not to the graveyard ("Farewell").
    #[serde(alias = "exilia")]
    pub exiles: bool,
    #[serde(alias = "porQue")]
    pub reason: Explanation,
    pub base: Vec<Explanation>,
    /// The seat of the ghost that reacts, if the ghosts fight, and the mana it pays: the one it
    /// kept in its turn (`GhostBoard::free_mana`). Catalogue 18: without them nothing is written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub seat: Option<PlayerId>,
    #[serde(default, skip_serializing_if = "is_zero")]
    #[ts(as = "Option<u8>", optional)]
    pub paid: u8,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

/// The card the ghost reacts with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PhantomCard {
    #[serde(alias = "nombre")]
    pub name: String,
    pub scryfall_id: String,
    #[serde(alias = "coste")]
    pub cost: String,
}

/// A why as key + parameters: the screen provides the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Explanation {
    #[serde(alias = "clave")]
    pub key: String,
    pub params: BTreeMap<String, String>,
}

/// What the player decides about a reaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Decision {
    /// "Resolve it": it is applied.
    #[serde(alias = "aceptar")]
    Accept,
    /// "I have a response": it has no effect.
    #[serde(alias = "teniaRespuesta")]
    HadAnswer,
    /// "Does not apply": it is removed.
    #[serde(alias = "noAplica")]
    NotApplicable,
}
