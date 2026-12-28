//! **Friends and messages** with the Tapete server (Tapete plan, Phase D): friend
//! requests, end-to-end encrypted messages and invitations to games. The game itself is still
//! P2P with iroh: the server only stores who is friends with whom and bytes it cannot read.
//!
//! - `signature.rs`: the signature of each request (`X-Tapete-*`), with the server's vectors.
//! - `encryption.rs`: the encryption key derived from the identity, each message and the safety
//!   number.
//! - `client.rs`: the API routes.
//! - `sync_now.rs`: the `sync` loop and what it does with each response.
//! - `presence.rs`: what my friends see of me (status, text, in a game), and «away» by itself.
//! - `live.rs`: the server's live notices (`/events`, SSE), which wake that loop.
//! - `notifications.rs`: the system notification with the app open; `background.rs`, with the app
//!   closed (Android, WorkManager).
//!
//! 🛑 **Nothing of Friends goes out to the server without consent** (D0; `usage.rs` is apart): until the person enters
//! "Friends" and accepts (`friends_enable`), the app does not call it; on leaving
//! (`friends_disable`) it stops doing so and can ask for its key to be deleted. The identity is the
//! networking one (iroh): there is no other key to keep.

pub mod background;
pub mod client;
pub mod encryption;
pub mod live;
pub mod notifications;
pub mod presence;
pub mod signature;
pub mod sync_now;

#[cfg(test)]
mod server_tests;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use tokio::sync::Notify;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use presence::{Announcement, FriendPresence, MyStatus, Playing};

/// Saved settings (`app_settings`).
pub(crate) const ACTIVE: &str = "friends.active";
pub(crate) const CURSOR: &str = "friends.cursor";
pub(crate) const HELLO: &str = "friends.hello";
pub(crate) const CODE: &str = "friends.code";
pub(crate) const STATUS: &str = "friends.status";

/// A friend, as the screen paints them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FriendView {
    /// Their identity (ed25519 key in hex).
    pub key: String,
    /// The name they introduce themselves with (theirs, the same for everyone).
    pub nickname: String,
    /// The one I gave them, only for me (`friend_aliases`). The screen shows it before `nickname`.
    pub alias: Option<String>,
    /// A note of mine about them (as in LoL), only for me.
    pub note: Option<String>,
    /// Not «offline»: seen less than 2.5 minutes ago, or with the app open right now.
    pub presence: FriendPresence,
    /// The text they show, if they wrote one.
    pub status_text: Option<String>,
    /// The game they are in, if they show it.
    pub game: Option<Playing>,
    /// When they were last seen (ISO), if known.
    pub seen: Option<String>,
    /// Their encryption key comes signed by their identity: they can be written to.
    pub key_valid: bool,
    /// The safety number was checked.
    pub verified: bool,
    /// Their key changed since last time: a warning is shown until it is looked at (plan D3).
    pub key_changed: bool,
    /// 12 digits, the same on both devices («1234 5678 9012»).
    pub safety_number: String,
    pub unread: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RequestView {
    pub id: String,
    pub key: String,
    pub nickname: String,
    pub created: Option<String>,
}

/// A notice from the server ("new version available", "maintenance on Saturday").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NoticeView {
    pub id: String,
    /// `info` · `warning` · `critical`.
    pub level: String,
    /// Per language (`es`, `en`): the screen chooses.
    pub texts: BTreeMap<String, String>,
}

/// Everything about friends that the screen shows. It arrives whole with the `friends://state` event.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FriendsState {
    /// The person accepted using the server (D0).
    pub active: bool,
    /// My friend code (`TAP-XXXX-XXXX`), if already registered.
    pub code: Option<String>,
    /// My identity (for the QR and the safety number).
    pub key: String,
    /// What I chose to show. `publish` fills it in, along with `away`.
    pub me: MyStatus,
    /// I show as away for not using the app.
    pub away: bool,
    pub friends: Vec<FriendView>,
    pub incoming: Vec<RequestView>,
    pub outgoing: Vec<RequestView>,
    pub blocked: Vec<String>,
    pub notices: Vec<NoticeView>,
    /// The last failure talking to the server (cleared by the next one that goes well).
    pub error: Option<AppError>,
    /// When the last good sync was (ms).
    #[ts(type = "number | null")]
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
    /// When the app was last used (ms): `presence.rs`.
    pub(crate) last_used: AtomicI64,
    /// The last thing the server was told about me, and with which key.
    pub(crate) told: tokio::sync::Mutex<Option<(String, Announcement)>>,
    /// Whether what my friends should see changed is being looked at, and look now.
    pub(crate) looking: AtomicBool,
    pub(crate) look: Notify,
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
            self.last_used.store(now_ms(), Ordering::SeqCst);
            self.now_please();
        }
    }
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
