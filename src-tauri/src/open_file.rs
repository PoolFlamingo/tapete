//! **Opening a `.tapdeck` from another app** (Android, `ACTION_VIEW`): our own plugin
//! (`plugins/android-extra`) picks up the `content://` of the intent and it arrives here. Rust
//! keeps it and notifies the frontend with `deck-file://opened` (the payload is the URI). If the
//! frontend is not listening yet (the app started with that file), it asks for it with
//! `deck_file_pending`, which returns it **only once**.
//!
//! Nothing is imported here: the frontend offers it (with the importer options) and the person
//! confirms. Rust only checks, on reading it, that it is a real package (`package::import`).

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};

/// A URI longer than this is not from a file provider.
const MAX_URI: usize = 2048;

/// The last opened file that nobody has picked up.
static PENDING: Mutex<Option<String>> = Mutex::new(None);

fn pending() -> std::sync::MutexGuard<'static, Option<String>> {
    match PENDING.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    }
}

/// Is this URI valid as a file opened from outside?
fn is_valid(uri: &str) -> bool {
    crate::file_access::is_uri(uri) && uri.len() <= MAX_URI
}

/// A file opened from another app arrives: it is kept, a notification goes out and the window comes
/// to the front.
pub fn receive(app: &AppHandle, uri: &str) {
    if !is_valid(uri) {
        return;
    }
    *pending() = Some(uri.to_string());
    let _ = app.emit("deck-file://opened", uri);
    if let Some(v) = app.get_webview_window("main") {
        let _ = v.show();
        let _ = v.set_focus();
    }
}

/// Starts listening to the other app (on Android; on desktop there is nothing).
pub fn listen(app: &AppHandle) {
    let h = app.clone();
    if let Err(e) = crate::android::on_open(app, move |uri| receive(&h, &uri)) {
        tracing::warn!(code = ?e.code, "could not listen for files opened from outside");
    }
}

/// The file that opened the app (or the last one), only once: the frontend asks for it at startup.
#[tauri::command]
pub fn deck_file_pending() -> Option<String> {
    pending().take()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reasonably_sized_content_uris_are_valid() {
        assert!(is_valid("content://com.x/document/1"));
        assert!(!is_valid("file:///sdcard/x.tapdeck"));
        assert!(!is_valid("proxybuilder://unirse/ABCDE12345"));
        assert!(!is_valid(&format!("content://{}", "a".repeat(MAX_URI))));
    }

    #[test]
    fn pending_is_delivered_once() {
        *pending() = Some("content://x/1".into());
        assert_eq!(deck_file_pending().as_deref(), Some("content://x/1"));
        assert_eq!(deck_file_pending(), None);
    }
}
