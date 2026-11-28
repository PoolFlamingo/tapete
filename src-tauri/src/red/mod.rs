//! **La mesa de juego en red** (Fase E): conexiones directas entre jugadores
//! con iroh (QUIC por clave pública, camino directo y relé de respaldo).
//!
//! - `perfil.rs`: `PB_PERFIL`, varias instancias en el mismo equipo (debug).
//! - `identidad.rs`: la clave de la instalación, el apodo y el avatar.
//! - `nodo.rs`: el `Endpoint` y sus protocolos.
//! - `protocolo.rs`: los mensajes de la partida, sus tramas y sus topes.
//! - `anfitrion.rs` / `invitado.rs`: los dos lados de la partida.
//! - `codigo.rs`: el código directo (dirección + secreto) para unirse.
//! - `mesa.rs`: la sesión de la app y los avisos a la pantalla, tras un trait.
//! - `imagenes.rs`: las imágenes propias de cada jugador.
//! - `latencia.rs`: RTT, camino y reloj con el anfitrión; el movimiento en vivo.
//!
//! Toda entrada que llega de otro equipo es **no confiable**: se valida
//! antes de tocar nada (tamaños, tipos, permisos en `mesa::resolver`).

pub mod code;
pub mod colors;
#[cfg(test)]
mod extra_tests;
pub mod guest;
pub mod host;
pub mod identity;
pub mod images;
pub mod latency;
pub mod node;
#[cfg(test)]
mod process_tests;
pub mod profile;
pub mod protocol;
pub mod rejoin;
pub mod spectator;
pub mod succession;
pub mod table;

use std::sync::{Arc, Mutex};

use iroh::{Endpoint, SecretKey};

use crate::error::AppResult;

/// La partida en red de esta app (en la sala o ya empezada).
pub enum Room {
    /// Esta app la abrió: atiende a los que llegan con `codigo`.
    Host {
        host_state: Arc<host::Host>,
        task: tokio::task::AbortHandle,
        code: String,
    },
    /// Esta app se unió a la de otro.
    Guest {
        connection: guest::GuestLink,
        role: protocol::RoomRole,
    },
}

impl Room {
    /// Sale: el anfitrión cede la partida a otro jugador si puede y, si no,
    /// la cierra para todos (`Anfitrion::irse`); el invitado se despide.
    pub async fn close(self) {
        match self {
            Room::Host {
                host_state, task, ..
            } => {
                host_state.leave().await;
                task.abort();
            }
            Room::Guest { connection, .. } => connection.leave_game().await,
        }
    }
}

/// La red de la app: la clave y, mientras hace falta, el nodo levantado.
pub struct Net {
    key: std::sync::RwLock<SecretKey>,
    node: tokio::sync::Mutex<Option<Endpoint>>,
    room: std::sync::Mutex<Option<Room>>,
}

impl Net {
    pub fn create(key: SecretKey) -> Self {
        Net {
            key: std::sync::RwLock::new(key),
            node: tokio::sync::Mutex::new(None),
            room: std::sync::Mutex::new(None),
        }
    }

    /// Con la sala (si la hay).
    pub fn with_room<R>(&self, f: impl FnOnce(&mut Option<Room>) -> R) -> R {
        let mut g = match self.room.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        f(&mut g)
    }

    /// Quita la sala (para cerrarla fuera del cerrojo).
    pub fn take_room(&self) -> Option<Room> {
        self.with_room(Option::take)
    }

    /// La clave de la instalación (una copia: puede cambiar al importar otra identidad).
    pub fn key(&self) -> SecretKey {
        match self.key.read() {
            Ok(g) => g.clone(),
            Err(e) => e.into_inner().clone(),
        }
    }

    /// Cambia la identidad: cierra el nodo (que se levantará de nuevo con la clave
    /// nueva cuando haga falta).
    pub async fn change_key(&self, fresh: SecretKey) {
        self.stop().await;
        match self.key.write() {
            Ok(mut g) => *g = fresh,
            Err(e) => *e.into_inner() = fresh,
        }
    }

    /// Si hay una partida en red abierta.
    pub fn busy(&self) -> bool {
        self.with_room(|s| s.is_some())
    }

    /// El nodo, levantándolo si aún no lo está.
    pub async fn node(&self) -> AppResult<Endpoint> {
        let mut n = self.node.lock().await;
        if let Some(ep) = n.as_ref().filter(|e| !e.is_closed()) {
            return Ok(ep.clone());
        }
        let ep = node::create(self.key(), node::relay_from_env()).await?;
        *n = Some(ep.clone());
        Ok(ep)
    }

    /// Avisa al nodo, si hay uno, de que la red ha podido cambiar: Android no lo
    /// dice al código nativo, así que se llama al volver de segundo plano.
    pub async fn network_changed(&self) {
        let ep = self.node.lock().await.clone();
        if let Some(ep) = ep.filter(|e| !e.is_closed()) {
            ep.network_change().await;
        }
    }

    /// Cierra el nodo (al salir de la partida en red o de la app).
    pub async fn stop(&self) {
        if let Some(ep) = self.node.lock().await.take() {
            ep.close().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn identity_change_restarts_node_with_new_key() {
        let a = SecretKey::generate();
        let b = SecretKey::generate();
        let net = Net::create(a.clone());
        assert!(!net.busy());
        // El nodo se levanta con la clave de ahora (sin relé: solo local).
        let ep = node::create(net.key(), node::Relay::None).await.unwrap();
        assert_eq!(ep.id(), a.public());
        ep.close().await;
        net.change_key(b.clone()).await;
        assert_eq!(net.key().public(), b.public());
        let ep = node::create(net.key(), node::Relay::None).await.unwrap();
        assert_eq!(ep.id(), b.public());
        ep.close().await;
    }
}

/// El deck con el que juega esta app la partida en red (y su lista): el
/// anfitrión lo tiene en su configuración, pero un invitado solo recibe la
/// partida. Sirve para que su historial la guarde bajo ese deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MyDeck {
    pub deck_id: String,
    pub list: Option<String>,
    pub name: String,
}

static MY_DECK: Mutex<Option<MyDeck>> = Mutex::new(None);

/// Apunta el deck con el que se juega (`None`: se mira, sin deck).
pub fn remember_my_deck(d: Option<MyDeck>) {
    if let Ok(mut m) = MY_DECK.lock() {
        *m = d;
    }
}

pub fn my_deck() -> Option<MyDeck> {
    MY_DECK.lock().ok().and_then(|m| m.clone())
}
