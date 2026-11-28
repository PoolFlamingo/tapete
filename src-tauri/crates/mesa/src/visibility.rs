//! **Quién ve qué.** Las reglas de visibilidad, en un solo sitio.
//!
//! Una carta se ve si lo dice su zona o si alguien se la ha enseñado
//! (`Carta::vista_por`):
//! - biblioteca, planes y planos: nadie (salvo «de arriba revelada»: la de
//!   arriba, todos);
//! - mano y banquillo: el dueño (la mano, todos si la revela y, con equipos,
//!   sus compañeros salvo que `Variantes::mano_privada_en_equipo` lo impida);
//! - campo, cementerio, exilio, mando, pila, plano activo y planes en
//!   marcha: todos, salvo lo que esté boca abajo (eso, solo quien diga
//!   `vista_por`: el controlador al jugarla boca abajo, nadie si se exilió
//!   «oculta»).
//!
//! Al cambiar de zona, `vista_por` vuelve a `Nadie` (`aplicar.rs`).

use crate::ids::PlayerId;
use crate::model::{Card, Game, Zone, ZoneRef};

/// Quién mira la mesa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewer {
    Player(PlayerId),
    Spectator,
    /// Todo a la vista: solo la repetición de una partida terminada.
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

/// Si el mirador ve qué cartas hay en la zona (aunque alguna esté boca
/// abajo). Si no, de esa zona solo sabe cuántas hay.
pub fn open_zone(p: &Game, zone: &ZoneRef, m: Viewer) -> bool {
    if m == Viewer::Everything {
        return true;
    }
    if zone.is_public() {
        return true;
    }
    let me = m.player();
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

/// Con equipos (y si no se ha hecho privada), un jugador ve la mano de sus
/// compañeros sin que nadie se la enseñe. Un espectador nunca.
pub fn sees_a_teammates_hand(p: &Game, me: Option<PlayerId>, owner: PlayerId) -> bool {
    let Some(me) = me else { return false };
    if p.variants.private_hands_in_team || me == owner {
        return false;
    }
    matches!(p.team_of(me), Some(e) if p.team_of(owner) == Some(e))
}

/// Si el mirador conoce la cara de esta carta, que está en `zona`, sitio
/// `indice`.
pub fn sees(p: &Game, c: &Card, zone: &ZoneRef, index: usize, m: Viewer) -> bool {
    if m == Viewer::Everything {
        return true;
    }
    let me = m.player();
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
