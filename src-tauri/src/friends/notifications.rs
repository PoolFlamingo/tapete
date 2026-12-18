//! **System notifications** when a message arrives (plan D4b): only if the window does not have
//! focus, not in «do not disturb» (`presence.rs`), and never with the message text (only "Message from <nickname>").
//!
//! Rust writes no prose: the screen passes it the texts already translated with `t()`
//! (`friends_texts`, at startup and on changing language) and here only the nickname is filled in.
//! On desktop, the system notification; on Android, the plugin's (with the app open;
//! with the app closed, WorkManager's periodic `sync`, separately: `background.rs`).

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;
use ts_rs::TS;

use super::presence::{self, Presence};
use crate::state::AppState;
use crate::store::friends as friends_store;

/// The notification texts, already translated. `{nickname}` is replaced with the friend's.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NoticeTexts {
    #[serde(alias = "titulo")]
    pub title: String,
    #[serde(alias = "mensajeDe")]
    pub message_from: String,
    #[serde(alias = "invitacionDe")]
    pub invitation_from: String,
}

static TEXTS: Mutex<Option<NoticeTexts>> = Mutex::new(None);

pub fn set_texts(t: NoticeTexts) {
    if let Ok(mut g) = TEXTS.lock() {
        *g = Some(t);
    }
}

fn window_focused(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false)
}

/// The notification body: the relevant text with the nickname filled in (never the message).
pub(crate) fn body(t: &NoticeTexts, nickname: &str, invitation: bool) -> String {
    let template = if invitation {
        &t.invitation_from
    } else {
        &t.message_from
    };
    // 4.1 wrote `{apodo}`: until the updated app is opened, the background check reads its file.
    let placeholder = if template.contains("{nickname}") {
        "{nickname}"
    } else {
        "{apodo}"
    };
    template.replace(placeholder, nickname)
}

pub fn new_messages(app: &AppHandle, friends: &[String]) {
    if window_focused(app) {
        return;
    }
    // «Do not disturb»: they wait in the app, without a system notification.
    if presence::mine(&app.state::<AppState>()).presence == Presence::Busy {
        return;
    }
    let Some(texts) = TEXTS.lock().ok().and_then(|g| g.clone()) else {
        return;
    };
    let st = app.state::<AppState>();
    let known = st
        .friends
        .friends
        .lock()
        .map(|a| a.clone())
        .unwrap_or_default();
    let alias = friends_store::alias(&st.db).unwrap_or_default();
    for key in friends {
        // The name I gave them, if I gave one; otherwise, theirs.
        let nickname = alias.get(key).cloned().unwrap_or_else(|| {
            known
                .get(key)
                .map_or_else(|| key.chars().take(8).collect(), |a| a.nickname.clone())
        });
        let invitation = friends_store::conversation(&st.db, key, None, 1)
            .ok()
            .and_then(|v| v.last().map(|m| m.kind == "invitation"))
            .unwrap_or(false);
        let text = body(&texts, &nickname, invitation);
        // On Android, our own notification (the Tauri plugin's comes with an «ⓘ» icon and, expanded,
        // without the text).
        if cfg!(target_os = "android") {
            if let Err(e) = crate::android::notify_friend(app, key, &texts.title, &text) {
                tracing::info!(code = ?e.code, "friends: could not notify");
            }
            continue;
        }
        let r = app
            .notification()
            .builder()
            .title(&texts.title)
            .body(text)
            .show();
        if let Err(e) = r {
            tracing::info!("friends: could not notify: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_has_nickname_never_text() {
        let t = NoticeTexts {
            title: "Tapete".into(),
            message_from: "Message from {nickname}".into(),
            invitation_from: "{nickname} invites you to a game".into(),
        };
        assert_eq!(body(&t, "Ana", false), "Message from Ana");
        assert_eq!(body(&t, "Ana", true), "Ana invites you to a game");
        // A nickname that looks like a placeholder stays as it is.
        assert_eq!(body(&t, "{apodo}", false), "Message from {apodo}");
    }

    #[test]
    fn texts_saved_by_4_1_still_get_the_nickname() {
        let t: NoticeTexts = serde_json::from_str(
            r#"{"titulo":"Tapete","mensajeDe":"Mensaje de {apodo}","invitacionDe":"{apodo} te invita"}"#,
        )
        .unwrap();
        assert_eq!(body(&t, "Ana", false), "Mensaje de Ana");
        assert_eq!(body(&t, "Ana", true), "Ana te invita");
    }
}
