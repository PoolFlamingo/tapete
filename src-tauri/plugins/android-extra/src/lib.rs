//! **Our own Android plugin** (the project's first Kotlin): what Tauri
//! and its official plugins do not do. 🛑 Only Rust calls it (the app wraps it
//! in `src/android.rs`): the screen still talks only through `ipc.ts`,
//! so it declares no commands or web view permissions.
//!
//! - `share`: `ACTION_SEND` with the template's `FileProvider`.
//! - `keep_screen_on`, `fullscreen`, `multicast`.
//! - `install_apk`: Android's installer, with the "install unknown
//!   apps" permission.
//! - `uri_name`: the name Android gives a `content://`.
//! - `device_name`: the device name, to introduce itself to other devices.
//! - `share_text`: `ACTION_SEND` of a text.
//! - `vault_seal`, `vault_open`: AES-GCM with an Android Keystore key.
//! - `scanner_open`, `scanner_close`, `scanner_torch`: the camera of "Identify by
//!   photo" (CameraX behind the transparent web view; the frames go to Rust through JNI,
//!   `NativeBridge.deliverFrame`, implemented by the app's `recognize::live`).
//! - Opening a file from another app (`ACTION_VIEW`): the URI arrives here.
//! - `friend_checks`: schedules or cancels the WorkManager `Worker` (`FriendNotificationsWorker.kt`) that
//!   notifies of messages with the app closed; it calls the app's `friends::background` through JNI.
//!
//! On desktop and iOS the plugin registers without doing anything.

use tauri::plugin::{Builder, TauriPlugin};
use tauri::Runtime;

#[cfg(target_os = "android")]
mod mobile;
#[cfg(target_os = "android")]
pub use mobile::AndroidExtra;

/// Registers the plugin. On Android it loads the Kotlin and leaves `AndroidExtra` in the
/// app state.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    #[allow(unused_mut)]
    let mut constructor = Builder::<R>::new("android-extra");
    #[cfg(target_os = "android")]
    {
        constructor = constructor.setup(|app, api| {
            use tauri::Manager;
            let handle = api.register_android_plugin(mobile::IDENTIFIER, "AndroidExtraPlugin")?;
            app.manage(AndroidExtra::create(handle));
            Ok(())
        });
    }
    constructor.build()
}
