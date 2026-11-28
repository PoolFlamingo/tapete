//! **Latencia, camino, reloj con el anfitrión y movimiento en vivo** (E7, E10).
//!
//! Todo va por datagramas de la conexión de la partida (`proxy-builder/mesa/1`):
//! no son fiables y no importa, porque se repiten solos.
//!
//! - **Latido y eco** (cada 2 s): el jugador manda `Latido { t }` y el
//!   anfitrión devuelve `Eco { t, t_host }`. De ahí sale el RTT de la propia
//!   app y el **desfase del reloj**: `t_host − (t + RTT/2)`, con la mediana
//!   de los últimos 10. El temporizador del turno cuenta desde la hora del
//!   anfitrión (`Turno.desde_ms` la pone él), así que la pantalla lee la
//!   hora como `Date.now() + desfase` y todos marcan lo mismo.
//! - **Enlaces** (cada 2 s): el anfitrión mide cada conexión (RTT de iroh y
//!   si el camino es directo o por relé) y manda la tabla a todos.
//! - **Fantasmas y señales** (E7): lo que se arrastra y el cursor de cada
//!   jugador, y los aros de aviso. El anfitrión **pone** quién los manda
//!   (nunca se fía del `jugador` que traen), los limita y los reparte; a un
//!   espectador solo le llegan si la carta es visible para él.
//!
//! Nada de esto se guarda, ni entra en el registro, ni en la repetición.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use iroh::endpoint::Connection;
use mesa::model::Game;
use mesa::{CardId, PlayerId, Viewer};

use super::host::Host;
use super::protocol::{
    datagram_from_bytes, datagram_to_bytes, Datagram, PlayerLink, RoomRole, COORD_MAX, MAX_MORE,
};
use super::table::{NetNotice, Table};
use crate::state::AppState;

/// Cada cuánto va el latido (y la tabla de enlaces).
pub const HEARTBEAT_EVERY: Duration = Duration::from_secs(2);
/// Cuántos desfases se promedian.
const SAMPLES: usize = 10;
/// Fantasmas por segundo que el anfitrión admite de un jugador (la pantalla
/// manda 20 del arrastre y 10 del cursor, como mucho).
const GHOSTS_PER_SECOND: usize = 60;

/// La hora de esta app, en ms desde 1970.
pub fn now_ms() -> u64 {
    crate::table::session::now_ms()
}

/// La hora de un datagrama que sale de la pantalla: la de ahora, pero nunca
/// igual ni menor que la del anterior (el anfitrión tira lo que no es más
/// nuevo, y dos movimientos en el mismo milisegundo no deben pisarse).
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

/// El reloj del anfitrión visto desde aquí.
#[derive(Debug, Default)]
pub struct Clock {
    offsets: VecDeque<i64>,
}

impl Clock {
    /// Llega el eco de un latido mandado en `t` (hora local), con la hora del
    /// anfitrión al recibirlo, y `ahora` es la hora local de ahora. Devuelve
    /// el RTT de la app en ms (`None` si el reloj fue hacia atrás).
    pub fn echo(&mut self, t: u64, t_host: u64, now: u64) -> Option<u32> {
        let rtt = now.checked_sub(t)?;
        // El eco tardó medio RTT en volver: en el instante `t + rtt/2` de
        // aquí, el anfitrión marcaba `t_host`.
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

    /// Lo que hay que sumar a la hora de aquí para tener la del anfitrión
    /// (la mediana de las últimas muestras; 0 si aún no hay).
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

/// Descarta los datagramas viejos: de cada jugador y clase solo valen los
/// que traen una hora mayor que la del último.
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

/// Lo que se mide de una conexión: el RTT (ms) y si el camino es directo.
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
        // Si no cabe o la conexión se cerró, se pierde: es lo que hay.
        let _ = conn.send_datagram(Bytes::from(b));
    }
}

/// Si un espectador vería esta carta tal como está ahora (si no, ni el
/// movimiento de lo que arrastra le llega).
pub fn visible_to_spectator(p: &Game, card: CardId) -> bool {
    let Some(c) = p.cards.get(&card) else {
        return false;
    };
    p.location(card)
        .is_some_and(|(zone, i)| mesa::visibility::sees(p, c, &zone, i, Viewer::Spectator))
}

fn clamp_coordinate(v: u16) -> u16 {
    v.min(COORD_MAX)
}

// ───────────────────────── anfitrión ─────────────────────────

/// Atiende los datagramas de un jugador (o espectador) conectado al
/// anfitrión, y cada `cada` le manda la tabla de enlaces.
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
                if let Some((rtt, directo)) = measure(&conn) {
                    host_state.set_link(connection, rtt, directo);
                }
                let filas = host_state.links();
                send(&conn, &Datagram::Links { rows: filas.clone(), absent_players: host_state.absent_players(), t: now_ms() });
                table.notify(NetNotice::Links { offset_ms: 0, rows: filas });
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
        // Eco y Enlaces son del anfitrión hacia los demás: de un jugador no valen.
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

/// Lo reparte a los demás y se lo cuenta a la pantalla del anfitrión.
fn broadcast<M: Table>(
    host_state: &Arc<Host>,
    table: &M,
    d: &Datagram,
    except: Option<PlayerId>,
    cards: &[CardId],
) {
    // Primero la sesión y luego la sala, nunca al revés (orden de cerrojos).
    // Al espectador solo le llega si ve todas las cartas que se arrastran.
    let visible = cards.iter().all(|c| {
        table.with_session(|m| {
            m.as_ref()
                .is_some_and(|s| visible_to_spectator(s.game(), *c))
        })
    });
    host_state.broadcast(d, except, visible);
    notify_movement(table, d);
}

/// Lo que llega de otro, a la pantalla.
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

// ───────────────────────── invitado ─────────────────────────

/// Atiende los datagramas del anfitrión y le manda el latido cada `cada`.
/// `reloj_local` es la hora de esta app (en las pruebas, una desfasada).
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
                    Datagram::Links { rows: nuevas, absent_players: ausentes, .. } => {
                        rows = nuevas;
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

/// La tabla que ve este jugador: el enlace de cada uno con el anfitrión y,
/// en la fila del propio anfitrión (el jugador 0), el de este con él.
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

// ───────────────────────── desde la pantalla ─────────────────────────

/// Quién manda en esta app cuando la pantalla quiere mover un fantasma.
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

/// Quién soy en la partida abierta (el asiento que mira esta pantalla).
fn me(state: &AppState) -> Option<PlayerId> {
    let g = match state.table.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    };
    g.as_ref().map(|s| s.me)
}

/// Si lo que se mueve es visible para un espectador (todas las cartas).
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

/// La pantalla mueve una carta (o su cursor, sin carta) por el `tablero`, y
/// con ella `mas` cartas si se arrastran varias.
/// Sin partida en red (o mirando), no hace nada.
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

/// La pantalla señala una carta o un jugador (un aro de 2 s en todas).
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
        // El reloj de aquí va 5 s por detrás del anfitrión; la red tarda
        // 40 ms de ida y 60 de vuelta (asimétrica).
        let mut r = Clock::default();
        let mut local = 1_000_000u64;
        for _ in 0..12 {
            let t = local;
            let host = (t + 40) + 5_000; // el anfitrión lo recibe
            local = t + 100; // el eco vuelve
            assert_eq!(r.echo(t, host, local), Some(100));
            local += 2_000;
        }
        // Con la hora del anfitrión = hora local + desfase, a ±50 ms.
        let d = i64::from(r.offset_ms());
        assert!((d - 5_000).abs() <= 50, "desfase {d}");
    }

    #[test]
    fn median_withstands_a_late_echo() {
        let mut r = Clock::default();
        for i in 0..9u64 {
            let t = 10_000 + i * 2_000;
            r.echo(t, t + 25 + 800, t + 50);
        }
        // Un eco que tardó 3 s en volver da un desfase disparatado.
        r.echo(40_000, 40_000 + 25 + 800, 43_000);
        let d = r.offset_ms();
        assert!((d - 800).abs() <= 5, "desfase {d}");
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
        // Otro jugador y otra clase llevan su cuenta.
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
