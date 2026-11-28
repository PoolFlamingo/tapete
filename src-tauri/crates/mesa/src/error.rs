//! Why an intent is not valid.
//!
//! It is data, not prose: the screen translates it by its name (the app turns it into
//! `AppError { code: "Rejected", params: { motivo } }`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[ts(export)]
pub enum Rejection {
    /// Something named (card, player, zone, reaction) does not exist or is not where the
    /// action says.
    #[error("does not exist")]
    #[serde(rename = "NoExiste")]
    NotFound,
    /// The actor cannot touch that (cards controlled by someone else, someone else's
    /// library…), unless "Everyone touches everything".
    #[error("not allowed")]
    #[serde(rename = "SinPermiso")]
    NotPermitted,
    /// The zone to take from is empty.
    #[error("empty zone")]
    #[serde(rename = "ZonaVacia")]
    EmptyZone,
    /// Only the active player can do it (passing the turn).
    #[error("out of turn")]
    #[serde(rename = "FueraDeTurno")]
    OutOfTurn,
    /// A number beyond reason (1,000 tokens, 500 characters…).
    #[error("limit")]
    #[serde(rename = "Limite")]
    Limit,
    /// The action makes no sense now (mulligan with the game started, undoing someone
    /// else's…).
    #[error("not possible")]
    #[serde(rename = "NoSePuede")]
    NotAllowed,
}
