//! **Actualizaciones dentro de la app.**
//!
//! Tres pasos, cada uno un comando (`commands/actualizar.rs`): buscar (lee el
//! `latest.json` del último release publicado de GitHub; los borradores no
//! cuentan), bajar (el paquete del instalador con el que se instaló —`.deb`,
//! AppImage, NSIS, MSI o `.app`— con su firma minisign comprobada) e instalar
//! y reiniciar. La pantalla decide cuándo: sola al arrancar o desde Ajustes.
//!
//! 🛑 La clave pública va en `tauri.conf.json` (`plugins.updater.pubkey`) y la
//! privada solo en `~/.tauri/proxy-builder.key` de Pablo y en el secreto
//! `TAURI_SIGNING_PRIVATE_KEY` de GitHub. Si se pierde, las versiones ya
//! instaladas no aceptarán ninguna actualización nueva.
//!
//! Con `requireSignedVersion` la firma lleva dentro la versión (`tauri build`
//! la pone), así nadie puede anunciar una versión nueva con un paquete viejo.
//!
//! **Android** (`release` solamente): el plugin del actualizador busca y baja
//! (con la firma comprobada) si se le da el objetivo `android-<arquitectura>`
//! (`android-aarch64` en el `latest.json`; lo añade `scripts/release.mjs`), pero
//! no instala. El APK se deja en `app_cache_dir/actualizacion/`, se vuelve a
//! comprobar su firma y se entrega al instalador de Android
//! (`crate::android::instalar_apk`): no hay reinicio, el sistema pide confirmar
//! y relanza la app él. Android ya exige la misma clave de firma y un
//! `versionCode` mayor: la firma de minisign es una segunda barrera.
//!
//! Para probarlo en un emulador (que es `x86_64`): la feature de Cargo
//! `actualizar-local` lee la URL de un `latest.json` local de `PB_ACTUALIZAR_URL`
//! (en tiempo de ejecución, o la que había al compilar). 🛑 El CI no la activa
//! nunca (un test lo vigila).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tauri::utils::config::BundleType;
use tauri::AppHandle;
use tauri_plugin_updater::{Update, UpdaterExt};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};

/// Una versión nueva encontrada.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateInfo {
    pub version: String,
    /// La versión que está en marcha.
    #[serde(rename = "actual")]
    pub current: String,
    /// Las notas del release (Markdown, en inglés).
    #[serde(rename = "notas")]
    pub notes: Option<String>,
    /// Cuándo se publicó (RFC 3339), si el release lo dice.
    #[serde(rename = "fecha")]
    pub date: Option<String>,
    /// Al instalarla el sistema pedirá la contraseña (`.deb` y `.rpm`, por
    /// `pkexec`).
    #[serde(rename = "pidePermiso")]
    pub needs_permission: bool,
}

/// Lo que se puede hacer en este equipo.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateStatus {
    /// `false` en desarrollo (`pnpm tauri dev`) o si el binario no viene de
    /// un instalador: no hay paquete con el que reemplazarlo.
    #[serde(rename = "soportada")]
    pub supported: bool,
    #[serde(rename = "actual")]
    pub current: String,
    /// Android: la instala el instalador del sistema, que pide confirmar y
    /// relanza la app; no hay «reiniciar» (la pantalla cambia sus textos).
    #[serde(rename = "instalaElSistema")]
    pub system_installs: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateProgressEvent {
    #[ts(type = "number")]
    #[serde(rename = "hecho")]
    pub done: u64,
    /// 0 si el servidor no dice cuánto ocupa.
    #[ts(type = "number")]
    pub total: u64,
}

/// La actualización encontrada y, cuando se ha bajado, su paquete.
#[derive(Default)]
pub struct AppUpdater {
    pending: Mutex<Option<PendingUpdate>>,
}

struct PendingUpdate {
    update: Update,
    downloaded: Option<DownloadedPackage>,
}

/// El paquete bajado y con la firma comprobada.
enum DownloadedPackage {
    /// Escritorio: en memoria hasta instalarlo.
    Memory(Vec<u8>),
    /// Android: el APK ya escrito en la caché (pesa decenas de MB y el
    /// instalador del sistema lo lee de un fichero).
    Apk(PathBuf),
}

impl AppUpdater {
    fn save(&self, p: Option<PendingUpdate>) {
        if let Ok(mut g) = self.pending.lock() {
            *g = p;
        }
    }

    /// La actualización encontrada, si es esa versión (por si se buscó otra
    /// vez entre medias).
    fn update(&self, version: &str) -> AppResult<Update> {
        self.pending
            .lock()
            .ok()
            .and_then(|g| {
                g.as_ref()
                    .filter(|p| p.update.version == version)
                    .map(|p| p.update.clone())
            })
            .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("detalle", version))
    }
}

/// Dónde están los instaladores de todas las versiones. Se queda con el nombre
/// viejo del repo: al renombrarlo, GitHub redirige esta URL (se comprueba con
/// `curl -I` en el paso del renombrado), y vale para cualquier versión.
pub const RELEASES_PAGE: &str = "https://github.com/PoolFlamingo/proxy-builder/releases/latest";

pub fn current_state(app: &AppHandle) -> UpdateStatus {
    UpdateStatus {
        supported: supported(),
        current: app.package_info().version.to_string(),
        system_installs: is_android(),
    }
}

fn supported() -> bool {
    // Android no tiene `bundle_type`: el APK es su único paquete.
    !cfg!(debug_assertions) && (tauri::utils::platform::bundle_type().is_some() || is_android())
}

fn is_android() -> bool {
    cfg!(target_os = "android")
}

/// La clave de este equipo en las `platforms` del `latest.json` de Android.
fn android_target(arch: &str) -> String {
    format!("android-{arch}")
}

/// Dónde se deja el APK bajado (dentro de la caché, que cubre el
/// `FileProvider` de la plantilla de Android).
fn apk_folder(cache: &Path) -> PathBuf {
    cache.join("actualizacion")
}

fn apk_path(cache: &Path, version: &str) -> PathBuf {
    apk_folder(cache).join(format!("Tapete_{version}.apk"))
}

/// Con la feature `actualizar-local` (solo pruebas), el `latest.json` sale de
/// `PB_ACTUALIZAR_URL` en vez de GitHub.
#[cfg(feature = "actualizar-local")]
fn with_local_endpoint(
    builder: tauri_plugin_updater::UpdaterBuilder,
) -> AppResult<tauri_plugin_updater::UpdaterBuilder> {
    let Some(url) = std::env::var("PB_ACTUALIZAR_URL")
        .ok()
        .or_else(|| option_env!("PB_ACTUALIZAR_URL").map(str::to_string))
    else {
        return Ok(builder);
    };
    let url: tauri::Url = url
        .parse()
        .map_err(|e| AppError::new(ErrorCode::InvalidInput).with("detalle", e))?;
    tracing::warn!(%url, "actualizaciones desde una URL local (PB_ACTUALIZAR_URL)");
    builder.endpoints(vec![url]).map_err(error)
}

#[cfg(not(feature = "actualizar-local"))]
fn with_local_endpoint(
    builder: tauri_plugin_updater::UpdaterBuilder,
) -> AppResult<tauri_plugin_updater::UpdaterBuilder> {
    Ok(builder)
}

/// Busca una versión más nueva. `None` si ya es la última.
pub async fn search(
    app: &AppHandle,
    app_state: &AppUpdater,
    cache: &Path,
) -> AppResult<Option<UpdateInfo>> {
    if !supported() {
        return Err(AppError::new(ErrorCode::Unsupported).with("detalle", "updater"));
    }
    let app2 = app.clone();
    let mut builder = app
        .updater_builder()
        .configure_client(crate::tls::reqwest)
        // En Windows el instalador cierra la app sin pasar por los eventos de
        // salida: se guarda antes el tamaño y la posición de la ventana.
        .on_before_exit(move || save_window(&app2));
    if is_android() {
        builder = builder.target(android_target(std::env::consts::ARCH));
    }
    let updater = with_local_endpoint(builder)?.build().map_err(error)?;
    let Some(update) = updater.check().await.map_err(error)? else {
        app_state.save(None);
        // Al día: si había un APK bajado de antes (ya instalado), sobra.
        if is_android() {
            let _ = std::fs::remove_dir_all(apk_folder(cache));
        }
        return Ok(None);
    };
    tracing::info!(version = %update.version, "hay una versión nueva");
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

/// Baja el paquete de la versión encontrada y comprueba su firma. Avisa del
/// avance con `al_avanzar(hecho, total)`.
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
    // `download` ya comprueba la firma; `install` lo hará otra vez.
    let downloaded = if is_android() {
        let path = apk_path(cache, version);
        let destination = path.clone();
        tauri::async_runtime::spawn_blocking(move || -> std::io::Result<()> {
            if let Some(folder) = destination.parent() {
                // Solo cabe un APK: los de antes sobran.
                let _ = std::fs::remove_dir_all(folder);
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(&destination, downloaded)
        })
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))??;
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

/// Instala la versión bajada y reinicia la app. En Windows el instalador
/// cierra la app él mismo y la abre al terminar.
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
            _ => return Err(AppError::new(ErrorCode::NotFound).with("detalle", version)),
        }
    };
    tracing::info!(version, "instalando la versión nueva");
    // Con `.deb` o `.rpm` espera a la contraseña de `pkexec`: fuera del hilo
    // de los comandos.
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let r = update.install(&downloaded);
        (update, downloaded, r)
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    let (update, downloaded, r) = outcome;
    if let Err(e) = r {
        // Se puede volver a intentar (p. ej. si se canceló la contraseña).
        app_state.save(Some(PendingUpdate {
            update,
            downloaded: Some(DownloadedPackage::Memory(downloaded)),
        }));
        return Err(error(e));
    }
    // Pasa por los eventos de salida: el window-state guarda la ventana.
    app.request_restart();
    Ok(())
}

/// Android: vuelve a comprobar la firma del APK ya bajado y se lo da al
/// instalador del sistema. Sin reiniciar: el sistema pide confirmar, sustituye
/// la app y la relanza. El paquete se queda por si se cancela y se reintenta; si
/// Android no deja instalar desde la app, `instalar_apk` abre su ajuste de
/// «instalar apps desconocidas» y devuelve `Unsupported` con
/// `motivo: instalar_permiso`.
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
            _ => return Err(AppError::new(ErrorCode::NotFound).with("detalle", version)),
        }
    };
    tracing::info!(version, "abriendo el instalador de Android");
    let path2 = path.clone();
    tauri::async_runtime::spawn_blocking(move || -> AppResult<()> {
        let bytes = std::fs::read(&path2)?;
        update.verify(&bytes).map_err(error)
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))??;
    crate::android::install_apk(app, &path)
}

#[cfg(desktop)]
fn save_window(app: &AppHandle) {
    use tauri_plugin_window_state::{AppHandleExt, StateFlags};
    let _ = app.save_window_state(StateFlags::all() & !StateFlags::VISIBLE);
}

/// En móvil no hay estado de ventana que guardar.
#[cfg(mobile)]
fn save_window(_app: &AppHandle) {}

fn error(e: tauri_plugin_updater::Error) -> AppError {
    use tauri_plugin_updater::Error as E;
    tracing::warn!(error = %e, "actualización");
    let code = match &e {
        E::Reqwest(_) | E::Network(_) => ErrorCode::Network,
        // Sin `latest.json` en el último release o sin paquete para este
        // instalador.
        E::ReleaseNotFound | E::TargetNotFound(_) | E::TargetsNotFound(_) => ErrorCode::NotFound,
        E::AuthenticationFailed => ErrorCode::Cancelled,
        E::Io(_) => ErrorCode::Io,
        _ => ErrorCode::Internal,
    };
    AppError::new(code).with("detalle", e)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use base64::Engine;

    use super::{android_target, apk_folder, apk_path};

    /// Los objetivos del `latest.json` de Android que escribe `scripts/release.mjs`.
    #[test]
    fn android_target_includes_architecture() {
        assert_eq!(android_target("aarch64"), "android-aarch64");
        assert_eq!(android_target("x86_64"), "android-x86_64");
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

    /// 🛑 `actualizar-local` (la URL local de pruebas) no puede estar en las
    /// features por defecto ni en el CI ni en el workflow de la release.
    #[test]
    fn test_feature_is_never_on_by_default() {
        let cargo = include_str!("../Cargo.toml");
        assert!(
            !cargo.contains("default = ["),
            "ninguna feature por defecto: `actualizar-local` no puede entrar"
        );
        for file in [
            include_str!("../../.github/workflows/ci.yml"),
            include_str!("../../.github/workflows/release.yml"),
            include_str!("../../package.json"),
        ] {
            assert!(!file.contains("actualizar-local"));
        }
        let conf = include_str!("../tauri.conf.json");
        assert!(!conf.contains("actualizar-local"));
    }

    /// Lo que no se puede romper sin dejar a todos sin actualizaciones.
    #[test]
    fn updater_configuration_is_valid() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["bundle"]["createUpdaterArtifacts"], true);
        let u = &conf["plugins"]["updater"];
        assert_eq!(u["requireSignedVersion"], true);
        // Primero el repo con el nombre nuevo y después el viejo: hasta que se
        // renombre, el nuevo da 404 y el plugin pasa al siguiente; después, el
        // viejo redirige. Así las copias de la 3.6.0 llegan a la 4.x pase lo
        // que pase con el repo.
        let endpoints: Vec<&str> = u["endpoints"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(
            endpoints,
            [
                "https://github.com/PoolFlamingo/tapete/releases/latest/download/latest.json",
                "https://github.com/PoolFlamingo/proxy-builder/releases/latest/download/latest.json",
            ]
        );
        let key = base64::engine::general_purpose::STANDARD
            .decode(u["pubkey"].as_str().unwrap())
            .unwrap();
        let key = String::from_utf8(key).unwrap();
        assert!(key.starts_with("untrusted comment: minisign public key: D7AD5B146D43F545\n"));
    }
}
