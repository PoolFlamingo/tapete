//! Por qué una intención no vale.
//!
//! Es un dato, no prosa: la pantalla lo traduce por su nombre (la app lo
//! convierte en `AppError { code: "Rejected", params: { motivo } }`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, thiserror::Error)]
#[ts(export)]
pub enum Rejection {
    /// Algo de lo nombrado (carta, jugador, zona, reacción) no existe o no
    /// está donde la acción dice.
    #[error("no existe")]
    #[serde(rename = "NoExiste")]
    NotFound,
    /// El actor no puede tocar eso (las cartas que controla otro, la
    /// biblioteca de otro…), salvo con «Todos tocan todo».
    #[error("sin permiso")]
    #[serde(rename = "SinPermiso")]
    NotPermitted,
    /// La zona de la que se quiere sacar está vacía.
    #[error("zona vacía")]
    #[serde(rename = "ZonaVacia")]
    EmptyZone,
    /// Solo el jugador activo puede hacerlo (pasar el turno).
    #[error("fuera de turno")]
    #[serde(rename = "FueraDeTurno")]
    OutOfTurn,
    /// Un número fuera de lo razonable (1.000 fichas, 500 caracteres…).
    #[error("límite")]
    #[serde(rename = "Limite")]
    Limit,
    /// La acción no tiene sentido ahora (mulligan con la partida empezada,
    /// deshacer lo de otro…).
    #[error("no se puede")]
    #[serde(rename = "NoSePuede")]
    NotAllowed,
}
