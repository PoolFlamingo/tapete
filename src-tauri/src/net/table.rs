//! **La mesa vista desde la red**: lo que necesitan las tareas del anfitrión y
//! del invitado de la app (la sesión abierta y avisar a la pantalla), detrás
//! de un trait para poder probarlas sin Tauri.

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

/// Lo que la red le cuenta a la pantalla (`red://aviso`).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export)]
pub enum NetNotice {
    /// Quién hay en la sala de espera.
    #[serde(rename = "sala")]
    Room {
        #[serde(rename = "jugadores")]
        players: Vec<RoomMember>,
    },
    /// Empezó la partida (o volvió): la pantalla se suscribe a la mesa.
    #[serde(rename = "empezada")]
    Started,
    /// Se cortó la conexión con el anfitrión y se intenta volver.
    #[serde(rename = "reconectando")]
    Reconnecting {
        #[serde(rename = "intento")]
        attempt: u32,
    },
    #[serde(rename = "conectada")]
    Connected,
    /// No se pudo volver.
    #[serde(rename = "perdida")]
    Lost,
    /// El anfitrión cerró la partida.
    #[serde(rename = "cerrada")]
    Closed,
    /// El anfitrión no dejó entrar (versión distinta, código malo, llena…).
    #[serde(rename = "rechazada")]
    Refused {
        #[serde(rename = "motivo")]
        reason: String,
    },
    /// Cómo va el enlace de cada jugador con el anfitrión y cuánto va el reloj
    /// de aquí por detrás del suyo (`desfase_ms`: se suma a `Date.now()` para
    /// el temporizador del turno).
    #[serde(rename_all = "camelCase")]
    #[serde(rename = "enlaces")]
    Links {
        #[serde(rename = "desfaseMs")]
        offset_ms: i32,
        #[serde(rename = "filas")]
        rows: Vec<PlayerLink>,
    },
    /// Quién falta de la partida (los que no están conectados con el
    /// anfitrión) y desde hace cuánto: sustituye a la lista anterior.
    #[serde(rename = "ausentes")]
    AbsentPlayers {
        #[serde(rename = "filas")]
        rows: Vec<AbsentPlayer>,
    },
    /// Alguien arrastra una carta (o mueve su cursor, sin carta) por un
    /// tablero, en coordenadas 0–10.000. Nada de esto se guarda.
    #[serde(rename_all = "camelCase")]
    #[serde(rename = "fantasma")]
    Ghost {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "tablero")]
        board: PlayerId,
        #[serde(rename = "carta")]
        card: Option<CardId>,
        /// Las demás cartas que arrastra con ella.
        #[serde(rename = "mas")]
        more: Vec<CardId>,
        x: u16,
        y: u16,
    },
    /// Alguien señala una carta o a un jugador (un aro de 2 s).
    #[serde(rename = "senal")]
    Signal {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "carta")]
        card: Option<CardId>,
        #[serde(rename = "a")]
        to: Option<PlayerId>,
    },
    /// El anfitrión no vuelve: se prueba con el siguiente (Fase K).
    #[serde(rename = "buscandoAnfitrion")]
    SearchingHost {
        #[serde(rename = "candidato")]
        candidate: PlayerId,
    },
    /// Hay anfitrión nuevo (`soy_yo`: esta app).
    #[serde(rename_all = "camelCase")]
    #[serde(rename = "nuevoAnfitrion")]
    NewHost {
        #[serde(rename = "jugador")]
        player: PlayerId,
        #[serde(rename = "soyYo")]
        is_me: bool,
    },
    /// Esta app es el anfitrión: cuántos jugadores están conectados (con
    /// ella) de cuántos hay, y si deja jugar (con más de la mitad).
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
    /// Hace algo con la sesión abierta (si la hay).
    fn with_session<R>(&self, f: impl FnOnce(&mut Option<Session>) -> R) -> R;
    /// Lo que ve un espectador (no tiene sesión).
    fn spectator_view<R>(&self, f: impl FnOnce(&mut Option<SpectatorView>) -> R) -> R;
    fn notify(&self, notice: NetNotice);
    /// La carpeta de las imágenes de la mesa (`app_cache_dir/mesa/`).
    fn folder(&self) -> std::path::PathBuf;
    /// Esta app pasa a ser el anfitrión (Fase K): `tarea` atiende a los que
    /// llegan y `codigo` es el código nuevo (su dirección, el mismo secreto).
    fn become_host(&self, host_state: Arc<Host>, task: tokio::task::AbortHandle, code: String);
    /// Esta app, que era el anfitrión, sigue como invitado de otro (Fase K).
    fn become_guest(&self, connection: GuestLink, role: RoomRole);
    /// Apunta (o, con `None`, olvida) la partida a la que se puede volver
    /// (`vuelta.rs`). En los tests no se guarda nada.
    fn remember_rejoin(&self, _u: Option<&super::guest::JoinInfo>) {}
    /// Llega una conexión `proxy-builder/deck/1` (pasar un deck) a un nodo
    /// que atiende una partida: es de `pasar/`, que no toca la mesa. Por
    /// defecto se cierra sin leer nada.
    fn handle_deck(&self, conn: iroh::endpoint::Connection) {
        conn.close(
            crate::transfer::CLOSE_UNEXPECTED.into(),
            b"no espero un deck",
        );
    }
}

/// La de la app: la sesión de `AppState.mesa` y los avisos por evento.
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
            tracing::warn!(error = %e, "no se pudo avisar a la pantalla");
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
        // El bucle del invitado ya terminó (o termina solo): nada que cerrar.
        drop(old);
    }

    fn become_guest(&self, connection: GuestLink, role: RoomRole) {
        let old = self
            .0
            .state::<AppState>()
            .net
            .with_room(|s| s.replace(super::Room::Guest { connection, role }));
        // Deja de atender a los que lleguen como anfitrión.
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
            tracing::warn!(error = ?e, "no se pudo apuntar la partida a la que volver");
        }
    }
}

/// Para los tests: una sesión en memoria y los avisos apuntados.
#[derive(Clone)]
pub struct MemoryTable {
    pub session: Arc<Mutex<Option<Session>>>,
    pub spectator_view: Arc<Mutex<Option<SpectatorView>>>,
    pub notices: Arc<Mutex<Vec<NetNotice>>>,
    /// Una carpeta temporal propia para las imágenes.
    pub folder: std::path::PathBuf,
    /// Lo que esta app es en la partida tras un traspaso (Fase K):
    /// `"anfitrion"` o `"invitado"`, con lo que haga falta para seguir.
    pub role: Arc<Mutex<Option<MemoryRole>>>,
    /// Qué hacer con una conexión `deck/1` (en los tests de `pasar/`); sin
    /// él, se cierra.
    pub deck: Arc<Mutex<Option<DeckHook>>>,
}

/// Lo que hace un test con una conexión `deck/1` que llega.
pub type DeckHook = Arc<dyn Fn(iroh::endpoint::Connection) + Send + Sync>;

/// Lo que queda en los tests de un traspaso.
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
