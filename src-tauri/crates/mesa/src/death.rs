//! **Quién está fuera de juego** (G8). Magic no tiene un juez aquí: la mesa
//! solo *avisa* de que alguien llegó a 0 vidas, al límite de veneno o al de
//! daño de un mismo comandante, y es la persona (o quien la sustituye) la que
//! lo confirma con `Accion::Eliminar`. Esto es la cuenta de ese aviso, pura;
//! la pantalla no recalcula nada.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{CardId, PlayerId};
use crate::model::Game;

/// Por qué se ha quedado fuera.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export)]
pub enum Cause {
    /// 0 vidas o menos (la vida compartida del equipo, si la hay).
    #[serde(rename = "vida")]
    Life,
    /// El límite de contadores de veneno (10, de fábrica).
    #[serde(rename = "veneno")]
    Poison,
    /// El límite de daño de un mismo comandante (21), que es de `de`.
    #[serde(rename = "comandante")]
    Commander {
        #[serde(rename = "de")]
        from: PlayerId,
        #[serde(rename = "carta")]
        card: CardId,
    },
}

/// Si `j` ha llegado a un límite y todavía no está eliminado. Varias
/// causas a la vez: la vida manda, luego el veneno y luego el comandante.
pub fn out_of_game(p: &Game, j: PlayerId) -> Option<Cause> {
    let x = p.player(j)?;
    if x.eliminated.is_some() {
        return None;
    }
    let vida = x
        .team
        .and_then(|e| p.teams.iter().find(|q| q.id == e))
        .and_then(|e| e.shared_life)
        .unwrap_or(x.life);
    if vida <= 0 {
        return Some(Cause::Life);
    }
    if x.poison >= p.options.poison_limit {
        return Some(Cause::Poison);
    }
    x.commander_damage
        .iter()
        .filter(|(_, d)| **d >= p.options.commander_damage_limit)
        .max_by_key(|(_, d)| **d)
        .map(|(carta, _)| Cause::Commander {
            from: p.cards.get(carta).map_or(j, |c| c.owner),
            card: *carta,
        })
}
