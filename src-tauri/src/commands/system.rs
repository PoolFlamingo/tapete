//! System commands: checking that the bridge with the screen works.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};

/// Which system the app runs on (`app_platform`; the screen, in `lib/platform.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Platform {
    Desktop,
    Android,
    Ios,
}

impl Platform {
    pub const fn current() -> Self {
        if cfg!(target_os = "android") {
            Self::Android
        } else if cfg!(target_os = "ios") {
            Self::Ios
        } else {
            Self::Desktop
        }
    }
}

/// Answers `"pong"`. Used to check the IPC bridge end to end.
#[tauri::command]
pub fn ping() -> String {
    "pong".to_string()
}

/// Always returns an `InvalidInput` error: proof that errors reach
/// the screen with their code and are translated.
#[tauri::command]
pub fn ping_error() -> AppResult<()> {
    Err(AppError::new(ErrorCode::InvalidInput).with("detail", "test"))
}

/// Which system the app runs on (the screen uses it to decide whether it is touched with a
/// finger and what to show: no "Show in folder" on mobile, for example).
#[tauri::command]
pub fn app_platform() -> Platform {
    Platform::current()
}

/// Exits the app (Android's "back" button in the library: there is no "close").
/// The screen saves its things first.
#[tauri::command]
pub fn app_exit(app: tauri::AppHandle) {
    app.exit(0);
}

/// “Support Tapete” (Settings > About): the server's page, in the browser. Never a platform's address: from
/// there it can change without a new version, and nothing about the person or this copy goes out.
#[tauri::command]
pub fn support_open(app: tauri::AppHandle, lang: String) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(support_url(&lang), None::<&str>)
        .map_err(|e| AppError::new(ErrorCode::Io).with("detail", e))
}

/// “Help and suggestions” (Settings > About): sends what the person wrote to the server (`contact.rs`).
#[tauri::command]
pub async fn contact_send(
    state: tauri::State<'_, crate::state::AppState>,
    message: crate::contact::Message,
) -> AppResult<()> {
    crate::contact::send(&state.db, &crate::friends::client::base(), &message).await
}

/// The screen is up, in this language: the device is told to the server (`usage.rs`), and again when
/// the language changes.
#[tauri::command]
pub fn usage_start(app: tauri::AppHandle, language: String) {
    crate::usage::start(app, language);
}

/// Whether this device is counted when it opens the app.
#[tauri::command]
pub fn usage_count(state: tauri::State<'_, crate::state::AppState>) -> AppResult<bool> {
    crate::usage::is_enabled(&state.db)
}

#[tauri::command]
pub fn usage_count_set(
    state: tauri::State<'_, crate::state::AppState>,
    enabled: bool,
) -> AppResult<()> {
    crate::usage::set_enabled(&state, enabled)
}

fn support_url(lang: &str) -> String {
    crate::friends::client::page("/support", lang)
}

/// The screen received the window's close request: it is alive, the watchdog does not close
/// without it (`lifecycle.rs`).
#[tauri::command]
pub fn app_close_seen() {
    crate::lifecycle::close_seen();
}

/// Puts the icon in the system tray with these texts, or removes it with `None` (`tray.rs`): the
/// screen sends it at startup and when the language or the setting changes.
#[tauri::command]
pub async fn tray_set(
    app: tauri::AppHandle,
    texts: Option<crate::tray::TrayTexts>,
) -> AppResult<()> {
    blocking(move || crate::tray::set(&app, texts.as_ref()))
        .await?
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))
}

/// Leaves the app in the tray, without a window. `false` if it cannot (the setting is off or this
/// desktop shows no icons): then it closes.
#[tauri::command]
pub async fn tray_hide(app: tauri::AppHandle) -> AppResult<bool> {
    blocking(move || crate::tray::hide(&app)).await
}

/// Brings the window back from the tray and to the front.
#[tauri::command]
pub fn tray_show(app: tauri::AppHandle) {
    crate::tray::show(&app);
}

/// Whether this system shows tray icons (on mobile, never).
#[tauri::command]
pub async fn tray_available() -> AppResult<bool> {
    blocking(crate::tray::available).await
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))
}

/// Hides or shows the Android system bars (the table's
/// full screen). On desktop it does nothing: the screen uses the window.
#[tauri::command]
pub fn app_fullscreen(app: tauri::AppHandle, enabled: bool) -> AppResult<()> {
    without_bars_is_ok(crate::android::fullscreen(&app, enabled))
}

/// Without Android there are no system bars to hide: `Unsupported` is a
/// "nothing to do", not a failure. Any other error is returned.
fn without_bars_is_ok(r: AppResult<()>) -> AppResult<()> {
    match r {
        Err(e) if e.code == ErrorCode::Unsupported => Ok(()),
        other => other,
    }
}

/// Shares a text (the invitation code or link of a game) with
/// another app on the phone. The Android plugin only shares files, so the
/// text goes in a temporary one in the cache (`invitation.txt`, deleted by the
/// sweep). Outside Android it gives `Unsupported`: the screen only offers it there.
#[tauri::command]
pub async fn app_share_text(app: tauri::AppHandle, text: String) -> AppResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let copy = crate::file_access::temporary(&app, "invitation.txt")?;
        std::fs::write(copy.path(), text.as_bytes())?;
        let path = copy.keep();
        crate::android::share(&app, &path, "text/plain")
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_without_android_is_not_an_error() {
        assert!(without_bars_is_ok(Err(AppError::new(ErrorCode::Unsupported))).is_ok());
        assert!(without_bars_is_ok(Ok(())).is_ok());
        let failure = without_bars_is_ok(Err(AppError::new(ErrorCode::Internal)));
        assert_eq!(failure.map_err(|e| e.code), Err(ErrorCode::Internal));
    }

    /// Every installed version opens this address: the server can never take it away.
    #[test]
    fn support_opens_our_own_page() {
        if std::env::var_os("TAPETE_SERVER").is_none() {
            assert_eq!(support_url("en"), "https://tapete.zodhub.app/support");
            assert_eq!(support_url("es"), "https://tapete.zodhub.app/es/support");
            assert_eq!(support_url("fr"), "https://tapete.zodhub.app/support");
        }
    }
}

/// The app icon with the theme colors (`app_icon.rs`): the screen sends it
/// every time the theme changes (`lib/live-icon.ts`).
#[tauri::command]
pub async fn app_icon(
    app: tauri::AppHandle,
    colors: crate::app_icon::IconColorsHex,
) -> AppResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        crate::app_icon::apply(&app, &app.state::<crate::state::AppState>(), &colors)
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?
}
