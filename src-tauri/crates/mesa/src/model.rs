//! **El modelo de la partida**: todo lo que hay en la mesa.
//!
//! Todo es `BTreeMap` y `Vec` (nunca `HashMap`): el JSON de una partida sale
//! siempre igual y su huella (`huella.rs`) se puede comparar entre equipos.
//! Las posiciones son enteros (`Pos`, 0–10.000) por la misma razón.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::format::{Format, Options, Variants};
use crate::ids::{CardId, PlayerId, TeamId};
use crate::sparring::SparringState;

/// Lo más lejos que llega una posición del campo en cada eje.
pub const MAX_POS: u16 = 10_000;

/// La partida entera. La lleva el host y, en red, cada jugador una copia
/// (Fase E): así cualquiera puede pasar a ser el host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: String,
    #[serde(rename = "formato")]
    pub format: Format,
    #[serde(rename = "variantes")]
    pub variants: Variants,
    #[serde(rename = "opciones")]
    pub options: Options,
    /// En el orden de los asientos (el de los turnos).
    #[serde(rename = "jugadores")]
    pub players: Vec<Player>,
    #[serde(rename = "equipos")]
    pub teams: Vec<Team>,
    #[serde(rename = "cartas")]
    pub cards: BTreeMap<CardId, Card>,
    /// El contenido de cada zona, en orden (en la biblioteca, el 0 es la de
    /// arriba; en la pila, el 0 es la de abajo y la última, la de arriba).
    #[serde(with = "zones_as_list")]
    #[serde(rename = "zonas")]
    pub zones: BTreeMap<ZoneRef, Vec<CardId>>,
    #[serde(rename = "turno")]
    pub turn: Turn,
    #[serde(rename = "flechas")]
    pub arrows: Vec<Arrow>,
    #[serde(rename = "bolitas")]
    pub markers: Vec<Marker>,
    /// Las notas de los jugadores (el maná de un tesoro, un recordatorio…).
    /// `skip_serializing_if` para que las partidas y los registros anteriores
    /// no cambien de huella.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "notas")]
    pub notes: Vec<Note>,
    #[serde(rename = "designaciones")]
    pub designations: Designations,
    #[serde(rename = "pausada")]
    pub paused: bool,
    /// La vida del rival imaginado del solitario («Phantom life»).
    #[serde(rename = "fantasma")]
    pub ghost: Option<GhostLife>,
    /// Más rivales imaginados (catálogo v6), para simular una partida de varios:
    /// solo marcadores, el sparring no los mira. Sin ellos no se escribe (la
    /// huella de antes no cambia).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "fantasmasExtra")]
    pub extra_ghosts: Vec<GhostLife>,
    #[serde(default)]
    pub sparring: SparringState,
    /// Mientras alguien no se ha quedado con su mano inicial.
    pub mulligan: Option<MulliganState>,
    /// El `seq` del último evento aplicado.
    pub seq: u64,
    #[serde(rename = "siguienteId")]
    pub next_id: u32,
    #[serde(rename = "fin")]
    pub end: Option<Outcome>,
}

impl Game {
    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.iter().find(|j| j.id == id)
    }

    pub fn player_mut(&mut self, id: PlayerId) -> Option<&mut Player> {
        self.players.iter_mut().find(|j| j.id == id)
    }

    pub fn zone(&self, z: &ZoneRef) -> &[CardId] {
        self.zones.get(z).map_or(&[], |v| v.as_slice())
    }

    /// Dónde está una carta: su zona y su sitio en ella.
    pub fn location(&self, id: CardId) -> Option<(ZoneRef, usize)> {
        self.zones
            .iter()
            .find_map(|(z, v)| v.iter().position(|c| *c == id).map(|i| (*z, i)))
    }

    pub fn team_of(&self, j: PlayerId) -> Option<TeamId> {
        self.player(j).and_then(|x| x.team)
    }

    /// Los rivales de `j` que siguen en pie. Con equipos y sin fuego amigo,
    /// los compañeros no cuentan.
    pub fn opponents(&self, j: PlayerId) -> Vec<PlayerId> {
        let mio = self.team_of(j);
        let fuego_amigo = self.variants.friendly_fire();
        self.players
            .iter()
            .filter(|x| x.id != j && x.eliminated.is_none())
            .filter(|x| fuego_amigo || mio.is_none() || x.team != mio)
            .map(|x| x.id)
            .collect()
    }
}

/// Una zona de un jugador o una de la mesa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export)]
pub enum ZoneRef {
    #[serde(rename = "de")]
    Owned {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "zona")]
        zone: Zone,
    },
    #[serde(rename = "comun")]
    Common {
        #[serde(rename = "zona")]
        zone: SharedZone,
    },
}

impl ZoneRef {
    pub fn from(player: PlayerId, zone: Zone) -> Self {
        ZoneRef::Owned { player, zone }
    }

    pub fn common(zone: SharedZone) -> Self {
        ZoneRef::Common { zone }
    }

    pub fn player(&self) -> Option<PlayerId> {
        match self {
            ZoneRef::Owned {
                player: jugador, ..
            } => Some(*jugador),
            ZoneRef::Common { .. } => None,
        }
    }

    pub fn is(&self, z: Zone) -> bool {
        matches!(self, ZoneRef::Owned { zone: zona, .. } if *zona == z)
    }

    pub fn is_battlefield(&self) -> bool {
        self.is(Zone::Battlefield)
    }

    /// Zonas a la vista de todos (salvo lo que esté boca abajo).
    pub fn is_public(&self) -> bool {
        match self {
            ZoneRef::Owned { zone: zona, .. } => matches!(
                zona,
                Zone::Battlefield
                    | Zone::Graveyard
                    | Zone::Exile
                    | Zone::Command
                    | Zone::OngoingSchemes
            ),
            ZoneRef::Common { zone: zona } => {
                matches!(zona, SharedZone::Stack | SharedZone::ActivePlane)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Zone {
    #[serde(rename = "biblioteca")]
    Library,
    #[serde(rename = "mano")]
    Hand,
    #[serde(rename = "campo")]
    Battlefield,
    #[serde(rename = "cementerio")]
    Graveyard,
    #[serde(rename = "exilio")]
    Exile,
    #[serde(rename = "mando")]
    Command,
    #[serde(rename = "banquillo")]
    Sideboard,
    /// El mazo de planes del archienemigo.
    #[serde(rename = "planes")]
    Schemes,
    #[serde(rename = "planesEnMarcha")]
    OngoingSchemes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SharedZone {
    #[serde(rename = "pila")]
    Stack,
    /// El mazo común de planos (Planechase).
    #[serde(rename = "planos")]
    Planes,
    #[serde(rename = "planoActivo")]
    ActivePlane,
}

/// Un contador cuyo tipo empieza por esto es **temporal**: se pierde al
/// terminar el turno (`aplicar::pasar_turno`). Es una convención del tipo (que
/// es texto libre), así que no hay acción nueva ni cambia `VERSION_CATALOGO`.
pub const TEMP_PREFIX: char = '~';

/// Una carta sobre la mesa (o una habilidad en la pila).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: CardId,
    #[serde(rename = "dueno")]
    pub owner: PlayerId,
    #[serde(rename = "controlador")]
    pub controller: PlayerId,
    #[serde(rename = "origen")]
    pub origin: CardOrigin,
    /// La cara que se ve (0 = la de delante).
    #[serde(rename = "cara")]
    pub face: u8,
    #[serde(rename = "girada")]
    pub tapped: bool,
    #[serde(rename = "bocaAbajo")]
    pub face_down: bool,
    #[serde(rename = "faseFuera")]
    pub phased_out: bool,
    #[serde(rename = "noEndereza")]
    pub does_not_untap: bool,
    #[serde(rename = "contadores")]
    pub counters: BTreeMap<String, i32>,
    /// Los «Keyword counters» (Flying, Haste…).
    #[serde(rename = "palabrasClave")]
    pub keywords: BTreeSet<String>,
    #[serde(rename = "etiquetas")]
    pub labels: Vec<Label>,
    pub pt: Pt,
    #[serde(rename = "adjuntaA")]
    pub attached_to: Option<CardId>,
    /// Solo en el campo.
    pub pos: Option<Pos>,
    /// Orden de pintado en el campo (la última movida, encima).
    pub z: u32,
    /// Quién conoce la cara además de lo que diga su zona (`visibilidad.rs`).
    #[serde(rename = "vistaPor")]
    pub view_for: Visibility,
    #[serde(rename = "resaltada")]
    pub highlighted: Option<u8>,
    #[serde(rename = "esFicha")]
    pub is_token: bool,
    #[serde(rename = "copiaDe")]
    pub copy_of: Option<CardId>,
    /// Un montón de fichas iguales es una sola carta con `cantidad > 1`.
    #[serde(rename = "cantidad")]
    pub amount: u32,
    /// Bajo qué carta se pinta: un montón de cartas de verdad, o lo exiliado
    /// por una carta (impulsos).
    #[serde(rename = "agrupadaBajo")]
    pub grouped_under: Option<CardId>,
    /// La ronda en que llegó a su zona (el separador «Antes»).
    #[serde(rename = "llegoEnRonda")]
    pub entered_round: u32,
    /// Una habilidad en la pila: el texto, y `origen` es el de la carta que
    /// la generó. Desaparece al salir de la pila.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "habilidad")]
    pub ability: Option<String>,
    /// Con el control robado «hasta el final del turno»: a quién vuelve al
    /// pasar el turno. `skip_serializing_if` para que las partidas y los
    /// registros anteriores no cambien de huella.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "devolverA")]
    pub return_to: Option<PlayerId>,
}

impl Card {
    pub fn is_new(id: CardId, owner: PlayerId, origin: CardOrigin) -> Self {
        Card {
            id,
            owner,
            controller: owner,
            origin,
            face: 0,
            tapped: false,
            face_down: false,
            phased_out: false,
            does_not_untap: false,
            counters: BTreeMap::new(),
            keywords: BTreeSet::new(),
            labels: Vec::new(),
            pt: Pt::default(),
            attached_to: None,
            pos: None,
            z: 0,
            view_for: Visibility::Nobody,
            highlighted: None,
            is_token: false,
            copy_of: None,
            amount: 1,
            grouped_under: None,
            entered_round: 0,
            ability: None,
            return_to: None,
        }
    }

    /// Lo que pierde al salir del campo.
    pub fn clear_battlefield_state(&mut self) {
        self.tapped = false;
        self.phased_out = false;
        self.does_not_untap = false;
        self.return_to = None;
        self.counters.clear();
        self.keywords.clear();
        self.labels.clear();
        self.pt = Pt::default();
        self.attached_to = None;
        self.pos = None;
        self.highlighted = None;
        self.grouped_under = None;
        self.controller = self.owner;
    }
}

/// De dónde sale una carta: lo que la app sabe de ella al empezar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardOrigin {
    /// El id de la `DeckCard` del deck (vacío en las fichas libres).
    #[serde(rename = "cartaDeck")]
    pub deck_card: String,
    #[serde(rename = "nombre")]
    pub name: String,
    /// Una imagen por cara.
    #[serde(rename = "caras")]
    pub faces: Vec<ImageRef>,
    #[serde(rename = "dorso")]
    pub back: ImageRef,
    pub scryfall_id: Option<String>,
    pub info: CardInfo,
}

/// Lo mínimo de una carta para buscar, organizar, las ayudas y el sparring.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardInfo {
    #[serde(rename = "tipo")]
    pub kind: Option<String>,
    /// El cmc × 10, para no usar coma flotante.
    #[serde(rename = "cmcDecimas")]
    pub cmc_tenths: Option<u16>,
    #[serde(rename = "coste")]
    pub cost: Option<String>,
    #[serde(rename = "colores")]
    pub colors: Vec<char>,
    #[serde(rename = "esTierra")]
    pub is_land: bool,
    #[serde(rename = "esCriatura")]
    pub is_creature: bool,
    #[serde(rename = "esLegendaria")]
    pub is_legendary: bool,
    #[serde(rename = "fuerza")]
    pub power: Option<String>,
    #[serde(rename = "resistencia")]
    pub toughness: Option<String>,
    #[serde(rename = "lealtad")]
    pub loyalty: Option<String>,
    #[serde(rename = "palabrasClave")]
    pub keywords: Vec<String>,
    /// `ramp`, `draw`, `removal`… (`proxy_core::stats::funciones`).
    #[serde(rename = "funciones")]
    pub roles: Vec<String>,
    /// El «+N/+N» fijo de un aura o un equipo (nunca «por cada»).
    #[serde(rename = "bonoFijo")]
    pub flat_bonus: Option<(i32, i32)>,
    #[serde(rename = "esComandante")]
    pub is_commander: bool,
}

impl CardInfo {
    fn type_has(&self, palabra: &str) -> bool {
        self.kind
            .as_deref()
            .is_some_and(|t| t.to_lowercase().contains(&palabra.to_lowercase()))
    }

    /// Lo que se queda en el campo al resolverse.
    pub fn is_permanent(&self) -> bool {
        self.is_land
            || self.is_creature
            || [
                "artifact",
                "enchantment",
                "planeswalker",
                "battle",
                "creature",
                "land",
            ]
            .iter()
            .any(|t| self.type_has(t))
    }

    pub fn is_saga(&self) -> bool {
        self.type_has("saga")
    }

    pub fn has_type(&self, palabra: &str) -> bool {
        self.type_has(palabra)
    }

    pub fn cmc(&self) -> u16 {
        self.cmc_tenths.unwrap_or(0) / 10
    }
}

/// Una imagen de una cara.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export)]
pub enum ImageRef {
    /// Sin retoques: los demás la bajan de `cards.scryfall.io` (`url`).
    Scryfall {
        id: String,
        #[serde(rename = "cara")]
        face: u8,
        url: String,
    },
    /// La imagen final preparada por la app (propia, retocada o diseñada).
    #[serde(rename = "propia")]
    Custom {
        sha256: String,
        #[serde(rename = "ancho")]
        width: u32,
        #[serde(rename = "alto")]
        height: u32,
    },
    /// El reverso de la app.
    #[serde(rename = "generica")]
    Generic,
}

/// Quién conoce la cara de una carta además de lo que diga su zona.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", content = "jugadores", rename_all = "camelCase")]
#[ts(export)]
pub enum Visibility {
    #[serde(rename = "nadie")]
    Nobody,
    #[serde(rename = "dueno")]
    Owner,
    #[serde(rename = "todos")]
    Everyone,
    #[serde(rename = "jugadores")]
    Players(Vec<PlayerId>),
}

impl Visibility {
    pub fn includes(&self, m: Option<PlayerId>, dueno: PlayerId) -> bool {
        match self {
            Visibility::Nobody => false,
            Visibility::Everyone => true,
            Visibility::Owner => m == Some(dueno),
            Visibility::Players(v) => m.is_some_and(|m| v.contains(&m)),
        }
    }

    /// Añade un jugador a los que la conocen.
    pub fn with(&self, j: PlayerId, dueno: PlayerId) -> Visibility {
        match self {
            Visibility::Everyone => Visibility::Everyone,
            Visibility::Nobody => Visibility::Players(vec![j]),
            Visibility::Owner if j == dueno => Visibility::Owner,
            Visibility::Owner => Visibility::Players(vec![dueno, j]),
            Visibility::Players(v) => {
                let mut v = v.clone();
                if !v.contains(&j) {
                    v.push(j);
                    v.sort();
                }
                Visibility::Players(v)
            }
        }
    }

    /// Quita un jugador de los que la conocen.
    pub fn without(&self, j: PlayerId, dueno: PlayerId) -> Visibility {
        match self {
            Visibility::Owner if j == dueno => Visibility::Nobody,
            Visibility::Players(v) => {
                let v: Vec<PlayerId> = v.iter().copied().filter(|x| *x != j).collect();
                if v.is_empty() {
                    Visibility::Nobody
                } else {
                    Visibility::Players(v)
                }
            }
            otra => otra.clone(),
        }
    }
}

/// Un punto del campo de un jugador, de 0 a `POS_MAX` en cada eje.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Pos {
    pub x: u16,
    pub y: u16,
}

impl Pos {
    pub fn is_new(x: u16, y: u16) -> Self {
        Pos {
            x: x.min(MAX_POS),
            y: y.min(MAX_POS),
        }
    }
}

/// Una etiqueta de texto sobre una carta (≤ 20 caracteres, 16 colores).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Label {
    #[serde(rename = "texto")]
    pub text: String,
    pub color: u8,
}

/// Las filas del diálogo de fuerza/resistencia. La base sale de
/// `InfoCarta`; los +1/+1, de `contadores`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Pt {
    #[serde(rename = "otros")]
    pub others: (i32, i32),
    /// Se borra al pasar el turno.
    #[serde(rename = "hastaFinDeTurno")]
    pub until_end_of_turn: (i32, i32),
    /// Tapa todo lo demás.
    #[serde(rename = "fijo")]
    pub fixed: Option<(i32, i32)>,
}

/// Una nota que apunta un jugador para acordarse de algo: el maná que dejó
/// sacrificar un tesoro, un efecto hasta el final del turno…
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Note {
    pub id: u32,
    #[serde(rename = "autor")]
    pub author: PlayerId,
    #[serde(rename = "texto")]
    pub text: String,
    /// Se borra sola al terminar el turno (como los contadores `~`).
    #[serde(rename = "temporal")]
    pub temporary: bool,
    /// Solo la ve su autor.
    #[serde(rename = "privada")]
    pub private: bool,
    /// La carta del campo a la que va atada (se suelta sola si la carta sale
    /// del campo). Catálogo v4; `skip_serializing_if` para que las partidas
    /// anteriores no cambien de huella.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "carta")]
    pub card: Option<CardId>,
}

impl Note {
    /// Si la ve este mirador. Ni siquiera «todo a la vista» (la repetición)
    /// enseña las privadas: son de quien las escribió.
    pub fn sees_it(&self, yo: Option<PlayerId>) -> bool {
        !self.private || yo == Some(self.author)
    }
}

/// Un «Place marker»: una bolita de color en un punto del campo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Marker {
    pub id: u32,
    #[serde(rename = "campoDe")]
    pub battlefield_of: PlayerId,
    pub pos: Pos,
    /// Uno de 16 colores.
    pub color: u8,
    #[serde(rename = "tamano")]
    pub size: Size,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Size {
    S,
    M,
    L,
}

/// Cuántos rivales imaginados puede haber a la vez (una mesa llega a 10 jugadores).
pub const MAX_GHOSTS: usize = 9;

/// La vida del rival imaginado del solitario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GhostLife {
    #[serde(rename = "vida")]
    pub life: i32,
    #[serde(rename = "danoComandante")]
    pub commander_damage: BTreeMap<CardId, i32>,
    pub visible: bool,
    /// Catálogo v4; sin veneno no se escribe (la huella de antes no cambia).
    #[serde(default, skip_serializing_if = "is_zero")]
    #[serde(rename = "veneno")]
    pub poison: i32,
}

fn is_zero(n: &i32) -> bool {
    *n == 0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub id: PlayerId,
    #[serde(rename = "nombre")]
    pub name: String,
    /// Color CSS (`#e11d48`).
    pub color: String,
    #[serde(rename = "equipo")]
    pub team: Option<TeamId>,
    #[serde(rename = "vida")]
    pub life: i32,
    #[serde(rename = "veneno")]
    pub poison: i32,
    /// Los «trackers»: energía, experiencia, tormenta, maná…
    #[serde(rename = "contadores")]
    pub counters: BTreeMap<String, i32>,
    #[serde(rename = "danoComandante")]
    pub commander_damage: BTreeMap<CardId, i32>,
    /// Veces lanzado cada comandante (el impuesto es 2 × eso).
    #[serde(rename = "lanzamientos")]
    pub cast_count: BTreeMap<CardId, u32>,
    /// Comandantes «sin coste extra».
    #[serde(rename = "sinCosteExtra")]
    pub no_extra_cost: BTreeSet<CardId>,
    #[serde(rename = "tapete")]
    pub playmat: Option<ImageRef>,
    pub mulligans: u8,
    #[serde(rename = "eliminado")]
    pub eliminated: Option<Elimination>,
    #[serde(rename = "manoRevelada")]
    pub hand_revealed: bool,
    #[serde(rename = "deArribaRevelada")]
    pub top_revealed: bool,
    #[serde(rename = "senal")]
    pub signal: Option<Signal>,
    /// Las fichas de la sección de fichas del deck.
    #[serde(rename = "fichas")]
    pub tokens: Vec<CardOrigin>,
    /// El reverso de su deck.
    #[serde(rename = "dorso")]
    pub back: ImageRef,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Elimination {
    #[serde(rename = "ronda")]
    pub round: u32,
    #[serde(rename = "por")]
    pub by: Option<PlayerId>,
}

/// Las señales de prioridad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Signal {
    #[serde(rename = "sinRespuesta")]
    NoResponse,
    #[serde(rename = "espera")]
    Wait,
    #[serde(rename = "pensando")]
    Thinking,
    #[serde(rename = "ausente")]
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Team {
    pub id: TeamId,
    #[serde(rename = "nombre")]
    pub name: String,
    pub color: String,
    #[serde(rename = "vidaCompartida")]
    pub shared_life: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Turn {
    /// 0 mientras dura el mulligan.
    #[serde(rename = "numero")]
    pub number: u32,
    #[serde(rename = "ronda")]
    pub round: u32,
    #[serde(rename = "activo")]
    pub active: PlayerId,
    /// El que empezó (cuando le vuelve a tocar, sube la ronda).
    #[serde(rename = "primero")]
    pub first: PlayerId,
    /// Hora del host al empezar el turno.
    #[ts(type = "number")]
    #[serde(rename = "desdeMs")]
    pub since_ms: u64,
    /// Turnos extra pendientes, en orden.
    pub extra: Vec<PlayerId>,
    /// Tiradas del dado planar en este turno (la siguiente cuesta eso).
    #[serde(rename = "tiradasPlanar")]
    pub planar_rolls: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Designations {
    #[serde(rename = "monarca")]
    pub monarch: Option<PlayerId>,
    #[serde(rename = "iniciativa")]
    pub initiative: Option<PlayerId>,
    #[serde(rename = "bendicion")]
    pub blessing: Vec<PlayerId>,
    #[serde(rename = "diaNoche")]
    pub day_night: Option<DayNight>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DayNight {
    #[serde(rename = "dia")]
    Day,
    #[serde(rename = "noche")]
    Night,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Arrow {
    #[serde(rename = "de")]
    pub from: Endpoint,
    #[serde(rename = "a")]
    pub to: Endpoint,
    #[serde(rename = "tipo")]
    pub kind: ArrowKind,
    /// Del color del que la puso.
    #[serde(rename = "deJugador")]
    pub of_player: PlayerId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", content = "id", rename_all = "camelCase")]
#[ts(export)]
pub enum Endpoint {
    #[serde(rename = "carta")]
    Card(CardId),
    #[serde(rename = "jugador")]
    Player(PlayerId),
    /// El rival imaginado del solitario (catálogo v4).
    #[serde(rename = "fantasma")]
    Ghost,
    /// Uno de los otros rivales imaginados, por su sitio en `fantasmas_extra` (v6).
    #[serde(rename = "otroFantasma")]
    OtherGhost(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ArrowKind {
    #[serde(rename = "ataque")]
    Attack,
    #[serde(rename = "objetivo")]
    Target,
}

/// Quién se ha quedado ya con su mano.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MulliganState {
    #[serde(rename = "decididos")]
    pub decided: Vec<PlayerId>,
}

/// Cómo acabó la partida.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Outcome {
    /// Varios = empate o un equipo.
    #[serde(rename = "ganadores")]
    pub winners: Vec<PlayerId>,
    #[serde(rename = "como")]
    pub how: WinMethod,
    #[serde(rename = "nota")]
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WinMethod {
    #[serde(rename = "combate")]
    Combat,
    Combo,
    #[serde(rename = "comandante")]
    Commander,
    #[serde(rename = "veneno")]
    Poison,
    #[serde(rename = "moler")]
    Mill,
    #[serde(rename = "alternativa")]
    Alternate,
    #[serde(rename = "noCombate")]
    NonCombat,
    #[serde(rename = "concesion")]
    Concession,
    #[serde(rename = "empate")]
    Draw,
}

/// `zonas` como lista de pares: un `RefZona` no puede ser clave de un
/// objeto JSON.
mod zones_as_list {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::ZoneRef;
    use crate::ids::CardId;

    pub fn serialize<S: Serializer>(
        m: &BTreeMap<ZoneRef, Vec<CardId>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        let v: Vec<(&ZoneRef, &Vec<CardId>)> = m.iter().collect();
        v.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<BTreeMap<ZoneRef, Vec<CardId>>, D::Error> {
        let v: Vec<(ZoneRef, Vec<CardId>)> = Vec::deserialize(d)?;
        Ok(v.into_iter().collect())
    }
}
