//! **The host of a networked game** (star topology: each
//! player, connected only to it). It orders the events: it receives everyone's
//! intents, resolves them with the app session (the same as in
//! solo play, `Session::remote_action`) and distributes each event to the others
//! (`distribute`, which the session calls on publishing it).
//!
//! - **Waiting room**: whoever enters with the code (the secret of the `Hello`)
//!   sends their deck (`Preparation`); the host sees who is there and starts.
//! - **Players**: receive the whole game (`Welcome`) and then each
//!   event, with the game fingerprint every 50 (if it does not match
//!   theirs, they ask for the game again). Each one keeps the whole game
//!   (decision D-E1: among friends, without fear of cheating), so anyone can
//!   carry on as host (`Host::inherit`, Phase F).
//! - **Spectators**: never receive the game or events about hidden things: only
//!   their view (`Viewer::Spectator`) and its patches.
//! - Limits: at most 30 intents per second per player; repeated
//!   intents (on reconnecting) are dropped by their `id`.
//!
//! 🛑 Lock order: the session (`Table::with_session`) before the room; the
//! session is never requested while holding the room.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use iroh::endpoint::Connection;
use iroh::{Endpoint, EndpointAddr, EndpointId};
use table_engine::action::{Change, Event};
use table_engine::log::Done;
use table_engine::matches::Match;
use table_engine::setup::TableDeck;
use table_engine::view::{patch, view};
use table_engine::{Game, PlayerId, Viewer};
use tokio::sync::mpsc;

use super::code::same_secret;
use super::node::{is_deck, is_img, is_table};
use super::protocol::{
    app_version, datagram_to_bytes, read_hello, read_to_host, write_frame, write_from_host,
    AbsentPlayer, Datagram, FromHost, PlayerLink, PlayerNode, RoomMember, RoomRole, ToHost,
    GENERAL_CAP, LAST_OLD_NAMES_PROTOCOL, OLD_VERSION_REJECTION, PROTOCOL,
};
use super::table::{NetNotice, Table};

/// How often, in events, the game fingerprint goes.
pub const FINGERPRINT_EVERY: u64 = 50;
/// Intents per second a player is allowed.
const PACE: usize = 30;
/// Players at most (with the host).
pub const MAX_PLAYERS: usize = 10;
/// Spectators at most.
const MAX_SPECTATORS: usize = 20;
/// How long the `Hello` of whoever connects is waited for.
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);

struct Peer {
    connection: u64,
    node: EndpointId,
    nickname: String,
    role: RoomRole,
    deck: Option<TableDeck>,
    player: Option<PlayerId>,
    tx: Option<mpsc::UnboundedSender<FromHost>>,
    conn: Option<Connection>,
    /// The last intent applied (earlier ones are dropped).
    last_id: u64,
    pace: VecDeque<Instant>,
    /// The last thing measured of its connection: RTT (ms) and whether it goes direct.
    link: Option<(u32, bool)>,
    /// Since when it has been missing, if the game already started and it left (G8).
    absent_since: Option<Instant>,
    /// Its `EndpointAddr` in JSON, checked against its node (Phase K).
    address: Option<String>,
    /// Left on purpose (was the host and handed over the game): does not count
    /// for the majority, because it is not going to vote again.
    gone: bool,
}

struct Room {
    started: bool,
    peers: Vec<Peer>,
}

pub struct Host {
    pub epoch: u32,
    secret: String,
    /// The host in the room: its nickname (which can change while waiting)
    /// and its deck.
    nickname: Mutex<String>,
    pub deck: Mutex<Option<String>>,
    room: Mutex<Room>,
    next: AtomicU64,
    /// Those kicked from this game: they do not get in again (G8).
    kicked: Mutex<std::collections::BTreeSet<EndpointId>>,
    /// This app's seat: 0 when opening the game; when inheriting it,
    /// its own.
    pub my_player: PlayerId,
    /// This app's node, if it inherited the game (not counted among the
    /// others).
    my_node: Option<EndpointId>,
    /// The node serving the game (to give its address).
    endpoint: Mutex<Option<Endpoint>>,
    /// Whether it allows playing. With a direct code, only with the majority of the
    /// players connected (Phase K): without it, it stops, so that there are not two
    /// games at once. With the room server, always.
    active: AtomicBool,
    /// Closed or handed over to another host: the watchdog stops.
    finish: AtomicBool,
    /// How the match (best of several) is going and who was chosen to
    /// start: it is sent to the players on starting, on returning and with
    /// each new game of the match.
    current_match: Mutex<(Option<Match>, Option<PlayerId>)>,
    /// Whether players may change deck between games (`TableConfig::deck_change`): it goes
    /// with the match, so that each guest knows whether to offer it.
    deck_change: AtomicBool,
}

/// How whoever enters ends up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admission {
    pub connection: u64,
    pub player: Option<PlayerId>,
    pub started: bool,
}

/// The longest a name in the room can be, in characters.
const MAX_NICKNAME: usize = 32;

/// A room name: without extra spaces and up to `MAX_NICKNAME` characters.
pub fn clean_player_nickname(nickname: &str) -> String {
    let joined = nickname.split_whitespace().collect::<Vec<_>>().join(" ");
    joined.chars().take(MAX_NICKNAME).collect()
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    match m.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    }
}

impl Host {
    pub fn create(nickname: String, secret: String) -> Arc<Self> {
        Arc::new(Host {
            epoch: 1,
            secret,
            nickname: Mutex::new(clean_player_nickname(&nickname)),
            deck: Mutex::new(None),
            room: Mutex::new(Room {
                started: false,
                peers: Vec::new(),
            }),
            next: AtomicU64::new(1),
            kicked: Mutex::new(Default::default()),
            my_player: PlayerId(0),
            my_node: None,
            endpoint: Mutex::new(None),
            active: AtomicBool::new(true),
            finish: AtomicBool::new(false),
            current_match: Mutex::new((None, None)),
            deck_change: AtomicBool::new(false),
        })
    }

    /// A host that carries on an already started game (on migrating: the host
    /// left and another player carries on). It knows the players by their node; it
    /// is `my_player` (`my_node`). With a direct code (`secret`) it starts
    /// stopped until it has the majority (Phase K); with the server, no.
    pub fn inherit(
        epoch: u32,
        secret: String,
        nickname: String,
        my_node: EndpointId,
        my_player: PlayerId,
        nodes: &[PlayerNode],
    ) -> Arc<Self> {
        let peers = nodes
            .iter()
            .filter_map(|n| {
                let node = n.node.parse::<EndpointId>().ok()?;
                if node == my_node {
                    return None;
                }
                Some(Peer {
                    connection: 0,
                    node,
                    nickname: String::new(),
                    role: RoomRole::Player,
                    deck: None,
                    player: Some(n.player),
                    tx: None,
                    conn: None,
                    last_id: 0,
                    pace: VecDeque::new(),
                    link: None,
                    // On migrating nobody is connected yet: they count from now.
                    absent_since: Some(Instant::now()),
                    address: n.address.clone(),
                    gone: false,
                })
            })
            .collect();
        let active = secret.is_empty();
        Arc::new(Host {
            epoch,
            secret,
            nickname: Mutex::new(clean_player_nickname(&nickname)),
            deck: Mutex::new(None),
            room: Mutex::new(Room {
                started: true,
                peers,
            }),
            next: AtomicU64::new(1),
            kicked: Mutex::new(Default::default()),
            my_player,
            my_node: Some(my_node),
            endpoint: Mutex::new(None),
            active: AtomicBool::new(active),
            finish: AtomicBool::new(false),
            current_match: Mutex::new((None, None)),
            deck_change: AtomicBool::new(false),
        })
    }

    /// Whether the game is a direct code one (without a room server).
    pub fn has_code(&self) -> bool {
        !self.secret.is_empty()
    }

    /// The node serving the game (to give its address to the others).
    pub fn set_endpoint(&self, ep: Endpoint) {
        *lock(&self.endpoint) = Some(ep);
    }

    /// Whether it allows playing (Phase K).
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    pub fn set_active(&self, on: bool) {
        self.active.store(on, Ordering::SeqCst);
    }

    /// Closed or handed over to another.
    pub fn is_finished(&self) -> bool {
        self.finish.load(Ordering::SeqCst)
    }

    /// How many players there are in the game (without the kicked ones, with this
    /// app) and how many are connected with it (with this app).
    pub fn head_count(&self) -> (usize, usize) {
        let kicked = lock(&self.kicked).clone();
        let s = lock(&self.room);
        let others: Vec<&Peer> = s
            .peers
            .iter()
            .filter(|p| {
                p.role == RoomRole::Player
                    && p.player.is_some()
                    && Some(p.node) != self.my_node
                    && !p.gone
                    && !kicked.contains(&p.node)
            })
            .collect();
        (
            others.len() + 1,
            others.iter().filter(|p| p.tx.is_some()).count() + 1,
        )
    }

    /// More than half of the players, with this app, are connected.
    pub fn has_majority(&self) -> bool {
        let (total, connected) = self.head_count();
        2 * connected > total
    }

    /// Less than half: those missing could hold the majority without this
    /// app (with exactly half, nobody has it).
    pub fn is_minority(&self) -> bool {
        let (total, connected) = self.head_count();
        2 * connected < total
    }

    /// Records how the match is going, without sending it (it is sent with the welcome).
    pub fn set_match(&self, current_match: Option<Match>, first: Option<PlayerId>) {
        *lock(&self.current_match) = (current_match, first);
    }

    /// Records whether players may change deck between games (sent with the match).
    pub fn set_deck_change(&self, on: bool) {
        self.deck_change.store(on, Ordering::Relaxed);
    }

    /// Tells every player that `player` plays the next game with `deck` (its name). It is
    /// also the answer to whoever sent the deck.
    pub fn broadcast_deck_changed(&self, player: PlayerId, deck: &str) {
        let s = lock(&self.room);
        for p in s.peers.iter().filter(|p| p.role == RoomRole::Player) {
            if let Some(tx) = &p.tx {
                let _ = tx.send(FromHost::DeckChanged {
                    player,
                    deck: deck.to_string(),
                });
            }
        }
    }

    /// Records how the match is going and sends it to the connected players.
    pub fn broadcast_match(&self, current_match: Option<Match>, first: Option<PlayerId>) {
        self.set_match(current_match, first);
        let s = lock(&self.room);
        for p in s.peers.iter().filter(|p| p.role == RoomRole::Player) {
            self.send_match(p);
        }
    }

    fn send_match(&self, p: &Peer) {
        let (current_match, first) = lock(&self.current_match).clone();
        let deck_change = self.deck_change.load(Ordering::Relaxed);
        // A single game also sends it if who starts was chosen (otherwise, the guest would
        // assume it was drawn) or if changing deck is allowed.
        if current_match.is_none() && first.is_none() && !deck_change {
            return;
        }
        if let Some(tx) = &p.tx {
            let _ = tx.send(FromHost::Match {
                current_match,
                first,
                deck_change,
            });
        }
    }

    /// Records that this player left on purpose (the former host, which
    /// handed over the game): it stops counting for the majority.
    pub fn mark_gone(&self, player: PlayerId) {
        let mut s = lock(&self.room);
        for p in s.peers.iter_mut().filter(|p| p.player == Some(player)) {
            p.gone = true;
        }
    }

    /// Whom to leave the game to if this host leaves: the connected one with the
    /// lowest seat (like the one the others would look for if it dropped).
    fn successor(&self) -> Option<PlayerId> {
        let kicked = lock(&self.kicked).clone();
        lock(&self.room)
            .peers
            .iter()
            .filter(|p| p.role == RoomRole::Player && p.tx.is_some() && !kicked.contains(&p.node))
            .filter_map(|p| p.player)
            .min()
    }

    /// Who would carry on if the host left now: only with the game
    /// started, with a direct code and some player connected.
    fn successor_if_yielding(&self) -> Option<PlayerId> {
        (self.started() && self.has_code() && !self.is_finished())
            .then(|| self.successor())
            .flatten()
    }

    /// Whether on the host leaving the game would go on with another player.
    pub fn can_hand_over(&self) -> bool {
        self.successor_if_yielding().is_some()
    }

    /// The host leaves on purpose. With the game started, with a direct
    /// code and some player connected, it hands it over: it tells everyone who
    /// carries on (so they do not wait to notice it is missing) and cuts without closing it. If not,
    /// it closes it for everyone. Returns whether it handed it over.
    pub async fn leave(&self) -> bool {
        let Some(successor) = self.successor_if_yielding() else {
            self.close();
            return false;
        };
        {
            let s = lock(&self.room);
            for p in s.peers.iter() {
                if let Some(tx) = &p.tx {
                    let _ = tx.send(FromHost::Handover {
                        player: self.my_player,
                        successor,
                    });
                }
            }
        }
        // A moment so that the notice goes out before cutting.
        tokio::time::sleep(HANDOVER_PAUSE).await;
        self.release();
        true
    }

    /// Stops being the host (hands over to another): cuts everyone without closing the
    /// game, so that they look for the host that carries on.
    pub fn release(&self) {
        self.finish.store(true, Ordering::SeqCst);
        self.set_active(false);
        let mut s = lock(&self.room);
        for p in s.peers.iter_mut() {
            p.tx = None;
            if let Some(c) = p.conn.take() {
                c.close(6u32.into(), b"other_host");
            }
        }
    }

    pub fn secret(&self) -> &str {
        &self.secret
    }

    /// Whether this node with this secret can get in.
    fn lets_in(&self, node: EndpointId, secret: Option<&str>) -> bool {
        if lock(&self.kicked).contains(&node) {
            return false;
        }
        secret.is_some_and(|s| same_secret(s, &self.secret))
    }

    pub fn started(&self) -> bool {
        lock(&self.room).started
    }

    /// Who is in the room (the host first).
    pub fn room_view(&self) -> Vec<RoomMember> {
        let s = lock(&self.room);
        let mut v = vec![RoomMember {
            id: 0,
            nickname: self.nickname(),
            role: RoomRole::Player,
            deck: lock(&self.deck).clone(),
        }];
        v.extend(
            s.peers
                .iter()
                .filter(|p| p.tx.is_some())
                .map(|p| RoomMember {
                    id: p.connection,
                    nickname: p.nickname.clone(),
                    role: p.role,
                    deck: p.deck.as_ref().map(|d| d.name.clone()),
                }),
        );
        v
    }

    /// Sends everyone in the room how it is (and tells the screen).
    pub fn notify_room<M: Table>(&self, table: &M) {
        let players = self.room_view();
        {
            let s = lock(&self.room);
            for p in s.peers.iter() {
                if let Some(tx) = &p.tx {
                    let _ = tx.send(FromHost::Room {
                        players: players.clone(),
                    });
                }
            }
        }
        table.notify(NetNotice::Room { players });
    }

    /// Admits whoever brings the secret: in the room, as new; with the
    /// game started, whoever returns (by their node) or a spectator.
    pub fn admit(
        &self,
        node: EndpointId,
        nickname: String,
        role: RoomRole,
        tx: mpsc::UnboundedSender<FromHost>,
        address: Option<String>,
    ) -> Result<Admission, &'static str> {
        let mut s = lock(&self.room);
        let connection = self.next.fetch_add(1, Ordering::SeqCst);
        let nickname = clean_player_nickname(&nickname);
        if s.started && role == RoomRole::Player {
            let Some(p) = s
                .peers
                .iter_mut()
                .find(|p| p.node == node && p.player.is_some())
            else {
                return Err("started");
            };
            p.connection = connection;
            p.tx = Some(tx);
            p.absent_since = None;
            p.gone = false;
            if address.is_some() {
                p.address = address;
            }
            if !nickname.is_empty() {
                p.nickname = nickname;
            }
            return Ok(Admission {
                connection,
                player: p.player,
                started: true,
            });
        }
        let count = s
            .peers
            .iter()
            .filter(|p| p.role == role && p.tx.is_some())
            .count();
        let max = match role {
            RoomRole::Player => MAX_PLAYERS - 1,
            RoomRole::Spectator => MAX_SPECTATORS,
        };
        if count >= max {
            return Err("full");
        }
        // If they were already there (returning to the room), their connection is replaced.
        s.peers.retain(|p| !(p.node == node && p.player.is_none()));
        s.peers.push(Peer {
            connection,
            node,
            nickname,
            role,
            deck: None,
            player: None,
            tx: Some(tx),
            conn: None,
            last_id: 0,
            pace: VecDeque::new(),
            link: None,
            absent_since: None,
            address,
            gone: false,
        });
        Ok(Admission {
            connection,
            player: None,
            started: s.started,
        })
    }

    /// The connection of whoever just got in (to be able to cut it).
    fn set_connection(&self, connection: u64, conn: Connection) {
        let mut s = lock(&self.room);
        if let Some(p) = s.peers.iter_mut().find(|p| p.connection == connection) {
            p.conn = Some(conn);
        }
    }

    /// The connection of a connected player (to request their images).
    pub fn connection_of(&self, player: PlayerId) -> Option<Connection> {
        let s = lock(&self.room);
        s.peers
            .iter()
            .find(|p| p.player == Some(player) && p.tx.is_some())
            .and_then(|p| p.conn.clone())
    }

    /// The player of this connection, if playing and the game already started.
    pub fn player_of(&self, connection: u64) -> Option<PlayerId> {
        let s = lock(&self.room);
        if !s.started {
            return None;
        }
        s.peers
            .iter()
            .find(|p| p.connection == connection && p.role == RoomRole::Player)
            .and_then(|p| p.player)
    }

    /// Records what was measured of someone's connection.
    pub fn set_link(&self, connection: u64, rtt_ms: u32, direct: bool) {
        let mut s = lock(&self.room);
        if let Some(p) = s.peers.iter_mut().find(|p| p.connection == connection) {
            p.link = Some((rtt_ms, direct));
        }
    }

    /// The link of each connected player with the host (its own, 0,
    /// goes first with 0 ms).
    pub fn links(&self) -> Vec<PlayerLink> {
        let s = lock(&self.room);
        let mut v = vec![PlayerLink {
            player: self.my_player,
            rtt_ms: 0,
            direct: true,
        }];
        v.extend(s.peers.iter().filter(|p| p.tx.is_some()).filter_map(|p| {
            let (rtt_ms, direct) = p.link?;
            Some(PlayerLink {
                player: p.player.filter(|_| p.role == RoomRole::Player)?,
                rtt_ms,
                direct,
            })
        }));
        v
    }

    /// The players of the game who are missing and for how long (the
    /// kicked ones do not count: they are already eliminated).
    pub fn absent_players(&self) -> Vec<AbsentPlayer> {
        let kicked = lock(&self.kicked).clone();
        let s = lock(&self.room);
        if !s.started {
            return Vec::new();
        }
        s.peers
            .iter()
            .filter(|p| p.role == RoomRole::Player && p.tx.is_none() && !kicked.contains(&p.node))
            .filter_map(|p| {
                Some(AbsentPlayer {
                    player: p.player?,
                    ago_ms: p.absent_since.map_or(0, |t| {
                        u32::try_from(t.elapsed().as_millis()).unwrap_or(u32::MAX)
                    }),
                })
            })
            .collect()
    }

    /// Distributes a datagram to those connected, except `except`. To
    /// spectators only if `to_spectators` (what they do not see, they are not told).
    pub fn broadcast(&self, d: &Datagram, except: Option<PlayerId>, to_spectators: bool) {
        let Some(bytes) = datagram_to_bytes(d) else {
            return;
        };
        let bytes = bytes::Bytes::from(bytes);
        let s = lock(&self.room);
        for p in s.peers.iter() {
            let Some(conn) = &p.conn else { continue };
            if p.tx.is_none() || (p.player.is_some() && p.player == except) {
                continue;
            }
            if p.role == RoomRole::Spectator && !to_spectators {
                continue;
            }
            let _ = conn.send_datagram(bytes.clone());
        }
    }

    /// Cuts a player's connection (kicking them, or in tests).
    pub fn cut_off(&self, player: PlayerId) {
        let s = lock(&self.room);
        if let Some(c) = s
            .peers
            .iter()
            .find(|p| p.player == Some(player))
            .and_then(|p| p.conn.as_ref())
        {
            c.close(3u32.into(), b"cut");
        }
    }

    /// Kicks a node (G8): its connection is cut and it no longer gets into this
    /// game. With the game started it returns its player, to consider them
    /// eliminated; in the waiting room they simply stop being there.
    pub fn kick(&self, node: EndpointId) -> Option<PlayerId> {
        lock(&self.kicked).insert(node);
        let mut s = lock(&self.room);
        let started = s.started;
        let mut player = None;
        for p in s.peers.iter_mut().filter(|p| p.node == node) {
            if started && p.role == RoomRole::Player {
                player = p.player;
            }
            if let Some(tx) = p.tx.take() {
                let _ = tx.send(FromHost::Rejection {
                    id: None,
                    reason: "kicked".into(),
                });
            }
            if let Some(c) = p.conn.take() {
                c.close(4u32.into(), b"kicked");
            }
        }
        if !started {
            s.peers.retain(|p| p.node != node);
        }
        player
    }

    /// Closes the game for everyone.
    pub fn close(&self) {
        self.finish.store(true, Ordering::SeqCst);
        let s = lock(&self.room);
        for p in s.peers.iter() {
            if let Some(tx) = &p.tx {
                let _ = tx.send(FromHost::Closed);
            }
        }
    }

    /// What the host is called.
    pub fn nickname(&self) -> String {
        lock(&self.nickname).clone()
    }

    /// The host changes its name in the waiting room; `false` if nothing
    /// changes (empty, the same or already started).
    pub fn set_nickname(&self, nickname: &str) -> bool {
        let fresh = clean_player_nickname(nickname);
        if fresh.is_empty() || self.started() {
            return false;
        }
        let mut a = lock(&self.nickname);
        if *a == fresh {
            return false;
        }
        *a = fresh;
        true
    }

    /// Someone in the room changes their name; `false` if nothing changes.
    pub fn set_nickname_of(&self, connection: u64, nickname: &str) -> bool {
        let fresh = clean_player_nickname(nickname);
        let mut s = lock(&self.room);
        if fresh.is_empty() || s.started {
            return false;
        }
        match s.peers.iter_mut().find(|p| p.connection == connection) {
            Some(p) if p.nickname != fresh => {
                p.nickname = fresh;
                true
            }
            _ => false,
        }
    }

    /// The deck someone in the room enters with.
    pub fn preparation(&self, connection: u64, deck: TableDeck) -> bool {
        let mut s = lock(&self.room);
        if s.started {
            return false;
        }
        match s
            .peers
            .iter_mut()
            .find(|p| p.connection == connection && p.role == RoomRole::Player)
        {
            Some(p) => {
                p.deck = Some(deck);
                true
            }
            None => false,
        }
    }

    /// Someone left: from the room, out; from the game, their place remains.
    pub fn disconnect(&self, connection: u64) {
        let mut s = lock(&self.room);
        if s.started {
            if let Some(p) = s.peers.iter_mut().find(|p| p.connection == connection) {
                if p.tx.is_some() {
                    p.absent_since = Some(Instant::now());
                }
                p.tx = None;
                p.conn = None;
            }
            s.peers.retain(|p| p.player.is_some() || p.tx.is_some());
        } else {
            s.peers.retain(|p| p.connection != connection);
        }
    }

    /// To start: the players in the room with a deck, in the order they
    /// entered (those who did not send one are left out).
    pub fn ready_to_start(&self) -> Vec<(u64, String, TableDeck)> {
        let s = lock(&self.room);
        s.peers
            .iter()
            .filter(|p| p.role == RoomRole::Player && p.tx.is_some())
            .filter_map(|p| Some((p.connection, p.nickname.clone(), p.deck.clone()?)))
            .collect()
    }

    /// Starts: each connection with its player. Those in the room without a deck leave.
    pub fn start(&self, assigned: &[(u64, PlayerId)]) {
        let mut s = lock(&self.room);
        s.started = true;
        for p in s.peers.iter_mut() {
            p.player = assigned
                .iter()
                .find(|(c, _)| *c == p.connection)
                .map(|(_, j)| *j);
            if p.role == RoomRole::Player && p.player.is_none() {
                if let Some(tx) = p.tx.take() {
                    let _ = tx.send(FromHost::Rejection {
                        id: None,
                        reason: "no_deck".into(),
                    });
                }
            }
        }
        s.peers
            .retain(|p| p.role == RoomRole::Spectator || p.player.is_some());
    }

    /// Who is who (so that anyone can carry on as host).
    pub fn nodes(&self, me: EndpointId) -> Vec<PlayerNode> {
        let kicked = lock(&self.kicked).clone();
        let mine = lock(&self.endpoint)
            .as_ref()
            .and_then(|e| serde_json::to_string(&e.addr()).ok());
        let s = lock(&self.room);
        let mut v = vec![PlayerNode {
            player: self.my_player,
            node: me.to_string(),
            address: mine,
        }];
        v.extend(
            s.peers
                .iter()
                // Whoever left on purpose is not a candidate to carry on as host.
                .filter(|p| p.node != me && !p.gone && !kicked.contains(&p.node))
                .filter_map(|p| {
                    Some(PlayerNode {
                        player: p.player.filter(|_| p.role == RoomRole::Player)?,
                        node: p.node.to_string(),
                        address: p.address.clone(),
                    })
                }),
        );
        v.sort_by_key(|n| n.player);
        v
    }

    /// The whole game to a player, or its view to a spectator.
    pub fn welcome(&self, connection: u64, game: &Game, nodes: Vec<PlayerNode>) {
        let s = lock(&self.room);
        let Some(p) = s.peers.iter().find(|p| p.connection == connection) else {
            return;
        };
        let Some(tx) = &p.tx else { return };
        let m = match (p.role, p.player) {
            (RoomRole::Player, Some(me)) => FromHost::Welcome {
                epoch: self.epoch,
                me,
                game: Box::new(game.clone()),
                nodes,
            },
            _ => FromHost::SpectatorView {
                epoch: self.epoch,
                view: Box::new(view(game, Viewer::Spectator)),
                nodes,
            },
        };
        let _ = tx.send(m);
        if p.role == RoomRole::Player {
            self.send_match(p);
        }
    }

    /// Everyone's welcomes (on starting).
    pub fn welcome_all(&self, game: &Game, me: EndpointId) {
        let nodes = self.nodes(me);
        let connections: Vec<u64> = lock(&self.room)
            .peers
            .iter()
            .map(|p| p.connection)
            .collect();
        for c in connections {
            self.welcome(c, game, nodes.clone());
        }
    }

    /// Distributes a just made event: to players, the event (with the
    /// confirmation of their intent and, every 50, the fingerprint); to
    /// spectators, their patch (or their whole view, if it was an undo).
    pub fn distribute(&self, game: &Game, done: &Done, origin: Option<(PlayerId, u64)>) {
        let s = lock(&self.room);
        let seq = done.event.seq;
        let fingerprint = seq
            .is_multiple_of(FINGERPRINT_EVERY)
            .then(|| table_engine::fingerprint(game));
        let restores = matches!(done.event.change, Change::Restore { .. });
        let mut spectator = None;
        for p in s.peers.iter() {
            let Some(tx) = &p.tx else { continue };
            let m = match (p.role, p.player) {
                (RoomRole::Player, Some(j)) => FromHost::Event {
                    epoch: self.epoch,
                    event: Box::new(done.event.clone()),
                    confirms: origin.filter(|(o, _)| *o == j).map(|(_, id)| id),
                    fingerprint: fingerprint.clone(),
                },
                (RoomRole::Spectator, _) => spectator
                    .get_or_insert_with(|| for_spectator(self.epoch, game, done, restores))
                    .clone(),
                _ => continue,
            };
            let _ = tx.send(m);
        }
    }

    /// Whether intent `id` of this connection has to be done: not repeated and
    /// without exceeding the rate. Returns the player, or the rejection reason
    /// (`None` = repeated, dropped with no more ado).
    fn can(&self, connection: u64, id: u64) -> Result<PlayerId, Option<&'static str>> {
        let mut s = lock(&self.room);
        let started = s.started;
        let Some(p) = s.peers.iter_mut().find(|p| p.connection == connection) else {
            return Err(Some("no_game"));
        };
        let Some(j) = p.player.filter(|_| started) else {
            return Err(Some(if p.role == RoomRole::Spectator {
                "spectator"
            } else {
                "no_game"
            }));
        };
        if id <= p.last_id {
            return Err(None);
        }
        let now = Instant::now();
        while p
            .pace
            .front()
            .is_some_and(|t| now.duration_since(*t) > Duration::from_secs(1))
        {
            p.pace.pop_front();
        }
        if p.pace.len() >= PACE {
            return Err(Some("too_fast"));
        }
        p.pace.push_back(now);
        p.last_id = id;
        Ok(j)
    }

    fn send(&self, connection: u64, m: FromHost) {
        let s = lock(&self.room);
        if let Some(tx) = s
            .peers
            .iter()
            .find(|p| p.connection == connection)
            .and_then(|p| p.tx.as_ref())
        {
            let _ = tx.send(m);
        }
    }
}

/// Starts the networked game: the host is player 0 (with `config`, which
/// carries the host and, after it, what the host chose for each guest:
/// color and team, in the same order as `order`) and those in the room with a deck,
/// the following ones. `order` is the guests' connections by seat;
/// empty, by order of arrival. If they are not exactly those in the room
/// (someone entered or left in between), it is rejected with `room_changed` and nothing
/// starts. Opens the session on `table` and sends the welcomes.
pub fn start_game<M: Table>(
    host_state: &Arc<Host>,
    table: &M,
    me: EndpointId,
    mut config: crate::table::session::TableConfig,
    deck: TableDeck,
    order: &[u64],
) -> crate::error::AppResult<()> {
    let mut guests = host_state.ready_to_start();
    if !order.is_empty() {
        let mut in_room: Vec<u64> = guests.iter().map(|(c, ..)| *c).collect();
        let mut requested = order.to_vec();
        in_room.sort_unstable();
        requested.sort_unstable();
        if in_room != requested {
            return Err(
                crate::error::AppError::new(crate::error::ErrorCode::Rejected)
                    .with("reason", "room_changed"),
            );
        }
        guests = order
            .iter()
            .filter_map(|c| guests.iter().find(|(x, ..)| x == c).cloned())
            .collect();
    }
    // What the host chose for each guest, by position.
    let chosen_ones = config.players.split_off(1.min(config.players.len()));
    let mut decks = vec![deck];
    let mut assigned = Vec::new();
    for (i, (connection, nickname, d)) in guests.into_iter().enumerate() {
        let j = PlayerId(u8::try_from(i + 1).unwrap_or(u8::MAX));
        let chosen_one = chosen_ones.get(i);
        config.players.push(crate::table::session::TablePlayer {
            deck_id: String::new(),
            name: if nickname.trim().is_empty() {
                d.name.clone()
            } else {
                nickname
            },
            color: chosen_one
                .map(|e| e.color.clone())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| super::colors::for_seat(i + 1)),
            list: None,
            team: chosen_one.and_then(|e| e.team),
        });
        decks.push(d);
        assigned.push((connection, j));
    }
    let first = config.first;
    host_state.set_deck_change(config.deck_change);
    let session = crate::table::session::Session::online(config, decks, host_state.clone())?;
    let game = session.game().clone();
    host_state.set_match(session.current_match.clone(), first);
    host_state.start(&assigned);
    table.with_session(|m| *m = Some(session));
    host_state.welcome_all(&game, me);
    watch_absent(host_state, table.clone(), MULLIGAN_TIMEOUT);
    // The others' images, in advance: those that never come out are also
    // needed for the history replay.
    tauri::async_runtime::spawn(super::images::preload_host(
        table.clone(),
        host_state.clone(),
    ));
    Ok(())
}

/// A guest's deck for the next game (`ChangeDeck`): it only touches that of whoever sends it.
/// If it can be done, the session tells everyone (`DeckChanged`, which is also the answer).
fn change_deck_of<M: Table>(host_state: &Arc<Host>, table: &M, connection: u64, deck: TableDeck) {
    let Some(j) = host_state.player_of(connection) else {
        host_state.send(
            connection,
            FromHost::DeckChangeRefused {
                reason: "no_game".into(),
            },
        );
        return;
    };
    let r = table.with_session(|m| match m.as_mut() {
        Some(s) => s.change_deck_of(j, deck, None),
        None => Err(crate::error::AppError::new(
            crate::error::ErrorCode::NotFound,
        )),
    });
    if let Err(e) = r {
        host_state.send(
            connection,
            FromHost::DeckChangeRefused {
                reason: e
                    .params
                    .get("reason")
                    .cloned()
                    .unwrap_or_else(|| format!("{:?}", e.code)),
            },
        );
    }
}

/// How long to wait for the handover notice to go out before cutting.
const HANDOVER_PAUSE: Duration = Duration::from_millis(250);

/// How long to wait for a player who left during the mulligan before keeping
/// for them the hand they have.
pub const MULLIGAN_TIMEOUT: Duration = Duration::from_secs(60);

/// Watches those missing from a game already open on `table` (G8): tells
/// the host's screen who is missing when it changes (the others are told
/// by the heartbeat) and, after a minute in the mulligan, keeps their hand
/// for them. It ends on its own when the game closes.
pub fn watch_absent<M: Table>(host_state: &Arc<Host>, table: M, mulligan_timeout: Duration) {
    let weak = Arc::downgrade(host_state);
    tauri::async_runtime::spawn(async move {
        let mut latest: Option<Vec<PlayerId>> = None;
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let Some(host_state) = weak.upgrade() else {
                return;
            };
            if table.with_session(|m| m.is_none()) {
                return;
            }
            let absent_players = host_state.absent_players();
            let who: Vec<PlayerId> = absent_players.iter().map(|a| a.player).collect();
            if latest.as_ref() != Some(&who) {
                latest = Some(who);
                table.notify(NetNotice::AbsentPlayers {
                    rows: absent_players.clone(),
                });
            }
            for a in absent_players
                .iter()
                .filter(|a| u128::from(a.ago_ms) >= mulligan_timeout.as_millis())
            {
                table.with_session(|m| {
                    let Some(s) = m.as_mut() else { return };
                    // Paused, nothing moves: whoever is missing is waited for too.
                    if s.game().paused {
                        return;
                    }
                    if let Some(action) = table_engine::absence::default_keep(s.game(), a.player) {
                        if let Err(e) = s.act_for(a.player, action) {
                            tracing::warn!(error = ?e.code, "could not keep the hand for the absent player");
                        }
                    }
                });
            }
        }
    });
}

fn for_spectator(epoch: u32, game: &Game, done: &Done, restores: bool) -> FromHost {
    if restores {
        FromHost::SpectatorView {
            epoch,
            view: Box::new(view(game, Viewer::Spectator)),
            // It already has the nodes from its first view.
            nodes: Vec::new(),
        }
    } else {
        let patch = patch(game, &done.touched, Viewer::Spectator);
        let event = visible_event(game, &done.event.change, &patch.removed)
            .then(|| Box::new(done.event.clone()));
        FromHost::SpectatorPatch {
            epoch,
            patch: Box::new(patch),
            event,
        }
    }
}

/// The fields of `Action` (and of what it contains) that name cards, as
/// they come out in JSON.
const CARD_FIELDS: &[&str] = &[
    // `LinkTargets`.
    "add",
    "bottom",
    "card",
    "cards",
    "choice",
    "chosen",
    "commander",
    // `ResolveCombat`: `(card, kind, n)` and the cards that would die.
    "counters",
    "dies",
    "except",
    "exile",
    "graveyard",
    "pile",
    "remove",
    "rest",
    // What an effect or a hold comes from.
    "source",
    "to",
    "toBottom",
    "top",
    "under",
];

/// The cards a change names. They are read from the JSON by field name
/// so as not to have to touch this code with each new action; if some number
/// is extra, the spectator misses that log line, never the other way round.
fn named_cards(change: &Change) -> Vec<u32> {
    fn ids(v: &serde_json::Value, out: &mut Vec<u32>) {
        match v {
            serde_json::Value::Number(n) => {
                out.extend(n.as_u64().and_then(|x| u32::try_from(x).ok()))
            }
            serde_json::Value::Array(a) => {
                for x in a {
                    match x {
                        serde_json::Value::Number(_) => ids(x, out),
                        // `(CardId, Destination)`: the card goes first.
                        serde_json::Value::Array(pair) => {
                            if let Some(first) = pair.first() {
                                ids(first, out);
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    fn walk(v: &serde_json::Value, out: &mut Vec<u32>) {
        match v {
            serde_json::Value::Object(m) => {
                // `DiscardMode::Chosen` goes as `{type: "chosen", value: [...]}`.
                if m.get("type").and_then(|t| t.as_str()) == Some("chosen") {
                    if let Some(value) = m.get("value") {
                        ids(value, out);
                    }
                }
                for (k, x) in m {
                    if CARD_FIELDS.contains(&k.as_str()) {
                        ids(x, out);
                    }
                    walk(x, out);
                }
            }
            serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    if let Ok(v) = serde_json::to_value(change) {
        walk(&v, &mut out);
    }
    out
}

/// Whether the spectator can receive the event as is: all the cards it
/// names they see now (in a public or revealed zone) or saw before
/// this event (`removed` of the patch). If not, they only get the patch: the
/// id of a hidden card (from hand to library, for example) would say
/// something their view does not say. An undo never reaches them as an event (it carries the
/// whole game).
fn visible_event(game: &Game, change: &Change, removed: &[table_engine::CardId]) -> bool {
    if matches!(change, Change::Restore { .. }) {
        return false;
    }
    // Notes (private or not) reach the spectator only in the patch.
    if matches!(change, Change::Action { action, .. } if action.is_note()) {
        return false;
    }
    named_cards(change).into_iter().all(|n| {
        let id = table_engine::CardId(n);
        if removed.contains(&id) {
            return true;
        }
        match (game.location(id), game.cards.get(&id)) {
            (Some((zone, i)), Some(c)) => {
                zone.is_public()
                    || table_engine::visibility::sees(game, c, &zone, i, Viewer::Spectator)
            }
            // It no longer exists (a token that left): it was in sight.
            _ => true,
        }
    })
}

/// Serves the connections arriving at the node while it lasts.
pub async fn handle<M: Table>(ep: Endpoint, host_state: Arc<Host>, table: M) {
    // While the game lasts, this loop is the only one that accepts on the node:
    // `transfer/` yields `deck/1` to it (the node is the same one, never two `accept`s).
    let _yielded = crate::transfer::yield_node(ep.id());
    host_state.set_endpoint(ep.clone());
    if host_state.has_code() {
        // Without a server, the host watches its majority (Phase K).
        tokio::spawn(super::succession::watch(
            Arc::downgrade(&host_state),
            ep.clone(),
            table.clone(),
        ));
    }
    while let Some(incoming) = ep.accept().await {
        let host_state = host_state.clone();
        let table = table.clone();
        let me = ep.id();
        tokio::spawn(async move {
            let Ok(conn) = incoming.await else { return };
            let alpn = conn.alpn().to_vec();
            if is_table(&alpn) {
                handle_connection(conn, host_state, table, me).await;
            } else if is_img(&alpn) {
                // Custom images (E8).
                super::images::serve(conn, table).await;
            } else if is_deck(&alpn) {
                // Transferring a deck does not touch the game (`transfer/`).
                table.handle_deck(conn);
            }
        });
    }
}

pub(crate) async fn handle_connection<M: Table>(
    conn: Connection,
    host_state: Arc<Host>,
    table: M,
    me: EndpointId,
) {
    let node = conn.remote_id();
    let Ok(Ok((mut tx, mut rx))) = tokio::time::timeout(HELLO_TIMEOUT, conn.accept_bi()).await
    else {
        conn.close(1u32.into(), b"sin stream");
        return;
    };
    // First of all, the Hello (with a size limit and deadline): without it nothing else is read.
    let hello = match tokio::time::timeout(HELLO_TIMEOUT, read_hello(&mut rx)).await {
        Ok(Ok(h)) => h,
        _ => {
            conn.close(1u32.into(), b"hola");
            return;
        }
    };
    let ToHost::Hello {
        protocol,
        app_version: v,
        catalog_version,
        role,
        nickname,
        secret,
        address,
        only_if_active,
        ..
    } = hello
    else {
        return;
    };
    // Its address is only valid if it is its node's.
    let address =
        address.filter(|d| serde_json::from_str::<EndpointAddr>(d).is_ok_and(|a| a.id == node));
    let rejection = if protocol != PROTOCOL
        || v != app_version()
        || catalog_version != table_engine::CATALOG_VERSION
    {
        Some("version")
    } else if !host_state.lets_in(node, secret.as_deref()) {
        Some("code")
    } else if only_if_active && !host_state.is_active() {
        Some("not_active")
    } else {
        None
    };
    if let Some(reason) = rejection {
        if protocol <= LAST_OLD_NAMES_PROTOCOL {
            // It could not read anything else.
            let _ = write_frame(&mut tx, OLD_VERSION_REJECTION, GENERAL_CAP).await;
        } else {
            let _ = write_from_host(
                &mut tx,
                &FromHost::Rejection {
                    id: None,
                    reason: reason.into(),
                },
            )
            .await;
        }
        let _ = tx.finish();
        tokio::time::sleep(Duration::from_millis(200)).await;
        conn.close(2u32.into(), reason.as_bytes());
        return;
    }
    let (output, mut input) = mpsc::unbounded_channel::<FromHost>();
    let admission = match host_state.admit(node, nickname, role, output.clone(), address) {
        Ok(a) => a,
        Err(reason) => {
            let _ = write_from_host(
                &mut tx,
                &FromHost::Rejection {
                    id: None,
                    reason: reason.into(),
                },
            )
            .await;
            let _ = tx.finish();
            tokio::time::sleep(Duration::from_millis(200)).await;
            conn.close(2u32.into(), reason.as_bytes());
            return;
        }
    };
    host_state.set_connection(admission.connection, conn.clone());
    // The other streams it opens are image requests.
    let images = tokio::spawn(super::images::serve_connection(
        conn.clone(),
        table.clone(),
        Some(host_state.clone()),
    ));
    // Heartbeats, links and live movement, by datagrams (E7, E10).
    let latency = tokio::spawn(super::latency::handle_host(
        conn.clone(),
        host_state.clone(),
        table.clone(),
        admission.connection,
        super::latency::HEARTBEAT_EVERY,
    ));
    // What goes out to it, in order, through its own task.
    let writer = tokio::spawn(async move {
        while let Some(m) = input.recv().await {
            if write_from_host(&mut tx, &m).await.is_err() {
                break;
            }
            if matches!(m, FromHost::Closed | FromHost::Handover { .. }) {
                let _ = tx.finish();
                break;
            }
        }
    });
    if admission.started {
        // Returns (or enters to watch): the whole game or their view.
        let game = table.with_session(|m| m.as_ref().map(|s| s.game().clone()));
        if let Some(p) = game {
            host_state.welcome(admission.connection, &p, host_state.nodes(me));
        }
    } else {
        host_state.notify_room(&table);
    }
    loop {
        let m = match read_to_host(&mut rx).await {
            Ok(m) => m,
            Err(e) => {
                tracing::info!(error = %e, "a player's connection closed");
                break;
            }
        };
        match m {
            ToHost::Hello { .. } => break,
            ToHost::Preparation { deck } => {
                if host_state.preparation(admission.connection, deck) {
                    host_state.notify_room(&table);
                }
            }
            ToHost::Nickname { nickname } => {
                if host_state.set_nickname_of(admission.connection, &nickname) {
                    host_state.notify_room(&table);
                }
            }
            ToHost::Intent { id, action } => match host_state.can(admission.connection, id) {
                Ok(j) => {
                    let r = table.with_session(|m| match m.as_mut() {
                        Some(s) => s.remote_action(j, id, action),
                        None => Err(crate::error::AppError::new(
                            crate::error::ErrorCode::NotFound,
                        )),
                    });
                    if let Err(e) = r {
                        let reason = e
                            .params
                            .get("reason")
                            .cloned()
                            .unwrap_or_else(|| format!("{:?}", e.code));
                        host_state.send(
                            admission.connection,
                            FromHost::Rejection {
                                id: Some(id),
                                reason,
                            },
                        );
                    }
                }
                Err(Some(reason)) => host_state.send(
                    admission.connection,
                    FromHost::Rejection {
                        id: Some(id),
                        reason: reason.into(),
                    },
                ),
                Err(None) => {}
            },
            ToHost::ChangeDeck { deck } => {
                change_deck_of(&host_state, &table, admission.connection, deck);
            }
            // Nobody with this protocol sends them (there is no sideboard since 12).
            ToHost::AskSideboard | ToHost::SwapSideboard { .. } => host_state.send(
                admission.connection,
                FromHost::SideboardRefused {
                    reason: "no_sideboard".into(),
                },
            ),
            ToHost::Ask { from_seq } => {
                // The events they are missing; if there are none, the whole game.
                let r = table.with_session(|m| {
                    m.as_ref().map(|s| {
                        let events: Vec<Event> = s
                            .log
                            .events
                            .iter()
                            .filter(|e| e.seq >= from_seq)
                            .cloned()
                            .collect();
                        let has_all = from_seq > s.log.initial.seq
                            && events.first().is_some_and(|e| e.seq == from_seq);
                        (has_all.then_some(events), s.game().clone())
                    })
                });
                match r {
                    Some((Some(events), _)) => {
                        for e in events {
                            host_state.send(
                                admission.connection,
                                FromHost::Event {
                                    epoch: host_state.epoch,
                                    event: Box::new(e),
                                    confirms: None,
                                    fingerprint: None,
                                },
                            );
                        }
                    }
                    Some((None, p)) => {
                        host_state.welcome(admission.connection, &p, host_state.nodes(me))
                    }
                    None => {}
                }
            }
            ToHost::Goodbye => break,
        }
    }
    host_state.disconnect(admission.connection);
    if !host_state.started() {
        host_state.notify_room(&table);
    }
    drop(output);
    writer.abort();
    images.abort();
    latency.abort();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::session::tests::{config, test_deck};
    use crate::table::session::Session;
    use table_engine::action::{Destination, DestinationZone, Position};
    use table_engine::model::{Zone, ZoneRef};
    use table_engine::Action;

    fn move_card(cards: Vec<table_engine::CardId>, zone: Zone) -> Change {
        Change::Action {
            action: Action::Move {
                cards,
                to: Destination {
                    zone: DestinationZone::Owned(zone),
                    player: None,
                    position: Position::Top,
                },
                how: None,
            },
            random: None,
            dealt_damage: Vec::new(),
            ghosts: None,
        }
    }

    #[test]
    fn spectator_never_gets_hidden_card_ids() {
        let s = Session::create(config(), vec![test_deck()]).unwrap();
        let p = s.game();
        let me = PlayerId(0);
        let hidden = p.zone(&ZoneRef::from(me, Zone::Library))[5];
        // From library to hand: not seen before or after.
        assert!(!visible_event(p, &move_card(vec![hidden], Zone::Hand), &[]));
        // If the patch removes it from their view, they were seeing it.
        assert!(visible_event(
            p,
            &move_card(vec![hidden], Zone::Hand),
            &[hidden]
        ));
        // Actions without cards (drawing) and cards that no longer exist, yes.
        let draw = Change::Action {
            action: Action::Draw { n: 1 },
            random: None,
            dealt_damage: Vec::new(),
            ghosts: None,
        };
        assert!(visible_event(p, &draw, &[]));
        assert!(visible_event(
            p,
            &move_card(vec![table_engine::CardId(9_999)], Zone::Graveyard),
            &[]
        ));
    }

    #[test]
    fn spectator_gets_no_note_events() {
        let s = Session::create(config(), vec![test_deck()]).unwrap();
        let note = Change::Action {
            action: Action::AddNote {
                text: "secreto".into(),
                temporary: false,
                private: true,
            },
            random: None,
            dealt_damage: Vec::new(),
            ghosts: None,
        };
        assert!(!visible_event(s.game(), &note, &[]));
    }

    #[test]
    fn cards_are_read_from_every_field_naming_them() {
        let c = move_card(
            vec![table_engine::CardId(3), table_engine::CardId(4)],
            Zone::Hand,
        );
        assert_eq!(named_cards(&c), vec![3, 4]);
        let d = Change::Dice {
            rolls: vec![],
            animation_seed: 7,
        };
        assert!(named_cards(&d).is_empty());
        // Every action whose card list goes under a name of its own.
        let id = table_engine::CardId(5);
        let named = |action: Action| {
            named_cards(&Change::Action {
                action,
                random: None,
                dealt_damage: Vec::new(),
                ghosts: None,
            })
        };
        for action in [
            Action::SwitchFace { card: id },
            Action::Tap {
                cards: vec![id],
                tapped: true,
            },
            Action::Attach { card: id, to: None },
            Action::KeepHand {
                to_bottom: vec![id],
            },
            Action::Reorder {
                from: PlayerId(0),
                top: vec![id],
                bottom: vec![],
                graveyard: vec![],
                exile: vec![],
            },
            Action::Reorder {
                from: PlayerId(0),
                top: vec![],
                bottom: vec![id],
                graveyard: vec![],
                exile: vec![],
            },
            Action::Reorder {
                from: PlayerId(0),
                top: vec![],
                bottom: vec![],
                graveyard: vec![id],
                exile: vec![],
            },
            Action::Reorder {
                from: PlayerId(0),
                top: vec![],
                bottom: vec![],
                graveyard: vec![],
                exile: vec![id],
            },
            Action::CommanderDamage {
                player: PlayerId(0),
                commander: id,
                delta: 1,
            },
            Action::Group {
                cards: vec![],
                under: Some(id),
            },
            Action::Detach {
                pile: id,
                as_they_are: true,
            },
            Action::DecideSparring {
                reaction: u64::MAX,
                decision: table_engine::sparring::Decision::Accept,
                choice: Some(id),
            },
            Action::Discard {
                mode: table_engine::action::DiscardMode::Chosen(vec![id]),
            },
            Action::ResolveDig {
                chosen: vec![(
                    id,
                    Destination {
                        zone: DestinationZone::Owned(Zone::Hand),
                        player: None,
                        position: Position::Top,
                    },
                )],
                rest: vec![],
                to: table_engine::action::DigRest::Top,
            },
            Action::ResolveDig {
                chosen: vec![],
                rest: vec![id],
                to: table_engine::action::DigRest::Top,
            },
        ] {
            assert!(named(action.clone()).contains(&5), "{action:?}");
        }
    }
}
