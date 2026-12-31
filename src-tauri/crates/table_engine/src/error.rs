//! Why an intent is not valid.
//!
//! It is data, not prose: the screen translates it by its name (the app turns it into
//! `AppError { code: "Rejected", params: { reason } }`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[ts(export)]
pub enum Rejection {
    /// Something named (card, player, zone, reaction) does not exist or is not where the
    /// action says.
    #[error("does not exist")]
    #[serde(alias = "NoExiste")]
    NotFound,
    /// The actor cannot touch that (cards controlled by someone else, someone else's
    /// library…), unless "Everyone touches everything".
    #[error("not allowed")]
    #[serde(alias = "SinPermiso")]
    NotPermitted,
    /// The zone to take from is empty.
    #[error("empty zone")]
    #[serde(alias = "ZonaVacia")]
    EmptyZone,
    /// Only the active player can do it (passing the turn).
    #[error("out of turn")]
    #[serde(alias = "FueraDeTurno")]
    OutOfTurn,
    /// A number beyond reason (1,000 tokens, 500 characters…).
    #[error("limit")]
    #[serde(alias = "Limite")]
    Limit,
    /// The action makes no sense now (mulligan with the game started, undoing someone
    /// else's…).
    #[error("not possible")]
    #[serde(alias = "NoSePuede")]
    NotAllowed,
    /// Another player controls this turn of the actor (Mindslaver, Emrakul): online the actor
    /// only talks, writes notes or ends the control. Catalogue v11.
    #[error("turn controlled")]
    TurnControlled,
    /// The game is paused: until someone resumes it nothing moves (`Action::goes_on_paused`).
    #[error("paused")]
    Paused,
    /// This planeswalker has already used a loyalty ability this turn. Catalogue v19.
    #[error("loyalty used")]
    LoyaltyUsed,
}
