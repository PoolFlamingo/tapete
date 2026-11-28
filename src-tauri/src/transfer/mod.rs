//! **Transferring decks between devices** (mobile plan, Phase M5): sending a deck to
//! another device —from the computer to the phone and back, or to a friend— over iroh,
//! without an account and without a server.
//!
//! - `protocol.rs`: the ALPN `proxy-builder/deck/1`, its frames and limits.
//! - `discover.rs`: devices nearby (mDNS, with their pass), the 8-digit code,
//!   the text code `PBD1-…` and its QR.
//! - `receive.rs` / `send.rs`: the two sides of an exchange.
//! - `images.rs`: downloading the missing images after receiving "originals
//!   only".
//! - `types.rs`: what the screen sees (`ts-rs`).
//!
//! 🛑 **A single node per installation** (`net::Net::node`): the same `Endpoint`
//! as the table, with the ALPN `deck/1` among its own. Whoever serves what comes
//! in is split like this: while there is a networked game, its `accept` loops do it
//! (the host's or the succession's), which send
//! `deck/1` to [`handle`]; the rest of the time, the own loop here
//! (`NodeEntry`). Never two at once: two `accept` loops would split the
//! connections at random. [`yield_node`] coordinates them.
//!
//! 🛑 Everything arriving from the other device is untrusted input: frames with a
//! limit, a validated offer, a package with size and fingerprint, and `package::import`,
//! which trusts nothing. Nothing reaches the library half-done.
//!
//! It works anywhere: with the code, two devices find each other over the internet
//! (also with mobile data) and, if they cannot talk directly, the data
//! goes through a relay, end-to-end encrypted (the relay cannot read it).

pub mod discover;
#[cfg(test)]
pub(crate) mod extra_tests;
pub mod images;
pub mod protocol;
pub mod receive;
pub mod send;
pub mod types;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use iroh::endpoint::Connection;
use iroh::{Endpoint, EndpointId};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tokio::sync::oneshot;
use tokio::task::AbortHandle;

use crate::net::node::ALPN_DECK;
use crate::state::AppState;
use discover::Search;
use types::{Decision, NearbyDevice, ReceiverState, SenderState};

/// Which code an unexpected `deck/1` connection is closed with.
pub const CLOSE_UNEXPECTED: u32 = 40;
/// Which code an exchange is cancelled with.
pub const CLOSE_CANCELLED: u32 = 41;
/// Which code one that ends well is closed with.
pub const CLOSE_DONE: u32 = 0;
/// Which code the receiver cuts with if the deck does not fit on its disk.
pub const CLOSE_NO_SPACE: u32 = 42;

/// What an exchange needs from the app, behind a trait to be able to
/// test it without Tauri (like `net::table::Table`).
pub trait TransferEnv: Clone + Send + Sync + 'static {
    fn app_state(&self) -> &AppState;
    /// What changes in "Receive".
    fn emit_receiver(&self, e: &ReceiverState);
    /// What changes in "Send".
    fn emit_sender(&self, e: &SenderState);
    /// The list of devices nearby.
    fn emit_nearby(&self, c: &[NearbyDevice]);
    /// The Wi-Fi `MulticastLock` (Android): without it mDNS is thrown away.
    /// Each use requests and releases it on its own (`android::multicast` counts).
    fn multicast(&self, _usage: crate::android::MulticastUse, _on: bool) {}
    /// Keeping the phone from turning the screen off during an exchange: with the
    /// screen off, Android ends up cutting the app's network.
    fn keep_screen_on(&self, _on: bool) {}
    /// The device name according to the system, for whoever has not chosen one.
    fn system_name(&self) -> Option<String> {
        None
    }
    /// Whether there is a networked game that may be expecting table
    /// connections on this node (the host succession, Phase K).
    fn online_game(&self) -> bool {
        self.app_state().net.busy()
    }
}

impl<Rt: Runtime> TransferEnv for AppHandle<Rt> {
    fn app_state(&self) -> &AppState {
        self.state::<AppState>().inner()
    }

    fn emit_receiver(&self, e: &ReceiverState) {
        if let Err(err) = self.emit("pasar://receptor", e) {
            tracing::warn!(error = %err, "transfer: could not notify the screen");
        }
    }

    fn emit_sender(&self, e: &SenderState) {
        if let Err(err) = self.emit("pasar://emisor", e) {
            tracing::warn!(error = %err, "transfer: could not notify the screen");
        }
    }

    fn emit_nearby(&self, c: &[NearbyDevice]) {
        if let Err(err) = self.emit("pasar://cerca", c) {
            tracing::warn!(error = %err, "transfer: could not notify the screen");
        }
    }

    fn system_name(&self) -> Option<String> {
        // `android::device_name` is the app's, with the usual runtime.
        let any_ref: &dyn std::any::Any = self;
        any_ref
            .downcast_ref::<AppHandle>()
            .and_then(crate::android::device_name)
    }

    fn multicast(&self, usage: crate::android::MulticastUse, on: bool) {
        // `android::multicast` is the app's, with the usual runtime.
        let any_ref: &dyn std::any::Any = self;
        if let Some(app) = any_ref.downcast_ref::<AppHandle>() {
            if let Err(e) = crate::android::multicast(app, usage, on) {
                tracing::warn!(codigo = ?e.code, "could not change the MulticastLock");
            }
        }
    }

    fn keep_screen_on(&self, on: bool) {
        let any_ref: &dyn std::any::Any = self;
        if let Some(app) = any_ref.downcast_ref::<AppHandle>() {
            let usage = crate::android::ScreenUse::Transfer;
            if let Err(e) = crate::android::keep_screen_on(app, usage, on) {
                tracing::warn!(codigo = ?e.code, "could not change keep screen on");
            }
        }
    }
}

/// The name this device introduces itself to others with: the one the person
/// chose ("Receive") or, if not, the one the system gives it.
pub fn device_name<E: TransferEnv>(e: &E) -> String {
    let st = e.app_state();
    crate::net::identity::read(&st.db, &st.net.key())
        .map(|i| i.nickname)
        .ok()
        .filter(|a| !a.is_empty())
        .or_else(|| e.system_name())
        .map(|n| protocol::clean_nickname(&n))
        .unwrap_or_default()
}

// ── The app state ───────────────────────────────────────────────────────

/// What the app has running for transferring decks.
#[derive(Default)]
pub struct Transfer {
    pub(crate) receiver: Mutex<Option<receive::DeckReceiver>>,
    pub(crate) sender: Mutex<Option<send::DeckSender>>,
    pub(crate) search: Mutex<Option<Search>>,
    generation: AtomicU64,
    /// Goes up every time opening or closing "Receive" is requested: an `open` still
    /// waiting for a relay knows this way that nobody wants it any more.
    receive_request: AtomicU64,
    /// The same for "Devices nearby": on opening and closing "Send" in a row (React
    /// mounts it twice in development), a slow `search` must not save its
    /// search after a `stop` or after another newer `search`.
    search_request: AtomicU64,
}

impl Transfer {
    pub(crate) fn next_generation(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub(crate) fn new_receive_request(&self) -> u64 {
        self.receive_request.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub(crate) fn receive_request(&self) -> u64 {
        self.receive_request.load(Ordering::SeqCst)
    }

    pub(crate) fn new_search_request(&self) -> u64 {
        self.search_request.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub(crate) fn search_request(&self) -> u64 {
        self.search_request.load(Ordering::SeqCst)
    }
}

/// What these bytes occupy while being received: the package in the cache and its
/// images in the store, at the same time until the package is deleted.
pub(crate) fn fits_when_receiving(current_state: &AppState, bytes: u64) -> bool {
    crate::store::blobs::has_space(&current_state.paths.cache, bytes.saturating_mul(2))
}

/// Why a connection has really dropped, if it was not because someone
/// cancelled: `cortado` if the network went, `otro_sin_espacio` if it does not fit
/// for the other. Without this, a loss of coverage would look like "Cancelled".
pub(crate) fn cut_reason(conn: &Connection) -> Option<&'static str> {
    use iroh::endpoint::ConnectionError as C;
    match conn.close_reason()? {
        C::TimedOut | C::Reset | C::TransportError(_) => Some("cortado"),
        C::ApplicationClosed(c) if c.error_code == CLOSE_NO_SPACE.into() => {
            Some("otro_sin_espacio")
        }
        _ => None,
    }
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match m.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    }
}

/// The folder of packages in transit (cache: it can be deleted).
pub(crate) fn temp_folder(current_state: &AppState) -> PathBuf {
    current_state.paths.cache.join("pasar")
}

/// A new folder inside that of packages in transit, deleted on
/// dropping it (also if the exchange is cancelled and the task aborted).
pub(crate) struct TempFolder(pub PathBuf);

impl TempFolder {
    pub fn create(current_state: &AppState) -> std::io::Result<TempFolder> {
        let d = temp_folder(current_state).join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&d)?;
        Ok(TempFolder(d))
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs something blocking (disk, SQLite) without stopping the other tasks of the
/// multi-threaded runtime; in the single-threaded one (tests) it just does it.
pub(crate) fn blocking<R>(f: impl FnOnce() -> R) -> R {
    use tokio::runtime::{Handle, RuntimeFlavor};
    match Handle::try_current() {
        Ok(h) if h.runtime_flavor() == RuntimeFlavor::MultiThread => tokio::task::block_in_place(f),
        _ => f(),
    }
}

// ── Who serves what comes in ────────────────────────────────────────────

type StartLoop = Arc<dyn Fn() -> AbortHandle + Send + Sync>;

#[derive(Default)]
struct NodeEntry {
    /// How to start the loop here; `None` if nothing is being received.
    start_loop: Option<StartLoop>,
    /// The loop here, if running.
    own: Option<AbortHandle>,
    /// How many game loops hold the node now.
    yielded: usize,
}

impl NodeEntry {
    fn is_empty(&self) -> bool {
        self.start_loop.is_none() && self.yielded == 0
    }

    /// Starts the loop here if nobody else serves the node.
    fn resume_loop(&mut self) {
        if self.yielded == 0 && self.own.is_none() {
            self.own = self.start_loop.as_ref().map(|a| a());
        }
    }
}

static REGISTRY: Mutex<BTreeMap<EndpointId, NodeEntry>> = Mutex::new(BTreeMap::new());

/// Starts serving `deck/1` on this node (if a game is not already
/// serving it). Called on opening "Receive".
pub(crate) fn register<E: TransferEnv>(e: &E, ep: Endpoint) {
    let id = ep.id();
    let e = e.clone();
    let h = tokio::runtime::Handle::current();
    let start_loop: StartLoop = Arc::new(move || {
        let (e, ep) = (e.clone(), ep.clone());
        h.spawn(accept_loop(e, ep)).abort_handle()
    });
    let mut r = lock(&REGISTRY);
    let en = r.entry(id).or_default();
    // It is already served (or a game serves it): the loop is not restarted.
    if en.start_loop.is_some() {
        return;
    }
    en.start_loop = Some(start_loop);
    en.resume_loop();
}

/// Stops serving `deck/1` here (the node was closed or "Receive" was closed).
pub(crate) fn unregister(id: EndpointId) {
    let mut r = lock(&REGISTRY);
    if let Some(en) = r.get_mut(&id) {
        en.start_loop = None;
        if let Some(a) = en.own.take() {
            a.abort();
        }
        if en.is_empty() {
            r.remove(&id);
        }
    }
}

/// Node `id` is now served by a game loop: the one here
/// stops while the guard lives (and, if nothing is being received, it is only
/// recorded, in case "Receive" is opened with the game running).
pub fn yield_node(id: EndpointId) -> YieldGuard {
    let mut r = lock(&REGISTRY);
    let en = r.entry(id).or_default();
    en.yielded += 1;
    if let Some(a) = en.own.take() {
        a.abort();
    }
    YieldGuard(id)
}

/// While it lives, the game loop serves `deck/1`; on dropping it, if
/// a deck is still being awaited, the one here comes back.
pub struct YieldGuard(EndpointId);

impl Drop for YieldGuard {
    fn drop(&mut self) {
        let mut r = lock(&REGISTRY);
        if let Some(en) = r.get_mut(&self.0) {
            en.yielded = en.yielded.saturating_sub(1);
            // Outside a runtime (on closing the app) there is nothing to resume.
            if tokio::runtime::Handle::try_current().is_ok() {
                en.resume_loop();
            }
            if en.is_empty() {
                r.remove(&self.0);
            }
        }
    }
}

/// How long a connection of another ALPN is held with a networked game.
const HOLD_FOR: std::time::Duration = std::time::Duration::from_secs(10);

/// The `accept` loop here: only `deck/1`. It lives while "Receive" is
/// open (`receive::close` and `cancel` remove it): with it alive, nobody
/// else serves the node. What is of another ALPN is closed at once, except with a
/// networked game running: it may be another player looking for a host
/// (`net/succession.rs`) and closing it would make them think there is nobody here; it is
/// held without answering, as if nobody were serving yet, until the other one
/// gives up (their attempt lasts `ATTEMPT_TIMEOUT`) and tries again, by then with the
/// host loop if this node is it (`yield_node` stops the one here).
async fn accept_loop<E: TransferEnv>(e: E, ep: Endpoint) {
    let id = ep.id();
    inner_accept_loop(e, ep).await;
    unregister(id);
}

async fn inner_accept_loop<E: TransferEnv>(e: E, ep: Endpoint) {
    while let Some(incoming) = ep.accept().await {
        let e = e.clone();
        tokio::spawn(async move {
            let Ok(conn) = incoming.await else { return };
            if conn.alpn() == ALPN_DECK {
                handle(e, conn).await;
            } else if e.online_game() {
                let _ = tokio::time::timeout(HOLD_FOR, conn.closed()).await;
            } else {
                conn.close(CLOSE_UNEXPECTED.into(), b"no se espera");
            }
        });
    }
}

/// Serves an incoming `deck/1` connection. Without "Receive" open, it is closed
/// at once without reading anything.
pub async fn handle<E: TransferEnv>(e: E, conn: Connection) {
    if !receive::is_waiting(&e) {
        conn.close(CLOSE_UNEXPECTED.into(), b"no espero un deck");
        return;
    }
    receive::session(e, conn).await;
}

// ── What the commands do ────────────────────────────────────────────────

/// Accepts or rejects the device that wants to send (the 8-digit code).
pub fn answer_request<E: TransferEnv>(e: &E, on: bool) {
    let tx = lock(&e.app_state().transfer.receiver)
        .as_mut()
        .and_then(|r| r.request.take());
    if let Some(tx) = tx {
        let _ = tx.send(on);
    }
}

/// What the receiver says about the offer.
pub fn respond<E: TransferEnv>(e: &E, decisions: Vec<Decision>) -> crate::error::AppResult<()> {
    receive::respond(e, decisions)
}

pub(crate) type Reply<T> = oneshot::Sender<T>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// A fake loop: counts how many times it is started and how many live.
    fn fake(starts: Arc<AtomicUsize>, alive: Arc<AtomicUsize>) -> StartLoop {
        Arc::new(move || {
            starts.fetch_add(1, Ordering::SeqCst);
            let v = alive.clone();
            tokio::spawn(async move {
                struct DropCounter(Arc<AtomicUsize>);
                impl Drop for DropCounter {
                    fn drop(&mut self) {
                        self.0.fetch_sub(1, Ordering::SeqCst);
                    }
                }
                v.fetch_add(1, Ordering::SeqCst);
                let _b = DropCounter(v);
                std::future::pending::<()>().await;
            })
            .abort_handle()
        })
    }

    async fn let_run() {
        for _ in 0..5 {
            tokio::task::yield_now().await;
        }
    }

    /// Never two `accept` loops at once on the same node: while a
    /// game holds it, that of `transfer/` is stopped, and when the game
    /// releases it, it returns (if a deck is still awaited).
    #[tokio::test]
    async fn transfer_loop_yields_node_to_game_and_takes_it_back() {
        let id = iroh::SecretKey::generate().public();
        let (starts, alive) = (
            Arc::new(AtomicUsize::default()),
            Arc::new(AtomicUsize::default()),
        );
        {
            let mut r = lock(&REGISTRY);
            let en = r.entry(id).or_default();
            en.start_loop = Some(fake(starts.clone(), alive.clone()));
            en.resume_loop();
        }
        let_run().await;
        assert_eq!(alive.load(Ordering::SeqCst), 1);

        // A game arrives: the one here stops.
        let g1 = yield_node(id);
        let_run().await;
        assert_eq!(alive.load(Ordering::SeqCst), 0);
        // Two at once: it stays stopped on releasing one.
        let g2 = yield_node(id);
        drop(g1);
        let_run().await;
        assert_eq!(alive.load(Ordering::SeqCst), 0);
        // On releasing the last one, it returns (only one).
        drop(g2);
        let_run().await;
        assert_eq!(alive.load(Ordering::SeqCst), 1);
        assert_eq!(starts.load(Ordering::SeqCst), 2);

        // Without "Receive" (nobody asked for the loop), a game is only recorded and
        // when it ends there is nothing to start.
        unregister(id);
        let_run().await;
        assert_eq!(alive.load(Ordering::SeqCst), 0);
        let g = yield_node(id);
        drop(g);
        let_run().await;
        assert_eq!(alive.load(Ordering::SeqCst), 0);
        assert_eq!(starts.load(Ordering::SeqCst), 2);
        assert!(
            lock(&REGISTRY).get(&id).is_none(),
            "the entry does not remain"
        );
    }

    #[test]
    fn temp_folder_is_deleted_on_drop() {
        let dir = tempfile::tempdir().unwrap();
        let t = TempFolder(dir.path().join("x"));
        std::fs::create_dir_all(&t.0).unwrap();
        std::fs::write(t.0.join("a"), b"1").unwrap();
        let path = t.0.clone();
        drop(t);
        assert!(!path.exists());
    }
}
