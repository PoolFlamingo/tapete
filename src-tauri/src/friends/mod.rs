//! **Friends and messages** with the Tapete server (Tapete plan, Phase D): friend
//! requests, end-to-end encrypted messages and invitations to games. The game itself is still
//! P2P with iroh: the server only stores who is friends with whom and bytes it cannot read.
//!
//! - `signature.rs`: the signature of each request (`X-Tapete-*`), with the server's vectors.
//! - `encryption.rs`: the encryption key derived from the identity, each message and the safety
//!   number.
//! - `client.rs`: the API routes.
//! - `sync_now.rs`: the `sync` loop and what it does with each response.
//! - `live.rs`: the server's live notices (`/events`, SSE), which wake that loop.
//! - `notifications.rs`: the system notification with the app open; `background.rs`, with the app
//!   closed (Android, WorkManager).
//!
//! 🛑 **Nothing goes out to the server without consent** (D0): until the person enters
//! "Friends" and accepts (`friends_enable`), the app does not call it; on leaving
//! (`friends_disable`) it stops doing so and can ask for its key to be deleted. The identity is the
//! networking one (iroh): there is no other key to keep.

pub mod background;
pub mod client;
pub mod encryption;
pub mod live;
pub mod notifications;
pub mod signature;
pub mod sync_now;

#[cfg(test)]
mod server_tests;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use tokio::sync::Notify;
use ts_rs::TS;

use crate::error::{AppError, AppResult};

/// Saved settings (`app_settings`).
pub(crate) const ACTIVE: &str = "amigos.activo";
pub(crate) const CURSOR: &str = "amigos.cursor";
pub(crate) const HELLO: &str = "amigos.hola";
pub(crate) const CODE: &str = "amigos.codigo";

/// A friend, as the screen paints them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FriendView {
    /// Their identity (ed25519 key in hex).
    #[serde(rename = "clave")]
    pub key: String,
    /// The name they introduce themselves with (theirs, the same for everyone).
    #[serde(rename = "apodo")]
    pub nickname: String,
    /// The one I gave them, only for me (`amigos_alias`). The screen shows it before `apodo`.
    pub alias: Option<String>,
    /// A note of mine about them (as in LoL), only for me.
    #[serde(rename = "nota")]
    pub note: Option<String>,
    /// Seen less than 2.5 minutes ago, or with the app open right now.
    #[serde(rename = "enLinea")]
    pub online: bool,
    /// When they were last seen (ISO), if known.
    #[serde(rename = "visto")]
    pub seen: Option<String>,
    /// Their encryption key comes signed by their identity: they can be written to.
    #[serde(rename = "claveValida")]
    pub key_valid: bool,
    /// The safety number was checked.
    #[serde(rename = "verificado")]
    pub verified: bool,
    /// Their key changed since last time: a warning is shown until it is looked at (plan D3).
    #[serde(rename = "claveCambio")]
    pub key_changed: bool,
    /// 12 digits, the same on both devices («1234 5678 9012»).
    #[serde(rename = "numeroSeguridad")]
    pub safety_number: String,
    #[serde(rename = "sinLeer")]
    pub unread: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RequestView {
    pub id: String,
    #[serde(rename = "clave")]
    pub key: String,
    #[serde(rename = "apodo")]
    pub nickname: String,
    #[serde(rename = "creada")]
    pub created: Option<String>,
}

/// A notice from the server ("new version available", "maintenance on Saturday").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NoticeView {
    pub id: String,
    /// `info` · `warning` · `critical`.
    #[serde(rename = "nivel")]
    pub level: String,
    /// Per language (`es`, `en`): the screen chooses.
    #[serde(rename = "textos")]
    pub texts: BTreeMap<String, String>,
}

/// Everything about friends that the screen shows. It arrives whole with the `amigos://estado` event.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FriendsState {
    /// The person accepted using the server (D0).
    #[serde(rename = "activo")]
    pub active: bool,
    /// My friend code (`TAP-XXXX-XXXX`), if already registered.
    #[serde(rename = "codigo")]
    pub code: Option<String>,
    /// My identity (for the QR and the safety number).
    #[serde(rename = "clave")]
    pub key: String,
    #[serde(rename = "amigos")]
    pub friends: Vec<FriendView>,
    #[serde(rename = "recibidas")]
    pub incoming: Vec<RequestView>,
    #[serde(rename = "enviadas")]
    pub outgoing: Vec<RequestView>,
    #[serde(rename = "bloqueados")]
    pub blocked: Vec<String>,
    #[serde(rename = "avisos")]
    pub notices: Vec<NoticeView>,
    /// The last failure talking to the server (cleared by the next one that goes well).
    pub error: Option<AppError>,
    /// When the last good sync was (ms).
    #[ts(type = "number | null")]
    #[serde(rename = "sincronizado")]
    pub synced_at: Option<i64>,
}

/// The app's friends state (in `AppState`).
#[derive(Default)]
pub struct Friends {
    client: OnceLock<client::FriendsClient>,
    pub(crate) state: Mutex<FriendsState>,
    /// The last thing the server said about each friend (to write to them and decrypt).
    pub(crate) friends: Mutex<BTreeMap<String, client::ServerFriend>>,
    pub(crate) chat_open: AtomicBool,
    pub(crate) in_background: AtomicBool,
    pub(crate) running: AtomicBool,
    pub(crate) wake: Notify,
    /// The `/events` listener is running (`live.rs`).
    pub(crate) listening: AtomicBool,
    /// …and connected right now: `sync` does not need to go faster with a chat open.
    pub(crate) live_connected: AtomicBool,
    /// Cuts the `/events` connection (background, exit, another identity) or wakes it. With
    /// `notify_waiters`, which leaves no stored notices: an old notice would cut the next
    /// connection as soon as it opened. Whatever is lost the connection itself sees with each heartbeat.
    pub(crate) cut_off: Notify,
    /// One sync at a time (the server accepts 3 requests at once per key).
    pub(crate) turn: tokio::sync::Mutex<()>,
}

impl Friends {
    pub fn client(&self) -> AppResult<&client::FriendsClient> {
        if let Some(c) = self.client.get() {
            return Ok(c);
        }
        let c = client::FriendsClient::create(client::base())?;
        Ok(self.client.get_or_init(|| c))
    }

    pub fn state(&self) -> FriendsState {
        self.state.lock().map(|e| e.clone()).unwrap_or_default()
    }

    /// Asks for a sync now (on opening a chat, on returning, after sending something).
    pub fn now_please(&self) {
        self.wake.notify_one();
    }

    pub fn pace(&self, chat_open: bool) {
        let before = self.chat_open.swap(chat_open, Ordering::SeqCst);
        if chat_open && !before {
            self.now_please();
        }
    }

    pub fn set_background(&self, on: bool) {
        self.in_background.store(on, Ordering::SeqCst);
        // In the background `/events` is closed; on returning, it opens again.
        self.cut_off.notify_waiters();
        if !on {
            self.now_please();
        }
    }
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
