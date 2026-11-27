//! **Lo que se hace por quien se ha ido** (G8): en el mulligan, quedarse con
//! la mano que tiene. Puro, como el resto: lo manda el anfitrión en nombre
//! del jugador ausente (`Sesion::suplir`).

use crate::action::Action;
use crate::format::MulliganMode;
use crate::ids::PlayerId;
use crate::model::{Game, Zone, ZoneRef};

/// Cuántas cartas van al fondo al quedarse (`None`: las que se quieran).
pub fn bottoms_owed(modo: MulliganMode, mulligans: u8) -> Option<usize> {
    match modo {
        MulliganMode::London => Some(usize::from(mulligans)),
        MulliganMode::LondonFirstFree => Some(usize::from(mulligans.saturating_sub(1))),
        MulliganMode::Friendly => Some(0),
        MulliganMode::Free => None,
    }
}

/// «Quedarse con la mano» por `j`, si la partida está en el mulligan y aún no
/// ha decidido: las últimas cartas de la mano van al fondo si le tocan.
pub fn default_keep(p: &Game, j: PlayerId) -> Option<Action> {
    let m = p.mulligan.as_ref()?;
    let x = p.player(j)?;
    if x.eliminated.is_some() || m.decided.contains(&j) {
        return None;
    }
    let mano = p.zone(&ZoneRef::from(j, Zone::Hand));
    let toca = bottoms_owed(p.options.mulligan, x.mulligans).map_or(0, |t| t.min(mano.len()));
    Some(Action::KeepHand {
        to_bottom: mano[mano.len() - toca..].to_vec(),
    })
}
