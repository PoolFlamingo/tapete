//! **What only Android does**, through our own plugin (`plugins/android-extra`, in Kotlin). It is
//! called from Rust: the frontend still talks only through `ipc.ts`. On desktop none of them does
//! anything (those that make no sense without it return `Unsupported`, and those that only touch up
//! the window return `Ok`).

use std::path::Path;

use tauri::AppHandle;

use crate::error::{AppError, AppResult, ErrorCode};

#[cfg(not(target_os = "android"))]
fn no_android() -> AppError {
    AppError::new(ErrorCode::Unsupported).with("detail", "android")
}

/// A Kotlin failure, as an app error (the text goes to the log).
#[cfg(target_os = "android")]
fn from_plugin(e: tauri::plugin::mobile::PluginInvokeError) -> AppError {
    tracing::warn!("Android plugin: {e}");
    AppError::new(ErrorCode::Internal).with("detail", format!("android: {e}"))
}

#[cfg(target_os = "android")]
fn plugin(
    app: &AppHandle,
) -> tauri::State<'_, tauri_plugin_android_extra::AndroidExtra<tauri::Wry>> {
    use tauri::Manager;
    app.state()
}

/// Shares a file (already written to the cache) with another app: `ACTION_SEND`.
#[cfg(target_os = "android")]
pub fn share(app: &AppHandle, path: &Path, kind: &str) -> AppResult<()> {
    plugin(app).share(path, kind).map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn share(_app: &AppHandle, _path: &Path, _kind: &str) -> AppResult<()> {
    Err(no_android())
}

/// A failure when opening the camera: no permission or no camera, with its `reason`
/// (`lib/errors.ts`); everything else, like any plugin failure.
#[cfg(target_os = "android")]
fn from_camera(e: tauri::plugin::mobile::PluginInvokeError) -> AppError {
    let text = e.to_string();
    if text.contains("no-permission") {
        AppError::new(ErrorCode::Unsupported).with("reason", "camera_permission")
    } else if text.contains("no-camera") {
        AppError::new(ErrorCode::Unsupported).with("reason", "camera")
    } else {
        from_plugin(e)
    }
}

/// Opens the camera of "Identify by photo" behind the web view (asks for the permission if needed).
/// Blocks until the person answers: call it from a separate thread.
#[cfg(target_os = "android")]
pub fn scanner_open(app: &AppHandle) -> AppResult<()> {
    plugin(app).scanner_open().map_err(from_camera)
}

#[cfg(not(target_os = "android"))]
pub fn scanner_open(_app: &AppHandle) -> AppResult<()> {
    Err(AppError::new(ErrorCode::Unsupported).with("reason", "camera"))
}

#[cfg(target_os = "android")]
pub fn scanner_close(app: &AppHandle) -> AppResult<()> {
    plugin(app).scanner_close().map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn scanner_close(_app: &AppHandle) -> AppResult<()> {
    Ok(())
}

/// Turns the torch on or off; `false` if the camera has none.
#[cfg(target_os = "android")]
pub fn scanner_torch(app: &AppHandle, enabled: bool) -> AppResult<bool> {
    plugin(app).scanner_torch(enabled).map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn scanner_torch(_app: &AppHandle, _enabled: bool) -> AppResult<bool> {
    Ok(false)
}

/// Who asks for the screen to stay on: an open table and a deck transfer can overlap, and finishing
/// one must not turn it off for the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScreenUse {
    Table,
    Transfer,
    /// The live scanner of "Identify by photo".
    Scanner,
}

static SCREEN_USES: std::sync::Mutex<std::collections::BTreeSet<ScreenUse>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

/// Keeps the screen on while somebody asks for it.
pub fn keep_screen_on(app: &AppHandle, usage: ScreenUse, enabled: bool) -> AppResult<()> {
    let mut uses = match SCREEN_USES.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    };
    let previous_uses = uses.clone();
    match count_uses(&mut uses, usage, enabled) {
        Some(turn_on) => system_screen_on(app, turn_on).inspect_err(|_| *uses = previous_uses),
        None => Ok(()),
    }
}

#[cfg(target_os = "android")]
fn system_screen_on(app: &AppHandle, enabled: bool) -> AppResult<()> {
    plugin(app).keep_screen_on(enabled).map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
fn system_screen_on(_app: &AppHandle, _enabled: bool) -> AppResult<()> {
    Ok(())
}

/// Shares a text with another app (the system chooser): `ACTION_SEND`.
#[cfg(target_os = "android")]
pub fn share_text(app: &AppHandle, text: &str) -> AppResult<()> {
    plugin(app).share_text(text).map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn share_text(_app: &AppHandle, _text: &str) -> AppResult<()> {
    Err(no_android())
}

/// Hides or shows the system bars (table fullscreen).
#[cfg(target_os = "android")]
pub fn fullscreen(app: &AppHandle, enabled: bool) -> AppResult<()> {
    plugin(app).fullscreen(enabled).map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn fullscreen(_app: &AppHandle, _enabled: bool) -> AppResult<()> {
    Err(no_android())
}

/// Who asks for the `MulticastLock`: the search for nearby devices and "Receive" use it at the same
/// time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MulticastUse {
    Search,
    Receive,
}

static MULTICAST_USES: std::sync::Mutex<std::collections::BTreeSet<MulticastUse>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

/// Records that `usage` asks for (or releases) something of the system and says what to do with it:
/// `Some(true)` take it (the first one), `Some(false)` release it (the last one), `None` nothing.
/// Asking for it or releasing it twice for the same usage does not count twice.
fn count_uses<U: Ord>(
    uses: &mut std::collections::BTreeSet<U>,
    usage: U,
    enabled: bool,
) -> Option<bool> {
    let before = !uses.is_empty();
    if enabled {
        uses.insert(usage);
    } else {
        uses.remove(&usage);
    }
    let now = !uses.is_empty();
    (before != now).then_some(now)
}

/// A Wi-Fi `MulticastLock`: without it Android drops mDNS. The Kotlin side has only one, without a
/// counter: who uses it is counted here, and it is released when nobody uses it any more (closing
/// "Receive" does not leave the search without it).
pub fn multicast(app: &AppHandle, usage: MulticastUse, enabled: bool) -> AppResult<()> {
    let mut uses = match MULTICAST_USES.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    };
    let previous_uses = uses.clone();
    match count_uses(&mut uses, usage, enabled) {
        Some(take) => system_multicast(app, take).inspect_err(|_| *uses = previous_uses),
        None => Ok(()),
    }
}

#[cfg(target_os = "android")]
fn system_multicast(app: &AppHandle, enabled: bool) -> AppResult<()> {
    plugin(app).multicast(enabled).map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
fn system_multicast(_app: &AppHandle, _enabled: bool) -> AppResult<()> {
    Ok(())
}

/// Opens the Android installer with this APK (already downloaded to the cache). If the "install
/// unknown apps" permission is missing, it opens its setting and returns `Unsupported` with
/// `reason: install_permission` (the person comes back and tries again).
#[cfg(target_os = "android")]
pub fn install_apk(app: &AppHandle, path: &Path) -> AppResult<()> {
    match plugin(app).install_apk(path).map_err(from_plugin)? {
        true => Ok(()),
        false => Err(AppError::new(ErrorCode::Unsupported).with("reason", "install_permission")),
    }
}

#[cfg(not(target_os = "android"))]
pub fn install_apk(_app: &AppHandle, _path: &Path) -> AppResult<()> {
    Err(no_android())
}

/// The name Android gives to a `content://` (`DISPLAY_NAME`): it has the extension, which the URI
/// does not always carry.
#[cfg(target_os = "android")]
pub fn uri_name(app: &AppHandle, uri: &str) -> Option<String> {
    plugin(app).uri_name(uri).ok().flatten()
}

#[cfg(not(target_os = "android"))]
pub fn uri_name(_app: &AppHandle, _uri: &str) -> Option<String> {
    None
}

/// The name of this device according to the system: the one the person gave it on Android and, if
/// there is none, its brand and model; on desktop, the computer name.
#[cfg(target_os = "android")]
pub fn device_name(app: &AppHandle) -> Option<String> {
    plugin(app).device_name().ok().flatten()
}

#[cfg(not(target_os = "android"))]
pub fn device_name(_app: &AppHandle) -> Option<String> {
    without_domain(&gethostname::gethostname().to_string_lossy())
}

/// `pablo-pc.local` → `pablo-pc`; `localhost` says nothing to anyone.
#[cfg(not(target_os = "android"))]
fn without_domain(name: &str) -> Option<String> {
    let short = name.split('.').next().unwrap_or_default().trim();
    (!short.is_empty() && !short.eq_ignore_ascii_case("localhost")).then(|| short.to_string())
}

/// Message notifications with the app closed (WorkManager): with `data` (the data folder, where the
/// identity and `amigos/` are) it schedules them; with `None` it cancels them. On desktop, nothing:
/// with the app closed there is nothing to notify.
#[cfg(target_os = "android")]
pub fn friend_notifications(app: &AppHandle, data: Option<&Path>) -> AppResult<()> {
    plugin(app).friend_checks(data).map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn friend_notifications(_app: &AppHandle, _data: Option<&Path>) -> AppResult<()> {
    Ok(())
}

/// A friends notification with the same look as the ones with the app closed (`FriendNotificationsWorker.kt`):
/// the Tapete icon, and the text also when the notification is expanded. On desktop, `Unsupported`
/// (it goes through the notifications plugin).
#[cfg(target_os = "android")]
pub fn notify_friend(app: &AppHandle, friend: &str, title: &str, body: &str) -> AppResult<()> {
    plugin(app)
        .friend_notification(friend, title, body)
        .map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn notify_friend(_app: &AppHandle, _friend: &str, _title: &str, _body: &str) -> AppResult<()> {
    Err(no_android())
}

/// Asks for permission to show notifications (Android 13+), if it has not been decided yet.
#[cfg(target_os = "android")]
pub fn request_notification_permission(app: &AppHandle) {
    use tauri_plugin_notification::{NotificationExt, PermissionState};
    let n = app.notification();
    if matches!(
        n.permission_state(),
        Ok(PermissionState::Prompt | PermissionState::PromptWithRationale)
    ) {
        if let Err(e) = n.request_permission() {
            tracing::info!("notifications: could not request the permission: {e}");
        }
    }
}

#[cfg(not(target_os = "android"))]
pub fn request_notification_permission(_app: &AppHandle) {}

/// The Android Keystore, so that the identity key cannot be used outside this phone.
#[cfg(target_os = "android")]
struct AndroidVault(AppHandle);

#[cfg(target_os = "android")]
impl crate::net::identity::Vault for AndroidVault {
    fn seal(&self, plaintext: &[u8]) -> AppResult<Vec<u8>> {
        use base64::Engine;
        let b = base64::engine::general_purpose::STANDARD;
        let s = plugin(&self.0)
            .vault_seal(&b.encode(plaintext))
            .map_err(from_plugin)?;
        b.decode(s)
            .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))
    }

    fn open(&self, sealed: &[u8]) -> AppResult<Vec<u8>> {
        use base64::Engine;
        let b = base64::engine::general_purpose::STANDARD;
        let s = plugin(&self.0)
            .vault_open(&b.encode(sealed))
            .map_err(from_plugin)?;
        b.decode(s)
            .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))
    }
}

/// Where to keep secrets on this system: on desktop, in no vault (the file with the user's
/// permissions).
#[cfg(target_os = "android")]
pub fn vault(app: &AppHandle) -> Option<Box<dyn crate::net::identity::Vault>> {
    Some(Box::new(AndroidVault(app.clone())))
}

#[cfg(not(target_os = "android"))]
pub fn vault(_app: &AppHandle) -> Option<Box<dyn crate::net::identity::Vault>> {
    None
}

/// Asks for every file that another app opens with this one (`ACTION_VIEW`, including the one that
/// launched the app) to reach `f` as `content://`.
#[cfg(target_os = "android")]
pub fn on_open(app: &AppHandle, f: impl Fn(String) + Send + Sync + 'static) -> AppResult<()> {
    plugin(app).on_open(f).map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn on_open(_app: &AppHandle, _f: impl Fn(String) + Send + Sync + 'static) -> AppResult<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_os = "android"))]
    #[test]
    fn computer_name_has_no_domain() {
        assert_eq!(
            without_domain("pablo-pc.local").as_deref(),
            Some("pablo-pc")
        );
        assert_eq!(without_domain("Zeus").as_deref(), Some("Zeus"));
        assert_eq!(without_domain("localhost"), None);
        assert_eq!(without_domain(""), None);
    }

    #[test]
    fn ending_a_transfer_keeps_table_screen_on() {
        let mut u = std::collections::BTreeSet::new();
        assert_eq!(count_uses(&mut u, ScreenUse::Table, true), Some(true));
        assert_eq!(count_uses(&mut u, ScreenUse::Transfer, true), None);
        assert_eq!(count_uses(&mut u, ScreenUse::Transfer, false), None);
        assert_eq!(count_uses(&mut u, ScreenUse::Table, false), Some(false));
    }

    #[test]
    fn multicast_is_released_when_unused() {
        let mut u = std::collections::BTreeSet::new();
        assert_eq!(count_uses(&mut u, MulticastUse::Search, true), Some(true));
        assert_eq!(count_uses(&mut u, MulticastUse::Receive, true), None);
        // Closing "Receive" does not take it away from the search.
        assert_eq!(count_uses(&mut u, MulticastUse::Receive, false), None);
        // Releasing it again does not count twice.
        assert_eq!(count_uses(&mut u, MulticastUse::Receive, false), None);
        assert_eq!(count_uses(&mut u, MulticastUse::Search, true), None);
        assert_eq!(count_uses(&mut u, MulticastUse::Search, false), Some(false));
        assert_eq!(count_uses(&mut u, MulticastUse::Search, false), None);
    }
}
