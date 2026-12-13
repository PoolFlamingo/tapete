//! **Who sees what.** The visibility rules, in one place.
//!
//! A card is seen if its zone says so or if someone has shown it to them
//! (`Card::view_for`):
//! - library, schemes and planes: no one (except "play with top revealed": the top one,
//!   everyone);
//! - hand and sideboard: the owner (the hand, everyone if they reveal it and, with
//!   teams, their teammates unless `Variants::private_hands_in_team` prevents it);
//! - battlefield, graveyard, exile, command, stack, active plane and schemes in motion:
//!   everyone, except what is face down (that, only whoever `view_for` says: the
//!   controller when playing it face down, no one if it was exiled "hidden").
//!
//! Whoever controls another player's turn (`Turn::controller`) sees, during it, what that player
//! sees.
//!
//! When changing zones, `view_for` goes back to `Nobody` (`apply.rs`).

use crate::ids::PlayerId;
use crate::model::{Card, Game, Zone, ZoneRef};

/// Who is looking at the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewer {
    Player(PlayerId),
    Spectator,
    /// Everything in sight: only the replay of a finished game.
    Everything,
}

impl Viewer {
    pub fn player(&self) -> Option<PlayerId> {
        match self {
            Viewer::Player(j) => Some(*j),
            _ => None,
        }
    }
}

/// Whether the viewer sees which cards are in the zone (even if some is face down). If
/// not, they only know how many there are in that zone.
pub fn open_zone(p: &Game, zone: &ZoneRef, m: Viewer) -> bool {
    if m == Viewer::Everything {
        return true;
    }
    if zone.is_public() {
        return true;
    }
    let me = m.player();
    if let Some(x) = controlled_seat(p, me) {
        if open_zone(p, zone, Viewer::Player(x)) {
            return true;
        }
    }
    match zone {
        ZoneRef::Owned {
            player,
            zone: Zone::Hand,
        } => {
            me == Some(*player)
                || p.player(*player).is_some_and(|j| j.hand_revealed)
                || sees_a_teammates_hand(p, me, *player)
        }
        ZoneRef::Owned {
            player,
            zone: Zone::Sideboard,
        } => me == Some(*player),
        _ => false,
    }
}

/// The player whose turn `me` controls now (Mindslaver, Emrakul): during it `me` sees what that
/// player sees. Never the viewer themselves, so it does not loop.
pub fn controlled_seat(p: &Game, me: Option<PlayerId>) -> Option<PlayerId> {
    let me = me?;
    p.turn
        .controlled_by(me, p.turn.active)
        .then_some(p.turn.active)
}

/// With teams (and unless made private), a player sees their teammates' hands without
/// anyone showing them. A spectator never.
pub fn sees_a_teammates_hand(p: &Game, me: Option<PlayerId>, owner: PlayerId) -> bool {
    let Some(me) = me else { return false };
    if p.variants.private_hands_in_team || me == owner {
        return false;
    }
    matches!(p.team_of(me), Some(e) if p.team_of(owner) == Some(e))
}

/// Whether the viewer knows the face of this card, which is in `zone`, at position
/// `index`.
pub fn sees(p: &Game, c: &Card, zone: &ZoneRef, index: usize, m: Viewer) -> bool {
    if m == Viewer::Everything {
        return true;
    }
    let me = m.player();
    // Whoever controls someone's turn sees what they see (Mindslaver: their hand too).
    if let Some(x) = controlled_seat(p, me) {
        if sees(p, c, zone, index, Viewer::Player(x)) {
            return true;
        }
    }
    let shown = c.view_for.includes(me, c.owner);
    if zone.is_public() {
        return !c.face_down || shown;
    }
    if shown {
        return true;
    }
    match zone {
        ZoneRef::Owned {
            zone: Zone::Hand | Zone::Sideboard,
            ..
        } => open_zone(p, zone, m),
        ZoneRef::Owned {
            player,
            zone: Zone::Library,
        } => index == 0 && p.player(*player).is_some_and(|j| j.top_revealed),
        _ => false,
    }
}
