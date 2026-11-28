//! **Enlaces `tapete://` y `proxybuilder://`**: un enlace de invitación abre la app con el
//! código ya puesto. Desde la retirada de las salas del servidor (plan Tapete, D7):
//!
//! - `tapete://unirse/<código directo>` (`PB1-…`): «Jugar en red» con el código puesto.
//! - `tapete://amigo/<código de amigo>` (`TAP-XXXX-XXXX`): «Amigos» con el código puesto.
//!
//! `proxybuilder://` se sigue aceptando con el mismo formato (los enlaces ya enviados y las
//! versiones anteriores a la 4.0, que lo generaban). El enlace **no hace nada por sí solo**:
//! Rust solo comprueba el código y se lo pasa a la pantalla; unirse o pedir amistad lo pulsa la
//! persona. Cualquier otra cosa (otro esquema, otra ruta, un código mal formado, un enlace
//! enorme) se ignora.
//!
//! Los enlaces que la app genera para compartir son los de la web
//! (`https://tapete.zodhub.app/join/<código>` y `/friend/<código>`), que abren la app con el
//! esquema que entienda la versión de cada uno o llevan a descargarla.
//!
//! Se escucha aquí, en Rust (`tauri-plugin-deep-link`, y `tauri-plugin-single-instance` para
//! que una segunda instancia lance el enlace a la primera en Windows y Linux), y a la pantalla
//! le llega el evento `enlace://entrante`. Si el enlace es el que abrió la app, la pantalla aún
//! no escucha: queda guardado y lo pide con `enlace_pendiente`.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

use crate::state::AppState;

/// El esquema del nombre nuevo (el que abre la web).
pub const SCHEME: &str = "tapete";
/// Los esquemas que se aceptan, los dos registrados en `tauri.conf.json`
/// (`plugins.deep-link`, escritorio y móvil) y en el `intent-filter` de Android.
pub const SCHEMES: [&str; 2] = ["proxybuilder", SCHEME];
/// La web que abre la app (y lleva a descargarla si no está).
pub const WEB: &str = "https://tapete.zodhub.app";
/// Un enlace más largo que esto no es de la app (un código directo cabe en 4 KiB).
const MAX_LINK: usize = 4_200;
const MAX_GAME_CODE: usize = 4_096;

/// Lo que trae un enlace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "tipo", content = "codigo", rename_all = "camelCase")]
#[ts(export)]
pub enum IncomingLink {
    /// Un código directo de partida (`PB1-…`).
    #[serde(rename = "unirse")]
    Join(String),
    /// Un código de amigo, ya normalizado (`TAP-XXXX-XXXX`).
    #[serde(rename = "amigo")]
    Friend(String),
}

const CROCKFORD: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// El código de amigo como lo guarda el servidor: 8 caracteres de Crockford (con o sin `TAP-`,
/// guiones, espacios; I y L se leen como 1 y O como 0) → `TAP-XXXX-XXXX`.
pub fn friend_code(text: &str) -> Option<String> {
    let t = text.trim();
    let t = t
        .strip_prefix("TAP-")
        .or_else(|| t.strip_prefix("tap-"))
        .unwrap_or(t);
    let c: String = t
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c.to_ascii_uppercase() {
            'I' | 'L' => '1',
            'O' => '0',
            x => x,
        })
        .collect();
    (c.chars().count() == 8 && c.chars().all(|x| CROCKFORD.contains(x)))
        .then(|| format!("TAP-{}-{}", &c[..4], &c[4..]))
}

/// El código de amigo de lo que se pega o se lee de un QR: el código suelto, el enlace de la web
/// (`…/friend/<código>`) o el de la app (`tapete://amigo/<código>`).
pub fn pasted_friend_code(text: &str) -> Option<String> {
    let t = text.trim();
    if t.len() > MAX_LINK {
        return None;
    }
    friend_code(t).or_else(|| {
        let (_, rest) = t
            .rsplit_once("/friend/")
            .or_else(|| t.rsplit_once("://amigo/"))?;
        friend_code(rest.split(['/', '?', '#']).next()?)
    })
}

/// Un código directo de partida con pinta de serlo (Rust lo comprueba de verdad al unirse).
fn game_code(text: &str) -> Option<String> {
    let rest = text.strip_prefix("PB1-")?;
    (rest.len() >= 8
        && text.len() <= MAX_GAME_CODE
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then(|| text.to_string())
}

/// Lo que trae un enlace `tapete://…` o `proxybuilder://…`, o `None` si no es de la app.
pub fn read(link: &str) -> Option<IncomingLink> {
    if link.len() > MAX_LINK {
        return None;
    }
    let (scheme, rest) = link.split_once("://")?;
    if !SCHEMES.iter().any(|e| scheme.eq_ignore_ascii_case(e)) {
        return None;
    }
    // Sin la consulta ni el fragmento.
    let rest = rest.split(['?', '#']).next()?;
    let mut parts = rest.trim_matches('/').split('/');
    let path = parts.next()?;
    let code = parts.next()?;
    // Ni nada más detrás.
    if parts.next().is_some() {
        return None;
    }
    if path.eq_ignore_ascii_case("unirse") {
        game_code(code).map(IncomingLink::Join)
    } else if path.eq_ignore_ascii_case("amigo") {
        friend_code(code).map(IncomingLink::Friend)
    } else {
        None
    }
}

/// El enlace que lo pendiente (por si la pantalla aún no escucha).
static PENDING: Mutex<Option<IncomingLink>> = Mutex::new(None);

fn pending() -> std::sync::MutexGuard<'static, Option<IncomingLink>> {
    match PENDING.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    }
}

/// Llegan enlaces (de la primera instancia o de una segunda): el primero que vale se guarda y
/// se avisa a la pantalla, y la ventana pasa al frente.
pub fn receive<S: AsRef<str>>(app: &AppHandle, links: impl IntoIterator<Item = S>) {
    let Some(e) = links.into_iter().find_map(|e| read(e.as_ref())) else {
        return;
    };
    *pending() = Some(e.clone());
    let _ = app.emit("enlace://entrante", &e);
    if let Some(v) = app.get_webview_window("main") {
        let _ = v.show();
        #[cfg(desktop)]
        let _ = v.unminimize();
        let _ = v.set_focus();
    }
}

/// El enlace pendiente, una sola vez: la pantalla lo pide al arrancar.
#[tauri::command]
pub fn deep_link_pending(_state: tauri::State<'_, AppState>) -> Option<IncomingLink> {
    pending().take()
}

/// El enlace de la web para invitar a una partida con un código directo: sin las IP del
/// anfitrión (solo el relé), como en las invitaciones a amigos.
#[tauri::command]
pub fn deep_link_invitation(code: String) -> crate::error::AppResult<String> {
    let relay_only = crate::net::code::relay_only(code.trim())?;
    Ok(format!("{WEB}/join/{relay_only}"))
}

/// El enlace de la web para que alguien te añada de amigo.
#[tauri::command]
pub fn deep_link_friend(code: String) -> Option<String> {
    friend_code(&code).map(|c| format!("{WEB}/friend/{c}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> String {
        format!("PB1-{}", "AbC_d-9".repeat(10))
    }

    #[test]
    fn join_with_either_scheme() {
        let c = game();
        for e in [
            format!("tapete://unirse/{c}"),
            format!("Tapete://UNIRSE/{c}/"),
            format!("proxybuilder://unirse/{c}?utm=x#y"),
        ] {
            assert_eq!(read(&e), Some(IncomingLink::Join(c.clone())), "{e}");
        }
    }

    #[test]
    fn a_friend_code_is_normalized() {
        for e in [
            "tapete://amigo/TAP-7K2M-9QXD",
            "tapete://amigo/7k2m9qxd",
            "proxybuilder://amigo/tap-7K2M 9QXD",
        ] {
            assert_eq!(
                read(e),
                Some(IncomingLink::Friend("TAP-7K2M-9QXD".into())),
                "{e}"
            );
        }
        // I, L y O se leen como 1, 1 y 0.
        assert_eq!(friend_code("ILO0ABCD").as_deref(), Some("TAP-1100-ABCD"));
    }

    #[test]
    fn accepted_schemes_are_registered() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let dl = &conf["plugins"]["deep-link"];
        let list = |v: &serde_json::Value| -> Vec<String> {
            v.as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_str().unwrap().to_string())
                .collect()
        };
        let mut expected: Vec<String> = SCHEMES.iter().map(|s| s.to_string()).collect();
        expected.sort();
        let mut desktop = list(&dl["desktop"]["schemes"]);
        desktop.sort();
        let mut mobile = list(&dl["mobile"][0]["scheme"]);
        mobile.sort();
        assert_eq!(desktop, expected);
        assert_eq!(mobile, expected);
        let manifest = include_str!("../gen/android/app/src/main/AndroidManifest.xml");
        for e in SCHEMES {
            assert!(
                manifest.contains(&format!("<data android:scheme=\"{e}\" />")),
                "{e} en el AndroidManifest"
            );
        }
    }

    #[test]
    fn non_app_links_are_ignored() {
        let c = game();
        for bad in [
            String::new(),
            format!("https://unirse/{c}"),
            format!("tapete://abrir/{c}"),
            "tapete://unirse/".into(),
            "tapete://unirse/ABCDE12345".into(),
            "tapete://unirse/PB1-corto".into(),
            "tapete://unirse/PB1-con espacio".into(),
            format!("tapete://unirse/{c}/mas"),
            "tapete://unirse/../../etc/passwd".into(),
            format!("tapete:unirse/{c}"),
            format!("tapetes://unirse/{c}"),
            "tapete://amigo/TAP-123".into(),
            "tapete://amigo/TAP-UUUU-UUUU".into(),
            format!("tapete://unirse/PB1-{}", "a".repeat(5000)),
        ] {
            assert_eq!(read(&bad), None, "{bad}");
        }
    }

    #[test]
    fn share_links_are_web_links() {
        assert_eq!(
            deep_link_friend("7k2m9qxd".into()).as_deref(),
            Some("https://tapete.zodhub.app/friend/TAP-7K2M-9QXD")
        );
        assert_eq!(deep_link_friend("nada".into()), None);
        for pasted in [
            "https://tapete.zodhub.app/friend/TAP-7K2M-9QXD",
            "https://tapete.zodhub.app/friend/7k2m-9qxd/?x=1",
            "tapete://amigo/TAP-7K2M-9QXD",
            " tap-7k2m-9qxd ",
        ] {
            assert_eq!(
                pasted_friend_code(pasted).as_deref(),
                Some("TAP-7K2M-9QXD"),
                "{pasted}"
            );
        }
        assert_eq!(pasted_friend_code("https://otra.web/friend/nada"), None);
        assert!(deep_link_invitation("PB1-xx".into()).is_err());
    }

    #[test]
    fn event_carries_kind_and_code() {
        let j = serde_json::to_value(IncomingLink::Friend("TAP-AAAA-BBBB".into())).unwrap();
        assert_eq!(
            j,
            serde_json::json!({"tipo": "amigo", "codigo": "TAP-AAAA-BBBB"})
        );
    }
}
