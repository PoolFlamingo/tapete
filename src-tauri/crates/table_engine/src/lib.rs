//! **The game table engine.**
//!
//! What it is: the account of a game of Magic as on the kitchen table. It knows where
//! each card is and what has been done to it (tapped, counters, face down…), records
//! each action as an event, decides the randomness (shuffling, dice) and tells each
//! player what they can see.
//!
//! What it is not: a judge. 🛑 There are no Magic rules (no mana, no phases, no legal
//! targets): it only checks that the action makes sense (the card exists, the actor may
//! touch it) and offers helpers that can be turned off (drawing and untapping at the start
//! of the turn, the commander tax, and the combat assistance of `combat`, which proposes the
//! account of a combat and only warns of an illegal block).
//!
//! Pure and deterministic, like `tapete-core`: no Tauri, no network, no database, no
//! clock and no outside randomness. The cycle is always the same:
//!
//! `Intent` → `resolve` → `Event` → `apply` → `Game` → `view`
//!
//! and the same event log serves solo play, the network, undo and replay.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod absence;
pub mod action;
pub mod apply;
pub mod combat;
pub mod death;
pub mod error;
pub mod fingerprint;
pub mod format;
pub mod ghosts;
pub mod ids;
pub mod legacy;
pub mod linked;
pub mod list;
pub mod log;
pub mod loyalty;
pub mod matches;
pub mod model;
pub mod random;
pub mod resolve;
pub mod setup;
pub mod sparring;
pub mod summary;
pub mod view;
pub mod visibility;

pub use action::{Action, Change, Event, Intent, CATALOG_VERSION};
pub use apply::{apply, Touched};
pub use death::{out_of_game, Cause};
pub use error::Rejection;
pub use fingerprint::fingerprint;
pub use ids::{CardId, PlayerId, TeamId};
pub use log::{Log, UndoMode};
pub use model::Game;
pub use random::Rng;
pub use resolve::resolve;
pub use summary::{summarize, GameSummary, Placing};
pub use view::{patch, view, TableView, ViewPatch};
pub use visibility::Viewer;
