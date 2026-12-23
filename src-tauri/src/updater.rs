//! **In-app updates.**
//!
//! Three steps, each one a command (`commands/updater.rs`): search (reads the `latest.json` of the
//! latest published GitHub release; drafts do not count), download (the package of the installer it
//! was installed with (`.deb`, AppImage, NSIS, MSI or `.app`) with its minisign signature checked)
//! and install and restart. The frontend decides when: by itself at startup or from Settings.
//!
//! 🛑 The public key goes in `tauri.conf.json` (`plugins.updater.pubkey`) and the private one only
//! in Pablo's `~/.tauri/proxy-builder.key` and in the GitHub secret `TAURI_SIGNING_PRIVATE_KEY`. If
//! it is lost, the already installed versions will not accept any new update.
//!
//! With `requireSignedVersion` the signature carries the version inside (`tauri build` puts it), so
//! nobody can announce a new version with an old package.
//!
//! **Android** (`release` only): the updater plugin searches and downloads (with the signature
//! checked) if it is given the target `android-<architecture>` (`android-aarch64` in `latest.json`;
//! `scripts/release.mjs` adds it), but it does not install. The APK is left in
//! `app_cache_dir/actualizacion/`, its signature is checked again and it is handed to the Android
//! installer (`crate::android::install_apk`): there is no restart, the system asks for confirmation
//! and relaunches the app itself. Android already requires the same signing key and a higher
//! `versionCode`: the minisign signature is a second barrier.
//!
//! To test it on an emulator (which is `x86_64`): the Cargo feature `actualizar-local` reads the
//! URL of a local `latest.json` from `TAPETE_ACTUALIZAR_URL` (at run time, or the one there was at
//! compile time). 🛑 CI never enables it (a test watches it).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tauri::utils::config::BundleType;
use tauri::AppHandle;
use tauri_plugin_updater::{Update, UpdaterExt};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};

/// A new version that was found.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateInfo {
    pub version: String,
    /// The version that is running.
    pub current: String,
    /// The release notes (Markdown, in English).
    pub notes: Option<String>,
    /// When it was published (RFC 3339), if the release says so.
    pub date: Option<String>,
    /// When installing it the system will ask for the password (`.deb` and `.rpm`, through
    /// `pkexec`).
    pub needs_permission: bool,
}

/// What can be done on this device.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateStatus {
    /// `false` in development (`pnpm tauri dev`) or if the binary does not come from an installer:
    /// there is no package to replace it with.
    pub supported: bool,
    pub current: String,
    /// Android: the system installer installs it, which asks for confirmation and relaunches the
    /// app; there is no "restart" (the frontend changes its texts).
    pub system_installs: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateProgressEvent {
    #[ts(type = "number")]
    pub done: u64,
    /// 0 if the server does not say how big it is.
    #[ts(type = "number")]
    pub total: u64,
}

/// The update found and, once it has been downloaded, its package.
#[derive(Default)]
pub struct AppUpdater {
    pending: Mutex<Option<PendingUpdate>>,
}

struct PendingUpdate {
    update: Update,
    downloaded: Option<DownloadedPackage>,
}

/// The package downloaded and with its signature checked.
enum DownloadedPackage {
    /// Desktop: in memory until it is installed.
    Memory(Vec<u8>),
    /// Android: the APK already written to the cache (it weighs tens of MB and the system installer
    /// reads it from a file).
    Apk(PathBuf),
}

impl AppUpdater {
    fn save(&self, p: Option<PendingUpdate>) {
        if let Ok(mut g) = self.pending.lock() {
            *g = p;
        }
    }

    /// The update found, if it is that version (in case another search was made in between).
    fn update(&self, version: &str) -> AppResult<Update> {
        self.pending
            .lock()
            .ok()
            .and_then(|g| {
                g.as_ref()
                    .filter(|p| p.update.version == version)
                    .map(|p| p.update.clone())
            })
            .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("detail", version))
    }
}

/// Where the installers of all versions are.
pub const RELEASES_PAGE: &str = "https://github.com/PoolFlamingo/tapete/releases/latest";

pub fn current_state(app: &AppHandle) -> UpdateStatus {
    UpdateStatus {
        supported: supported(),
        current: app.package_info().version.to_string(),
        system_installs: is_android(),
    }
}

fn supported() -> bool {
    // Android has no `bundle_type`: the APK is its only package.
    !cfg!(debug_assertions) && (tauri::utils::platform::bundle_type().is_some() || is_android())
}

fn is_android() -> bool {
    cfg!(target_os = "android")
}

/// The key of this device in the `platforms` of the Android `latest.json`.
fn android_target(arch: &str) -> String {
    format!("android-{arch}")
}

/// Where the downloaded APK is left (inside the cache, which the `FileProvider` of the Android
/// template covers).
fn apk_folder(cache: &Path) -> PathBuf {
    cache.join("actualizacion")
}

fn apk_path(cache: &Path, version: &str) -> PathBuf {
    apk_folder(cache).join(format!("Tapete_{version}.apk"))
}

/// With the `actualizar-local` feature (testing only), the `latest.json` comes from
/// `TAPETE_ACTUALIZAR_URL` instead of GitHub.
#[cfg(feature = "actualizar-local")]
fn with_local_endpoint(
    builder: tauri_plugin_updater::UpdaterBuilder,
) -> AppResult<tauri_plugin_updater::UpdaterBuilder> {
    let Some(url) = std::env::var("TAPETE_ACTUALIZAR_URL")
        .ok()
        .or_else(|| option_env!("TAPETE_ACTUALIZAR_URL").map(str::to_string))
    else {
        return Ok(builder);
    };
    let url: tauri::Url = url
        .parse()
        .map_err(|e| AppError::new(ErrorCode::InvalidInput).with("detail", e))?;
    tracing::warn!(%url, "updates from a local URL (TAPETE_ACTUALIZAR_URL)");
    builder.endpoints(vec![url]).map_err(error)
}

#[cfg(not(feature = "actualizar-local"))]
fn with_local_endpoint(
    builder: tauri_plugin_updater::UpdaterBuilder,
) -> AppResult<tauri_plugin_updater::UpdaterBuilder> {
    Ok(builder)
}

/// Looks for a newer version. `None` if it is already the latest.
pub async fn search(
    app: &AppHandle,
    app_state: &AppUpdater,
    cache: &Path,
) -> AppResult<Option<UpdateInfo>> {
    if !supported() {
        return Err(AppError::new(ErrorCode::Unsupported).with("detail", "updater"));
    }
    let app2 = app.clone();
    let mut builder = app
        .updater_builder()
        .configure_client(crate::tls::reqwest)
        // On Windows the installer closes the app without going through the exit events: the size
        // and position of the window are saved beforehand.
        .on_before_exit(move || save_window(&app2));
    if is_android() {
        builder = builder.target(android_target(std::env::consts::ARCH));
    }
    let updater = with_local_endpoint(builder)?.build().map_err(error)?;
    let found = match updater.check().await {
        // The macOS package can arrive some time after publishing the version
        // (`release-macos.yml`): until then, for this system there is nothing new.
        Err(e) if not_for_this_system(&e) => {
            tracing::info!(error = %e, "the new version has no package for this system yet");
            None
        }
        other => other.map_err(error)?,
    };
    let Some(update) = found else {
        app_state.save(None);
        // Up to date: if there was an APK downloaded before (already installed), it is no longer
        // needed.
        if is_android() {
            let _ = std::fs::remove_dir_all(apk_folder(cache));
        }
        return Ok(None);
    };
    tracing::info!(version = %update.version, "there is a new version");
    let info = UpdateInfo {
        version: update.version.clone(),
        current: update.current_version.clone(),
        notes: update.body.clone().filter(|n| !n.trim().is_empty()),
        date: update
            .raw_json
            .get("pub_date")
            .and_then(|f| f.as_str())
            .map(str::to_string),
        needs_permission: matches!(
            tauri::utils::platform::bundle_type(),
            Some(BundleType::Deb | BundleType::Rpm)
        ),
    };
    app_state.save(Some(PendingUpdate {
        update,
        downloaded: None,
    }));
    Ok(Some(info))
}

/// Downloads the package of the version found and checks its signature. Reports progress with
/// `on_progress(done, total)`.
pub async fn download(
    app_state: &AppUpdater,
    cache: &Path,
    version: &str,
    mut on_progress: impl FnMut(u64, u64),
) -> AppResult<()> {
    let update = app_state.update(version)?;
    let mut done = 0u64;
    let downloaded = update
        .download(
            |chunk, total| {
                done += chunk as u64;
                on_progress(done, total.unwrap_or(0));
            },
            || {},
        )
        .await
        .map_err(error)?;
    // `download` already checks the signature; `install` will do it again.
    let downloaded = if is_android() {
        let path = apk_path(cache, version);
        let destination = path.clone();
        tauri::async_runtime::spawn_blocking(move || -> std::io::Result<()> {
            if let Some(folder) = destination.parent() {
                // Only one APK fits: the earlier ones are not needed.
                let _ = std::fs::remove_dir_all(folder);
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(&destination, downloaded)
        })
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))??;
        DownloadedPackage::Apk(path)
    } else {
        DownloadedPackage::Memory(downloaded)
    };
    app_state.save(Some(PendingUpdate {
        update,
        downloaded: Some(downloaded),
    }));
    Ok(())
}

/// Installs the downloaded version and restarts the app. On Windows the installer closes the app
/// itself and opens it when done.
pub async fn install(app: &AppHandle, app_state: &AppUpdater, version: &str) -> AppResult<()> {
    if is_android() {
        return install_android(app, app_state, version).await;
    }
    let (update, downloaded) = {
        let mut g = app_state
            .pending
            .lock()
            .map_err(|_| AppError::new(ErrorCode::Internal))?;
        match g.as_mut() {
            Some(p)
                if p.update.version == version
                    && matches!(p.downloaded, Some(DownloadedPackage::Memory(_))) =>
            {
                let Some(DownloadedPackage::Memory(bytes)) = p.downloaded.take() else {
                    return Err(AppError::new(ErrorCode::Internal));
                };
                (p.update.clone(), bytes)
            }
            _ => return Err(AppError::new(ErrorCode::NotFound).with("detail", version)),
        }
    };
    tracing::info!(version, "installing the new version");
    // With `.deb` or `.rpm` it waits for the `pkexec` password: off the command thread.
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let r = update.install(&downloaded);
        (update, downloaded, r)
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    let (update, downloaded, r) = outcome;
    if let Err(e) = r {
        // It can be tried again (e.g. if the password was cancelled).
        app_state.save(Some(PendingUpdate {
            update,
            downloaded: Some(DownloadedPackage::Memory(downloaded)),
        }));
        return Err(error(e));
    }
    // It goes through the exit events: window-state saves the window.
    app.request_restart();
    Ok(())
}

/// Android: checks the signature of the already downloaded APK again and hands it to the system
/// installer. Without restarting: the system asks for confirmation, replaces the app and relaunches
/// it. The package stays in case it is cancelled and retried; if Android does not allow installing
/// from the app, `install_apk` opens its "install unknown apps" setting and returns `Unsupported`
/// with `reason: install_permission`.
async fn install_android(app: &AppHandle, app_state: &AppUpdater, version: &str) -> AppResult<()> {
    let (update, path) = {
        let g = app_state
            .pending
            .lock()
            .map_err(|_| AppError::new(ErrorCode::Internal))?;
        match g.as_ref() {
            Some(PendingUpdate {
                update,
                downloaded: Some(DownloadedPackage::Apk(path)),
            }) if update.version == version => (update.clone(), path.clone()),
            _ => return Err(AppError::new(ErrorCode::NotFound).with("detail", version)),
        }
    };
    tracing::info!(version, "opening the Android installer");
    let path2 = path.clone();
    tauri::async_runtime::spawn_blocking(move || -> AppResult<()> {
        let bytes = std::fs::read(&path2)?;
        update.verify(&bytes).map_err(error)
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))??;
    crate::android::install_apk(app, &path)
}

#[cfg(desktop)]
fn save_window(app: &AppHandle) {
    use tauri_plugin_window_state::AppHandleExt;
    let _ = app.save_window_state(crate::lifecycle::window_state_flags());
}

/// On mobile there is no window state to save.
#[cfg(mobile)]
fn save_window(_app: &AppHandle) {}

/// There is a newer version, but its `latest.json` has no entry for this system.
fn not_for_this_system(e: &tauri_plugin_updater::Error) -> bool {
    use tauri_plugin_updater::Error as E;
    matches!(e, E::TargetNotFound(_) | E::TargetsNotFound(_))
}

fn error(e: tauri_plugin_updater::Error) -> AppError {
    use tauri_plugin_updater::Error as E;
    tracing::warn!(error = %e, "update");
    let code = match &e {
        E::Reqwest(_) | E::Network(_) => ErrorCode::Network,
        // Without a `latest.json` in the latest release or without a package for this installer.
        E::ReleaseNotFound | E::TargetNotFound(_) | E::TargetsNotFound(_) => ErrorCode::NotFound,
        E::AuthenticationFailed => ErrorCode::Cancelled,
        E::Io(_) => ErrorCode::Io,
        _ => ErrorCode::Internal,
    };
    AppError::new(code).with("detail", e)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use base64::Engine;

    use super::{android_target, apk_folder, apk_path, not_for_this_system};

    /// The targets of the Android `latest.json` that `scripts/release.mjs` writes.
    #[test]
    fn android_target_includes_architecture() {
        assert_eq!(android_target("aarch64"), "android-aarch64");
        assert_eq!(android_target("x86_64"), "android-x86_64");
    }

    /// A version published before its macOS package is ready is not an error on a Mac; a missing
    /// `latest.json` still is.
    #[test]
    fn a_version_without_this_system_is_not_an_error() {
        use tauri_plugin_updater::Error as E;
        assert!(not_for_this_system(&E::TargetNotFound(
            "darwin-aarch64".into()
        )));
        assert!(not_for_this_system(&E::TargetsNotFound(vec![
            "darwin-aarch64-app".into()
        ])));
        assert!(!not_for_this_system(&E::ReleaseNotFound));
    }

    #[test]
    fn downloaded_apk_goes_to_a_cache_folder() {
        let cache = Path::new("/cache");
        assert_eq!(apk_folder(cache), Path::new("/cache/actualizacion"));
        assert_eq!(
            apk_path(cache, "3.2.4"),
            Path::new("/cache/actualizacion/Tapete_3.2.4.apk")
        );
    }

    /// 🛑 `actualizar-local` (the local test URL) cannot be in the default features, nor in CI, nor
    /// in the release workflow.
    #[test]
    fn test_feature_is_never_on_by_default() {
        let cargo = include_str!("../Cargo.toml");
        assert!(
            !cargo.contains("default = ["),
            "no default feature: `actualizar-local` cannot get in"
        );
        for file in [
            include_str!("../../.github/workflows/ci.yml"),
            include_str!("../../.github/workflows/release.yml"),
            include_str!("../../.github/workflows/release-macos.yml"),
            include_str!("../../package.json"),
        ] {
            assert!(!file.contains("actualizar-local"));
        }
        let conf = include_str!("../tauri.conf.json");
        assert!(!conf.contains("actualizar-local"));
    }

    /// What cannot be broken without leaving everybody without updates.
    #[test]
    fn updater_configuration_is_valid() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["bundle"]["createUpdaterArtifacts"], true);
        let u = &conf["plugins"]["updater"];
        assert_eq!(u["requireSignedVersion"], true);
        let endpoints: Vec<&str> = u["endpoints"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(
            endpoints,
            ["https://github.com/PoolFlamingo/tapete/releases/latest/download/latest.json",]
        );
        let key = base64::engine::general_purpose::STANDARD
            .decode(u["pubkey"].as_str().unwrap())
            .unwrap();
        let key = String::from_utf8(key).unwrap();
        assert!(key.starts_with("untrusted comment: minisign public key: D7AD5B146D43F545\n"));
    }
}
