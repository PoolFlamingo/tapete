//! **What is done for someone who has left** (G8): in the mulligan, keeping the hand
//! they have. Pure, like the rest: the host sends it on behalf of the absent player
//! (`Session::act_for`).

use crate::action::Action;
use crate::format::MulliganMode;
use crate::ids::PlayerId;
use crate::model::{Game, Zone, ZoneRef};

/// How many cards go to the bottom when keeping (`None`: as many as wanted).
pub fn bottoms_owed(mode: MulliganMode, mulligans: u8) -> Option<usize> {
    match mode {
        MulliganMode::London => Some(usize::from(mulligans)),
        MulliganMode::LondonFirstFree => Some(usize::from(mulligans.saturating_sub(1))),
        MulliganMode::Friendly => Some(0),
        MulliganMode::Free => None,
    }
}

/// "Keep the hand" for `j`, if the game is in the mulligan and they have not decided
/// yet: the last cards of the hand go to the bottom if they owe any.
pub fn default_keep(p: &Game, j: PlayerId) -> Option<Action> {
    let m = p.mulligan.as_ref()?;
    let x = p.player(j)?;
    if x.eliminated.is_some() || m.decided.contains(&j) {
        return None;
    }
    let hand = p.zone(&ZoneRef::from(j, Zone::Hand));
    let touches = bottoms_owed(p.options.mulligan, x.mulligans).map_or(0, |t| t.min(hand.len()));
    Some(Action::KeepHand {
        to_bottom: hand[hand.len() - touches..].to_vec(),
    })
}
