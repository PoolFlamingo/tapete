//! **The lifecycle on Android.** Going to the background gives no warning before the system freezes
//! or kills the process (on Android 14 or newer, about 10 s later), so on leaving everything is
//! saved and on coming back the network is told.
//!
//! - On leaving (`WindowEvent::Suspended`): the open game is saved and the frontend is notified
//!   (`lifecycle://pause`), which saves the deck and the card being designed (`src/lib/lifecycle.ts`).
//! - On coming back (`WindowEvent::Resumed`): the iroh node checks whether the network has changed
//!   (`network_change`; never `install_android_jni_context`, which tao already does and twice
//!   panics) and the frontend is notified (`lifecycle://resume`). The online table reconnects by
//!   itself, as after a drop.
//!
//! On desktop none of that is called. What is called there is the close watchdog:
//!
//! - 🛑 **A window that always closes** (`WindowEvent::CloseRequested`). With a listener for
//!   `onCloseRequested` (`features/shell/confirm-close.tsx`) Tauri leaves the decision to the
//!   screen, so a hung web view (a loop in JavaScript or in WebKit itself) left a window that
//!   nothing could close, not even the window manager. The screen answers at once
//!   (`app_close_seen`, before saving or asking anything); if it does not answer within
//!   [`CLOSE_GRACE`], the game is saved from here (never waiting more than [`SAVE_LIMIT`]: what
//!   is stuck could be the game itself) and the app exits; if the event loop does not answer
//!   either, the process ends.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

#[cfg(mobile)]
use tauri::Emitter;
use tauri::{AppHandle, Manager, Window, WindowEvent};

#[cfg(mobile)]
use crate::state::AppState;

/// The `on_window_event` of the app.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    match event {
        #[cfg(mobile)]
        WindowEvent::Suspended => on_background(window.app_handle()),
        #[cfg(mobile)]
        WindowEvent::Resumed => on_resume(window.app_handle()),
        #[cfg(desktop)]
        WindowEvent::CloseRequested { .. } => watch_close(window.app_handle()),
        _ => {
            let _ = window;
        }
    }
}

/// What is remembered of the window: everything but whether it was visible (it starts hidden and the
/// page shows it).
#[cfg(desktop)]
pub(crate) fn window_state_flags() -> tauri_plugin_window_state::StateFlags {
    use tauri_plugin_window_state::StateFlags;
    StateFlags::all() & !StateFlags::VISIBLE
}

/// How long the screen has to answer a close request before the window is closed without it.
pub const CLOSE_GRACE: Duration = Duration::from_secs(4);
/// How long a forced close waits for the game to be saved.
pub const SAVE_LIMIT: Duration = Duration::from_secs(3);
/// How long the event loop has to exit before the process is ended.
pub const EXIT_LIMIT: Duration = Duration::from_secs(3);

/// The close requests and the last one the screen answered.
pub struct CloseWatch {
    requested: AtomicU64,
    seen: AtomicU64,
}

impl CloseWatch {
    pub const fn new() -> Self {
        Self {
            requested: AtomicU64::new(0),
            seen: AtomicU64::new(0),
        }
    }

    /// A new request: its number.
    pub fn request(&self) -> u64 {
        self.requested.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// The screen is alive: every request made so far counts as answered.
    pub fn seen(&self) {
        self.seen
            .fetch_max(self.requested.load(Ordering::SeqCst), Ordering::SeqCst);
    }

    /// Whether the screen answered request `n` (or a later one).
    pub fn answered(&self, n: u64) -> bool {
        self.seen.load(Ordering::SeqCst) >= n
    }
}

impl Default for CloseWatch {
    fn default() -> Self {
        Self::new()
    }
}

static CLOSE: CloseWatch = CloseWatch::new();

/// The screen received the close request (`app_close_seen`).
pub fn close_seen() {
    CLOSE.seen();
}

/// Waits for the screen to answer a close request (the window's, or «Exit» in the tray menu) and
/// closes without it if it does not.
#[cfg(desktop)]
pub(crate) fn watch_close(app: &AppHandle) {
    let n = CLOSE.request();
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(CLOSE_GRACE);
        if !CLOSE.answered(n) {
            force_close(&app);
        }
    });
}

/// Closes without the screen: it saves the game and exits, and if the exit gets stuck, the
/// process ends.
#[cfg(desktop)]
fn force_close(app: &AppHandle) {
    if app.webview_windows().is_empty() {
        return;
    }
    tracing::warn!("the screen did not answer the close request: closing without it");
    let (done, wait) = std::sync::mpsc::channel();
    let h = app.clone();
    std::thread::spawn(move || {
        if let Some(state) = h.try_state::<crate::state::AppState>() {
            crate::commands::table::save_if_due(&state, true);
        }
        let _ = done.send(());
    });
    if wait.recv_timeout(SAVE_LIMIT).is_err() {
        tracing::warn!("the game could not be saved in time on closing");
    }
    app.exit(0);
    std::thread::sleep(EXIT_LIMIT);
    std::process::exit(0);
}

#[cfg(mobile)]
fn on_background(app: &AppHandle) {
    if let Some(app_state) = app.try_state::<AppState>() {
        crate::commands::table::save_if_due(&app_state, true);
        // In the background the friends server is not called (plan D1).
        app_state.friends.set_background(true);
    }
    let _ = app.emit("lifecycle://pause", ());
}

#[cfg(mobile)]
fn on_resume(app: &AppHandle) {
    let _ = app.emit("lifecycle://resume", ());
    if let Some(app_state) = app.try_state::<AppState>() {
        app_state.friends.set_background(false);
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(app_state) = app.try_state::<AppState>() {
            app_state.net.network_changed().await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::CloseWatch;

    #[test]
    fn a_request_is_answered_only_after_the_screen_sees_it() {
        let w = CloseWatch::new();
        let first = w.request();
        assert!(!w.answered(first));
        w.seen();
        assert!(w.answered(first));
        let second = w.request();
        assert!(!w.answered(second), "a new request needs its own answer");
        w.seen();
        assert!(w.answered(second));
    }
}
