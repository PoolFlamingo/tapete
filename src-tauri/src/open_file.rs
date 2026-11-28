//! **Abrir un `.pbdeck` desde otra app** (Android, `ACTION_VIEW`): el plugin
//! propio (`plugins/android-extra`) recoge la `content://` del intent y llega
//! aquí. Rust la guarda y avisa a la pantalla con `pbdeck://abierto` (la carga
//! es la URI). Si la pantalla aún no escucha (la app arrancó con ese fichero),
//! la pide con `pbdeck_pendiente`, que la devuelve **una sola vez**.
//!
//! Nada se importa aquí: la pantalla lo ofrece (con las opciones del
//! importador) y la persona confirma. Rust solo comprueba, al leerlo, que sea
//! un paquete de verdad (`package::import`).

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};

/// Una URI más larga que esto no es de un proveedor de ficheros.
const MAX_URI: usize = 2048;

/// El último fichero abierto que nadie ha recogido.
static PENDING: Mutex<Option<String>> = Mutex::new(None);

fn pending() -> std::sync::MutexGuard<'static, Option<String>> {
    match PENDING.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    }
}

/// ¿Vale esta URI como fichero abierto desde fuera?
fn is_valid(uri: &str) -> bool {
    crate::file_access::is_uri(uri) && uri.len() <= MAX_URI
}

/// Llega un fichero abierto desde otra app: se guarda, se avisa y la ventana
/// pasa al frente.
pub fn receive(app: &AppHandle, uri: &str) {
    if !is_valid(uri) {
        return;
    }
    *pending() = Some(uri.to_string());
    let _ = app.emit("pbdeck://abierto", uri);
    if let Some(v) = app.get_webview_window("main") {
        let _ = v.show();
        let _ = v.set_focus();
    }
}

/// Empieza a escuchar a la otra app (en Android; en escritorio no hay nada).
pub fn listen(app: &AppHandle) {
    let h = app.clone();
    if let Err(e) = crate::android::on_open(app, move |uri| receive(&h, &uri)) {
        tracing::warn!(codigo = ?e.code, "no se pudo escuchar los ficheros abiertos desde fuera");
    }
}

/// El fichero que abrió la app (o el último), una sola vez: la pantalla lo
/// pide al arrancar.
#[tauri::command]
pub fn pbdeck_pending() -> Option<String> {
    pending().take()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reasonably_sized_content_uris_are_valid() {
        assert!(is_valid("content://com.x/document/1"));
        assert!(!is_valid("file:///sdcard/x.pbdeck"));
        assert!(!is_valid("proxybuilder://unirse/ABCDE12345"));
        assert!(!is_valid(&format!("content://{}", "a".repeat(MAX_URI))));
    }

    #[test]
    fn pending_is_delivered_once() {
        *pending() = Some("content://x/1".into());
        assert_eq!(pbdeck_pending().as_deref(), Some("content://x/1"));
        assert_eq!(pbdeck_pending(), None);
    }
}
