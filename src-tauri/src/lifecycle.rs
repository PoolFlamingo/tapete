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
//! On desktop none of this is called.

#[cfg(mobile)]
use tauri::{AppHandle, Emitter, Manager};
use tauri::{Window, WindowEvent};

#[cfg(mobile)]
use crate::state::AppState;

/// The `on_window_event` of the app.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    match event {
        #[cfg(mobile)]
        WindowEvent::Suspended => on_background(window.app_handle()),
        #[cfg(mobile)]
        WindowEvent::Resumed => on_resume(window.app_handle()),
        _ => {
            let _ = window;
        }
    }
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
