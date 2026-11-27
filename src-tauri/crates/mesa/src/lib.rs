//! **El motor de la mesa de juego.**
//!
//! Qué es: la cuenta de una partida de Magic como en la mesa de la cocina.
//! Sabe dónde está cada carta y qué se le ha hecho (girada, contadores,
//! boca abajo…), apunta cada acción como un evento, decide el azar
//! (barajar, dados) y le dice a cada jugador qué puede ver.
//!
//! Qué no es: un juez. 🛑 No hay reglas de Magic (ni maná, ni fases, ni
//! objetivos legales, ni combate): solo comprueba que la acción tenga
//! sentido (la carta existe, el actor puede tocarla) y ofrece ayudas que se
//! pueden apagar (robar y enderezar al empezar el turno, el impuesto del
//! comandante).
//!
//! Puro y determinista, como `proxy-core`: sin Tauri, sin red, sin base de
//! datos, sin reloj y sin azar de fuera. El ciclo es siempre el mismo:
//!
//! `Intencion` → `resolver` → `Evento` → `aplicar` → `Partida` → `vista`
//!
//! y el mismo registro de eventos sirve para el solitario, la red, deshacer
//! y la repetición.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod absence;
pub mod action;
pub mod apply;
pub mod death;
pub mod error;
pub mod fingerprint;
pub mod format;
pub mod ids;
pub mod list;
pub mod log;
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
