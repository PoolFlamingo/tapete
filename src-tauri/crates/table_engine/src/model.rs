//! **The game model**: everything on the table.
//!
//! Everything is `BTreeMap` and `Vec` (never `HashMap`): a game's JSON always comes out
//! the same and its fingerprint (`fingerprint.rs`) can be compared between machines.
//! Positions are integers (`Pos`, 0–10,000) for the same reason.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::format::{Format, Options, Variants};
use crate::ghosts::{self, FacedTurn, GhostBoard, GhostsStep};
use crate::ids::{CardId, PlayerId, TeamId};
use crate::linked::{EffectOffer, Hold, LinkedEffect};
use crate::sparring::SparringState;

/// The furthest a battlefield position reaches on each axis.
pub const MAX_POS: u16 = 10_000;

/// The whole game. The host keeps it and, over the network, each player a copy
/// (Phase E): that way anyone can become the host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: String,
    #[serde(alias = "formato")]
    pub format: Format,
    #[serde(alias = "variantes")]
    pub variants: Variants,
    #[serde(alias = "opciones")]
    pub options: Options,
    /// In seat order (the turn order).
    #[serde(alias = "jugadores")]
    pub players: Vec<Player>,
    #[serde(alias = "equipos")]
    pub teams: Vec<Team>,
    #[serde(alias = "cartas")]
    pub cards: BTreeMap<CardId, Card>,
    /// The content of each zone, in order (in the library, 0 is the top one; on the stack,
    /// 0 is the bottom one and the last, the top one).
    #[serde(with = "zones_as_list")]
    #[serde(alias = "zonas")]
    pub zones: BTreeMap<ZoneRef, Vec<CardId>>,
    #[serde(alias = "turno")]
    pub turn: Turn,
    #[serde(alias = "flechas")]
    pub arrows: Vec<Arrow>,
    #[serde(alias = "bolitas")]
    pub markers: Vec<Marker>,
    /// The players' notes (the mana from a treasure, a reminder…).
    /// `skip_serializing_if` so that earlier games and logs do not change fingerprint.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(alias = "notas")]
    pub notes: Vec<Note>,
    #[serde(alias = "designaciones")]
    pub designations: Designations,
    #[serde(alias = "pausada")]
    pub paused: bool,
    /// The life of the imagined opponent in solo play ("Phantom life").
    #[serde(alias = "fantasma")]
    pub ghost: Option<GhostLife>,
    /// More imagined opponents (catalogue v6), to simulate a multiplayer game: just
    /// trackers, the sparring does not look at them. Without them nothing is written (the
    /// earlier fingerprint does not change).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(alias = "fantasmasExtra")]
    pub extra_ghosts: Vec<GhostLife>,
    #[serde(default)]
    pub sparring: SparringState,
    /// While someone has not kept their opening hand.
    pub mulligan: Option<MulliganState>,
    /// The `seq` of the last applied event.
    pub seq: u64,
    #[serde(alias = "siguienteId")]
    pub next_id: u32,
    #[serde(alias = "fin")]
    pub end: Option<Outcome>,
    /// The creatures that the last confirmed combat says would die and are still on the
    /// battlefield (`Action::ResolveCombat`), and those that a linked effect, on ending or
    /// changing, leaves with toughness 0 or less (`linked::settle::note_deaths`): each controller sends them to the graveyard with
    /// one tap, or not. Emptied when the turn passes; a card that leaves the battlefield leaves
    /// the list. Catalogue 12: empty is not written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub combat_deaths: Vec<CardId>,
    /// What each card gives to others while it is there (`linked`). Catalogue 13: empty is not
    /// written, so earlier games keep their fingerprint.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linked: Vec<LinkedEffect>,
    /// What each card holds while it is there: exiled or stolen cards. Catalogue 13.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holds: Vec<Hold>,
    /// The creatures paired with each other (Soulbond, `linked::pairs`). Catalogue 17: empty is
    /// not written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pairs: Vec<(CardId, CardId)>,
    /// What each turn of the ghosts that fight has brought, for the summary. Catalogue 18: empty
    /// is not written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub faced: Vec<FacedTurn>,
}

impl Game {
    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.iter().find(|j| j.id == id)
    }

    pub fn player_mut(&mut self, id: PlayerId) -> Option<&mut Player> {
        self.players.iter_mut().find(|j| j.id == id)
    }

    /// Whether that seat has a battlefield, a graveyard and an exile: a player, or a ghost that
    /// fights (`ghosts`). 🛑 `player` says no for a ghost, on purpose: everything a player has and
    /// does asks for one; only where a card goes asks for this.
    pub fn has_seat(&self, j: PlayerId) -> bool {
        self.player(j).is_some() || self.is_ghost_seat(j)
    }

    pub fn is_ghost_seat(&self, j: PlayerId) -> bool {
        ghosts::seats(self).any(|s| s == j)
    }

    /// Whether `other` is an opponent of `j`, also a ghost that fights: they are everyone's.
    pub fn is_opponent(&self, j: PlayerId, other: PlayerId) -> bool {
        if self.is_ghost_seat(j) || self.is_ghost_seat(other) {
            return j != other;
        }
        self.opponents(j).contains(&other)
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

    /// `j`'s commanders, wherever they are (several with partner, a background…).
    pub fn commanders_of(&self, j: PlayerId) -> Vec<CardId> {
        self.cards
            .values()
            .filter(|c| c.owner == j && c.is_a_commander())
            .map(|c| c.id)
            .collect()
    }

    /// Whether `j`'s commanders share the tax: chosen for the game and they play several. With a
    /// single commander nothing changes: it pays for its own casts.
    pub fn shares_tax(&self, j: PlayerId) -> bool {
        self.variants.shared_tax && self.commanders_of(j).len() >= 2
    }
}

/// A player's zone or one of the table's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(remote = "Self", tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum ZoneRef {
    #[serde(alias = "de")]
    Owned {
        #[serde(alias = "jugador")]
        player: PlayerId,
        #[serde(alias = "zona")]
        zone: Zone,
    },
    #[serde(alias = "comun")]
    Common {
        #[serde(alias = "zona")]
        zone: SharedZone,
    },
}
crate::legacy_tags!(ZoneRef, [("tipo", "type")]);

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
        matches!(self, ZoneRef::Owned { zone, .. } if *zone == z)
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
    #[serde(alias = "biblioteca")]
    Library,
    #[serde(alias = "mano")]
    Hand,
    #[serde(alias = "campo")]
    Battlefield,
    #[serde(alias = "cementerio")]
    Graveyard,
    #[serde(alias = "exilio")]
    Exile,
    #[serde(alias = "mando")]
    Command,
    /// No longer used (since 4.3 there is no sideboard at the table): it stays so that
    /// the games and logs of earlier versions are still read.
    #[serde(alias = "banquillo")]
    Sideboard,
    /// The archenemy's scheme deck.
    #[serde(alias = "planes")]
    Schemes,
    #[serde(alias = "planesEnMarcha")]
    OngoingSchemes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SharedZone {
    #[serde(alias = "pila")]
    Stack,
    /// The shared plane deck (Planechase).
    #[serde(alias = "planos")]
    Planes,
    #[serde(alias = "planoActivo")]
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
    #[serde(alias = "dueno")]
    pub owner: PlayerId,
    #[serde(alias = "controlador")]
    pub controller: PlayerId,
    #[serde(alias = "origen")]
    pub origin: CardOrigin,
    /// The face that is seen (0 = the front).
    #[serde(alias = "cara")]
    pub face: u8,
    #[serde(alias = "girada")]
    pub tapped: bool,
    #[serde(alias = "bocaAbajo")]
    pub face_down: bool,
    #[serde(alias = "faseFuera")]
    pub phased_out: bool,
    #[serde(alias = "noEndereza")]
    pub does_not_untap: bool,
    #[serde(alias = "contadores")]
    pub counters: BTreeMap<String, i32>,
    /// The "Keyword counters" (Flying, Haste…).
    #[serde(alias = "palabrasClave")]
    pub keywords: BTreeSet<String>,
    #[serde(alias = "etiquetas")]
    pub labels: Vec<Label>,
    pub pt: Pt,
    #[serde(alias = "adjuntaA")]
    pub attached_to: Option<CardId>,
    /// Only on the battlefield.
    pub pos: Option<Pos>,
    /// Paint order on the battlefield (the last one moved, on top).
    pub z: u32,
    /// Who knows the face besides what its zone says (`visibility.rs`).
    #[serde(alias = "vistaPor")]
    pub view_for: Visibility,
    #[serde(alias = "resaltada")]
    pub highlighted: Option<u8>,
    #[serde(alias = "esFicha")]
    pub is_token: bool,
    #[serde(alias = "copiaDe")]
    pub copy_of: Option<CardId>,
    /// A pile of identical tokens is a single card with `amount > 1`.
    #[serde(alias = "cantidad")]
    pub amount: u32,
    /// Under which card it is painted: a pile of real cards, or what a card has exiled
    /// (impulses).
    #[serde(alias = "agrupadaBajo")]
    pub grouped_under: Option<CardId>,
    /// The round it reached its zone (the "Before" separator).
    #[serde(alias = "llegoEnRonda")]
    pub entered_round: u32,
    /// An ability on the stack: the text, and `origin` is that of the card that generated
    /// it. It disappears when leaving the stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "habilidad")]
    pub ability: Option<String>,
    /// With control stolen "until end of turn": whom it goes back to when the turn passes.
    /// `skip_serializing_if` so that earlier games and logs do not change fingerprint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "devolverA")]
    pub return_to: Option<PlayerId>,
    /// It has used a loyalty ability this turn (`loyalty`). Catalogue v19: false is not written,
    /// so earlier games keep their fingerprint.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub loyalty_used: bool,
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
            loyalty_used: false,
        }
    }

    /// The commander itself: not a token copy of it nor one of its abilities on the stack.
    pub fn is_a_commander(&self) -> bool {
        self.origin.info.is_commander && !self.is_token && self.ability.is_none()
    }

    /// What it loses when leaving the battlefield.
    pub fn clear_battlefield_state(&mut self) {
        self.tapped = false;
        self.phased_out = false;
        self.does_not_untap = false;
        self.return_to = None;
        self.loyalty_used = false;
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
    #[serde(alias = "cartaDeck")]
    pub deck_card: String,
    #[serde(alias = "nombre")]
    pub name: String,
    /// One image per face.
    #[serde(alias = "caras")]
    pub faces: Vec<ImageRef>,
    #[serde(alias = "dorso")]
    pub back: ImageRef,
    pub scryfall_id: Option<String>,
    pub info: CardInfo,
}

/// The minimum about a card to search, arrange, the helpers and the sparring.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardInfo {
    #[serde(alias = "tipo")]
    pub kind: Option<String>,
    /// The cmc × 10, to avoid floating point.
    #[serde(alias = "cmcDecimas")]
    pub cmc_tenths: Option<u16>,
    #[serde(alias = "coste")]
    pub cost: Option<String>,
    #[serde(alias = "colores")]
    pub colors: Vec<char>,
    #[serde(alias = "esTierra")]
    pub is_land: bool,
    #[serde(alias = "esCriatura")]
    pub is_creature: bool,
    #[serde(alias = "esLegendaria")]
    pub is_legendary: bool,
    #[serde(alias = "fuerza")]
    pub power: Option<String>,
    #[serde(alias = "resistencia")]
    pub toughness: Option<String>,
    #[serde(alias = "lealtad")]
    pub loyalty: Option<String>,
    #[serde(alias = "palabrasClave")]
    pub keywords: Vec<String>,
    /// `ramp`, `draw`, `removal`… (`tapete_core::stats::roles`).
    #[serde(alias = "funciones")]
    pub roles: Vec<String>,
    /// The fixed "+N/+N" of an aura or equipment (never "for each").
    #[serde(alias = "bonoFijo")]
    pub flat_bonus: Option<(i32, i32)>,
    #[serde(alias = "esComandante")]
    pub is_commander: bool,
    /// Nothing is known of it but its name (a card not released yet, an unlinked image), in a
    /// game that plays them (`table/unidentified.rs` in the app): on resolving it stays on the
    /// battlefield, which is what most cards do. False is not written, so earlier games keep
    /// their fingerprint.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unidentified: bool,
    /// Written by hand by whoever plays it (not released yet, leaked, invented): it plays like any
    /// other card, but only in a game that allows it (`table/unidentified.rs` in the app takes it
    /// out otherwise). False is not written, so earlier games keep their fingerprint.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub experimental: bool,
    /// The colours of mana it can produce (`W`, `U`, `B`, `R`, `G`, `C`), from Scryfall's
    /// `produced_mana`; what piles lands by colour (`Action::PileLands`). Catalogue v11:
    /// empty is not written, so earlier games keep their fingerprint.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<char>>", optional)]
    pub mana: Vec<char>,
    /// What matters in combat that the card has **of its own**, one list per face (index =
    /// `Card.face`), in the canonical form of `combat::traits` (`Flying`, `Toxic 2`, `Can't
    /// block`…): from the lines of its rules text that are only keywords or that speak of the
    /// card itself, never from what it gives to others (`table/setup.rs`). Catalogue 12: empty
    /// is not written, so earlier games keep their fingerprint.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Vec<String>>>", optional)]
    pub combat_traits: Vec<Vec<String>>,
    /// What an Aura or Equipment gives to the creature it is attached to ("Equipped creature
    /// has trample"), in the same form. Catalogue 12.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub grants: Vec<String>,
    /// The card's key in the catalogue of global combat effects (`combat::effects`, its English
    /// name), put when the table is set up: `origin.name` may be a printed name in another
    /// language or that of a proxy. Catalogue 12.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub combat_effect: Option<String>,
    /// The linked effects its text offers (`linked::NewEffect` without a source yet), read when
    /// the table is set up. Catalogue 13: empty is not written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<EffectOffer>>", optional)]
    pub offers: Vec<EffectOffer>,
    /// The kinds of rule it puts on the whole table that nobody applies but the players
    /// (`cost`, `forbids`, `landDrop`, `handSize`, `entersTapped`, `replaces`): only to remind of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub table_rules: Vec<String>,
    /// What its text says of the creature it is paired with (Soulbond), in English as the card
    /// says it: only to read it on both, since half of them give an ability in quotes that the
    /// table does not play. Catalogue 17.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pair_text: Option<String>,
    /// The loyalty abilities it has and gives (`loyalty`). Catalogue 19.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub loyalty_text: Option<crate::loyalty::LoyaltyText>,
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
#[serde(remote = "Self", tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum ImageRef {
    /// Without adjustments: the others download it from `cards.scryfall.io` (`url`).
    Scryfall {
        id: String,
        #[serde(alias = "cara")]
        face: u8,
        url: String,
    },
    /// The final image prepared by the app (custom, adjusted or designed).
    #[serde(alias = "propia")]
    Custom {
        sha256: String,
        #[serde(alias = "ancho")]
        width: u32,
        #[serde(alias = "alto")]
        height: u32,
    },
    /// The app's card back.
    #[serde(alias = "generica")]
    Generic,
}
crate::legacy_tags!(ImageRef, [("tipo", "type")]);

/// Who knows a card's face besides what its zone says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    remote = "Self",
    tag = "type",
    content = "players",
    rename_all = "camelCase"
)]
#[ts(export)]
pub enum Visibility {
    #[serde(alias = "nadie")]
    Nobody,
    #[serde(alias = "dueno")]
    Owner,
    #[serde(alias = "todos")]
    Everyone,
    #[serde(alias = "jugadores")]
    Players(Vec<PlayerId>),
}
crate::legacy_tags!(Visibility, [("tipo", "type"), ("jugadores", "players")]);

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
    #[serde(alias = "texto")]
    pub text: String,
    pub color: u8,
}

/// The rows of the power/toughness dialog. The base comes from `CardInfo`; the +1/+1,
/// from `counters`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Pt {
    #[serde(alias = "otros")]
    pub others: (i32, i32),
    /// Cleared when the turn passes.
    #[serde(alias = "hastaFinDeTurno")]
    pub until_end_of_turn: (i32, i32),
    /// Overrides everything else.
    #[serde(alias = "fijo")]
    pub fixed: Option<(i32, i32)>,
}

/// A note a player writes down to remember something: the mana left by sacrificing a
/// treasure, an effect until end of turn…
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Note {
    pub id: u32,
    #[serde(alias = "autor")]
    pub author: PlayerId,
    #[serde(alias = "texto")]
    pub text: String,
    /// Deleted by itself at the end of the turn (like `~` counters).
    #[serde(alias = "temporal")]
    pub temporary: bool,
    /// Only its author sees it.
    #[serde(alias = "privada")]
    pub private: bool,
    /// The battlefield card it is attached to (it comes loose by itself if the card leaves
    /// the battlefield). Catalogue v4; `skip_serializing_if` so that earlier games do not
    /// change fingerprint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "carta")]
    pub card: Option<CardId>,
    /// A reminder: the moment of the turn when its author wants it to go off (the screen
    /// shows it; the engine only keeps it). Catalogue v10, same `skip_serializing_if` as
    /// `card`. A reminder is always private.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reminder: Option<ReminderMoment>,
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
    #[serde(alias = "campoDe")]
    pub battlefield_of: PlayerId,
    pub pos: Pos,
    /// One of 16 colors.
    pub color: u8,
    #[serde(alias = "tamano")]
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
    #[serde(alias = "vida")]
    pub life: i32,
    #[serde(alias = "danoComandante")]
    pub commander_damage: BTreeMap<CardId, i32>,
    pub visible: bool,
    /// Catalogue v4; without poison nothing is written (the earlier fingerprint does not change).
    #[serde(default, skip_serializing_if = "is_zero")]
    #[serde(alias = "veneno")]
    pub poison: i32,
    /// Its battlefield, its lands and its hand, if the ghosts fight (`Variants.ghosts`).
    /// Catalogue 18: without it nothing is written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub board: Option<GhostBoard>,
}

fn never(ms: &u64) -> bool {
    *ms == 0
}

fn is_zero(n: &i32) -> bool {
    *n == 0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub id: PlayerId,
    #[serde(alias = "nombre")]
    pub name: String,
    /// CSS color (`#e11d48`).
    pub color: String,
    #[serde(alias = "equipo")]
    pub team: Option<TeamId>,
    #[serde(alias = "vida")]
    pub life: i32,
    #[serde(alias = "veneno")]
    pub poison: i32,
    /// The "trackers": energy, experience, storm, mana…
    #[serde(alias = "contadores")]
    pub counters: BTreeMap<String, i32>,
    #[serde(alias = "danoComandante")]
    pub commander_damage: BTreeMap<CardId, i32>,
    /// Times each commander has been cast (the tax is 2 × that). With `Game::shares_tax`, the
    /// times any of them has been lost: the same number for all of them.
    #[serde(alias = "lanzamientos")]
    pub cast_count: BTreeMap<CardId, u32>,
    /// "No extra cost" commanders.
    #[serde(alias = "sinCosteExtra")]
    pub no_extra_cost: BTreeSet<CardId>,
    #[serde(alias = "tapete")]
    pub playmat: Option<ImageRef>,
    pub mulligans: u8,
    #[serde(alias = "eliminado")]
    pub eliminated: Option<Elimination>,
    #[serde(alias = "manoRevelada")]
    pub hand_revealed: bool,
    #[serde(alias = "deArribaRevelada")]
    pub top_revealed: bool,
    #[serde(alias = "senal")]
    pub signal: Option<Signal>,
    /// The tokens of the deck's token section.
    #[serde(alias = "fichas")]
    pub tokens: Vec<CardOrigin>,
    /// The card back of their deck.
    #[serde(alias = "dorso")]
    pub back: ImageRef,
    /// The effects on combat marked on this player (a Fog, Falter…), in the form of
    /// `combat::traits::PlayerEffect`; with `~`, only this turn (`pass_turn` removes them).
    /// Catalogue 12: empty is not written.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub combat_effects: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Elimination {
    #[serde(alias = "ronda")]
    pub round: u32,
    #[serde(alias = "por")]
    pub by: Option<PlayerId>,
}

/// The priority signals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Signal {
    #[serde(alias = "sinRespuesta")]
    NoResponse,
    #[serde(alias = "espera")]
    Wait,
    #[serde(alias = "pensando")]
    Thinking,
    #[serde(alias = "ausente")]
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Team {
    pub id: TeamId,
    #[serde(alias = "nombre")]
    pub name: String,
    pub color: String,
    #[serde(alias = "vidaCompartida")]
    pub shared_life: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Turn {
    /// 0 while the mulligan lasts.
    #[serde(alias = "numero")]
    pub number: u32,
    #[serde(alias = "ronda")]
    pub round: u32,
    #[serde(alias = "activo")]
    pub active: PlayerId,
    /// The one who started (when it is their turn again, the round goes up).
    #[serde(alias = "primero")]
    pub first: PlayerId,
    /// The host's time at the start of the turn.
    #[ts(type = "number")]
    #[serde(alias = "desdeMs")]
    pub since_ms: u64,
    /// Pending extra turns, in order.
    pub extra: Vec<PlayerId>,
    /// Planar die rolls this turn (the next one costs that).
    #[serde(alias = "tiradasPlanar")]
    pub planar_rolls: u32,
    /// Since when the game is paused (the host's time): the clock of the turn stands there.
    /// Catalogue v20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub paused_at: Option<u64>,
    /// How long this turn has been paused, which its clock does not count. 🛑 Apart and never added to
    /// `since_ms`: the screen tells one turn from another by it (the reminders). Catalogue v20.
    #[serde(default, skip_serializing_if = "never")]
    #[ts(as = "Option<u32>", optional)]
    pub paused_ms: u64,
    /// The step the table is at, only in games with `Variants.steps` (the host starts them in
    /// `Beginning` each turn and the active player moves it). Catalogue v10; `skip_serializing_if`
    /// so that earlier games do not change fingerprint. It blocks nothing: it is a marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<TableStep>,
    /// Who controls this turn instead of the active player (Mindslaver, Emrakul, the Promised
    /// End): they see the active player's hand and act in their name (`Action::PerPlayer`).
    /// Catalogue v11, with `skip_serializing_if` like `step`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub controller: Option<PlayerId>,
    /// The turns already promised: `(player, controller)`, the controller of that player's next
    /// turn (`start_turn` moves it to `controller`). At most one per player: the last one wins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<(PlayerId, PlayerId)>>", optional)]
    pub next_controllers: Vec<(PlayerId, PlayerId)>,
    /// The ghosts that fight have attacked and the player answers: the turn has not passed yet
    /// (their creatures are still tapped) and the next `PassTurn` starts it. Catalogue v18.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ghosts: Option<GhostsStep>,
}

impl Turn {
    /// Whether `me` controls the turn being played now, which is `player`'s.
    pub fn controlled_by(&self, me: PlayerId, player: PlayerId) -> bool {
        self.active == player && self.controller == Some(me) && me != player
    }
}

/// What `Action::ControlTurn` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TurnControlMode {
    /// Their next turn (the effect of the card: it is played on someone else's turn or before).
    Next,
    /// The turn being played now, if it is theirs (it was forgotten when casting it).
    Current,
    /// Ends the control, the one under way and the one promised.
    End,
}

/// The steps of a turn that the optional indicator shows (Variants.steps). It is only a
/// marker for the table: no action depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TableStep {
    Beginning,
    Main1,
    Combat,
    Main2,
    End,
}

/// When a reminder goes off, for whoever wrote it. The screen decides: the engine only keeps
/// the moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReminderMoment {
    /// When my turn starts.
    TurnStart,
    /// When I attack.
    Attack,
    /// When my turn ends.
    TurnEnd,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Designations {
    #[serde(alias = "monarca")]
    pub monarch: Option<PlayerId>,
    #[serde(alias = "iniciativa")]
    pub initiative: Option<PlayerId>,
    #[serde(alias = "bendicion")]
    pub blessing: Vec<PlayerId>,
    #[serde(alias = "diaNoche")]
    pub day_night: Option<DayNight>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DayNight {
    #[serde(alias = "dia")]
    Day,
    #[serde(alias = "noche")]
    Night,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Arrow {
    #[serde(alias = "de")]
    pub from: Endpoint,
    #[serde(alias = "a")]
    pub to: Endpoint,
    #[serde(alias = "tipo")]
    pub kind: ArrowKind,
    /// In the color of whoever placed it.
    #[serde(alias = "deJugador")]
    pub of_player: PlayerId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    remote = "Self",
    tag = "type",
    content = "id",
    rename_all = "camelCase"
)]
#[ts(export)]
pub enum Endpoint {
    #[serde(alias = "carta")]
    Card(CardId),
    #[serde(alias = "jugador")]
    Player(PlayerId),
    /// The imagined opponent of solo play (catalogue v4).
    #[serde(alias = "fantasma")]
    Ghost,
    /// One of the other imagined opponents, by its position in `extra_ghosts` (v6).
    #[serde(alias = "otroFantasma")]
    OtherGhost(u8),
}
crate::legacy_tags!(Endpoint, [("tipo", "type")]);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ArrowKind {
    #[serde(alias = "ataque")]
    Attack,
    #[serde(alias = "objetivo")]
    Target,
    /// From a creature of mine to one that attacks (catalogue 12): what the combat assistance
    /// reads (`combat::propose`). Like any arrow, a marker: an illegal block is only warned.
    Block,
}

/// Who has already kept their hand.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MulliganState {
    #[serde(alias = "decididos")]
    pub decided: Vec<PlayerId>,
}

/// How the game ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Outcome {
    /// Several = draw or a team.
    #[serde(alias = "ganadores")]
    pub winners: Vec<PlayerId>,
    #[serde(alias = "como")]
    pub how: WinMethod,
    #[serde(alias = "nota")]
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WinMethod {
    #[serde(alias = "combate")]
    Combat,
    Combo,
    #[serde(alias = "comandante")]
    Commander,
    #[serde(alias = "veneno")]
    Poison,
    #[serde(alias = "moler")]
    Mill,
    #[serde(alias = "alternativa")]
    Alternate,
    #[serde(alias = "noCombate")]
    NonCombat,
    #[serde(alias = "concesion")]
    Concession,
    #[serde(alias = "empate")]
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
