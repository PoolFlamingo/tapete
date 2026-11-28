//! **El anfitrión de una partida en red** (topología en estrella: cada
//! jugador, conectado solo con él). Ordena los eventos: recibe las
//! intenciones de todos, las resuelve con la sesión de la app (la misma de
//! solitario, `Sesion::accion_remota`) y reparte cada evento a los demás
//! (`difundir`, que llama la sesión al publicarlo).
//!
//! - **Sala de espera**: quien entra con el código (el secreto del `Hola`)
//!   manda su deck (`Preparacion`); el anfitrión ve quién hay y empieza.
//! - **Jugadores**: reciben la partida entera (`Bienvenida`) y luego cada
//!   evento, con la huella de la partida cada 50 (si no coincide con la
//!   suya, piden la partida otra vez). Cada uno guarda la partida entera
//!   (decisión D-E1: entre amigos, sin miedo a trampas), así cualquiera puede
//!   seguir de anfitrión (`Anfitrion::desde`, Fase F).
//! - **Espectadores**: nunca reciben la partida ni eventos de lo oculto: solo
//!   su vista (`Mirador::Espectador`) y sus parches.
//! - Topes: como mucho 30 intenciones por segundo por jugador; las
//!   intenciones repetidas (al reconectar) se tiran por su `id`.
//!
//! 🛑 Orden de los cerrojos: la sesión (`Mesa::con`) antes que la sala; nunca
//! se pide la sesión con la sala cogida.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use iroh::endpoint::Connection;
use iroh::{Endpoint, EndpointAddr, EndpointId};
use mesa::action::{Change, Event};
use mesa::log::Done;
use mesa::matches::Match;
use mesa::setup::TableDeck;
use mesa::view::{patch, view};
use mesa::{Game, PlayerId, Viewer};
use tokio::sync::mpsc;

use super::code::same_secret;
use super::node::{ALPN_DECK, ALPN_IMG, ALPN_TABLE};
use super::protocol::{
    app_version, datagram_to_bytes, read_hello, read_to_host, write_from_host, AbsentPlayer,
    Datagram, FromHost, PlayerLink, PlayerNode, RoomMember, RoomRole, ToHost, PROTOCOL,
};
use super::table::{NetNotice, Table};

/// Cada cuántos eventos va la huella de la partida.
pub const FINGERPRINT_EVERY: u64 = 50;
/// Intenciones por segundo que se le consienten a un jugador.
const PACE: usize = 30;
/// Jugadores como mucho (con el anfitrión).
pub const MAX_PLAYERS: usize = 10;
/// Espectadores como mucho.
const MAX_SPECTATORS: usize = 20;
/// Lo que se espera el `Hola` de quien conecta.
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
    /// La última intención aplicada (las de antes se tiran).
    last_id: u64,
    pace: VecDeque<Instant>,
    /// Lo último que se midió de su conexión: RTT (ms) y si va directa.
    link: Option<(u32, bool)>,
    /// Desde cuándo falta, si ya empezó la partida y se fue (G8).
    absent_since: Option<Instant>,
    /// Su `EndpointAddr` en JSON, comprobado con su nodo (Fase K).
    address: Option<String>,
    /// Se fue a propósito (era el anfitrión y cedió la partida): no cuenta
    /// para la mayoría, porque no va a volver a votar.
    gone: bool,
}

struct Room {
    started: bool,
    peers: Vec<Peer>,
}

pub struct Host {
    pub epoch: u32,
    secret: String,
    /// El anfitrión en la sala: su apodo (que puede cambiar mientras se espera)
    /// y su deck.
    nickname: Mutex<String>,
    pub deck: Mutex<Option<String>>,
    room: Mutex<Room>,
    next: AtomicU64,
    /// Los expulsados de esta partida: no vuelven a entrar (G8).
    kicked: Mutex<std::collections::BTreeSet<EndpointId>>,
    /// El asiento de esta app: el 0 al abrir la partida; al heredarla, el
    /// suyo.
    pub my_player: PlayerId,
    /// El nodo de esta app, si heredó la partida (no se cuenta entre los
    /// demás).
    my_node: Option<EndpointId>,
    /// El nodo que atiende la partida (para dar su dirección).
    endpoint: Mutex<Option<Endpoint>>,
    /// Si deja jugar. Con código directo, solo con la mayoría de los
    /// jugadores conectados (Fase K): sin ella se para, para que no haya dos
    /// partidas a la vez. Con el servidor de salas, siempre.
    active: AtomicBool,
    /// Cerrado o cedido a otro anfitrión: el vigía se para.
    finish: AtomicBool,
    /// Cómo va el encuentro (al mejor de varias) y quién se eligió para
    /// empezar: se les manda a los jugadores al empezar, al volver y con
    /// cada partida nueva del encuentro.
    current_match: Mutex<(Option<Match>, Option<PlayerId>)>,
}

/// Cómo queda quien entra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admission {
    pub connection: u64,
    pub player: Option<PlayerId>,
    pub started: bool,
}

/// Lo más largo que puede ser un nombre en la sala, en caracteres.
const MAX_NICKNAME: usize = 32;

/// Un nombre de la sala: sin espacios de más y hasta `MAX_APODO` caracteres.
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
        })
    }

    /// Un anfitrión que sigue una partida ya empezada (al migrar: el host
    /// se fue y otro jugador sigue). Conoce a los jugadores por su nodo; él
    /// es `mi_jugador` (`mi_nodo`). Con código directo (`secreto`) empieza
    /// parado hasta tener la mayoría (Fase K); con el servidor, no.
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
                    // Al migrar nadie está conectado todavía: cuentan desde ahora.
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
        })
    }

    /// Si la partida es de código directo (sin servidor de salas).
    pub fn has_code(&self) -> bool {
        !self.secret.is_empty()
    }

    /// El nodo que atiende la partida (para dar su dirección a los demás).
    pub fn set_endpoint(&self, ep: Endpoint) {
        *lock(&self.endpoint) = Some(ep);
    }

    /// Si deja jugar (Fase K).
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }

    pub fn set_active(&self, on: bool) {
        self.active.store(on, Ordering::SeqCst);
    }

    /// Cerrado o cedido a otro.
    pub fn is_finished(&self) -> bool {
        self.finish.load(Ordering::SeqCst)
    }

    /// Cuántos jugadores hay en la partida (sin los expulsados, con esta
    /// app) y cuántos están conectados con ella (con esta app).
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

    /// Más de la mitad de los jugadores, con esta app, están conectados.
    pub fn has_majority(&self) -> bool {
        let (total, connected) = self.head_count();
        2 * connected > total
    }

    /// Menos de la mitad: los que faltan podrían tener la mayoría sin esta
    /// app (con justo la mitad, nadie la tiene).
    pub fn is_minority(&self) -> bool {
        let (total, connected) = self.head_count();
        2 * connected < total
    }

    /// Apunta cómo va el encuentro, sin mandarlo (se manda con la bienvenida).
    pub fn set_match(&self, current_match: Option<Match>, first: Option<PlayerId>) {
        *lock(&self.current_match) = (current_match, first);
    }

    /// Apunta cómo va el encuentro y se lo manda a los jugadores conectados.
    pub fn broadcast_match(&self, current_match: Option<Match>, first: Option<PlayerId>) {
        self.set_match(current_match, first);
        let s = lock(&self.room);
        for p in s.peers.iter().filter(|p| p.role == RoomRole::Player) {
            self.send_match(p);
        }
    }

    fn send_match(&self, p: &Peer) {
        let (current_match, first) = lock(&self.current_match).clone();
        // Una partida suelta también lo manda si se eligió quién empieza: si no,
        // el invitado lo daría por sorteado.
        if current_match.is_none() && first.is_none() {
            return;
        }
        if let Some(tx) = &p.tx {
            let _ = tx.send(FromHost::Match {
                current_match,
                first,
            });
        }
    }

    /// Apunta que este jugador se fue a propósito (el anfitrión de antes, que
    /// cedió la partida): deja de contar para la mayoría.
    pub fn mark_gone(&self, player: PlayerId) {
        let mut s = lock(&self.room);
        for p in s.peers.iter_mut().filter(|p| p.player == Some(player)) {
            p.gone = true;
        }
    }

    /// A quien dejar la partida si este anfitrión se va: el conectado de
    /// asiento más bajo (como el que buscarían los demás si se cayera).
    fn successor(&self) -> Option<PlayerId> {
        let kicked = lock(&self.kicked).clone();
        lock(&self.room)
            .peers
            .iter()
            .filter(|p| p.role == RoomRole::Player && p.tx.is_some() && !kicked.contains(&p.node))
            .filter_map(|p| p.player)
            .min()
    }

    /// Quién seguiría si el anfitrión se fuera ahora: solo con la partida
    /// empezada, de código directo y algún jugador conectado.
    fn successor_if_yielding(&self) -> Option<PlayerId> {
        (self.started() && self.has_code() && !self.is_finished())
            .then(|| self.successor())
            .flatten()
    }

    /// Si al irse el anfitrión la partida seguiría con otro jugador.
    pub fn can_hand_over(&self) -> bool {
        self.successor_if_yielding().is_some()
    }

    /// El anfitrión se va a propósito. Con la partida empezada, de código
    /// directo y algún jugador conectado, la cede: les dice a todos quién
    /// sigue (así no esperan a notar que falta) y corta sin cerrarla. Si no,
    /// la cierra para todos. Devuelve si la cedió.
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
        // Un momento para que el aviso salga antes de cortar.
        tokio::time::sleep(HANDOVER_PAUSE).await;
        self.release();
        true
    }

    /// Deja de ser el anfitrión (cede a otro): corta a todos sin cerrar la
    /// partida, para que busquen al anfitrión que sigue.
    pub fn release(&self) {
        self.finish.store(true, Ordering::SeqCst);
        self.set_active(false);
        let mut s = lock(&self.room);
        for p in s.peers.iter_mut() {
            p.tx = None;
            if let Some(c) = p.conn.take() {
                c.close(6u32.into(), b"otro_anfitrion");
            }
        }
    }

    pub fn secret(&self) -> &str {
        &self.secret
    }

    /// Si este nodo con este secreto puede entrar.
    fn lets_in(&self, node: EndpointId, secret: Option<&str>) -> bool {
        if lock(&self.kicked).contains(&node) {
            return false;
        }
        secret.is_some_and(|s| same_secret(s, &self.secret))
    }

    pub fn started(&self) -> bool {
        lock(&self.room).started
    }

    /// Quién hay en la sala (el anfitrión primero).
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

    /// Manda a todos los de la sala cómo está (y se lo cuenta a la pantalla).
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

    /// Admite a quien trae el secreto: en la sala, como nuevo; con la
    /// partida empezada, a quien vuelve (por su nodo) o a un espectador.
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
                return Err("empezada");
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
            return Err("llena");
        }
        // Si ya estaba (vuelve a la sala), se cambia su conexión.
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

    /// La conexión de quien acaba de entrar (para poder cortarla).
    fn set_connection(&self, connection: u64, conn: Connection) {
        let mut s = lock(&self.room);
        if let Some(p) = s.peers.iter_mut().find(|p| p.connection == connection) {
            p.conn = Some(conn);
        }
    }

    /// La conexión de un jugador conectado (para pedirle sus imágenes).
    pub fn connection_of(&self, player: PlayerId) -> Option<Connection> {
        let s = lock(&self.room);
        s.peers
            .iter()
            .find(|p| p.player == Some(player) && p.tx.is_some())
            .and_then(|p| p.conn.clone())
    }

    /// El jugador de esta conexión, si juega y la partida ya empezó.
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

    /// Apunta lo que se midió de la conexión de alguien.
    pub fn set_link(&self, connection: u64, rtt_ms: u32, direct: bool) {
        let mut s = lock(&self.room);
        if let Some(p) = s.peers.iter_mut().find(|p| p.connection == connection) {
            p.link = Some((rtt_ms, direct));
        }
    }

    /// El enlace de cada jugador conectado con el anfitrión (el suyo, el 0,
    /// va primero con 0 ms).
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

    /// Los jugadores de la partida que faltan y desde hace cuánto (los
    /// expulsados no cuentan: ya están eliminados).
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

    /// Reparte un datagrama a los conectados, salvo a `excepto`. A los
    /// espectadores solo si `a_espectadores` (lo que no ven, no se les cuenta).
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

    /// Corta la conexión de un jugador (expulsarlo, o en las pruebas).
    pub fn cut_off(&self, player: PlayerId) {
        let s = lock(&self.room);
        if let Some(c) = s
            .peers
            .iter()
            .find(|p| p.player == Some(player))
            .and_then(|p| p.conn.as_ref())
        {
            c.close(3u32.into(), b"cortada");
        }
    }

    /// Expulsa a un nodo (G8): se corta su conexión y ya no entra más a esta
    /// partida. Con la partida empezada devuelve su jugador, para darlo por
    /// eliminado; en la sala de espera simplemente deja de estar.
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
                    reason: "expulsado".into(),
                });
            }
            if let Some(c) = p.conn.take() {
                c.close(4u32.into(), b"expulsado");
            }
        }
        if !started {
            s.peers.retain(|p| p.node != node);
        }
        player
    }

    /// Cierra la partida para todos.
    pub fn close(&self) {
        self.finish.store(true, Ordering::SeqCst);
        let s = lock(&self.room);
        for p in s.peers.iter() {
            if let Some(tx) = &p.tx {
                let _ = tx.send(FromHost::Closed);
            }
        }
    }

    /// Cómo se llama el anfitrión.
    pub fn nickname(&self) -> String {
        lock(&self.nickname).clone()
    }

    /// El anfitrión cambia su nombre en la sala de espera; `false` si no
    /// cambia nada (vacío, igual o ya empezada).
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

    /// Alguien de la sala cambia su nombre; `false` si no cambia nada.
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

    /// El deck con el que entra alguien de la sala.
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

    /// Se fue alguien: de la sala, fuera; de la partida, queda su sitio.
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

    /// Para empezar: los jugadores de la sala con deck, en el orden en que
    /// entraron (los que no lo mandaron, se quedan fuera).
    pub fn ready_to_start(&self) -> Vec<(u64, String, TableDeck)> {
        let s = lock(&self.room);
        s.peers
            .iter()
            .filter(|p| p.role == RoomRole::Player && p.tx.is_some())
            .filter_map(|p| Some((p.connection, p.nickname.clone(), p.deck.clone()?)))
            .collect()
    }

    /// Empieza: cada conexión con su jugador. Los de la sala sin deck se van.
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
                        reason: "sin_deck".into(),
                    });
                }
            }
        }
        s.peers
            .retain(|p| p.role == RoomRole::Spectator || p.player.is_some());
    }

    /// Quién es quién (para que cualquiera pueda seguir de anfitrión).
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
                // Quien se fue a propósito no es candidato a seguir de anfitrión.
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

    /// La partida entera a un jugador, o su vista a un espectador.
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

    /// Las bienvenidas de todos (al empezar).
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

    /// Reparte un evento recién hecho: a los jugadores, el evento (con la
    /// confirmación de su intención y, cada 50, la huella); a los
    /// espectadores, su parche (o su vista entera, si era un deshacer).
    pub fn distribute(&self, game: &Game, done: &Done, origin: Option<(PlayerId, u64)>) {
        let s = lock(&self.room);
        let seq = done.event.seq;
        let fingerprint = seq
            .is_multiple_of(FINGERPRINT_EVERY)
            .then(|| mesa::fingerprint(game));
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

    /// Si la intención `id` de esta conexión hay que hacerla: no repetida y
    /// sin pasarse del ritmo. Devuelve el jugador, o el motivo del rechazo
    /// (`None` = repetida, se tira sin más).
    fn can(&self, connection: u64, id: u64) -> Result<PlayerId, Option<&'static str>> {
        let mut s = lock(&self.room);
        let started = s.started;
        let Some(p) = s.peers.iter_mut().find(|p| p.connection == connection) else {
            return Err(Some("sin_partida"));
        };
        let Some(j) = p.player.filter(|_| started) else {
            return Err(Some(if p.role == RoomRole::Spectator {
                "espectador"
            } else {
                "sin_partida"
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
            return Err(Some("ritmo"));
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

/// Empieza la partida en red: el anfitrión es el jugador 0 (con `config`, que
/// trae al anfitrión y, tras él, lo que el anfitrión eligió de cada invitado:
/// color y equipo, por el mismo orden que `orden`) y los de la sala con deck,
/// los siguientes. `orden` son las conexiones de los invitados por asiento;
/// vacío, por orden de llegada. Si no son exactamente los que hay en la sala
/// (alguien entró o se fue entre medias), se rechaza con `sala_cambio` y no
/// empieza nada. Abre la sesión en `mesa` y manda las bienvenidas.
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
                    .with("motivo", "sala_cambio"),
            );
        }
        guests = order
            .iter()
            .filter_map(|c| guests.iter().find(|(x, ..)| x == c).cloned())
            .collect();
    }
    // Lo que el anfitrión eligió de cada invitado, por posición.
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
    let session = crate::table::session::Session::online(config, decks, host_state.clone())?;
    let game = session.game().clone();
    host_state.set_match(session.current_match.clone(), first);
    host_state.start(&assigned);
    table.with_session(|m| *m = Some(session));
    host_state.welcome_all(&game, me);
    watch_absent(host_state, table.clone(), MULLIGAN_TIMEOUT);
    // Las imágenes de los demás, de antemano: las que nunca salgan también
    // hacen falta para la repetición del historial.
    tauri::async_runtime::spawn(super::images::preload_host(
        table.clone(),
        host_state.clone(),
    ));
    Ok(())
}

/// Lo del banquillo de un jugador entre dos partidas de un encuentro: el
/// cambio, si trae uno, y siempre su mazo y su banquillo como quedan. Solo
/// toca el de quien lo pide.
fn sideboard_of<M: Table>(
    host_state: &Arc<Host>,
    table: &M,
    connection: u64,
    change: Option<(Vec<String>, Vec<String>)>,
) {
    let Some(j) = host_state.player_of(connection) else {
        host_state.send(
            connection,
            FromHost::SideboardRefused {
                reason: "sin_partida".into(),
            },
        );
        return;
    };
    let r = table.with_session(|m| match m.as_mut() {
        Some(s) => {
            if let Some((leaves, enters)) = change {
                s.swap_sideboard_of(j, leaves, enters)?;
            }
            s.sideboard_of(j)
        }
        None => Err(crate::error::AppError::new(
            crate::error::ErrorCode::NotFound,
        )),
    });
    host_state.send(
        connection,
        match r {
            Ok(view) => FromHost::Sideboard { view },
            Err(e) => FromHost::SideboardRefused {
                reason: e
                    .params
                    .get("motivo")
                    .cloned()
                    .unwrap_or_else(|| format!("{:?}", e.code)),
            },
        },
    );
}

/// Lo que se espera a que salga el aviso de traspaso antes de cortar.
const HANDOVER_PAUSE: Duration = Duration::from_millis(250);

/// Lo que se espera a un jugador que se fue en el mulligan antes de quedarse
/// por él con la mano que tiene.
pub const MULLIGAN_TIMEOUT: Duration = Duration::from_secs(60);

/// Vigila a los que faltan de una partida ya abierta en `mesa` (G8): le dice
/// a la pantalla del anfitrión quién falta cuando cambia (a los demás se lo
/// cuenta el latido) y, pasado un minuto en el mulligan, se queda por ellos
/// con su mano. Acaba sola cuando se cierra la partida.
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
                    if let Some(action) = mesa::absence::default_keep(s.game(), a.player) {
                        if let Err(e) = s.act_for(a.player, action) {
                            tracing::warn!(error = ?e.code, "no se pudo quedar por el ausente");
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
            // Los nodos ya los tiene de su primera vista.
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

/// Los campos de `Accion` (y de lo que lleva dentro) que nombran cartas, como
/// salen en JSON.
const CARD_FIELDS: &[&str] = &[
    "carta",
    "cartas",
    "a",
    "abajo",
    "alFondo",
    "arriba",
    "bajo",
    "cementerio",
    "comandante",
    "eleccion",
    "elegidas",
    "exilio",
    "monton",
    "resto",
];

/// Las cartas que nombra un cambio. Se leen del JSON por el nombre del campo
/// para no tener que tocar este código con cada acción nueva; si sobra algún
/// número, el espectador se queda sin esa línea del registro, nunca al revés.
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
                        // `(IdCarta, Destino)`: la carta va primero.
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
                // `ModoDescarte::Elegidas` va como `{tipo: "elegidas", valor: [...]}`.
                if m.get("tipo").and_then(|t| t.as_str()) == Some("elegidas") {
                    if let Some(value) = m.get("valor") {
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

/// Si el espectador puede recibir el evento tal cual: todas las cartas que
/// nombra las ve ahora (en una zona pública o enseñadas) o las veía antes de
/// este evento (`quitadas` del parche). Si no, solo le llega el parche: el
/// id de una carta oculta (de la mano a la biblioteca, por ejemplo) diría
/// algo que su vista no dice. Deshacer nunca le llega como evento (lleva la
/// partida entera).
fn visible_event(game: &Game, change: &Change, removed: &[mesa::CardId]) -> bool {
    if matches!(change, Change::Restore { .. }) {
        return false;
    }
    // Las notas (privadas o no) llegan al espectador solo en el parche.
    if matches!(change, Change::Action { action: accion, .. } if accion.is_note()) {
        return false;
    }
    named_cards(change).into_iter().all(|n| {
        let id = mesa::CardId(n);
        if removed.contains(&id) {
            return true;
        }
        match (game.location(id), game.cards.get(&id)) {
            (Some((zone, i)), Some(c)) => {
                zone.is_public() || mesa::visibility::sees(game, c, &zone, i, Viewer::Spectator)
            }
            // Ya no existe (una ficha que se fue): estaba a la vista.
            _ => true,
        }
    })
}

/// Atiende las conexiones que llegan al nodo mientras dure.
pub async fn handle<M: Table>(ep: Endpoint, host_state: Arc<Host>, table: M) {
    // Mientras dure la partida, este bucle es el único que acepta en el nodo:
    // `pasar/` le cede `deck/1` (el nodo es el mismo, nunca dos `accept`).
    let _yielded = crate::transfer::yield_node(ep.id());
    host_state.set_endpoint(ep.clone());
    if host_state.has_code() {
        // Sin servidor, el anfitrión vigila su mayoría (Fase K).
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
            if alpn == ALPN_TABLE {
                handle_connection(conn, host_state, table, me).await;
            } else if alpn == ALPN_IMG {
                // Las imágenes propias (E8).
                super::images::serve(conn, table).await;
            } else if alpn == ALPN_DECK {
                // Pasar un deck no toca la partida (`pasar/`).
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
    // Lo primero, el Hola (con tope y plazo): sin él no se lee nada más.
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
    // Su dirección solo vale si es la de su nodo.
    let address =
        address.filter(|d| serde_json::from_str::<EndpointAddr>(d).is_ok_and(|a| a.id == node));
    let rejection =
        if protocol != PROTOCOL || v != app_version() || catalog_version != mesa::CATALOG_VERSION {
            Some("version")
        } else if !host_state.lets_in(node, secret.as_deref()) {
            Some("codigo")
        } else if only_if_active && !host_state.is_active() {
            Some("no_activo")
        } else {
            None
        };
    if let Some(reason) = rejection {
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
    // Los demás streams que abra son peticiones de imágenes.
    let images = tokio::spawn(super::images::serve_connection(
        conn.clone(),
        table.clone(),
        Some(host_state.clone()),
    ));
    // Latidos, enlaces y movimiento en vivo, por datagramas (E7, E10).
    let latency = tokio::spawn(super::latency::handle_host(
        conn.clone(),
        host_state.clone(),
        table.clone(),
        admission.connection,
        super::latency::HEARTBEAT_EVERY,
    ));
    // Lo que sale hacia él, en orden, por su propia tarea.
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
        // Vuelve (o entra a mirar): la partida entera o su vista.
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
                tracing::info!(error = %e, "se cerró la conexión de un jugador");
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
                            .get("motivo")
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
            ToHost::AskSideboard => sideboard_of(&host_state, &table, admission.connection, None),
            ToHost::SwapSideboard { leaves, enters } => {
                sideboard_of(
                    &host_state,
                    &table,
                    admission.connection,
                    Some((leaves, enters)),
                );
            }
            ToHost::Ask { from_seq } => {
                // Los eventos que le faltan; si no los hay, la partida entera.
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
    use mesa::action::{Destination, DestinationZone, Position};
    use mesa::model::{Zone, ZoneRef};
    use mesa::Action;

    fn move_card(cards: Vec<mesa::CardId>, zone: Zone) -> Change {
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
        }
    }

    #[test]
    fn spectator_never_gets_hidden_card_ids() {
        let s = Session::create(config(), vec![test_deck()]).unwrap();
        let p = s.game();
        let me = PlayerId(0);
        let hidden = p.zone(&ZoneRef::from(me, Zone::Library))[5];
        // De la biblioteca a la mano: no la ve antes ni después.
        assert!(!visible_event(p, &move_card(vec![hidden], Zone::Hand), &[]));
        // Si el parche la quita de su vista, es que la veía.
        assert!(visible_event(
            p,
            &move_card(vec![hidden], Zone::Hand),
            &[hidden]
        ));
        // Acciones sin cartas (robar) y cartas que ya no existen, sí.
        let draw = Change::Action {
            action: Action::Draw { n: 1 },
            random: None,
        };
        assert!(visible_event(p, &draw, &[]));
        assert!(visible_event(
            p,
            &move_card(vec![mesa::CardId(9_999)], Zone::Graveyard),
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
        };
        assert!(!visible_event(s.game(), &note, &[]));
    }

    #[test]
    fn cards_are_read_from_every_field_naming_them() {
        let c = move_card(vec![mesa::CardId(3), mesa::CardId(4)], Zone::Hand);
        assert_eq!(named_cards(&c), vec![3, 4]);
        let d = Change::Dice {
            rolls: vec![],
            animation_seed: 7,
        };
        assert!(named_cards(&d).is_empty());
    }
}
