//! **The networked game protocol** (`tapete/table/1`).
//!
//! One reliable bidirectional stream per player with the host, with frames of
//! `u32` (big endian) length + JSON. JSON and not binary: the messages
//! are small and few, are debugged at a glance and are the same shapes
//! as the examples in `fixtures/` (decision D-E5 of the plan).
//!
//! Limits (whatever exceeds them is cut and the connection closes):
//! - 64 KiB per frame, in general;
//! - `Preparation` (the deck a player enters with) and `ChangeDeck` (the one they change
//!   to between games): 2 MiB and at most 500 cards;
//! - `Welcome` (with the whole game) and `Event` (a `Restore` carries the
//!   whole game): 4 MiB.
//!
//! Separately, datagrams (unreliable, ≤ 1,200 bytes) for what does not matter if
//! lost: heartbeats, live dragging and pings.
//!
//! 🛑 Everything arriving from another device is untrusted input: frames with
//! a limit before reading them, typed JSON, validated decks (`validate_deck`) and
//! intents, through `table_engine::resolve` on the host (permissions and that the
//! cards exist). The actor of an intent never travels: the host sets it according to
//! the connection.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use table_engine::action::{Action, Event};
use table_engine::matches::Match;
use table_engine::model::{Game, ImageRef};
use table_engine::setup::TableDeck;
use table_engine::view::{TableView, ViewPatch};
use table_engine::{CardId, PlayerId};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use ts_rs::TS;

/// The protocol version (it goes up with any incompatible change).
/// 5: catalogue v4 (poison and arrows to the ghost, notes attached to cards).
/// 6: catalogue v5 (friendly chat phrases).
/// 7: catalogue v6 (more imagined rivals in solo play).
/// 8: catalogue v7 (removing a single arrow).
/// 9: catalogue v8 (changing the playmat mid-game).
/// 10: English names in every message (catalogue v9).
/// 11: catalogue v10 (optional phases, reminders and proliferate).
/// 12: no sideboard; changing deck or list between games (`ChangeDeck`, `DeckChanged`).
/// 13: catalogue v11 (lands piled by colour, controlling another player's turn, the
/// `TurnControlled` rejection).
/// 14: catalogue v12 (the combat assistance: blocks, `ResolveCombat`, `CombatEffect`, and the
/// combat traits of `CardInfo`).
/// 15: the shared commander tax (`Variants::shared_tax`), which an earlier copy would count
/// otherwise, and the unidentified cards (`CardInfo::unidentified`), which it would resolve
/// otherwise.
/// 16: catalogue v13 (the linked effects and what a card holds, `CardInfo::offers`).
/// 17: the experimental cards (`CardInfo::experimental`): an earlier host would not take a guest's
/// out of a game that does not allow them.
/// 18: a group's power and toughness only reach what can have them (`filter::can_have_pt`, a
/// kindred Equipment no longer gets a +1/+1) and the cards it leaves out travel in the event
/// (`resolve::left_out`): an earlier copy would count them and its games would split.
/// 19: catalogue v14 (`SetPt`, the power and toughness of several cards at once).
/// 20: catalogue v15 (`AttackFromPile`) and a pile of tokens that attacks counting for all of
/// them (`AttackerView::count`).
/// 21: catalogue v16 (diving: `Lasts::CombatDamage` and `Change::Action::dealt_damage`, which an
/// earlier copy would not apply).
/// 22: the helper cards of a deck (tokens, The Ring, dungeons…) go to the tokens section when a
/// game starts, by `tapete_core::model::is_game_piece` (`setup.rs`): a peer that still split them
/// by the old rule would start a different game.
/// 23: catalogue v17 (the paired creatures: `Pair`, `Unpair`, `Targets::Pair` and
/// `CardInfo::pair_text`).
/// 24: catalogue v18 (the ghosts that fight: `GhostBlocks`, `GhostMana`, `Variants::ghosts` and
/// `Change::Action::ghosts`). They only fight in solo games, but the catalogue is the same.
/// 25: catalogue v19 (the loyalty abilities: `Loyalty`, `CardInfo::loyalty_text` and the
/// `LoyaltyUsed` rejection; groups by toughness, `CardFilter::power_or_toughness`; `LinkEdit`).
/// 26: catalogue v20 (a pause stops the clock of the turn, `Pause::clock`; `GhostClash::dead`; `OfferDoes::Empower`).
/// 27: catalogue v21 (what is piled keeps what it has: an earlier copy would count every token as
/// the first one, and the games would split).
pub const PROTOCOL: u32 = 27;
/// The last protocol whose messages had the 4.1 names: a guest of that or an earlier one only
/// understands a rejection written with them.
pub const LAST_OLD_NAMES_PROTOCOL: u32 = 9;
/// `Rejection { reason: "version" }` as those versions read it, so that they say the versions do
/// not match instead of failing in a confusing way.
pub const OLD_VERSION_REJECTION: &[u8] = br#"{"tipo":"rechazo","id":null,"motivo":"version"}"#;
pub const GENERAL_CAP: usize = 64 * 1024;
pub const PREPARATION_CAP: usize = 2 * 1024 * 1024;
pub const GAME_CAP: usize = 4 * 1024 * 1024;
pub const DATAGRAM_CAP: usize = 1_200;
pub const MAX_DECK_CARDS: usize = 500;
/// The most the host can read of a `Hello` before admitting someone.
pub const HELLO_CAP: usize = 4 * 1024;

pub fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RoomRole {
    #[serde(alias = "jugador")]
    Player,
    #[serde(alias = "espectador")]
    Spectator,
}

/// What a player (or a spectator) sends to the host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    remote = "Self",
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[allow(clippy::large_enum_variant)]
pub enum ToHost {
    /// First of all, always. If the app version or the action catalogue
    /// version is not the host's, it is rejected: a new action would break
    /// whoever does not know it.
    #[serde(alias = "hola")]
    Hello {
        #[serde(alias = "protocolo")]
        protocol: u32,
        #[serde(alias = "versionApp")]
        app_version: String,
        #[serde(alias = "versionCatalogo")]
        catalog_version: u32,
        #[serde(alias = "rol")]
        role: RoomRole,
        #[serde(alias = "apodo")]
        nickname: String,
        /// The direct code secret (in hexadecimal), if entering with one.
        #[serde(alias = "secreto")]
        secret: Option<String>,
        /// On returning: the last event held and the epoch.
        #[serde(alias = "ultimoSeq")]
        last_seq: Option<u64>,
        epoch: u32,
        /// Its `EndpointAddr` in JSON, so that the others can reach it
        /// if it becomes host (Phase K). The host checks it against the
        /// connection's node.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[serde(alias = "direccion")]
        address: Option<String>,
        /// Enters only if this host already has the majority (whoever was
        /// host and joins the new one, Phase K): if not, `not_active`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[serde(alias = "soloSiActivo")]
        only_if_active: bool,
    },
    /// The deck it enters with (in the waiting room). Sending it again
    /// replaces it with the new one.
    #[serde(alias = "preparacion")]
    Preparation { deck: TableDeck },
    /// What it is called in the waiting room: changed by hand. The host
    /// cleans it (`clean_player_nickname`) and tells everyone.
    #[serde(alias = "apodo")]
    Nickname {
        #[serde(alias = "apodo")]
        nickname: String,
    },
    /// An intent: the host sets the actor according to the connection.
    #[serde(alias = "intencion")]
    Intent {
        id: u64,
        #[serde(alias = "accion")]
        action: Action,
    },
    /// Events are missing (a gap): send them from `seq`.
    #[serde(alias = "pide")]
    Ask {
        #[serde(alias = "desdeSeq")]
        from_seq: u64,
    },
    /// Only read (protocol 11 and earlier, `tests/compat-4.1`): the sideboard is gone since
    /// 12 and nobody sends it; the host answers `SideboardRefused`.
    #[serde(alias = "pideBanquillo")]
    AskSideboard,
    /// Only read, like `AskSideboard`.
    #[serde(alias = "cambiaBanquillo")]
    SwapSideboard {
        #[serde(alias = "sale")]
        leaves: Vec<String>,
        #[serde(alias = "entra")]
        enters: Vec<String>,
    },
    /// Between two games, if the game allows it (`TableConfig::deck_change`): the deck (and
    /// list) this player plays the next one with, already prepared. Only touches their own.
    ChangeDeck { deck: TableDeck },
    #[serde(alias = "adios")]
    Goodbye,
}
table_engine::legacy_tags!(ToHost, [("tipo", "type")]);

/// Whoever is in the waiting room.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RoomMember {
    /// To point at them when choosing seats and teams: that of their connection (the
    /// host, 0). Only valid while the room lasts.
    #[serde(default)]
    #[ts(type = "number")]
    pub id: u64,
    #[serde(alias = "apodo")]
    pub nickname: String,
    #[serde(alias = "rol")]
    pub role: RoomRole,
    /// The deck they bring (its name), if already sent.
    pub deck: Option<String>,
}

/// Each player's node (public key): anyone can carry on as
/// host if the current one leaves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerNode {
    #[serde(alias = "jugador")]
    pub player: PlayerId,
    #[serde(alias = "nodo")]
    pub node: String,
    /// Its `EndpointAddr` in JSON, if known (Phase K: to look for it without a
    /// server if the host leaves).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(alias = "direccion")]
    pub address: Option<String>,
}

/// A card of the deck or sideboard, as the sideboard dialog of 4.2 and earlier showed it. Only
/// read (`FromHost::Sideboard`); the names stay because `tests/compat-4.1` prints them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SideboardCard {
    pub id: String,
    #[serde(alias = "nombre")]
    pub name: String,
}

/// Only read, like `SideboardCard`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SideboardView {
    #[serde(alias = "mazo")]
    pub deck: Vec<SideboardCard>,
    #[serde(alias = "banquillo")]
    pub sideboard: Vec<SideboardCard>,
}

/// What the host sends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    remote = "Self",
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[allow(clippy::large_enum_variant)]
pub enum FromHost {
    /// Who is in the waiting room (before starting).
    #[serde(alias = "sala")]
    Room {
        #[serde(alias = "jugadores")]
        players: Vec<RoomMember>,
    },
    /// To a player: the whole game (starting or returning) and who they are in it.
    #[serde(alias = "bienvenida")]
    Welcome {
        epoch: u32,
        #[serde(alias = "yo")]
        me: PlayerId,
        #[serde(alias = "partida")]
        game: Box<Game>,
        #[serde(alias = "nodos")]
        nodes: Vec<PlayerNode>,
    },
    /// An event, in `seq` order. `confirms` is the `id` of the intent of
    /// whoever receives it that brought it about; `fingerprint`, every 50 events, that of the
    /// host's game after applying it.
    #[serde(alias = "evento")]
    Event {
        epoch: u32,
        #[serde(alias = "evento")]
        event: Box<Event>,
        #[serde(alias = "confirma")]
        confirms: Option<u64>,
        #[serde(alias = "huella")]
        fingerprint: Option<String>,
    },
    /// Intent `id` could not be done (or the `Hello`, without `id`).
    #[serde(alias = "rechazo")]
    Rejection {
        id: Option<u64>,
        #[serde(alias = "motivo")]
        reason: String,
    },
    /// To a spectator: their view (never the game: hidden things do not travel).
    #[serde(alias = "vistaEspectador")]
    SpectatorView {
        epoch: u32,
        #[serde(alias = "vista")]
        view: Box<TableView>,
        /// The players, to go on watching if the host leaves (Phase K).
        #[serde(default)]
        #[serde(alias = "nodos")]
        nodes: Vec<PlayerNode>,
    },
    /// To a spectator: what changed and, if it can be told, the event.
    #[serde(alias = "parcheEspectador")]
    SpectatorPatch {
        epoch: u32,
        #[serde(alias = "parche")]
        patch: Box<ViewPatch>,
        #[serde(alias = "evento")]
        event: Option<Box<Event>>,
    },
    /// The host closes the game.
    #[serde(alias = "cerrada")]
    Closed,
    /// Only read (protocol 11 and earlier, `tests/compat-4.1`): the sideboard is gone.
    #[serde(alias = "banquillo")]
    Sideboard {
        #[serde(alias = "vista")]
        view: SideboardView,
    },
    /// The answer to an `AskSideboard` or `SwapSideboard` that still arrives: always refused.
    #[serde(alias = "banquilloNo")]
    SideboardRefused {
        #[serde(alias = "motivo")]
        reason: String,
    },
    /// To every player: `player` will play the next game with `deck` (its name). Also the
    /// answer to whoever sent the `ChangeDeck`.
    DeckChanged { player: PlayerId, deck: String },
    /// To whoever sent a `ChangeDeck`: it could not be done (`reason`).
    DeckChangeRefused { reason: String },
    /// To a player: how the match (best of several) is going. Each one keeps
    /// the score on their own with this and the result of their game.
    #[serde(alias = "encuentro")]
    Match {
        #[serde(alias = "encuentro")]
        current_match: Option<Match>,
        /// Who was chosen to start the first game, if someone was chosen.
        #[serde(alias = "primero")]
        first: Option<PlayerId>,
        /// Whether a player may change deck or list between games.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        deck_change: bool,
    },
    /// The host leaves on purpose and the game goes on: `player` is its seat
    /// and `successor` who carries on as host (the first of those connected,
    /// by seat). No need to wait for the absence to be noticed.
    #[serde(alias = "traspaso")]
    Handover {
        #[serde(alias = "jugador")]
        player: PlayerId,
        #[serde(alias = "sucesor")]
        successor: PlayerId,
    },
}
table_engine::legacy_tags!(FromHost, [("tipo", "type")]);

impl FromHost {
    /// The limit of this frame when writing it (and what it is allowed when reading it).
    fn cap(&self) -> usize {
        match self {
            FromHost::Welcome { .. } | FromHost::Event { .. } | FromHost::SpectatorView { .. } => {
                GAME_CAP
            }
            FromHost::SpectatorPatch { .. } => GAME_CAP,
            _ => GENERAL_CAP,
        }
    }
}

impl ToHost {
    fn cap(&self) -> usize {
        match self {
            ToHost::Preparation { .. } | ToHost::ChangeDeck { .. } => PREPARATION_CAP,
            _ => GENERAL_CAP,
        }
    }
}

/// How a player's link with the host is going.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlayerLink {
    #[serde(alias = "jugador")]
    pub player: PlayerId,
    /// Round trip, in milliseconds (0 on the host itself).
    pub rtt_ms: u32,
    /// Direct path (`true`) or through the relay (`false`).
    #[serde(alias = "directo")]
    pub direct: bool,
}

/// A player of the game who is not connected with the host (G8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AbsentPlayer {
    #[serde(alias = "jugador")]
    pub player: PlayerId,
    /// For how long, in milliseconds (on the host's clock).
    #[serde(alias = "haceMs")]
    pub ago_ms: u32,
}

/// How many cards beyond the first are counted in a drag of several.
pub const MAX_MORE: usize = 8;

/// The coordinates of a `Ghost` go from 0 to this value (like `Pos`).
pub const COORD_MAX: u16 = 10_000;

/// Datagrams: they are dropped if they arrive old (`t`, the sender's
/// clock: compared only with the previous ones from the same player).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    remote = "Self",
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Datagram {
    /// Player → host, every 2 s.
    #[serde(alias = "latido")]
    Heartbeat { t: u64 },
    /// Host → player: the heartbeat back, with the host's time.
    #[serde(alias = "eco")]
    Echo { t: u64, t_host: u64 },
    /// Where a dragged card (or the cursor, without a card) is going, in
    /// coordinates of the `board` it is over (0–10,000). `player` is
    /// who drags: the host sets it according to the connection, it never trusts
    /// what the sender says.
    #[serde(alias = "fantasma")]
    Ghost {
        #[serde(alias = "jugador")]
        player: PlayerId,
        #[serde(alias = "tablero")]
        board: PlayerId,
        #[serde(alias = "carta")]
        card: Option<CardId>,
        /// The other cards dragged with `card` (up to `MAX_MORE`): they come out
        /// stacked next to it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[serde(alias = "mas")]
        more: Vec<CardId>,
        x: u16,
        y: u16,
        t: u64,
    },
    /// A ring over a card or a player.
    #[serde(alias = "senal")]
    Signal {
        #[serde(alias = "jugador")]
        player: PlayerId,
        #[serde(alias = "carta")]
        card: Option<CardId>,
        #[serde(alias = "a")]
        to: Option<PlayerId>,
        t: u64,
    },
    /// Host → player, every 2 s: how each one's link with it is going and
    /// who is missing (`absent_players`, to skip their turn if needed).
    #[serde(alias = "enlaces")]
    Links {
        #[serde(alias = "filas")]
        rows: Vec<PlayerLink>,
        #[serde(default)]
        #[serde(alias = "ausentes")]
        absent_players: Vec<AbsentPlayer>,
        t: u64,
    },
}
table_engine::legacy_tags!(Datagram, [("tipo", "type")]);

#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("the frame is {0} bytes, more than allowed")]
    TooLarge(usize),
    #[error("broken JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("connection: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid message: {0}")]
    Invalid(&'static str),
}

pub(crate) async fn write_frame<W: AsyncWrite + Unpin>(
    w: &mut W,
    bytes: &[u8],
    cap: usize,
) -> Result<(), FrameError> {
    if bytes.len() > cap {
        return Err(FrameError::TooLarge(bytes.len()));
    }
    let n = u32::try_from(bytes.len()).map_err(|_| FrameError::TooLarge(bytes.len()))?;
    w.write_all(&n.to_be_bytes()).await?;
    w.write_all(bytes).await?;
    w.flush().await?;
    Ok(())
}

/// Reads a frame of at most `cap` bytes: if it claims to be larger, it is not even read.
pub(crate) async fn read_frame<R: AsyncRead + Unpin>(
    r: &mut R,
    cap: usize,
) -> Result<Vec<u8>, FrameError> {
    let mut length = [0u8; 4];
    r.read_exact(&mut length).await?;
    let n = u32::from_be_bytes(length) as usize;
    if n > cap {
        return Err(FrameError::TooLarge(n));
    }
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf).await?;
    Ok(buf)
}

async fn read_json<T: DeserializeOwned, R: AsyncRead + Unpin>(
    r: &mut R,
    cap: usize,
) -> Result<(T, usize), FrameError> {
    let b = read_frame(r, cap).await?;
    Ok((serde_json::from_slice(&b)?, b.len()))
}

pub async fn write_to_host<W: AsyncWrite + Unpin>(w: &mut W, m: &ToHost) -> Result<(), FrameError> {
    write_frame(w, &serde_json::to_vec(m)?, m.cap()).await
}

pub async fn write_from_host<W: AsyncWrite + Unpin>(
    w: &mut W,
    m: &FromHost,
) -> Result<(), FrameError> {
    write_frame(w, &serde_json::to_vec(m)?, m.cap()).await
}

/// What the host reads from a player: each message with its limit (a frame
/// of more than 64 KiB is only valid if it is a `Preparation` or a `ChangeDeck`), and the
/// validated deck.
pub async fn read_to_host<R: AsyncRead + Unpin>(r: &mut R) -> Result<ToHost, FrameError> {
    let (m, n): (ToHost, usize) = read_json(r, PREPARATION_CAP).await?;
    if n > m.cap() {
        return Err(FrameError::TooLarge(n));
    }
    if let ToHost::Preparation { deck } | ToHost::ChangeDeck { deck } = &m {
        validate_deck(deck).map_err(FrameError::Invalid)?;
    }
    Ok(m)
}

/// The first message, before admitting anyone: at most `HELLO_CAP`
/// bytes, and it has to be a `Hello`.
pub async fn read_hello<R: AsyncRead + Unpin>(r: &mut R) -> Result<ToHost, FrameError> {
    let (m, _): (ToHost, usize) = read_json(r, HELLO_CAP).await?;
    match m {
        ToHost::Hello { .. } => Ok(m),
        _ => Err(FrameError::Invalid("a Hello was expected")),
    }
}

/// What a player reads from the host (with each message's limit).
pub async fn read_from_host<R: AsyncRead + Unpin>(r: &mut R) -> Result<FromHost, FrameError> {
    let (m, n): (FromHost, usize) = read_json(r, GAME_CAP).await?;
    if n > m.cap() {
        return Err(FrameError::TooLarge(n));
    }
    Ok(m)
}

pub fn datagram_to_bytes(d: &Datagram) -> Option<Vec<u8>> {
    serde_json::to_vec(d)
        .ok()
        .filter(|b| b.len() <= DATAGRAM_CAP)
}

pub fn datagram_from_bytes(b: &[u8]) -> Option<Datagram> {
    if b.len() > DATAGRAM_CAP {
        return None;
    }
    serde_json::from_slice(b).ok()
}

fn short_text(s: &str, max: usize) -> bool {
    s.chars().count() <= max
}

fn valid_image(r: &ImageRef) -> bool {
    match r {
        ImageRef::Generic => true,
        ImageRef::Custom {
            sha256,
            width,
            height,
        } => {
            sha256.len() == 64
                && sha256.chars().all(|c| c.is_ascii_hexdigit())
                && *width > 0
                && *height > 0
                && *width <= 4096
                && *height <= 4096
        }
        // Each one downloads the Scryfall ones, and only from cards.scryfall.io (E9).
        ImageRef::Scryfall { id, url, face } => {
            short_text(id, 64)
                && *face <= 1
                && url.starts_with("https://cards.scryfall.io/")
                && short_text(url, 300)
        }
    }
}

/// What the deck a player brings is allowed.
pub fn validate_deck(d: &TableDeck) -> Result<(), &'static str> {
    if d.cards.len() > MAX_DECK_CARDS {
        return Err("too many cards");
    }
    if !short_text(&d.name, 200) || !valid_image(&d.back) {
        return Err("deck");
    }
    if d.playmat.as_ref().is_some_and(|t| !valid_image(t)) {
        return Err("playmat");
    }
    for c in &d.cards {
        let o = &c.origin;
        let info = &o.info;
        let ok = short_text(&o.name, 200)
            && short_text(&c.deck_card, 100)
            && o.faces.len() <= 4
            && o.faces.iter().all(valid_image)
            && valid_image(&o.back)
            && info.kind.as_deref().is_none_or(|t| short_text(t, 200))
            && info.cost.as_deref().is_none_or(|t| short_text(t, 100))
            && info.keywords.len() <= 30
            && info.roles.len() <= 30
            && info.colors.len() <= 6
            // The combat assistance (catalogue 12): a face is at most 4, a trait 30 characters.
            && info.combat_traits.len() <= 4
            && info
                .combat_traits
                .iter()
                .all(|f| f.len() <= 30 && f.iter().all(|t| short_text(t, 30)))
            && info.grants.len() <= 30
            && info.grants.iter().all(|t| short_text(t, 30))
            && info.combat_effect.as_deref().is_none_or(|t| short_text(t, 200))
            // The linked effects its text offers (catalogue 13).
            && info.offers.len() <= 12
            && info.offers.iter().all(|o| o.is_sound())
            && info.table_rules.len() <= 10
            && info.table_rules.iter().all(|t| short_text(t, 30));
        if !ok {
            return Err("card");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use table_engine::action::{Actor, Change};
    use table_engine::model::{CardInfo, CardOrigin};
    use table_engine::setup::{TableCard, TableSection};

    fn deck(n: usize) -> TableDeck {
        TableDeck {
            name: "Prueba".into(),
            cards: (0..n)
                .map(|i| TableCard {
                    deck_card: format!("c{i}"),
                    section: TableSection::Deck,
                    origin: CardOrigin {
                        deck_card: format!("c{i}"),
                        name: format!("Carta {i}"),
                        faces: vec![ImageRef::Custom {
                            sha256: "a".repeat(64),
                            width: 745,
                            height: 1040,
                        }],
                        back: ImageRef::Generic,
                        scryfall_id: None,
                        info: CardInfo::default(),
                    },
                })
                .collect(),
            playmat: None,
            back: ImageRef::Generic,
        }
    }

    /// A linked effect offered by a deck that arrives by the network has to make sense.
    #[test]
    fn a_strange_offer_is_refused() {
        use table_engine::linked::{EffectOffer, HoldKind, Lasts, OfferDoes, OfferWhen};
        let mut d = deck(2);
        let offer = EffectOffer {
            text: "Exile target creature".into(),
            face: 0,
            when: OfferWhen::Enters,
            does: OfferDoes::Hold {
                kind: HoldKind::Exile,
                lasts: Lasts::WhileSource,
            },
            choose_type: false,
        };
        d.cards[0].origin.info.offers = vec![offer.clone()];
        assert!(validate_deck(&d).is_ok());
        d.cards[0].origin.info.offers = vec![EffectOffer {
            text: "a".repeat(5_000),
            ..offer.clone()
        }];
        assert!(validate_deck(&d).is_err());
        d.cards[0].origin.info.offers = vec![offer; 13];
        assert!(validate_deck(&d).is_err());
    }

    fn hello() -> ToHost {
        ToHost::Hello {
            protocol: PROTOCOL,
            app_version: app_version(),
            catalog_version: table_engine::CATALOG_VERSION,
            role: RoomRole::Player,
            nickname: "Pablo".into(),
            secret: Some("00".repeat(16)),
            last_seq: None,
            epoch: 1,
            address: None,
            only_if_active: false,
        }
    }

    /// Each example message (`fixtures/`) is read and written back the same.
    #[tokio::test]
    async fn every_message_round_trips() {
        let to_host = vec![
            hello(),
            ToHost::Preparation { deck: deck(3) },
            ToHost::Nickname {
                nickname: "Ana".into(),
            },
            ToHost::Intent {
                id: 7,
                action: Action::Draw { n: 1 },
            },
            ToHost::Ask { from_seq: 40 },
            ToHost::AskSideboard,
            ToHost::SwapSideboard {
                leaves: vec!["c1".into()],
                enters: vec!["b1".into()],
            },
            ToHost::ChangeDeck { deck: deck(3) },
            ToHost::Goodbye,
        ];
        let event = Event {
            seq: 41,
            actor: Actor::Player(PlayerId(1)),
            t_ms: 5,
            change: Change::Action {
                action: Action::Draw { n: 1 },
                random: None,
                dealt_damage: Vec::new(),
                ghosts: None,
            },
        };
        let from_host = vec![
            FromHost::Room {
                players: vec![RoomMember {
                    id: 0,
                    nickname: "Pablo".into(),
                    role: RoomRole::Player,
                    deck: Some("Prueba".into()),
                }],
            },
            FromHost::Event {
                epoch: 1,
                event: Box::new(event.clone()),
                confirms: Some(7),
                fingerprint: Some("abc".into()),
            },
            FromHost::Rejection {
                id: Some(8),
                reason: "too_fast".into(),
            },
            // With cards: their ids are keys of a map inside a tagged
            // enum (they arrive as text).
            FromHost::Welcome {
                epoch: 1,
                me: PlayerId(1),
                game: Box::new(
                    table_engine::setup::initialize(
                        "p".into(),
                        table_engine::setup::Config {
                            extra_ghosts: None,
                            format: table_engine::format::Format::Constructed,
                            variants: Default::default(),
                            options: table_engine::format::Options::factory_default(
                                table_engine::format::Format::Constructed,
                                &Default::default(),
                                2,
                            ),
                            players: (0..2)
                                .map(|i| table_engine::setup::NewPlayer {
                                    name: format!("J{i}"),
                                    color: "#fff".into(),
                                    team: None,
                                    player_deck: deck(40),
                                })
                                .collect(),
                            teams: vec![],
                            first: None,
                        },
                        1,
                        0,
                    )
                    .unwrap(),
                ),
                nodes: vec![],
            },
            FromHost::Closed,
            FromHost::Handover {
                player: PlayerId(0),
                successor: PlayerId(1),
            },
            FromHost::Sideboard {
                view: SideboardView {
                    deck: vec![SideboardCard {
                        id: "c1".into(),
                        name: "Isla".into(),
                    }],
                    sideboard: vec![],
                },
            },
            FromHost::SideboardRefused {
                reason: "unfinished".into(),
            },
            FromHost::DeckChanged {
                player: PlayerId(1),
                deck: "Prueba".into(),
            },
            FromHost::DeckChangeRefused {
                reason: "deck_change_off".into(),
            },
            FromHost::Match {
                current_match: Some(Match::new_card(3).unwrap()),
                first: Some(PlayerId(1)),
                deck_change: true,
            },
            FromHost::Match {
                current_match: None,
                first: None,
                deck_change: false,
            },
        ];
        let (mut a, mut b) = tokio::io::duplex(8 * 1024 * 1024);
        for m in &to_host {
            write_to_host(&mut a, m).await.unwrap();
            assert_eq!(&read_to_host(&mut b).await.unwrap(), m);
        }
        for m in &from_host {
            write_from_host(&mut a, m).await.unwrap();
            assert_eq!(&read_from_host(&mut b).await.unwrap(), m);
        }
        for d in [
            Datagram::Heartbeat { t: 1 },
            Datagram::Echo { t: 1, t_host: 2 },
            Datagram::Ghost {
                player: PlayerId(1),
                board: PlayerId(0),
                card: Some(CardId(3)),
                more: vec![CardId(4)],
                x: 5_000,
                y: 2_000,
                t: 9,
            },
            Datagram::Signal {
                player: PlayerId(0),
                card: None,
                to: Some(PlayerId(1)),
                t: 9,
            },
            Datagram::Links {
                rows: vec![PlayerLink {
                    player: PlayerId(1),
                    rtt_ms: 23,
                    direct: true,
                }],
                absent_players: vec![AbsentPlayer {
                    player: PlayerId(2),
                    ago_ms: 31_000,
                }],
                t: 9,
            },
        ] {
            let b = datagram_to_bytes(&d).unwrap();
            assert_eq!(datagram_from_bytes(&b), Some(d));
        }
    }

    /// Writes the examples of `fixtures/` (`TAPETE_FIXTURES=1 cargo test --lib write_fixtures`).
    #[tokio::test]
    async fn write_fixtures() {
        if std::env::var("TAPETE_FIXTURES").is_err() {
            return;
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/net/fixtures");
        let to_host = vec![
            hello(),
            ToHost::Preparation { deck: deck(1) },
            ToHost::Intent {
                id: 7,
                action: Action::Draw { n: 1 },
            },
            ToHost::Ask { from_seq: 40 },
            ToHost::ChangeDeck { deck: deck(1) },
            ToHost::Goodbye,
        ];
        let from_host = vec![
            FromHost::Room {
                players: vec![RoomMember {
                    id: 0,
                    nickname: "Pablo".into(),
                    role: RoomRole::Player,
                    deck: Some("Prueba".into()),
                }],
            },
            FromHost::Event {
                epoch: 1,
                event: Box::new(Event {
                    seq: 41,
                    actor: Actor::Player(PlayerId(1)),
                    t_ms: 5,
                    change: Change::Action {
                        action: Action::Draw { n: 1 },
                        random: None,
                        dealt_damage: Vec::new(),
                        ghosts: None,
                    },
                }),
                confirms: Some(7),
                fingerprint: None,
            },
            FromHost::Rejection {
                id: Some(8),
                reason: "too_fast".into(),
            },
            FromHost::Closed,
            FromHost::Handover {
                player: PlayerId(0),
                successor: PlayerId(1),
            },
            FromHost::DeckChanged {
                player: PlayerId(1),
                deck: "Prueba".into(),
            },
            FromHost::DeckChangeRefused {
                reason: "deck_change_off".into(),
            },
            FromHost::Match {
                current_match: Some(Match::new_card(3).unwrap()),
                first: Some(PlayerId(1)),
                deck_change: true,
            },
        ];
        let dg = vec![
            Datagram::Heartbeat { t: 1 },
            Datagram::Echo { t: 1, t_host: 2 },
            Datagram::Ghost {
                player: PlayerId(1),
                board: PlayerId(0),
                card: Some(CardId(3)),
                more: vec![CardId(4)],
                x: 5_000,
                y: 2_000,
                t: 9,
            },
            Datagram::Signal {
                player: PlayerId(0),
                card: None,
                to: Some(PlayerId(1)),
                t: 9,
            },
            Datagram::Links {
                rows: vec![
                    PlayerLink {
                        player: PlayerId(0),
                        rtt_ms: 0,
                        direct: true,
                    },
                    PlayerLink {
                        player: PlayerId(1),
                        rtt_ms: 42,
                        direct: false,
                    },
                ],
                absent_players: vec![AbsentPlayer {
                    player: PlayerId(2),
                    ago_ms: 31_000,
                }],
                t: 10,
            },
        ];
        let write_file = |n: &str, j: String| std::fs::write(dir.join(n), j + "\n").unwrap();
        write_file(
            "to-host.json",
            serde_json::to_string_pretty(&to_host).unwrap(),
        );
        write_file(
            "from-host.json",
            serde_json::to_string_pretty(&from_host).unwrap(),
        );
        write_file("datagrams.json", serde_json::to_string_pretty(&dg).unwrap());
    }

    #[test]
    fn fixture_examples_are_read() {
        let to_host: Vec<ToHost> =
            serde_json::from_str(include_str!("fixtures/to-host.json")).unwrap();
        assert!(matches!(to_host[0], ToHost::Hello { .. }));
        let from_host: Vec<FromHost> =
            serde_json::from_str(include_str!("fixtures/from-host.json")).unwrap();
        assert!(!from_host.is_empty());
        let dg: Vec<Datagram> =
            serde_json::from_str(include_str!("fixtures/datagrams.json")).unwrap();
        assert_eq!(dg.len(), 5);
    }

    #[tokio::test]
    async fn a_huge_frame_is_not_even_read() {
        let (mut a, mut b) = tokio::io::duplex(1024);
        // Claims to be 5 MiB.
        a.write_all(&(5u32 * 1024 * 1024).to_be_bytes())
            .await
            .unwrap();
        assert!(matches!(
            read_to_host(&mut b).await,
            Err(FrameError::TooLarge(_))
        ));
        let (mut a, mut b) = tokio::io::duplex(1024);
        a.write_all(&(5u32 * 1024 * 1024).to_be_bytes())
            .await
            .unwrap();
        assert!(matches!(
            read_from_host(&mut b).await,
            Err(FrameError::TooLarge(_))
        ));
    }

    #[tokio::test]
    async fn over_64_kib_only_for_preparation() {
        let (mut a, mut b) = tokio::io::duplex(8 * 1024 * 1024);
        // An intent inflated with a huge text.
        let big_message = ToHost::Intent {
            id: 1,
            action: Action::Chat {
                text: "x".repeat(100 * 1024),
            },
        };
        let bytes = serde_json::to_vec(&big_message).unwrap();
        a.write_all(&(bytes.len() as u32).to_be_bytes())
            .await
            .unwrap();
        a.write_all(&bytes).await.unwrap();
        assert!(matches!(
            read_to_host(&mut b).await,
            Err(FrameError::TooLarge(_))
        ));
        // A 300-card deck, yes (and writing it, the fat one, no).
        assert!(write_to_host(&mut a, &big_message).await.is_err());
        let prep = ToHost::Preparation { deck: deck(300) };
        write_to_host(&mut a, &prep).await.unwrap();
        assert_eq!(read_to_host(&mut b).await.unwrap(), prep);
    }

    #[tokio::test]
    async fn broken_json_and_bad_decks() {
        let (mut a, mut b) = tokio::io::duplex(1024 * 1024);
        a.write_all(&5u32.to_be_bytes()).await.unwrap();
        a.write_all(b"{nope").await.unwrap();
        assert!(matches!(
            read_to_host(&mut b).await,
            Err(FrameError::Json(_))
        ));
        // 501 cards.
        assert_eq!(validate_deck(&deck(501)), Err("too many cards"));
        // A Scryfall image from somewhere else.
        let mut d = deck(1);
        d.cards[0].origin.faces = vec![ImageRef::Scryfall {
            id: "x".into(),
            face: 0,
            url: "https://malo.example/x.jpg".into(),
        }];
        assert_eq!(validate_deck(&d), Err("card"));
        // A fingerprint that is not one.
        let mut d = deck(1);
        d.cards[0].origin.faces = vec![ImageRef::Custom {
            sha256: "../../etc".into(),
            width: 1,
            height: 1,
        }];
        assert_eq!(validate_deck(&d), Err("card"));
        assert_eq!(validate_deck(&deck(10)), Ok(()));
        // The combat traits: short, and at most 4 faces.
        let mut d = deck(1);
        d.cards[0].origin.info.combat_traits = vec![vec!["Flying".into()]];
        d.cards[0].origin.info.grants = vec!["Trample".into()];
        assert_eq!(validate_deck(&d), Ok(()));
        d.cards[0].origin.info.combat_traits = vec![vec!["x".repeat(200)]];
        assert_eq!(validate_deck(&d), Err("card"));
        d.cards[0].origin.info.combat_traits = vec![Vec::new(); 5];
        assert_eq!(validate_deck(&d), Err("card"));
    }

    #[tokio::test]
    async fn hello_is_capped_and_goes_first() {
        let (mut a, mut b) = tokio::io::duplex(64 * 1024);
        write_to_host(&mut a, &hello()).await.unwrap();
        assert!(matches!(read_hello(&mut b).await, Ok(ToHost::Hello { .. })));
        // Something that is not a Hello.
        write_to_host(&mut a, &ToHost::Goodbye).await.unwrap();
        assert!(read_hello(&mut b).await.is_err());
        // A Hello of more than 4 KiB.
        let big_hello = ToHost::Hello {
            protocol: 1,
            app_version: "x".repeat(5_000),
            catalog_version: 1,
            role: RoomRole::Player,
            nickname: String::new(),
            secret: None,
            last_seq: None,
            epoch: 1,
            address: None,
            only_if_active: false,
        };
        write_to_host(&mut a, &big_hello).await.unwrap();
        assert!(matches!(
            read_hello(&mut b).await,
            Err(FrameError::TooLarge(_))
        ));
    }

    #[test]
    fn a_big_or_broken_datagram_is_dropped() {
        assert_eq!(datagram_from_bytes(&[b'x'; 1_300]), None);
        assert_eq!(datagram_from_bytes(b"{roto"), None);
    }
}
