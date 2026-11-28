//! The Rust side of the Android plugin: each function calls its
//! `@Command` in `AndroidExtraPlugin.kt`.

use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::plugin::PluginHandle;
use tauri::Runtime;

/// The plugin's Kotlin package.
pub const IDENTIFIER: &str = "com.estigio.proxybuilder.extra";

pub type OpResult<T> = Result<T, tauri::plugin::mobile::PluginInvokeError>;

pub struct AndroidExtra<R: Runtime>(PluginHandle<R>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShareArgs<'to> {
    path: &'to str,
    kind: &'to str,
}

#[derive(Serialize)]
struct ToggleArgs {
    on: bool,
}

#[derive(Serialize)]
struct TextArgs<'to> {
    text: &'to str,
}

#[derive(Serialize)]
struct PathArgs<'to> {
    path: &'to str,
}

#[derive(Serialize)]
struct Uri<'to> {
    uri: &'to str,
}

#[derive(Serialize)]
struct ListenArgs {
    handler: Channel,
}

#[derive(Serialize, Deserialize)]
struct DataArgs {
    data: String,
}

/// The app data folder, or `None` to cancel.
#[derive(Serialize)]
struct FriendChecksArgs<'to> {
    data: Option<&'to str>,
}

#[derive(Serialize)]
struct FriendNoticeArgs<'to> {
    friend: &'to str,
    title: &'to str,
    body: &'to str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TorchReply {
    /// `false`: the camera has no flash.
    torch_on: bool,
}

#[derive(Deserialize)]
struct NameReply {
    name: Option<String>,
}

#[derive(Deserialize)]
struct InstallReply {
    /// `false`: Android does not allow installing from this app (yet); its
    /// setting has been opened.
    launched: bool,
}

#[derive(Deserialize)]
struct OpenedFile {
    uri: Option<String>,
}

impl<R: Runtime> AndroidExtra<R> {
    pub(crate) fn create(h: PluginHandle<R>) -> Self {
        Self(h)
    }

    /// Shares a file (in the app cache) with another app.
    pub fn share(&self, path: &Path, kind: &str) -> OpResult<()> {
        let path = path.to_string_lossy();
        self.0
            .run_mobile_plugin("share", ShareArgs { path: &path, kind })
    }

    /// Shares a text with another app.
    pub fn share_text(&self, text: &str) -> OpResult<()> {
        self.0.run_mobile_plugin("shareText", TextArgs { text })
    }

    /// Seals this data (in base64) with the Android Keystore key.
    pub fn vault_seal(&self, data: &str) -> OpResult<String> {
        let r: DataArgs = self.0.run_mobile_plugin(
            "vaultSeal",
            DataArgs {
                data: data.to_string(),
            },
        )?;
        Ok(r.data)
    }

    /// Opens what `vault_seal` sealed.
    pub fn vault_open(&self, data: &str) -> OpResult<String> {
        let r: DataArgs = self.0.run_mobile_plugin(
            "vaultOpen",
            DataArgs {
                data: data.to_string(),
            },
        )?;
        Ok(r.data)
    }

    pub fn keep_screen_on(&self, on: bool) -> OpResult<()> {
        self.0.run_mobile_plugin("keepScreenOn", ToggleArgs { on })
    }

    pub fn fullscreen(&self, on: bool) -> OpResult<()> {
        self.0.run_mobile_plugin("fullscreen", ToggleArgs { on })
    }

    pub fn multicast(&self, on: bool) -> OpResult<()> {
        self.0.run_mobile_plugin("multicast", ToggleArgs { on })
    }

    /// Opens the installer with this APK. `Ok(false)`: the "install
    /// unknown apps" permission is missing and the setting has been opened.
    pub fn install_apk(&self, path: &Path) -> OpResult<bool> {
        let path = path.to_string_lossy();
        let r: InstallReply = self
            .0
            .run_mobile_plugin("installApk", PathArgs { path: &path })?;
        Ok(r.launched)
    }

    /// The name Android gives a `content://` (`DISPLAY_NAME`).
    pub fn uri_name(&self, uri: &str) -> OpResult<Option<String>> {
        let r: NameReply = self.0.run_mobile_plugin("uriName", Uri { uri })?;
        Ok(r.name.filter(|n| !n.is_empty()))
    }

    /// The device name: the one the person gave it, or its brand and model.
    pub fn device_name(&self) -> OpResult<Option<String>> {
        let r: NameReply = self.0.run_mobile_plugin("deviceName", ())?;
        Ok(r.name.filter(|n| !n.is_empty()))
    }

    /// Schedules (with the app data folder) or cancels (`None`) the check for
    /// messages with the app closed (`FriendNotificationsWorker.kt`, WorkManager every ~15 min).
    pub fn friend_checks(&self, data: Option<&Path>) -> OpResult<()> {
        let data = data.map(|d| d.to_string_lossy());
        self.0.run_mobile_plugin(
            "friendChecks",
            FriendChecksArgs {
                data: data.as_deref(),
            },
        )
    }

    /// A friends notification (Tapete icon, full text; one per friend).
    pub fn friend_notification(&self, friend: &str, title: &str, body: &str) -> OpResult<()> {
        self.0.run_mobile_plugin(
            "friendNotification",
            FriendNoticeArgs {
                friend,
                title,
                body,
            },
        )
    }

    /// Opens the camera behind the web view (which becomes transparent) and
    /// starts sending frames to Rust through JNI (`NativeBridge.deliverFrame`). It asks
    /// for the permission if needed: without it, it fails with «no-permission».
    pub fn scanner_open(&self) -> OpResult<()> {
        self.0.run_mobile_plugin("scannerOpen", ())
    }

    /// Closes the camera and gives the web view its background back.
    pub fn scanner_close(&self) -> OpResult<()> {
        self.0.run_mobile_plugin("scannerClose", ())
    }

    /// Turns the torch on or off; `false` if it could not (no flash).
    pub fn scanner_torch(&self, on: bool) -> OpResult<bool> {
        let r: TorchReply = self
            .0
            .run_mobile_plugin("scannerTorch", ToggleArgs { on })?;
        Ok(r.torch_on)
    }

    /// Reports each file another app opens with this one (`ACTION_VIEW`),
    /// including the one that started the app.
    pub fn on_open(&self, f: impl Fn(String) + Send + Sync + 'static) -> OpResult<()> {
        let handler = Channel::new(move |body| {
            if let InvokeResponseBody::Json(json) = body {
                if let Ok(OpenedFile { uri: Some(u) }) = serde_json::from_str(&json) {
                    f(u);
                }
            }
            Ok(())
        });
        self.0
            .run_mobile_plugin("listenOpened", ListenArgs { handler })
    }
}
