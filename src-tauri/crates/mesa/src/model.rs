//! **The game model**: everything on the table.
//!
//! Everything is `BTreeMap` and `Vec` (never `HashMap`): a game's JSON always comes out
//! the same and its fingerprint (`fingerprint.rs`) can be compared between machines.
//! Positions are integers (`Pos`, 0–10,000) for the same reason.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::format::{Format, Options, Variants};
use crate::ids::{CardId, PlayerId, TeamId};
use crate::sparring::SparringState;

/// The furthest a battlefield position reaches on each axis.
pub const MAX_POS: u16 = 10_000;

/// The whole game. The host keeps it and, over the network, each player a copy
/// (Phase E): that way anyone can become the host.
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
    /// In seat order (the turn order).
    #[serde(rename = "jugadores")]
    pub players: Vec<Player>,
    #[serde(rename = "equipos")]
    pub teams: Vec<Team>,
    #[serde(rename = "cartas")]
    pub cards: BTreeMap<CardId, Card>,
    /// The content of each zone, in order (in the library, 0 is the top one; on the stack,
    /// 0 is the bottom one and the last, the top one).
    #[serde(with = "zones_as_list")]
    #[serde(rename = "zonas")]
    pub zones: BTreeMap<ZoneRef, Vec<CardId>>,
    #[serde(rename = "turno")]
    pub turn: Turn,
    #[serde(rename = "flechas")]
    pub arrows: Vec<Arrow>,
    #[serde(rename = "bolitas")]
    pub markers: Vec<Marker>,
    /// The players' notes (the mana from a treasure, a reminder…).
    /// `skip_serializing_if` so that earlier games and logs do not change fingerprint.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "notas")]
    pub notes: Vec<Note>,
    #[serde(rename = "designaciones")]
    pub designations: Designations,
    #[serde(rename = "pausada")]
    pub paused: bool,
    /// The life of the imagined opponent in solo play ("Phantom life").
    #[serde(rename = "fantasma")]
    pub ghost: Option<GhostLife>,
    /// More imagined opponents (catalogue v6), to simulate a multiplayer game: just
    /// trackers, the sparring does not look at them. Without them nothing is written (the
    /// earlier fingerprint does not change).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "fantasmasExtra")]
    pub extra_ghosts: Vec<GhostLife>,
    #[serde(default)]
    pub sparring: SparringState,
    /// While someone has not kept their opening hand.
    pub mulligan: Option<MulliganState>,
    /// The `seq` of the last applied event.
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

    /// Where a card is: its zone and its place in it.
    pub fn location(&self, id: CardId) -> Option<(ZoneRef, usize)> {
        self.zones
            .iter()
            .find_map(|(z, v)| v.iter().position(|c| *c == id).map(|i| (*z, i)))
    }

    pub fn team_of(&self, j: PlayerId) -> Option<TeamId> {
        self.player(j).and_then(|x| x.team)
    }

    /// `j`'s opponents that are still standing. With teams and without friendly fire,
    /// teammates do not count.
    pub fn opponents(&self, j: PlayerId) -> Vec<PlayerId> {
        let mine = self.team_of(j);
        let friendly_fire = self.variants.friendly_fire();
        self.players
            .iter()
            .filter(|x| x.id != j && x.eliminated.is_none())
            .filter(|x| friendly_fire || mine.is_none() || x.team != mine)
            .map(|x| x.id)
            .collect()
    }
}

/// A player's zone or one of the table's.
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
            ZoneRef::Owned { player, .. } => Some(*player),
            ZoneRef::Common { .. } => None,
        }
    }

    pub fn is(&self, z: Zone) -> bool {
        matches!(self, ZoneRef::Owned { zone: zona, .. } if *zona == z)
    }

    pub fn is_battlefield(&self) -> bool {
        self.is(Zone::Battlefield)
    }

    /// Zones in everyone's sight (except what is face down).
    pub fn is_public(&self) -> bool {
        match self {
            ZoneRef::Owned { zone, .. } => matches!(
                zone,
                Zone::Battlefield
                    | Zone::Graveyard
                    | Zone::Exile
                    | Zone::Command
                    | Zone::OngoingSchemes
            ),
            ZoneRef::Common { zone } => {
                matches!(zone, SharedZone::Stack | SharedZone::ActivePlane)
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
    /// The archenemy's scheme deck.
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
    /// The shared plane deck (Planechase).
    #[serde(rename = "planos")]
    Planes,
    #[serde(rename = "planoActivo")]
    ActivePlane,
}

/// A counter whose kind starts with this is **temporary**: it is lost at the end of the
/// turn (`apply::pass_turn`). It is a convention of the kind (which is free text), so
/// there is no new action and `CATALOG_VERSION` does not change.
pub const TEMP_PREFIX: char = '~';

/// A card on the table (or an ability on the stack).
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
    /// The face that is seen (0 = the front).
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
    /// The "Keyword counters" (Flying, Haste…).
    #[serde(rename = "palabrasClave")]
    pub keywords: BTreeSet<String>,
    #[serde(rename = "etiquetas")]
    pub labels: Vec<Label>,
    pub pt: Pt,
    #[serde(rename = "adjuntaA")]
    pub attached_to: Option<CardId>,
    /// Only on the battlefield.
    pub pos: Option<Pos>,
    /// Paint order on the battlefield (the last one moved, on top).
    pub z: u32,
    /// Who knows the face besides what its zone says (`visibility.rs`).
    #[serde(rename = "vistaPor")]
    pub view_for: Visibility,
    #[serde(rename = "resaltada")]
    pub highlighted: Option<u8>,
    #[serde(rename = "esFicha")]
    pub is_token: bool,
    #[serde(rename = "copiaDe")]
    pub copy_of: Option<CardId>,
    /// A pile of identical tokens is a single card with `amount > 1`.
    #[serde(rename = "cantidad")]
    pub amount: u32,
    /// Under which card it is painted: a pile of real cards, or what a card has exiled
    /// (impulses).
    #[serde(rename = "agrupadaBajo")]
    pub grouped_under: Option<CardId>,
    /// The round it reached its zone (the "Before" separator).
    #[serde(rename = "llegoEnRonda")]
    pub entered_round: u32,
    /// An ability on the stack: the text, and `origin` is that of the card that generated
    /// it. It disappears when leaving the stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "habilidad")]
    pub ability: Option<String>,
    /// With control stolen "until end of turn": whom it goes back to when the turn passes.
    /// `skip_serializing_if` so that earlier games and logs do not change fingerprint.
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

    /// What it loses when leaving the battlefield.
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

/// Where a card comes from: what the app knows about it at the start.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardOrigin {
    /// The id of the deck's `DeckCard` (empty for free tokens).
    #[serde(rename = "cartaDeck")]
    pub deck_card: String,
    #[serde(rename = "nombre")]
    pub name: String,
    /// One image per face.
    #[serde(rename = "caras")]
    pub faces: Vec<ImageRef>,
    #[serde(rename = "dorso")]
    pub back: ImageRef,
    pub scryfall_id: Option<String>,
    pub info: CardInfo,
}

/// The minimum about a card to search, arrange, the helpers and the sparring.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardInfo {
    #[serde(rename = "tipo")]
    pub kind: Option<String>,
    /// The cmc × 10, to avoid floating point.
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
    /// `ramp`, `draw`, `removal`… (`proxy_core::stats::roles`).
    #[serde(rename = "funciones")]
    pub roles: Vec<String>,
    /// The fixed "+N/+N" of an aura or equipment (never "for each").
    #[serde(rename = "bonoFijo")]
    pub flat_bonus: Option<(i32, i32)>,
    #[serde(rename = "esComandante")]
    pub is_commander: bool,
}

impl CardInfo {
    fn type_has(&self, keyword: &str) -> bool {
        self.kind
            .as_deref()
            .is_some_and(|t| t.to_lowercase().contains(&keyword.to_lowercase()))
    }

    /// What stays on the battlefield when it resolves.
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

    pub fn has_type(&self, keyword: &str) -> bool {
        self.type_has(keyword)
    }

    pub fn cmc(&self) -> u16 {
        self.cmc_tenths.unwrap_or(0) / 10
    }
}

/// An image of a face.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export)]
pub enum ImageRef {
    /// Without adjustments: the others download it from `cards.scryfall.io` (`url`).
    Scryfall {
        id: String,
        #[serde(rename = "cara")]
        face: u8,
        url: String,
    },
    /// The final image prepared by the app (custom, adjusted or designed).
    #[serde(rename = "propia")]
    Custom {
        sha256: String,
        #[serde(rename = "ancho")]
        width: u32,
        #[serde(rename = "alto")]
        height: u32,
    },
    /// The app's card back.
    #[serde(rename = "generica")]
    Generic,
}

/// Who knows a card's face besides what its zone says.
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
    pub fn includes(&self, m: Option<PlayerId>, owner: PlayerId) -> bool {
        match self {
            Visibility::Nobody => false,
            Visibility::Everyone => true,
            Visibility::Owner => m == Some(owner),
            Visibility::Players(v) => m.is_some_and(|m| v.contains(&m)),
        }
    }

    /// Adds a player to those who know it.
    pub fn with(&self, j: PlayerId, owner: PlayerId) -> Visibility {
        match self {
            Visibility::Everyone => Visibility::Everyone,
            Visibility::Nobody => Visibility::Players(vec![j]),
            Visibility::Owner if j == owner => Visibility::Owner,
            Visibility::Owner => Visibility::Players(vec![owner, j]),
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

    /// Removes a player from those who know it.
    pub fn without(&self, j: PlayerId, owner: PlayerId) -> Visibility {
        match self {
            Visibility::Owner if j == owner => Visibility::Nobody,
            Visibility::Players(v) => {
                let v: Vec<PlayerId> = v.iter().copied().filter(|x| *x != j).collect();
                if v.is_empty() {
                    Visibility::Nobody
                } else {
                    Visibility::Players(v)
                }
            }
            another => another.clone(),
        }
    }
}

/// A point on a player's battlefield, from 0 to `MAX_POS` on each axis.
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

/// A text label on a card (≤ 20 characters, 16 colors).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Label {
    #[serde(rename = "texto")]
    pub text: String,
    pub color: u8,
}

/// The rows of the power/toughness dialog. The base comes from `CardInfo`; the +1/+1,
/// from `counters`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Pt {
    #[serde(rename = "otros")]
    pub others: (i32, i32),
    /// Cleared when the turn passes.
    #[serde(rename = "hastaFinDeTurno")]
    pub until_end_of_turn: (i32, i32),
    /// Overrides everything else.
    #[serde(rename = "fijo")]
    pub fixed: Option<(i32, i32)>,
}

/// A note a player writes down to remember something: the mana left by sacrificing a
/// treasure, an effect until end of turn…
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Note {
    pub id: u32,
    #[serde(rename = "autor")]
    pub author: PlayerId,
    #[serde(rename = "texto")]
    pub text: String,
    /// Deleted by itself at the end of the turn (like `~` counters).
    #[serde(rename = "temporal")]
    pub temporary: bool,
    /// Only its author sees it.
    #[serde(rename = "privada")]
    pub private: bool,
    /// The battlefield card it is attached to (it comes loose by itself if the card leaves
    /// the battlefield). Catalogue v4; `skip_serializing_if` so that earlier games do not
    /// change fingerprint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(rename = "carta")]
    pub card: Option<CardId>,
}

impl Note {
    /// Whether this viewer sees it. Not even "everything in sight" (the replay) shows the
    /// private ones: they belong to whoever wrote them.
    pub fn sees_it(&self, me: Option<PlayerId>) -> bool {
        !self.private || me == Some(self.author)
    }
}

/// A "Place marker": a colored marker at a point on the battlefield.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Marker {
    pub id: u32,
    #[serde(rename = "campoDe")]
    pub battlefield_of: PlayerId,
    pub pos: Pos,
    /// One of 16 colors.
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

/// How many imagined opponents there can be at once (a table reaches 10 players).
pub const MAX_GHOSTS: usize = 9;

/// The life of the imagined opponent in solo play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GhostLife {
    #[serde(rename = "vida")]
    pub life: i32,
    #[serde(rename = "danoComandante")]
    pub commander_damage: BTreeMap<CardId, i32>,
    pub visible: bool,
    /// Catalogue v4; without poison nothing is written (the earlier fingerprint does not change).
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
    /// CSS color (`#e11d48`).
    pub color: String,
    #[serde(rename = "equipo")]
    pub team: Option<TeamId>,
    #[serde(rename = "vida")]
    pub life: i32,
    #[serde(rename = "veneno")]
    pub poison: i32,
    /// The "trackers": energy, experience, storm, mana…
    #[serde(rename = "contadores")]
    pub counters: BTreeMap<String, i32>,
    #[serde(rename = "danoComandante")]
    pub commander_damage: BTreeMap<CardId, i32>,
    /// Times each commander has been cast (the tax is 2 × that).
    #[serde(rename = "lanzamientos")]
    pub cast_count: BTreeMap<CardId, u32>,
    /// "No extra cost" commanders.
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
    /// The tokens of the deck's token section.
    #[serde(rename = "fichas")]
    pub tokens: Vec<CardOrigin>,
    /// The card back of their deck.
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

/// The priority signals.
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
    /// 0 while the mulligan lasts.
    #[serde(rename = "numero")]
    pub number: u32,
    #[serde(rename = "ronda")]
    pub round: u32,
    #[serde(rename = "activo")]
    pub active: PlayerId,
    /// The one who started (when it is their turn again, the round goes up).
    #[serde(rename = "primero")]
    pub first: PlayerId,
    /// The host's time at the start of the turn.
    #[ts(type = "number")]
    #[serde(rename = "desdeMs")]
    pub since_ms: u64,
    /// Pending extra turns, in order.
    pub extra: Vec<PlayerId>,
    /// Planar die rolls this turn (the next one costs that).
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
    /// In the color of whoever placed it.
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
    /// The imagined opponent of solo play (catalogue v4).
    #[serde(rename = "fantasma")]
    Ghost,
    /// One of the other imagined opponents, by its position in `extra_ghosts` (v6).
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

/// Who has already kept their hand.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MulliganState {
    #[serde(rename = "decididos")]
    pub decided: Vec<PlayerId>,
}

/// How the game ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Outcome {
    /// Several = draw or a team.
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

/// `zones` as a list of pairs: a `ZoneRef` cannot be the key of a JSON object.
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
