//! **Lo que solo hace Android**, por el plugin propio (`plugins/android-extra`,
//! en Kotlin). Se llama desde Rust: la pantalla sigue hablando solo por
//! `ipc.ts`. En escritorio ninguna hace nada (devuelven `Unsupported` las que
//! no tienen sentido sin ella, y `Ok` las que solo retocan la ventana).

use std::path::Path;

use tauri::AppHandle;

use crate::error::{AppError, AppResult, ErrorCode};

#[cfg(not(target_os = "android"))]
fn no_android() -> AppError {
    AppError::new(ErrorCode::Unsupported).with("detalle", "android")
}

/// Un fallo del Kotlin, como error de la app (el texto va al registro).
#[cfg(target_os = "android")]
fn from_plugin(e: tauri::plugin::mobile::PluginInvokeError) -> AppError {
    tracing::warn!("plugin de Android: {e}");
    AppError::new(ErrorCode::Internal).with("detalle", format!("android: {e}"))
}

#[cfg(target_os = "android")]
fn plugin(
    app: &AppHandle,
) -> tauri::State<'_, tauri_plugin_android_extra::AndroidExtra<tauri::Wry>> {
    use tauri::Manager;
    app.state()
}

/// Comparte un fichero (ya escrito en la caché) con otra app: `ACTION_SEND`.
#[cfg(target_os = "android")]
pub fn share(app: &AppHandle, path: &Path, kind: &str) -> AppResult<()> {
    plugin(app).share(path, kind).map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn share(_app: &AppHandle, _path: &Path, _kind: &str) -> AppResult<()> {
    Err(no_android())
}

/// Un fallo al abrir la cámara: sin permiso o sin cámara, con su `motivo`
/// (`lib/errores.ts`); lo demás, como cualquier fallo del plugin.
#[cfg(target_os = "android")]
fn from_camera(e: tauri::plugin::mobile::PluginInvokeError) -> AppError {
    let text = e.to_string();
    if text.contains("sin-permiso") {
        AppError::new(ErrorCode::Unsupported).with("motivo", "permiso_camara")
    } else if text.contains("sin-camara") {
        AppError::new(ErrorCode::Unsupported).with("motivo", "camara")
    } else {
        from_plugin(e)
    }
}

/// Abre la cámara de «Identificar por foto» detrás de la vista web (pide el
/// permiso si hace falta). Bloquea hasta que la persona contesta: desde un
/// hilo aparte.
#[cfg(target_os = "android")]
pub fn scanner_open(app: &AppHandle) -> AppResult<()> {
    plugin(app).scanner_open().map_err(from_camera)
}

#[cfg(not(target_os = "android"))]
pub fn scanner_open(_app: &AppHandle) -> AppResult<()> {
    Err(AppError::new(ErrorCode::Unsupported).with("motivo", "camara"))
}

#[cfg(target_os = "android")]
pub fn scanner_close(app: &AppHandle) -> AppResult<()> {
    plugin(app).scanner_close().map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn scanner_close(_app: &AppHandle) -> AppResult<()> {
    Ok(())
}

/// Enciende o apaga la linterna; `false` si la cámara no tiene.
#[cfg(target_os = "android")]
pub fn scanner_torch(app: &AppHandle, enabled: bool) -> AppResult<bool> {
    plugin(app).scanner_torch(enabled).map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn scanner_torch(_app: &AppHandle, _enabled: bool) -> AppResult<bool> {
    Ok(false)
}

/// Quién pide que la pantalla no se apague: una mesa abierta y un intercambio
/// de decks pueden coincidir, y acabar uno no debe apagársela al otro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScreenUse {
    Table,
    Transfer,
    /// El escáner en vivo de «Identificar por foto».
    Scanner,
}

static SCREEN_USES: std::sync::Mutex<std::collections::BTreeSet<ScreenUse>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

/// Que la pantalla no se apague mientras alguien lo pida.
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

/// Comparte un texto con otra app (el selector del sistema): `ACTION_SEND`.
#[cfg(target_os = "android")]
pub fn share_text(app: &AppHandle, text: &str) -> AppResult<()> {
    plugin(app).share_text(text).map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn share_text(_app: &AppHandle, _text: &str) -> AppResult<()> {
    Err(no_android())
}

/// Esconde o enseña las barras del sistema (pantalla completa de la mesa).
#[cfg(target_os = "android")]
pub fn fullscreen(app: &AppHandle, enabled: bool) -> AppResult<()> {
    plugin(app).fullscreen(enabled).map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn fullscreen(_app: &AppHandle, _enabled: bool) -> AppResult<()> {
    Err(no_android())
}

/// Quién pide el `MulticastLock`: la búsqueda de equipos cerca y «Recibir»
/// lo usan a la vez.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MulticastUse {
    Search,
    Receive,
}

static MULTICAST_USES: std::sync::Mutex<std::collections::BTreeSet<MulticastUse>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

/// Apunta que `uso` pide (o suelta) algo del sistema y dice qué hacer con ello:
/// `Some(true)` cogerlo (el primero), `Some(false)` soltarlo (el último), `None`
/// nada. Pedirlo o soltarlo dos veces el mismo uso no cuenta doble.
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

/// Un `MulticastLock` de la Wi-Fi: sin él Android tira el mDNS. El Kotlin
/// tiene uno solo, sin contador: aquí se cuenta quién lo usa, y se suelta
/// cuando ya no lo usa nadie (cerrar «Recibir» no deja sin él a la búsqueda).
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

/// Abre el instalador de Android con este APK (ya bajado a la caché). Si falta
/// el permiso de «instalar apps desconocidas», abre su ajuste y devuelve
/// `Unsupported` con `motivo: instalar_permiso` (la persona vuelve y repite).
#[cfg(target_os = "android")]
pub fn install_apk(app: &AppHandle, path: &Path) -> AppResult<()> {
    match plugin(app).install_apk(path).map_err(from_plugin)? {
        true => Ok(()),
        false => Err(AppError::new(ErrorCode::Unsupported).with("motivo", "instalar_permiso")),
    }
}

#[cfg(not(target_os = "android"))]
pub fn install_apk(_app: &AppHandle, _path: &Path) -> AppResult<()> {
    Err(no_android())
}

/// El nombre que Android da a un `content://` (`DISPLAY_NAME`): tiene la
/// extensión, que la URI no siempre lleva.
#[cfg(target_os = "android")]
pub fn uri_name(app: &AppHandle, uri: &str) -> Option<String> {
    plugin(app).uri_name(uri).ok().flatten()
}

#[cfg(not(target_os = "android"))]
pub fn uri_name(_app: &AppHandle, _uri: &str) -> Option<String> {
    None
}

/// El nombre de este equipo según el sistema: el que le puso la persona en
/// Android y, si no hay, su marca y modelo; en escritorio, el del ordenador.
#[cfg(target_os = "android")]
pub fn device_name(app: &AppHandle) -> Option<String> {
    plugin(app).device_name().ok().flatten()
}

#[cfg(not(target_os = "android"))]
pub fn device_name(_app: &AppHandle) -> Option<String> {
    without_domain(&gethostname::gethostname().to_string_lossy())
}

/// `pablo-pc.local` → `pablo-pc`; `localhost` no le dice nada a nadie.
#[cfg(not(target_os = "android"))]
fn without_domain(name: &str) -> Option<String> {
    let short = name.split('.').next().unwrap_or_default().trim();
    (!short.is_empty() && !short.eq_ignore_ascii_case("localhost")).then(|| short.to_string())
}

/// Avisos de mensajes con la app cerrada (WorkManager): con `datos` (la carpeta de datos, donde
/// están la identidad y `amigos/`) los programa; con `None` los cancela. En escritorio, nada: con
/// la app cerrada no hay nada que avisar.
#[cfg(target_os = "android")]
pub fn friend_notifications(app: &AppHandle, data: Option<&Path>) -> AppResult<()> {
    plugin(app).friend_checks(data).map_err(from_plugin)
}

#[cfg(not(target_os = "android"))]
pub fn friend_notifications(_app: &AppHandle, _data: Option<&Path>) -> AppResult<()> {
    Ok(())
}

/// Un aviso de amigos con el mismo aspecto que los de la app cerrada (`AvisosAmigos.kt`): icono
/// de Tapete y el texto también con el aviso expandido. En escritorio, `Unsupported` (va por el
/// plugin de notificaciones).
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

/// Pide permiso para enseñar avisos (Android 13+), si aún no se ha decidido.
#[cfg(target_os = "android")]
pub fn request_notification_permission(app: &AppHandle) {
    use tauri_plugin_notification::{NotificationExt, PermissionState};
    let n = app.notification();
    if matches!(
        n.permission_state(),
        Ok(PermissionState::Prompt | PermissionState::PromptWithRationale)
    ) {
        if let Err(e) = n.request_permission() {
            tracing::info!("avisos: no se pudo pedir el permiso: {e}");
        }
    }
}

#[cfg(not(target_os = "android"))]
pub fn request_notification_permission(_app: &AppHandle) {}

/// El Android Keystore, para que la clave de la identidad no se pueda usar fuera de
/// este móvil.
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
            .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))
    }

    fn open(&self, sealed: &[u8]) -> AppResult<Vec<u8>> {
        use base64::Engine;
        let b = base64::engine::general_purpose::STANDARD;
        let s = plugin(&self.0)
            .vault_open(&b.encode(sealed))
            .map_err(from_plugin)?;
        b.decode(s)
            .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))
    }
}

/// Dónde guardar secretos en este sistema: en el escritorio, en ningún cofre (el
/// fichero con permisos del usuario).
#[cfg(target_os = "android")]
pub fn vault(app: &AppHandle) -> Option<Box<dyn crate::net::identity::Vault>> {
    Some(Box::new(AndroidVault(app.clone())))
}

#[cfg(not(target_os = "android"))]
pub fn vault(_app: &AppHandle) -> Option<Box<dyn crate::net::identity::Vault>> {
    None
}

/// Pide que cada fichero que otra app abra con esta (`ACTION_VIEW`, incluido
/// el que arrancó la app) llegue a `f` como `content://`.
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
        // Cerrar «Recibir» no se lo quita a la búsqueda.
        assert_eq!(count_uses(&mut u, MulticastUse::Receive, false), None);
        // Soltarlo otra vez no cuenta doble.
        assert_eq!(count_uses(&mut u, MulticastUse::Receive, false), None);
        assert_eq!(count_uses(&mut u, MulticastUse::Search, true), None);
        assert_eq!(count_uses(&mut u, MulticastUse::Search, false), Some(false));
        assert_eq!(count_uses(&mut u, MulticastUse::Search, false), None);
    }
}
