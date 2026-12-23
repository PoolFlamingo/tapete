//! **`tapete://` and `proxybuilder://` links**: an invitation link opens the app with the code
//! already filled in. Since the server rooms were removed (Tapete plan, D7):
//!
//! - `tapete://unirse/<direct code>` (`TP1-…`): "Play online" with the code filled in.
//! - `tapete://amigo/<friend code>` (`TAP-XXXX-XXXX`): "Friends" with the code filled in.
//!
//! `proxybuilder://` is still accepted with the same format (links already sent and versions before
//! 4.0, which generated it). The link **does nothing on its own**: Rust only checks the code and
//! passes it to the frontend; joining or sending a friend request is clicked by the person.
//! Anything else (another scheme, another path, a malformed code, a huge link) is ignored.
//!
//! The links the app generates for sharing are the web ones
//! (`https://tapete.zodhub.app/join/<code>` and `/friend/<code>`), which open the app with the
//! scheme each person's version understands, or lead to downloading it.
//!
//! They are listened for here, in Rust (`tauri-plugin-deep-link`, and
//! `tauri-plugin-single-instance` so that a second instance hands the link to the first one on
//! Windows and Linux), and the frontend receives the `link://incoming` event. If the link is the
//! one that opened the app, the frontend is not listening yet: it is kept and the frontend asks for
//! it with `deep_link_pending`.

use std::sync::Mutex;

use serde::Serialize;
#[cfg(not(desktop))]
use tauri::Manager;
use tauri::{AppHandle, Emitter};
use ts_rs::TS;

use crate::state::AppState;

/// The scheme of the new name (the one the web opens).
pub const SCHEME: &str = "tapete";
/// The accepted schemes, both registered in `tauri.conf.json` (`plugins.deep-link`, desktop and
/// mobile) and in the Android `intent-filter`.
pub const SCHEMES: [&str; 2] = ["proxybuilder", SCHEME];
/// The web that opens the app (and leads to downloading it if it is not there).
pub const WEB: &str = "https://tapete.zodhub.app";
/// A link longer than this is not from the app (a direct code fits in 4 KiB).
const MAX_LINK: usize = 4_200;
const MAX_GAME_CODE: usize = 4_096;

/// What a link carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type", content = "code", rename_all = "camelCase")]
#[ts(export)]
pub enum IncomingLink {
    /// A direct game code (`TP1-…`).
    Join(String),
    /// A friend code, already normalized (`TAP-XXXX-XXXX`).
    Friend(String),
}

const CROCKFORD: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// The friend code as the server stores it: 8 Crockford characters (with or without `TAP-`, dashes,
/// spaces; I and L read as 1 and O as 0) → `TAP-XXXX-XXXX`.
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

/// The friend code in what is pasted or read from a QR: the bare code, the web link
/// (`…/friend/<code>`) or the app link (`tapete://amigo/<code>`).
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

/// A direct game code that looks like one (Rust really checks it when joining).
fn game_code(text: &str) -> Option<String> {
    let rest = crate::net::code::game_code_body(text)?;
    (rest.len() >= 8
        && text.len() <= MAX_GAME_CODE
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then(|| text.to_string())
}

/// What a `tapete://…` or `proxybuilder://…` link carries, or `None` if it is not from the app.
pub fn read(link: &str) -> Option<IncomingLink> {
    if link.len() > MAX_LINK {
        return None;
    }
    let (scheme, rest) = link.split_once("://")?;
    if !SCHEMES.iter().any(|e| scheme.eq_ignore_ascii_case(e)) {
        return None;
    }
    // Without the query or the fragment.
    let rest = rest.split(['?', '#']).next()?;
    let mut parts = rest.trim_matches('/').split('/');
    let path = parts.next()?;
    let code = parts.next()?;
    // Nor anything else after it.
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

/// The pending link (in case the frontend is not listening yet).
static PENDING: Mutex<Option<IncomingLink>> = Mutex::new(None);

fn pending() -> std::sync::MutexGuard<'static, Option<IncomingLink>> {
    match PENDING.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    }
}

/// Links arrive (from the first instance or from a second one): the first valid one is kept and the
/// frontend is notified, and the window comes to the front.
pub fn receive<S: AsRef<str>>(app: &AppHandle, links: impl IntoIterator<Item = S>) {
    let Some(e) = links.into_iter().find_map(|e| read(e.as_ref())) else {
        return;
    };
    *pending() = Some(e.clone());
    let _ = app.emit("link://incoming", &e);
    #[cfg(desktop)]
    crate::tray::show(app);
    #[cfg(not(desktop))]
    if let Some(v) = app.get_webview_window("main") {
        let _ = v.show();
        let _ = v.set_focus();
    }
}

/// The pending link, only once: the frontend asks for it at startup.
#[tauri::command]
pub fn deep_link_pending(_state: tauri::State<'_, AppState>) -> Option<IncomingLink> {
    pending().take()
}

/// The web link to invite to a game with a direct code: without the host's IPs (only the relay), as
/// in invitations to friends.
#[tauri::command]
pub fn deep_link_invitation(code: String) -> crate::error::AppResult<String> {
    let relay_only = crate::net::code::relay_only(code.trim())?;
    Ok(format!("{WEB}/join/{relay_only}"))
}

/// The web link for somebody to add you as a friend.
#[tauri::command]
pub fn deep_link_friend(code: String) -> Option<String> {
    friend_code(&code).map(|c| format!("{WEB}/friend/{c}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> String {
        format!("TP1-{}", "AbC_d-9".repeat(10))
    }

    #[test]
    fn join_with_either_scheme() {
        let c = game();
        // A link sent by 4.2 or earlier carries the code with its earlier prefix.
        let earlier = c.replace("TP1-", "PB1-");
        assert_eq!(
            read(&format!("proxybuilder://unirse/{earlier}")),
            Some(IncomingLink::Join(earlier))
        );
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
        // I, L and O are read as 1, 1 and 0.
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
                "{e} in the AndroidManifest"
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
            "tapete://unirse/TP1-corto".into(),
            "tapete://unirse/TP1-con espacio".into(),
            format!("tapete://unirse/{c}/mas"),
            "tapete://unirse/../../etc/passwd".into(),
            format!("tapete:unirse/{c}"),
            format!("tapetes://unirse/{c}"),
            "tapete://amigo/TAP-123".into(),
            "tapete://amigo/TAP-UUUU-UUUU".into(),
            format!("tapete://unirse/TP1-{}", "a".repeat(5000)),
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
        assert!(deep_link_invitation("TP1-xx".into()).is_err());
    }

    #[test]
    fn event_carries_kind_and_code() {
        let j = serde_json::to_value(IncomingLink::Friend("TAP-AAAA-BBBB".into())).unwrap();
        assert_eq!(
            j,
            serde_json::json!({"type": "friend", "code": "TAP-AAAA-BBBB"})
        );
    }
}
