//! **Latency, path, clock with the host and live movement** (E7, E10).
//!
//! Everything goes by datagrams of the game connection (`proxy-builder/mesa/1`):
//! they are not reliable and it does not matter, because they repeat on their own.
//!
//! - **Heartbeat and echo** (every 2 s): the player sends `Heartbeat { t }` and the
//!   host returns `Echo { t, t_host }`. From there come the app's own RTT and
//!   the **clock offset**: `t_host − (t + RTT/2)`, with the median
//!   of the last 10. The turn timer counts from the host's time
//!   (`Turn.since_ms` is set by it), so the screen reads the
//!   time as `Date.now() + offset` and everyone shows the same.
//! - **Links** (every 2 s): the host measures each connection (iroh's RTT and
//!   whether the path is direct or through a relay) and sends the table to everyone.
//! - **Live movements and pings** (E7): what each player drags and their
//!   cursor, and the notice rings. The host **sets** who sends them
//!   (it never trusts the `player` they carry), limits them and distributes them; a
//!   spectator only gets them if the card is visible to them.
//!
//! None of this is saved, nor goes into the log or the replay.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use iroh::endpoint::Connection;
use table_engine::model::Game;
use table_engine::{CardId, PlayerId, Viewer};

use super::host::Host;
use super::protocol::{
    datagram_from_bytes, datagram_to_bytes, Datagram, PlayerLink, RoomRole, COORD_MAX, MAX_MORE,
};
use super::table::{NetNotice, Table};
use crate::state::AppState;

/// How often the heartbeat (and the link table) goes.
pub const HEARTBEAT_EVERY: Duration = Duration::from_secs(2);
/// How many offsets are averaged.
const SAMPLES: usize = 10;
/// Live movements per second the host accepts from a player (the screen
/// sends 20 for the drag and 10 for the cursor, at most).
const GHOSTS_PER_SECOND: usize = 60;

/// This app's time, in ms since 1970.
pub fn now_ms() -> u64 {
    crate::table::session::now_ms()
}

/// The time of a datagram leaving the screen: the current one, but never
/// equal to or lower than the previous one's (the host drops what is not
/// newer, and two moves in the same millisecond must not step on each other).
fn stamp() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = now_ms();
    let mut previous = LAST.load(Ordering::Relaxed);
    loop {
        let fresh = now.max(previous.saturating_add(1));
        match LAST.compare_exchange_weak(previous, fresh, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return fresh,
            Err(p) => previous = p,
        }
    }
}

/// The host's clock as seen from here.
#[derive(Debug, Default)]
pub struct Clock {
    offsets: VecDeque<i64>,
}

impl Clock {
    /// The echo of a heartbeat sent at `t` (local time) arrives, with the host's
    /// time on receiving it, and `now` is the current local time. Returns
    /// the app's RTT in ms (`None` if the clock went backwards).
    pub fn echo(&mut self, t: u64, t_host: u64, now: u64) -> Option<u32> {
        let rtt = now.checked_sub(t)?;
        // The echo took half an RTT to come back: at instant `t + rtt/2` here,
        // the host showed `t_host`.
        let half = i64::try_from(rtt / 2).unwrap_or(i64::MAX);
        let offset = i64::try_from(t_host)
            .unwrap_or(i64::MAX)
            .saturating_sub(i64::try_from(t).unwrap_or(i64::MAX).saturating_add(half));
        self.offsets.push_back(offset);
        while self.offsets.len() > SAMPLES {
            self.offsets.pop_front();
        }
        Some(u32::try_from(rtt).unwrap_or(u32::MAX))
    }

    /// What has to be added to the time here to get the host's
    /// (the median of the last samples; 0 if there are none yet).
    pub fn offset_ms(&self) -> i32 {
        if self.offsets.is_empty() {
            return 0;
        }
        let mut v: Vec<i64> = self.offsets.iter().copied().collect();
        v.sort_unstable();
        let n = v.len();
        let median = if n % 2 == 1 {
            v[n / 2]
        } else {
            (v[n / 2 - 1] + v[n / 2]) / 2
        };
        i32::try_from(median.clamp(i64::from(i32::MIN), i64::from(i32::MAX))).unwrap_or(0)
    }
}

/// Discards old datagrams: from each player and class only those
/// carrying a time greater than the last one's count.
#[derive(Debug, Default)]
pub struct Freshness {
    latest: BTreeMap<(PlayerId, u8), u64>,
}

impl Freshness {
    pub fn admits(&mut self, player: PlayerId, class_id: u8, t: u64) -> bool {
        match self.latest.get(&(player, class_id)) {
            Some(&u) if t <= u => false,
            _ => {
                self.latest.insert((player, class_id), t);
                true
            }
        }
    }
}

const GHOST_CLASS: u8 = 0;
const SIGNAL_CLASS: u8 = 1;

/// What is measured of a connection: the RTT (ms) and whether the path is direct.
pub fn measure(conn: &Connection) -> Option<(u32, bool)> {
    let paths = conn.paths();
    let p = paths.iter().find(|p| p.is_selected())?;
    Some((
        u32::try_from(p.rtt().as_millis()).unwrap_or(u32::MAX),
        p.is_ip(),
    ))
}

pub(super) fn send(conn: &Connection, d: &Datagram) {
    if let Some(b) = datagram_to_bytes(d) {
        // If it does not fit or the connection closed, it is lost: that is how it is.
        let _ = conn.send_datagram(Bytes::from(b));
    }
}

/// Whether a spectator would see this card as it is now (if not, not even the
/// movement of what is being dragged reaches them).
pub fn visible_to_spectator(p: &Game, card: CardId) -> bool {
    let Some(c) = p.cards.get(&card) else {
        return false;
    };
    p.location(card)
        .is_some_and(|(zone, i)| table_engine::visibility::sees(p, c, &zone, i, Viewer::Spectator))
}

fn clamp_coordinate(v: u16) -> u16 {
    v.min(COORD_MAX)
}

// ───────────────────────── host ─────────────────────────────

/// Serves the datagrams of a player (or spectator) connected to the
/// host, and every `every` sends them the link table.
pub async fn handle_host<M: Table>(
    conn: Connection,
    host_state: Arc<Host>,
    table: M,
    connection: u64,
    every: Duration,
) {
    let mut tick = tokio::time::interval(every);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut freshness = Freshness::default();
    let mut pace: VecDeque<Instant> = VecDeque::new();
    loop {
        tokio::select! {
            d = conn.read_datagram() => {
                let Ok(bytes) = d else { return };
                let Some(dg) = datagram_from_bytes(&bytes) else { continue };
                process_on_host(&conn, &host_state, &table, connection, dg, &mut freshness, &mut pace);
            }
            _ = tick.tick() => {
                if let Some((rtt, direct)) = measure(&conn) {
                    host_state.set_link(connection, rtt, direct);
                }
                let rows = host_state.links();
                send(&conn, &Datagram::Links { rows: rows.clone(), absent_players: host_state.absent_players(), t: now_ms() });
                table.notify(NetNotice::Links { offset_ms: 0, rows });
            }
        }
    }
}

fn process_on_host<M: Table>(
    conn: &Connection,
    host_state: &Arc<Host>,
    table: &M,
    connection: u64,
    dg: Datagram,
    freshness: &mut Freshness,
    pace: &mut VecDeque<Instant>,
) {
    match dg {
        Datagram::Heartbeat { t } => send(
            conn,
            &Datagram::Echo {
                t,
                t_host: now_ms(),
            },
        ),
        Datagram::Ghost {
            board,
            card,
            mut more,
            x,
            y,
            t,
            ..
        } => {
            let Some(who) = host_state.player_of(connection) else {
                return;
            };
            if !within_pace(pace) || !freshness.admits(who, GHOST_CLASS, t) {
                return;
            }
            more.truncate(MAX_MORE);
            let cards: Vec<CardId> = card.into_iter().chain(more.iter().copied()).collect();
            let d = Datagram::Ghost {
                player: who,
                board,
                card,
                more,
                x: clamp_coordinate(x),
                y: clamp_coordinate(y),
                t,
            };
            broadcast(host_state, table, &d, Some(who), &cards);
        }
        Datagram::Signal { card, to: a, t, .. } => {
            let Some(who) = host_state.player_of(connection) else {
                return;
            };
            if !within_pace(pace) || !freshness.admits(who, SIGNAL_CLASS, t) {
                return;
            }
            let d = Datagram::Signal {
                player: who,
                card,
                to: a,
                t,
            };
            broadcast(host_state, table, &d, Some(who), card.as_slice());
        }
        // Echo and Links go from the host to the others: from a player they are not valid.
        Datagram::Echo { .. } | Datagram::Links { .. } => {}
    }
}

fn within_pace(pace: &mut VecDeque<Instant>) -> bool {
    let now = Instant::now();
    while pace
        .front()
        .is_some_and(|t| now.duration_since(*t) > Duration::from_secs(1))
    {
        pace.pop_front();
    }
    if pace.len() >= GHOSTS_PER_SECOND {
        return false;
    }
    pace.push_back(now);
    true
}

/// Distributes it to the others and tells the host's screen.
fn broadcast<M: Table>(
    host_state: &Arc<Host>,
    table: &M,
    d: &Datagram,
    except: Option<PlayerId>,
    cards: &[CardId],
) {
    // First the session and then the room, never the other way round (lock order).
    // The spectator only gets it if they see all the cards being dragged.
    let visible = cards.iter().all(|c| {
        table.with_session(|m| {
            m.as_ref()
                .is_some_and(|s| visible_to_spectator(s.game(), *c))
        })
    });
    host_state.broadcast(d, except, visible);
    notify_movement(table, d);
}

/// What arrives from another, to the screen.
fn notify_movement<M: Table>(table: &M, d: &Datagram) {
    match d {
        Datagram::Ghost {
            player,
            board,
            card,
            more,
            x,
            y,
            ..
        } => table.notify(NetNotice::Ghost {
            player: *player,
            board: *board,
            card: *card,
            more: more.clone(),
            x: *x,
            y: *y,
        }),
        Datagram::Signal {
            player,
            card,
            to: a,
            ..
        } => table.notify(NetNotice::Signal {
            player: *player,
            card: *card,
            to: *a,
        }),
        _ => {}
    }
}

// ───────────────────────── guest ────────────────────────────

/// Serves the host's datagrams and sends it the heartbeat every `every`.
/// `local_clock` is this app's time (in tests, an offset one).
pub async fn handle_guest<M: Table>(
    conn: Connection,
    table: M,
    local_clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    every: Duration,
) {
    let mut tick = tokio::time::interval(every);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut clock = Clock::default();
    let mut freshness = Freshness::default();
    let mut rows: Vec<PlayerLink> = Vec::new();
    let mut app_rtt: Option<u32> = None;
    loop {
        tokio::select! {
            d = conn.read_datagram() => {
                let Ok(bytes) = d else { return };
                let Some(dg) = datagram_from_bytes(&bytes) else { continue };
                match dg {
                    Datagram::Echo { t, t_host } => {
                        if let Some(r) = clock.echo(t, t_host, local_clock()) {
                            app_rtt = Some(r);
                            notify_links(&table, &conn, &clock, &rows, app_rtt);
                        }
                    }
                    Datagram::Links { rows: fresh_rows, absent_players: ausentes, .. } => {
                        rows = fresh_rows;
                        table.notify(NetNotice::AbsentPlayers { rows: ausentes });
                        notify_links(&table, &conn, &clock, &rows, app_rtt);
                    }
                    Datagram::Ghost { player: jugador, t, .. } => {
                        if freshness.admits(jugador, GHOST_CLASS, t) {
                            notify_movement(&table, &dg);
                        }
                    }
                    Datagram::Signal { player: jugador, t, .. } => {
                        if freshness.admits(jugador, SIGNAL_CLASS, t) {
                            notify_movement(&table, &dg);
                        }
                    }
                    Datagram::Heartbeat { .. } => {}
                }
            }
            _ = tick.tick() => send(&conn, &Datagram::Heartbeat { t: local_clock() }),
        }
    }
}

/// The table this player sees: each one's link with the host and,
/// in the host's own row (player 0), this one's with it.
fn notify_links<M: Table>(
    table: &M,
    conn: &Connection,
    clock: &Clock,
    rows: &[PlayerLink],
    app_rtt: Option<u32>,
) {
    let mut rows = rows.to_vec();
    if let Some((rtt, direct)) = measure(conn) {
        let mine = PlayerLink {
            player: PlayerId(0),
            rtt_ms: app_rtt.unwrap_or(rtt),
            direct,
        };
        match rows.iter_mut().find(|f| f.player == mine.player) {
            Some(f) => *f = mine,
            None => rows.insert(0, mine),
        }
    }
    table.notify(NetNotice::Links {
        offset_ms: clock.offset_ms(),
        rows,
    });
}

// ───────────────────────── from the screen ──────────────────

/// Who rules in this app when the screen wants to move something live.
enum Exit {
    Host(Arc<Host>),
    Guest(Connection),
}

fn output(state: &AppState) -> Option<Exit> {
    state.net.with_room(|s| match s {
        Some(super::Room::Host { host_state, .. }) => Some(Exit::Host(host_state.clone())),
        Some(super::Room::Guest {
            connection,
            role: RoomRole::Player,
        }) => connection.connection().map(Exit::Guest),
        _ => None,
    })
}

/// Who I am in the open game (the seat this screen watches).
fn me(state: &AppState) -> Option<PlayerId> {
    let g = match state.table.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    };
    g.as_ref().map(|s| s.me)
}

/// Whether what moves is visible to a spectator (all the cards).
fn visible(state: &AppState, cards: &[CardId]) -> bool {
    let g = match state.table.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    };
    cards.iter().all(|c| {
        g.as_ref()
            .is_some_and(|s| visible_to_spectator(s.game(), *c))
    })
}

/// The screen moves a card (or its cursor, without a card) over the `board`, and
/// with it `more` cards if several are being dragged.
/// Without a networked game (or when watching), it does nothing.
pub fn move_ghost(
    state: &AppState,
    board: PlayerId,
    card: Option<CardId>,
    mut more: Vec<CardId>,
    x: u16,
    y: u16,
) {
    let (Some(output), Some(me)) = (output(state), me(state)) else {
        return;
    };
    more.truncate(MAX_MORE);
    let cards: Vec<CardId> = card.into_iter().chain(more.iter().copied()).collect();
    let d = Datagram::Ghost {
        player: me,
        board,
        card,
        more,
        x: clamp_coordinate(x),
        y: clamp_coordinate(y),
        t: stamp(),
    };
    send_message(state, output, &d, me, &cards);
}

/// The screen pings a card or a player (a 2 s ring on all screens).
pub fn send_signal(state: &AppState, card: Option<CardId>, a: Option<PlayerId>) {
    let (Some(output), Some(me)) = (output(state), me(state)) else {
        return;
    };
    let d = Datagram::Signal {
        player: me,
        card,
        to: a,
        t: stamp(),
    };
    send_message(state, output, &d, me, card.as_slice());
}

fn send_message(state: &AppState, output: Exit, d: &Datagram, me: PlayerId, cards: &[CardId]) {
    match output {
        Exit::Host(host_state) => host_state.broadcast(d, Some(me), visible(state, cards)),
        Exit::Guest(conn) => send(&conn, d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offset_found_with_clock_five_seconds_behind() {
        // The clock here runs 5 s behind the host; the network takes
        // 40 ms there and 60 back (asymmetric).
        let mut r = Clock::default();
        let mut local = 1_000_000u64;
        for _ in 0..12 {
            let t = local;
            let host = (t + 40) + 5_000; // the host receives it
            local = t + 100; // the echo comes back
            assert_eq!(r.echo(t, host, local), Some(100));
            local += 2_000;
        }
        // With the host's time = local time + offset, to within ±50 ms.
        let d = i64::from(r.offset_ms());
        assert!((d - 5_000).abs() <= 50, "offset {d}");
    }

    #[test]
    fn median_withstands_a_late_echo() {
        let mut r = Clock::default();
        for i in 0..9u64 {
            let t = 10_000 + i * 2_000;
            r.echo(t, t + 25 + 800, t + 50);
        }
        // An echo that took 3 s to come back gives a wild offset.
        r.echo(40_000, 40_000 + 25 + 800, 43_000);
        let d = r.offset_ms();
        assert!((d - 800).abs() <= 5, "offset {d}");
    }

    #[test]
    fn no_samples_no_offset_and_backward_clock_dropped() {
        let mut r = Clock::default();
        assert_eq!(r.offset_ms(), 0);
        assert_eq!(r.echo(500, 600, 400), None);
        assert_eq!(r.offset_ms(), 0);
    }

    #[test]
    fn old_datagrams_are_dropped_per_player_and_class() {
        let mut f = Freshness::default();
        let (a, b) = (PlayerId(0), PlayerId(1));
        assert!(f.admits(a, GHOST_CLASS, 10));
        assert!(!f.admits(a, GHOST_CLASS, 10));
        assert!(!f.admits(a, GHOST_CLASS, 9));
        assert!(f.admits(a, GHOST_CLASS, 11));
        // Another player and another class keep their own count.
        assert!(f.admits(b, GHOST_CLASS, 1));
        assert!(f.admits(a, SIGNAL_CLASS, 1));
    }

    #[test]
    fn pace_limit_cuts_above_sixty_per_second() {
        let mut r = VecDeque::new();
        let passed = (0..100).filter(|_| within_pace(&mut r)).count();
        assert_eq!(passed, GHOSTS_PER_SECOND);
    }

    #[test]
    fn movement_stamp_always_grows() {
        let a: Vec<u64> = (0..1000).map(|_| stamp()).collect();
        assert!(a.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn coordinates_are_clamped() {
        assert_eq!(clamp_coordinate(65_000), COORD_MAX);
        assert_eq!(clamp_coordinate(4_000), 4_000);
    }
}
