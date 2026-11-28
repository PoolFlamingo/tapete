//! **The table as seen from the network**: what the app's host and guest
//! tasks need (the open session and notifying the screen), behind
//! a trait to be able to test them without Tauri.

use std::sync::{Arc, Mutex};

use mesa::{CardId, PlayerId};
use serde::Serialize;
use tauri::{Emitter, Manager};
use ts_rs::TS;

use super::guest::GuestLink;
use super::host::Host;
use super::protocol::{AbsentPlayer, PlayerLink, RoomMember, RoomRole};
use super::spectator::SpectatorView;
use crate::state::AppState;
use crate::table::session::Session;

/// What the network tells the screen (`red://aviso`).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export)]
pub enum NetNotice {
    /// Who is in the waiting room.
    #[serde(rename = "sala")]
    Room {
        #[serde(rename = "jugadores")]
        players: Vec<RoomMember>,
    },
    /// The game started (or they returned): the screen subscribes to the table.
    #[serde(rename = "empezada")]
    Started,
    /// The connection with the host was cut and a return is being attempted.
    #[serde(rename = "reconectando")]
    Reconnecting {
        #[serde(rename = "intento")]
        attempt: u32,
    },
    #[serde(rename = "conectada")]
    Connected,
    /// Could not return.
    #[serde(rename = "perdida")]
    Lost,
    /// The host closed the game.
    #[serde(rename = "cerrada")]
    Closed,
    /// The host did not let them in (different version, bad code, full…).
    #[serde(rename = "rechazada")]
    Refused {
        #[serde(rename = "motivo")]
        reason: String,
    },
    /// How each player's link with the host is going and how far the clock
    /// here is behind its own (`offset_ms`: it is added to `Date.now()` for
    /// the turn timer).
    #[serde(rename_all = "camelCase")]
    #[serde(rename = "enlaces")]
    Links {
        #[serde(rename = "desfaseMs")]
        offset_ms: i32,
        #[serde(rename = "filas")]
        rows: Vec<PlayerLink>,
    },
    /// Who is missing from the game (those not connected with the
    /// host) and for how long: it replaces the previous list.
    #[serde(rename = "ausentes")]
    AbsentPlayers {
        #[serde(rename = "filas")]
        rows: Vec<AbsentPlayer>,
    },
    /// Someone drags a card (or moves their cursor, without a card) over a
    /// board, in 0–10,000 coordinates. None of this is saved.
    #[serde(rename_all = "camelCase")]
    #[serde(rename = "fantasma")]
    Ghost {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "tablero")]
        board: PlayerId,
        #[serde(rename = "carta")]
        card: Option<CardId>,
        /// The other cards dragged with it.
        #[serde(rename = "mas")]
        more: Vec<CardId>,
        x: u16,
        y: u16,
    },
    /// Someone pings a card or a player (a 2 s ring).
    #[serde(rename = "senal")]
    Signal {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "carta")]
        card: Option<CardId>,
        #[serde(rename = "a")]
        to: Option<PlayerId>,
    },
    /// The host does not come back: the next one is tried (Phase K).
    #[serde(rename = "buscandoAnfitrion")]
    SearchingHost {
        #[serde(rename = "candidato")]
        candidate: PlayerId,
    },
    /// There is a new host (`is_me`: this app).
    #[serde(rename_all = "camelCase")]
    #[serde(rename = "nuevoAnfitrion")]
    NewHost {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "soyYo")]
        is_me: bool,
    },
    /// This app is the host: how many players are connected (with
    /// it) out of how many there are, and whether it allows playing (with more than half).
    #[serde(rename = "mayoria")]
    Majority {
        #[serde(rename = "activa")]
        active: bool,
        #[serde(rename = "conectados")]
        connected: u32,
        total: u32,
    },
}

pub trait Table: Clone + Send + Sync + 'static {
    /// Does something with the open session (if there is one).
    fn with_session<R>(&self, f: impl FnOnce(&mut Option<Session>) -> R) -> R;
    /// What a spectator sees (they have no session).
    fn spectator_view<R>(&self, f: impl FnOnce(&mut Option<SpectatorView>) -> R) -> R;
    fn notify(&self, notice: NetNotice);
    /// The table images folder (`app_cache_dir/mesa/`).
    fn folder(&self) -> std::path::PathBuf;
    /// This app becomes the host (Phase K): `task` serves those who
    /// arrive and `code` is the new code (its address, the same secret).
    fn become_host(&self, host_state: Arc<Host>, task: tokio::task::AbortHandle, code: String);
    /// This app, which was the host, carries on as another's guest (Phase K).
    fn become_guest(&self, connection: GuestLink, role: RoomRole);
    /// Records (or, with `None`, forgets) the game that can be returned to
    /// (`rejoin.rs`). In tests nothing is saved.
    fn remember_rejoin(&self, _u: Option<&super::guest::JoinInfo>) {}
    /// A `proxy-builder/deck/1` connection (transferring a deck) arrives at a node
    /// serving a game: it belongs to `transfer/`, which does not touch the table. By
    /// default it is closed without reading anything.
    fn handle_deck(&self, conn: iroh::endpoint::Connection) {
        conn.close(
            crate::transfer::CLOSE_UNEXPECTED.into(),
            b"no espero un deck",
        );
    }
}

/// The app's: the session of `AppState.mesa` and the notices by event.
pub struct AppTable<Rt: tauri::Runtime = tauri::Wry>(pub tauri::AppHandle<Rt>);

impl<Rt: tauri::Runtime> Clone for AppTable<Rt> {
    fn clone(&self) -> Self {
        AppTable(self.0.clone())
    }
}

impl<Rt: tauri::Runtime> Table for AppTable<Rt> {
    fn with_session<R>(&self, f: impl FnOnce(&mut Option<Session>) -> R) -> R {
        let current_state = self.0.state::<AppState>();
        let mut g = match current_state.table.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        f(&mut g)
    }

    fn spectator_view<R>(&self, f: impl FnOnce(&mut Option<SpectatorView>) -> R) -> R {
        let current_state = self.0.state::<AppState>();
        let mut g = match current_state.spectator.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        f(&mut g)
    }

    fn notify(&self, notice: NetNotice) {
        if let Err(e) = self.0.emit("red://aviso", notice) {
            tracing::warn!(error = %e, "could not notify the screen");
        }
    }

    fn folder(&self) -> std::path::PathBuf {
        crate::table::images::folder(&self.0.state::<AppState>())
    }

    fn become_host(&self, host_state: Arc<Host>, task: tokio::task::AbortHandle, code: String) {
        let old = self.0.state::<AppState>().net.with_room(|s| {
            s.replace(super::Room::Host {
                host_state,
                task,
                code,
            })
        });
        // The guest's loop has already ended (or ends on its own): nothing to close.
        drop(old);
    }

    fn become_guest(&self, connection: GuestLink, role: RoomRole) {
        let old = self
            .0
            .state::<AppState>()
            .net
            .with_room(|s| s.replace(super::Room::Guest { connection, role }));
        // Stops serving those arriving as host.
        if let Some(super::Room::Host { task, .. }) = old {
            task.abort();
        }
    }

    fn handle_deck(&self, conn: iroh::endpoint::Connection) {
        let app = self.0.clone();
        tokio::spawn(crate::transfer::handle(app, conn));
    }

    fn remember_rejoin(&self, u: Option<&super::guest::JoinInfo>) {
        let db = &self.0.state::<AppState>().db;
        let r = match u {
            Some(u) => super::rejoin::remember(db, u),
            None => super::rejoin::forget(db),
        };
        if let Err(e) = r {
            tracing::warn!(error = ?e, "could not record the game to return to");
        }
    }
}

/// For tests: an in-memory session and the recorded notices.
#[derive(Clone)]
pub struct MemoryTable {
    pub session: Arc<Mutex<Option<Session>>>,
    pub spectator_view: Arc<Mutex<Option<SpectatorView>>>,
    pub notices: Arc<Mutex<Vec<NetNotice>>>,
    /// Its own temporary folder for the images.
    pub folder: std::path::PathBuf,
    /// What this app is in the game after a handover (Phase K):
    /// `"anfitrion"` or `"invitado"`, with whatever is needed to go on.
    pub role: Arc<Mutex<Option<MemoryRole>>>,
    /// What to do with a `deck/1` connection (in the tests of `transfer/`); without
    /// it, it is closed.
    pub deck: Arc<Mutex<Option<DeckHook>>>,
}

/// What a test does with an incoming `deck/1` connection.
pub type DeckHook = Arc<dyn Fn(iroh::endpoint::Connection) + Send + Sync>;

/// What remains in tests of a handover.
pub enum MemoryRole {
    Host {
        host_state: Arc<Host>,
        task: tokio::task::AbortHandle,
    },
    Guest(GuestLink),
}

impl Default for MemoryTable {
    fn default() -> Self {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        MemoryTable {
            session: Arc::default(),
            spectator_view: Arc::default(),
            notices: Arc::default(),
            role: Arc::default(),
            deck: Arc::default(),
            folder: std::env::temp_dir().join(format!(
                "pb-mesa-{}-{n}-{}",
                std::process::id(),
                crate::table::session::seed()
            )),
        }
    }
}

impl Table for MemoryTable {
    fn with_session<R>(&self, f: impl FnOnce(&mut Option<Session>) -> R) -> R {
        let mut g = match self.session.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        f(&mut g)
    }

    fn spectator_view<R>(&self, f: impl FnOnce(&mut Option<SpectatorView>) -> R) -> R {
        let mut g = match self.spectator_view.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        f(&mut g)
    }

    fn notify(&self, notice: NetNotice) {
        if let Ok(mut v) = self.notices.lock() {
            v.push(notice);
        }
    }

    fn folder(&self) -> std::path::PathBuf {
        self.folder.clone()
    }

    fn become_host(&self, host_state: Arc<Host>, task: tokio::task::AbortHandle, _code: String) {
        if let Ok(mut p) = self.role.lock() {
            *p = Some(MemoryRole::Host { host_state, task });
        }
    }

    fn handle_deck(&self, conn: iroh::endpoint::Connection) {
        let hook = self.deck.lock().ok().and_then(|g| g.clone());
        match hook {
            Some(f) => f(conn),
            None => conn.close(
                crate::transfer::CLOSE_UNEXPECTED.into(),
                b"no espero un deck",
            ),
        }
    }

    fn become_guest(&self, connection: GuestLink, _role: RoomRole) {
        if let Ok(mut p) = self.role.lock() {
            if let Some(MemoryRole::Host { task, .. }) = p.take() {
                task.abort();
            }
            *p = Some(MemoryRole::Guest(connection));
        }
    }
}
