//! Comandos de **amigos y mensajes** (plan Tapete, Fase D). La lógica está en `crate::amigos`;
//! aquí solo se valida, se llama y se pide una sincronización para que la pantalla se ponga al
//! día. 🛑 Ninguno habla con el servidor si la persona no aceptó (`amigos_activar`).

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::friends::encryption::{self, Content, Letter};
use crate::friends::notifications::{self, NoticeTexts};
use crate::friends::sync_now::{self, initial_state, is_active, publish};
use crate::friends::{now_ms, FriendsState, ACTIVE, CODE, CURSOR, HELLO};
use crate::state::AppState;
use crate::store::friends::{self as almacen, Message};
use crate::store::settings;

fn disabled() -> AppError {
    AppError::new(ErrorCode::InvalidInput).with("motivo", "amigos_apagado")
}

fn require_enabled(st: &AppState) -> AppResult<()> {
    if is_active(st) {
        Ok(())
    } else {
        Err(disabled())
    }
}

/// Lo último que se sabe (sin llamar al servidor).
#[tauri::command]
pub fn friends_state(state: State<'_, AppState>) -> FriendsState {
    let e = state.amigos.state();
    if e.active || e.synced_at.is_some() {
        e
    } else {
        initial_state(&state)
    }
}

/// La persona acepta usar el servidor (D0): se presenta, sincroniza y arranca el bucle.
#[tauri::command]
pub async fn friends_enable(app: AppHandle) -> AppResult<FriendsState> {
    let st = app.state::<AppState>();
    settings::set(&st.db, ACTIVE, "1")?;
    // Con la app cerrada, los avisos los da el sistema (D4b): el permiso se pide ahora, al
    // aceptar usar el servidor, y no antes.
    crate::android::request_notification_permission(&app);
    sync_now::start(app.clone());
    if let Err(e) = sync_now::sync_now(&app).await {
        let mut current = initial_state(&st);
        current.error = Some(e.clone());
        publish(&app, current);
        return Err(e);
    }
    Ok(st.amigos.state())
}

/// Deja de usar el servidor. Con `borrar_servidor`, antes le pide que borre esta clave con sus
/// amistades y mensajes; con `borrar_local`, borra también las conversaciones de este equipo.
#[tauri::command]
pub async fn friends_disable(
    app: AppHandle,
    delete_server: bool,
    delete_local: bool,
) -> AppResult<FriendsState> {
    let st = app.state::<AppState>();
    if delete_server && is_active(&st) {
        let key = st.net.key();
        match st.amigos.client()?.delete_me(&key).await {
            Ok(()) => {}
            // Ya no estaba: da igual.
            Err(e) if e.params.get("code").map(String::as_str) == Some("not_registered") => {}
            Err(e) => return Err(e),
        }
        for k in [CODE, CURSOR, HELLO] {
            settings::set(&st.db, k, "")?;
        }
    }
    settings::set(&st.db, ACTIVE, "0")?;
    // Cierra `/events`; la escucha ve que ya no está activo y se para.
    st.amigos.cut_off.notify_waiters();
    if let Err(e) = crate::android::friend_notifications(&app, None) {
        tracing::info!(codigo = ?e.code, "amigos: no se pudieron cancelar los avisos");
    }
    if delete_local {
        almacen::delete_all(&st.db)?;
    }
    st.amigos.now_please();
    let e = initial_state(&st);
    publish(&app, e.clone());
    Ok(e)
}

/// Sincroniza ya (el botón de recargar, al abrir la pantalla de amigos).
#[tauri::command]
pub async fn friends_sync(app: AppHandle) -> AppResult<FriendsState> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    sync_now::sync_now(&app).await?;
    Ok(st.amigos.state())
}

/// Pide amistad con un código (`TAP-XXXX-XXXX`). Devuelve `pending` o `accepted` (si el otro
/// ya te la había pedido).
#[tauri::command]
pub async fn friends_request(app: AppHandle, code: String) -> AppResult<String> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    // Vale el código suelto o el enlace entero (pegado o leído de un QR).
    let Some(code) = crate::deep_link::pasted_friend_code(&code) else {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "codigo"));
    };
    let r = st
        .amigos
        .client()?
        .request_friend(&st.net.key(), &code)
        .await?;
    st.amigos.now_please();
    Ok(r.status)
}

/// El QR de mi código de amigo: el enlace de la web, que cualquier cámara abre (y la app lee).
#[tauri::command]
pub fn friends_qr(app: AppHandle) -> AppResult<Option<String>> {
    let st = app.state::<AppState>();
    let Some(code) = sync_now::initial_state(&st).code else {
        return Ok(None);
    };
    crate::deep_link::deep_link_friend(code)
        .map(|e| crate::transfer::discover::qr_svg(&e))
        .transpose()
}

#[tauri::command]
pub async fn friends_respond(app: AppHandle, id: String, accept: bool) -> AppResult<()> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    st.amigos
        .client()?
        .respond(&st.net.key(), &id, accept)
        .await?;
    st.amigos.now_please();
    Ok(())
}

/// Quita a un amigo (y borra aquí la conversación).
#[tauri::command]
pub async fn friends_remove(app: AppHandle, key: String) -> AppResult<()> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    st.amigos.client()?.remove(&st.net.key(), &key).await?;
    almacen::forget(&st.db, &key)?;
    st.amigos.now_please();
    Ok(())
}

/// Bloquea (quita la amistad y borra aquí la conversación) o desbloquea.
#[tauri::command]
pub async fn friends_block(app: AppHandle, key: String, block: bool) -> AppResult<()> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    st.amigos
        .client()?
        .block(&st.net.key(), &key, block)
        .await?;
    if block {
        almacen::forget(&st.db, &key)?;
    }
    st.amigos.now_please();
    Ok(())
}

/// Denuncia (con motivo; nunca con mensajes salvo lo que la persona pegue en la nota).
#[tauri::command]
pub async fn friends_report(
    app: AppHandle,
    key: String,
    reason: String,
    note: Option<String>,
) -> AppResult<()> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    if !["spam", "abuse", "impersonation", "cheating", "other"].contains(&reason.as_str()) {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "motivo"));
    }
    let note = note
        .map(|n| n.chars().take(2000).collect::<String>())
        .filter(|n| !n.trim().is_empty());
    st.amigos
        .client()?
        .report(&st.net.key(), &key, &reason, note.as_deref())
        .await
}

/// Un código de amigo nuevo (el viejo deja de valer).
#[tauri::command]
pub async fn friends_new_code(app: AppHandle) -> AppResult<String> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    let c = st.amigos.client()?.new_code(&st.net.key()).await?;
    settings::set(&st.db, CODE, &c)?;
    st.amigos.now_please();
    Ok(c)
}

/// Lo que devuelve mandar: el mensaje tal como quedó y, si el servidor dijo que no, por qué.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SendResult {
    #[serde(rename = "mensaje")]
    pub message: Message,
    pub error: Option<AppError>,
}

async fn send_message(app: &AppHandle, key: &str, content: Content) -> AppResult<SendResult> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    let friend = st
        .amigos
        .friends
        .lock()
        .ok()
        .and_then(|a| a.get(key).cloned())
        .ok_or_else(|| AppError::new(ErrorCode::Server).with("code", "not_friends"))?;
    let me = st.net.key();
    let card = Letter {
        content,
        sent_at: now_ms(),
    };
    // Antes de guardarlo: que se pueda cifrar y quepa.
    let to = encryption::friend_key(
        &friend.key,
        &friend.encryption_key,
        &friend.encryption_key_signature,
    )
    .ok_or_else(|| AppError::new(ErrorCode::Server).with("code", "bad_encryption_key"))?;
    encryption::close(&me, &to, &card)?;
    let mut client_id = [0u8; 16];
    getrandom::fill(&mut client_id)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    let client_id = crate::friends::signature::hex(&client_id);
    let id = almacen::save_mine(&st.db, key, &card, &client_id, now_ms())?;
    let error = sync_now::send_stored(&st, &me, &friend, &card, &client_id)
        .await
        .err();
    let message = almacen::mine(&st.db, id)?
        .map(|(m, _)| m)
        .ok_or_else(|| AppError::new(ErrorCode::Internal).with("detalle", "mensaje perdido"))?;
    Ok(SendResult { message, error })
}

#[tauri::command]
pub async fn friends_send(app: AppHandle, key: String, text: String) -> AppResult<SendResult> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "vacio"));
    }
    send_message(&app, &key, Content::Text { text }).await
}

/// Invita a una partida: manda el código directo que lleva solo el relé (`codigoMensaje`),
/// nunca el del QR con las IP (plan D5).
#[tauri::command]
pub async fn friends_invite(app: AppHandle, key: String, code: String) -> AppResult<SendResult> {
    // Sin las IP del anfitrión, aunque la pantalla mande el código entero.
    let code = crate::net::code::relay_only(code.trim())?;
    send_message(&app, &key, Content::Invitation { code }).await
}

/// Vuelve a mandar uno que falló (con el mismo `clientId`: el servidor no lo duplica).
#[tauri::command]
pub async fn friends_retry(app: AppHandle, id: i64) -> AppResult<SendResult> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    let (m, client_id) =
        almacen::mine(&st.db, id)?.ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
    let friend = st
        .amigos
        .friends
        .lock()
        .ok()
        .and_then(|a| a.get(&m.friend).cloned())
        .ok_or_else(|| AppError::new(ErrorCode::Server).with("code", "not_friends"))?;
    almacen::set_status(&st.db, &client_id, "pendiente")?;
    let card = Letter {
        content: if m.kind == "invitacion" {
            Content::Invitation { code: m.text }
        } else {
            Content::Text { text: m.text }
        },
        sent_at: m.sent,
    };
    let error = sync_now::send_stored(&st, &st.net.key(), &friend, &card, &client_id)
        .await
        .err();
    let message = almacen::mine(&st.db, id)?
        .map(|(m, _)| m)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
    Ok(SendResult { message, error })
}

/// La conversación con un amigo (los últimos 50, o los 50 anteriores a `antes`).
#[tauri::command]
pub fn friends_conversation(
    state: State<'_, AppState>,
    key: String,
    before: Option<i64>,
) -> AppResult<Vec<Message>> {
    almacen::conversation(&state.db, &key, before, 50)
}

/// La conversación se ha visto: deja de contar como sin leer.
#[tauri::command]
pub fn friends_mark_read(app: AppHandle, key: String) -> AppResult<()> {
    let st = app.state::<AppState>();
    almacen::mark_read(&st.db, &key)?;
    let mut e = st.amigos.state();
    if let Some(a) = e.friends.iter_mut().find(|a| a.key == key) {
        a.unread = 0;
    }
    publish(&app, e);
    Ok(())
}

/// Se comprobó (o se retira) el número de seguridad. También quita el aviso de clave cambiada.
#[tauri::command]
pub fn friends_verify(app: AppHandle, key: String, verified: bool) -> AppResult<()> {
    let st = app.state::<AppState>();
    almacen::verify(&st.db, &key, verified)?;
    let mut e = st.amigos.state();
    if let Some(a) = e.friends.iter_mut().find(|a| a.key == key) {
        a.verified = verified;
        a.key_changed = false;
    }
    publish(&app, e);
    Ok(())
}

/// Pone (o quita, con vacío) el nombre con el que veo a un amigo y mi nota sobre él, solo en este
/// equipo. Devuelve el estado con el cambio ya puesto.
#[tauri::command]
pub fn friends_personal(
    app: AppHandle,
    st: State<'_, AppState>,
    key: String,
    alias: String,
    note: String,
) -> AppResult<FriendsState> {
    let stored = almacen::set_personal(&st.db, &key, &alias, &note)?;
    // Para los avisos con la app cerrada (Android), que no leen la base de datos.
    if cfg!(target_os = "android") {
        let all = almacen::alias(&st.db)?;
        if let Err(e) = crate::friends::background::save_aliases(&st.paths.data, &all) {
            tracing::info!(codigo = ?e.code, "amigos: no se guardaron los nombres para los avisos");
        }
    }
    let mut e = st.amigos.state();
    if let Some(a) = e.friends.iter_mut().find(|a| a.key == key) {
        a.alias = stored.alias;
        a.note = stored.note;
    }
    publish(&app, e.clone());
    Ok(e)
}

/// «Estoy escribiendo» a un amigo: el servidor se lo pasa al momento si está conectado. La
/// pantalla lo manda como mucho cada 3 s mientras se escribe; un fallo no importa.
#[tauri::command]
pub async fn friends_typing(app: AppHandle, key: String) {
    let st = app.state::<AppState>();
    if !is_active(&st) {
        return;
    }
    let me = st.net.key();
    if let Ok(c) = st.amigos.client() {
        if let Err(e) = c.typing(&me, &key).await {
            tracing::debug!(codigo = ?e.code, "amigos: no se pudo avisar de que se escribe");
        }
    }
}

/// El ritmo de `sync`: cada 10 s con un chat abierto, cada 60 s si no.
#[tauri::command]
pub fn friends_pace(state: State<'_, AppState>, chat_open: bool) {
    state.amigos.pace(chat_open);
}

/// Los textos de los avisos del sistema, ya traducidos (Rust no escribe prosa).
#[tauri::command]
pub fn friends_texts(st: State<'_, AppState>, texts: NoticeTexts) {
    // También para los avisos con la app cerrada (`amigos::fondo`), que no tienen la pantalla.
    if cfg!(target_os = "android") {
        if let Err(e) = crate::friends::background::save_texts(&st.paths.data, &texts) {
            tracing::info!(codigo = ?e.code, "amigos: no se guardaron los textos de los avisos");
        }
    }
    notifications::set_texts(texts);
}

/// La política de privacidad del servidor, en el navegador del sistema (la vista web no sale a
/// internet). La enlaza la pantalla de consentimiento (D0).
#[tauri::command]
pub fn friends_privacy(app: AppHandle) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let url = format!("{}/privacy", crate::friends::client::base());
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))
}
