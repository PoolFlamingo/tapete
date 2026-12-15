//! **The networked game table** (Phase E): direct connections between players
//! with iroh (QUIC by public key, direct path and fallback relay).
//!
//! - `profile.rs`: `TAPETE_PERFIL`, several instances on the same device (debug).
//! - `identity.rs`: the installation's key, nickname and avatar.
//! - `node.rs`: the `Endpoint` and its protocols.
//! - `protocol.rs`: the game messages, their frames and their limits.
//! - `host.rs` / `guest.rs`: the two sides of the game.
//! - `code.rs`: the direct code (address + secret) to join.
//! - `table.rs`: the app session and the notices to the screen, behind a trait.
//! - `images.rs`: each player's custom images.
//! - `latency.rs`: RTT, path and clock with the host; live movement.
//!
//! Every input arriving from another device is **untrusted**: it is validated
//! before touching anything (sizes, types, permissions in `table_engine::resolve`).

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

/// This app's networked game (in the room or already started).
pub enum Room {
    /// This app opened it: it serves those arriving with `code`.
    Host {
        host_state: Arc<host::Host>,
        task: tokio::task::AbortHandle,
        code: String,
    },
    /// This app joined someone else's.
    Guest {
        connection: guest::GuestLink,
        role: protocol::RoomRole,
    },
}

impl Room {
    /// Leaves: the host hands the game over to another player if it can and, if not,
    /// closes it for everyone (`Host::leave`); the guest says goodbye.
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

/// The app's networking: the key and, while needed, the node brought up.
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

    /// With the room (if there is one).
    pub fn with_room<R>(&self, f: impl FnOnce(&mut Option<Room>) -> R) -> R {
        let mut g = match self.room.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        f(&mut g)
    }

    /// Removes the room (to close it outside the lock).
    pub fn take_room(&self) -> Option<Room> {
        self.with_room(Option::take)
    }

    /// The installation's key (a copy: it may change on importing another identity).
    pub fn key(&self) -> SecretKey {
        match self.key.read() {
            Ok(g) => g.clone(),
            Err(e) => e.into_inner().clone(),
        }
    }

    /// Changes the identity: closes the node (which will be brought up again with the new
    /// key when needed).
    pub async fn change_key(&self, fresh: SecretKey) {
        self.stop().await;
        match self.key.write() {
            Ok(mut g) => *g = fresh,
            Err(e) => *e.into_inner() = fresh,
        }
    }

    /// Whether there is a networked game open.
    pub fn busy(&self) -> bool {
        self.with_room(|s| s.is_some())
    }

    /// The node, bringing it up if it is not yet.
    pub async fn node(&self) -> AppResult<Endpoint> {
        let mut n = self.node.lock().await;
        if let Some(ep) = n.as_ref().filter(|e| !e.is_closed()) {
            return Ok(ep.clone());
        }
        let ep = node::create(self.key(), node::relay_from_env()).await?;
        *n = Some(ep.clone());
        Ok(ep)
    }

    /// Tells the node, if there is one, that the network may have changed: Android does not
    /// tell native code, so it is called on returning from the background.
    pub async fn network_changed(&self) {
        let ep = self.node.lock().await.clone();
        if let Some(ep) = ep.filter(|e| !e.is_closed()) {
            ep.network_change().await;
        }
    }

    /// Closes the node (on leaving the networked game or the app).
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
        // The node is brought up with the current key (without a relay: local only).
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

/// The deck this app plays the networked game with (and its list): the
/// host has it in its configuration, but a guest only receives the
/// game. It lets its history save it under that deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MyDeck {
    pub deck_id: String,
    pub list: Option<String>,
    pub name: String,
}

static MY_DECK: Mutex<Option<MyDeck>> = Mutex::new(None);

/// Records the deck being played with (`None`: watching, without a deck).
pub fn remember_my_deck(d: Option<MyDeck>) {
    if let Ok(mut m) = MY_DECK.lock() {
        *m = d;
    }
}

pub fn my_deck() -> Option<MyDeck> {
    MY_DECK.lock().ok().and_then(|m| m.clone())
}
