//! **Live notices** from the server (`GET /events`, SSE): while the app is in front, an open
//! connection through which `cambio` arrives (a request, an acceptance, a message, a receipt, a
//! friend who connects…) and `escribiendo`. With `cambio` (and `hola`, on connecting) the loop of
//! `sync_now.rs` is woken, which does the usual `sync`: nothing else is read or saved here. (These
//! are the server's event names.)
//!
//! The 60 s `sync` stays underneath as a safety net; while this is connected, opening a
//! chat no longer speeds it up to 10 s. If it drops, it reconnects with a growing wait (2 s… 2 min).
//! With a server without `/events` (404), it gives up and only the periodic `sync` remains. In the
//! background (the phone) it closes, and on returning it opens again (`Friends::set_background`).

use std::sync::atomic::Ordering;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use super::client::{LiveEvent, SseReader};
use super::sync_now::is_active;
use crate::error::{AppResult, ErrorCode};
use crate::state::AppState;

const MIN_WAIT: Duration = Duration::from_secs(2);
const MAX_WAIT: Duration = Duration::from_secs(120);

/// Starts listening if the person accepted using the server and it is not already running.
pub fn start(app: AppHandle) {
    let st = app.state::<AppState>();
    if !is_active(&st) || st.friends.listening.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let mut wait = MIN_WAIT;
        loop {
            let st = app.state::<AppState>();
            if !is_active(&st) {
                break;
            }
            if st.friends.in_background.load(Ordering::SeqCst) {
                // Until it returns: `set_background(false)` notifies through `cut_off` and,
                // in case the notice arrives just before waiting for it, it is checked again
                // every few seconds.
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(5)) => {}
                    _ = st.friends.cut_off.notified() => {}
                }
                continue;
            }
            let connect_started = std::time::Instant::now();
            match listen(&app).await {
                Ok(()) => {}
                Err(e) if e.code == ErrorCode::NotFound => {
                    tracing::info!("friends: the server has no /events; periodic sync only");
                    break;
                }
                Err(e) => tracing::info!(code = ?e.code, "friends: /events dropped"),
            }
            st.friends.live_connected.store(false, Ordering::SeqCst);
            // A connection that lasted a while does not count as a failure.
            if connect_started.elapsed() > Duration::from_secs(60) {
                wait = MIN_WAIT;
            }
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = st.friends.cut_off.notified() => {}
            }
            wait = (wait * 2).min(MAX_WAIT);
        }
        let st = app.state::<AppState>();
        st.friends.live_connected.store(false, Ordering::SeqCst);
        st.friends.listening.store(false, Ordering::SeqCst);
    });
}

/// One connection, until it drops or cutting it is asked (background, exit, another identity).
async fn listen(app: &AppHandle) -> AppResult<()> {
    let st = app.state::<AppState>();
    let key = st.net.key();
    // Connecting shows me to my friends: first, how they have to see me.
    super::presence::announce_first(&st, &key).await?;
    let mut r = st.friends.client()?.open_live(&key).await?;
    // While open, it remains valid if the app is still in front, with friends and with this key
    // (checked with each chunk; the heartbeat arrives every 20 s).
    let still_on = || {
        is_active(&st)
            && !st.friends.in_background.load(Ordering::SeqCst)
            && st.net.key().public() == key.public()
    };
    st.friends.live_connected.store(true, Ordering::SeqCst);
    let mut reader = SseReader::default();
    loop {
        let chunk = tokio::select! {
            t = r.chunk() => t.map_err(crate::error::network_error)?,
            _ = st.friends.cut_off.notified() => return Ok(()),
        };
        let Some(chunk) = chunk else {
            return Ok(());
        };
        if !still_on() {
            return Ok(());
        }
        for e in reader.read(&chunk) {
            match e {
                LiveEvent::Hello | LiveEvent::Change => st.friends.now_please(),
                LiveEvent::Typing(from) => {
                    let _ = app.emit("friends://typing", from);
                }
            }
        }
    }
}
