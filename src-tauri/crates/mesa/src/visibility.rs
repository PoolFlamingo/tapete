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
pub fn open_zone(p: &Game, zona: &ZoneRef, m: Viewer) -> bool {
    if m == Viewer::Everything {
        return true;
    }
    if zona.is_public() {
        return true;
    }
    let yo = m.player();
    match zona {
        ZoneRef::Owned {
            player: jugador,
            zone: Zone::Hand,
        } => {
            yo == Some(*jugador)
                || p.player(*jugador).is_some_and(|j| j.hand_revealed)
                || sees_a_teammates_hand(p, yo, *jugador)
        }
        ZoneRef::Owned {
            player: jugador,
            zone: Zone::Sideboard,
        } => yo == Some(*jugador),
        _ => false,
    }
}

/// Con equipos (y si no se ha hecho privada), un jugador ve la mano de sus
/// compañeros sin que nadie se la enseñe. Un espectador nunca.
pub fn sees_a_teammates_hand(p: &Game, yo: Option<PlayerId>, dueno: PlayerId) -> bool {
    let Some(yo) = yo else { return false };
    if p.variants.private_hands_in_team || yo == dueno {
        return false;
    }
    matches!(p.team_of(yo), Some(e) if p.team_of(dueno) == Some(e))
}

/// Si el mirador conoce la cara de esta carta, que está en `zona`, sitio
/// `indice`.
pub fn sees(p: &Game, c: &Card, zona: &ZoneRef, indice: usize, m: Viewer) -> bool {
    if m == Viewer::Everything {
        return true;
    }
    let yo = m.player();
    let enseñada = c.view_for.includes(yo, c.owner);
    if zona.is_public() {
        return !c.face_down || enseñada;
    }
    if enseñada {
        return true;
    }
    match zona {
        ZoneRef::Owned {
            zone: Zone::Hand | Zone::Sideboard,
            ..
        } => open_zone(p, zona, m),
        ZoneRef::Owned {
            player: jugador,
            zone: Zone::Library,
        } => indice == 0 && p.player(*jugador).is_some_and(|j| j.top_revealed),
        _ => false,
    }
}
