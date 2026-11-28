//! **Avisos del sistema** cuando llega un mensaje (plan D4b): solo si la ventana no tiene el
//! foco, y nunca con el texto del mensaje (solo «Mensaje de <apodo>»).
//!
//! Rust no escribe prosa: la pantalla le pasa los textos ya traducidos con `t()`
//! (`amigos_textos`, al arrancar y al cambiar de idioma) y aquí solo se pone el apodo.
//! En el escritorio, la notificación del sistema; en Android, la del plugin (con la app abierta;
//! con la app cerrada, el `sync` periódico de WorkManager, aparte: `fondo.rs`).

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;
use ts_rs::TS;

use crate::state::AppState;
use crate::store::friends as almacen;

/// Los textos de los avisos, ya traducidos. `{apodo}` se cambia por el del amigo.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NoticeTexts {
    #[serde(rename = "titulo")]
    pub title: String,
    #[serde(rename = "mensajeDe")]
    pub message_from: String,
    #[serde(rename = "invitacionDe")]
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

/// El cuerpo del aviso: el texto que toca con el apodo puesto (nunca el mensaje).
pub(crate) fn body(t: &NoticeTexts, nickname: &str, invitation: bool) -> String {
    let template = if invitation {
        &t.invitation_from
    } else {
        &t.message_from
    };
    template.replace("{apodo}", nickname)
}

pub fn new_messages(app: &AppHandle, friends: &[String]) {
    if window_focused(app) {
        return;
    }
    let Some(texts) = TEXTS.lock().ok().and_then(|g| g.clone()) else {
        return;
    };
    let st = app.state::<AppState>();
    let known = st
        .amigos
        .friends
        .lock()
        .map(|a| a.clone())
        .unwrap_or_default();
    let alias = almacen::alias(&st.db).unwrap_or_default();
    for key in friends {
        // El nombre que le puse yo, si le puse uno; si no, el suyo.
        let nickname = alias.get(key).cloned().unwrap_or_else(|| {
            known
                .get(key)
                .map_or_else(|| key.chars().take(8).collect(), |a| a.nickname.clone())
        });
        let invitation = almacen::conversation(&st.db, key, None, 1)
            .ok()
            .and_then(|v| v.last().map(|m| m.kind == "invitacion"))
            .unwrap_or(false);
        let text = body(&texts, &nickname, invitation);
        // En Android, el aviso propio (el del plugin de Tauri sale con un icono «ⓘ» y, expandido,
        // sin el texto).
        if cfg!(target_os = "android") {
            if let Err(e) = crate::android::notify_friend(app, key, &texts.title, &text) {
                tracing::info!(codigo = ?e.code, "amigos: no se pudo avisar");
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
            tracing::info!("amigos: no se pudo avisar: {e}");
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
            message_from: "Mensaje de {apodo}".into(),
            invitation_from: "{apodo} te invita a una partida".into(),
        };
        assert_eq!(body(&t, "Ana", false), "Mensaje de Ana");
        assert_eq!(body(&t, "Ana", true), "Ana te invita a una partida");
    }
}
