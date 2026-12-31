//! Commands for **friends and messages** (Tapete plan, Phase D). The logic is in `crate::friends`;
//! here things are only validated, called and a sync requested so that the screen catches
//! up. 🛑 None of them talks to the server if the person did not accept (`friends_enable`).

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::friends::encryption::{self, Content, Letter};
use crate::friends::notifications::{self, NoticeTexts};
use crate::friends::presence::{self, MyStatus};
use crate::friends::sync_now::{self, initial_state, is_active, publish};
use crate::friends::{now_ms, FriendsState, ACTIVE, CODE, CURSOR, HELLO};
use crate::state::AppState;
use crate::store::friends::{self as friends_store, Message};
use crate::store::settings;

fn disabled() -> AppError {
    AppError::new(ErrorCode::InvalidInput).with("reason", "friends_off")
}

fn require_enabled(st: &AppState) -> AppResult<()> {
    if is_active(st) {
        Ok(())
    } else {
        Err(disabled())
    }
}

/// The last thing known (without calling the server).
#[tauri::command]
pub fn friends_state(state: State<'_, AppState>) -> FriendsState {
    let e = state.friends.state();
    if e.active || e.synced_at.is_some() {
        e
    } else {
        initial_state(&state)
    }
}

/// The person accepts using the server (D0): introduces itself, syncs and starts the loop.
#[tauri::command]
pub async fn friends_enable(app: AppHandle) -> AppResult<FriendsState> {
    let st = app.state::<AppState>();
    settings::set(&st.db, ACTIVE, "1")?;
    st.usage.changed();
    // With the app closed, the system shows the notifications (D4b): the permission is asked now,
    // on accepting to use the server, and not before.
    crate::android::request_notification_permission(&app);
    sync_now::start(app.clone());
    if let Err(e) = sync_now::sync_now(&app).await {
        let mut current = initial_state(&st);
        current.error = Some(e.clone());
        publish(&app, current);
        return Err(e);
    }
    Ok(st.friends.state())
}

/// Stops using the server. With `delete_server`, it first asks it to delete this key with its
/// friendships and messages; with `delete_local`, it also deletes this device's conversations.
#[tauri::command]
pub async fn friends_disable(
    app: AppHandle,
    delete_server: bool,
    delete_local: bool,
) -> AppResult<FriendsState> {
    let st = app.state::<AppState>();
    if delete_server && is_active(&st) {
        let key = st.net.key();
        match st.friends.client()?.delete_me(&key).await {
            Ok(()) => {}
            // It was already gone: never mind.
            Err(e) if e.params.get("code").map(String::as_str) == Some("not_registered") => {}
            Err(e) => return Err(e),
        }
        for k in [CODE, CURSOR, HELLO] {
            settings::set(&st.db, k, "")?;
        }
        // With it went what my friends had to see: coming back, it is told again.
        presence::forget_told(&st).await;
    }
    settings::set(&st.db, ACTIVE, "0")?;
    st.usage.changed();
    // Closes `/events`; the listener sees it is no longer active and stops.
    st.friends.cut_off.notify_waiters();
    if let Err(e) = crate::android::friend_notifications(&app, None) {
        tracing::info!(code = ?e.code, "friends: could not cancel the notifications");
    }
    if delete_local {
        friends_store::delete_all(&st.db)?;
    }
    st.friends.now_please();
    let e = initial_state(&st);
    publish(&app, e.clone());
    Ok(e)
}

/// Syncs now (the reload button, when opening the friends screen).
#[tauri::command]
pub async fn friends_sync(app: AppHandle) -> AppResult<FriendsState> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    sync_now::sync_now(&app).await?;
    Ok(st.friends.state())
}

/// Requests friendship with a code (`TAP-XXXX-XXXX`). Returns `pending` or `accepted` (if the other
/// one had already requested it from you).
#[tauri::command]
pub async fn friends_request(app: AppHandle, code: String) -> AppResult<String> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    // The bare code or the whole link works (pasted or read from a QR).
    let Some(code) = crate::deep_link::pasted_friend_code(&code) else {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "code"));
    };
    let r = st
        .friends
        .client()?
        .request_friend(&st.net.key(), &code)
        .await?;
    st.friends.now_please();
    Ok(r.status)
}

/// The QR of my friend code: the web link, which any camera opens (and the app reads).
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
    st.friends
        .client()?
        .respond(&st.net.key(), &id, accept)
        .await?;
    st.friends.now_please();
    Ok(())
}

/// Removes a friend (and deletes the conversation here).
#[tauri::command]
pub async fn friends_remove(app: AppHandle, key: String) -> AppResult<()> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    st.friends.client()?.remove(&st.net.key(), &key).await?;
    friends_store::forget(&st.db, &key)?;
    st.friends.now_please();
    Ok(())
}

/// Blocks (removes the friendship and deletes the conversation here) or unblocks.
#[tauri::command]
pub async fn friends_block(app: AppHandle, key: String, block: bool) -> AppResult<()> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    st.friends
        .client()?
        .block(&st.net.key(), &key, block)
        .await?;
    if block {
        friends_store::forget(&st.db, &key)?;
    }
    st.friends.now_please();
    Ok(())
}

/// Reports (with a reason; never with messages except what the person pastes in the note).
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
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "reason"));
    }
    let note = note
        .map(|n| n.chars().take(2000).collect::<String>())
        .filter(|n| !n.trim().is_empty());
    st.friends
        .client()?
        .report(&st.net.key(), &key, &reason, note.as_deref())
        .await
}

/// A new friend code (the old one stops working).
#[tauri::command]
pub async fn friends_new_code(app: AppHandle) -> AppResult<String> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    let c = st.friends.client()?.new_code(&st.net.key()).await?;
    settings::set(&st.db, CODE, &c)?;
    st.friends.now_please();
    Ok(c)
}

/// What sending returns: the message as it ended up and, if the server said no, why.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SendResult {
    pub message: Message,
    pub error: Option<AppError>,
}

async fn send_message(app: &AppHandle, key: &str, content: Content) -> AppResult<SendResult> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    let friend = st
        .friends
        .friends
        .lock()
        .ok()
        .and_then(|a| a.get(key).cloned())
        .ok_or_else(|| AppError::new(ErrorCode::Server).with("code", "not_friends"))?;
    let me = st.net.key();
    let letter = Letter {
        content,
        sent_at: now_ms(),
    };
    // Before saving it: that it can be encrypted and fits.
    let to = encryption::friend_key(
        &friend.key,
        &friend.encryption_key,
        &friend.encryption_key_signature,
    )
    .ok_or_else(|| AppError::new(ErrorCode::Server).with("code", "bad_encryption_key"))?;
    encryption::close(&me, &to, &letter)?;
    let mut client_id = [0u8; 16];
    getrandom::fill(&mut client_id)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    let client_id = crate::friends::signature::hex(&client_id);
    let id = friends_store::save_mine(&st.db, key, &letter, &client_id, now_ms())?;
    let error = sync_now::send_stored(&st, &me, &friend, &letter, &client_id)
        .await
        .err();
    let message = friends_store::mine(&st.db, id)?
        .map(|(m, _)| m)
        .ok_or_else(|| AppError::new(ErrorCode::Internal).with("detail", "message lost"))?;
    Ok(SendResult { message, error })
}

#[tauri::command]
pub async fn friends_send(app: AppHandle, key: String, text: String) -> AppResult<SendResult> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "empty"));
    }
    send_message(&app, &key, Content::Text { text }).await
}

/// Invites to a game: sends the direct code that carries only the relay (`message_code`),
/// never the QR one with the IPs (plan D5).
#[tauri::command]
pub async fn friends_invite(app: AppHandle, key: String, code: String) -> AppResult<SendResult> {
    // Without the host's IPs, even if the screen sends the whole code.
    let code = crate::net::code::relay_only(code.trim())?;
    send_message(&app, &key, Content::Invitation { code }).await
}

/// Sends again one that failed (with the same `clientId`: the server does not duplicate it).
#[tauri::command]
pub async fn friends_retry(app: AppHandle, id: i64) -> AppResult<SendResult> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    let (m, client_id) =
        friends_store::mine(&st.db, id)?.ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
    let friend = st
        .friends
        .friends
        .lock()
        .ok()
        .and_then(|a| a.get(&m.friend).cloned())
        .ok_or_else(|| AppError::new(ErrorCode::Server).with("code", "not_friends"))?;
    friends_store::set_status(&st.db, &client_id, "pending")?;
    let letter = Letter {
        content: if m.kind == "invitation" {
            Content::Invitation { code: m.text }
        } else {
            Content::Text { text: m.text }
        },
        sent_at: m.sent,
    };
    let error = sync_now::send_stored(&st, &st.net.key(), &friend, &letter, &client_id)
        .await
        .err();
    let message = friends_store::mine(&st.db, id)?
        .map(|(m, _)| m)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
    Ok(SendResult { message, error })
}

/// The conversation with a friend (the last 50, or the 50 before `before`).
#[tauri::command]
pub fn friends_conversation(
    state: State<'_, AppState>,
    key: String,
    before: Option<i64>,
) -> AppResult<Vec<Message>> {
    friends_store::conversation(&state.db, &key, before, 50)
}

/// The conversation has been seen: it no longer counts as unread.
#[tauri::command]
pub fn friends_mark_read(app: AppHandle, key: String) -> AppResult<()> {
    let st = app.state::<AppState>();
    friends_store::mark_read(&st.db, &key)?;
    let mut e = st.friends.state();
    if let Some(a) = e.friends.iter_mut().find(|a| a.key == key) {
        a.unread = 0;
    }
    publish(&app, e);
    Ok(())
}

/// The safety number was checked (or is withdrawn). It also removes the changed key warning.
#[tauri::command]
pub fn friends_verify(app: AppHandle, key: String, verified: bool) -> AppResult<()> {
    let st = app.state::<AppState>();
    friends_store::verify(&st.db, &key, verified)?;
    let mut e = st.friends.state();
    if let Some(a) = e.friends.iter_mut().find(|a| a.key == key) {
        a.verified = verified;
        a.key_changed = false;
    }
    publish(&app, e);
    Ok(())
}

/// Sets (or removes, with empty) the name I see a friend with and my note about them, only on this
/// device. Returns the state with the change already applied.
#[tauri::command]
pub fn friends_personal(
    app: AppHandle,
    st: State<'_, AppState>,
    key: String,
    alias: String,
    note: String,
) -> AppResult<FriendsState> {
    let stored = friends_store::set_personal(&st.db, &key, &alias, &note)?;
    // For the notifications with the app closed (Android), which do not read the database.
    if cfg!(target_os = "android") {
        let all = friends_store::alias(&st.db)?;
        if let Err(e) = crate::friends::background::save_aliases(&st.paths.data, &all) {
            tracing::info!(code = ?e.code, "friends: the names for the notifications were not saved");
        }
    }
    let mut e = st.friends.state();
    if let Some(a) = e.friends.iter_mut().find(|a| a.key == key) {
        a.alias = stored.alias;
        a.note = stored.note;
    }
    publish(&app, e.clone());
    Ok(e)
}

/// Changes what my friends see of me: status, text and whether they see that I am in a game.
#[tauri::command]
pub async fn friends_status_set(app: AppHandle, status: MyStatus) -> AppResult<FriendsState> {
    let st = app.state::<AppState>();
    require_enabled(&st)?;
    presence::change(&app, status).await?;
    Ok(st.friends.state())
}

/// The app is being used (the screen says it every so often, while it is): without this, «away».
#[tauri::command]
pub fn friends_activity(state: State<'_, AppState>) {
    presence::used(&state);
}

/// "I am typing" to a friend: the server passes it on at once if they are connected. The
/// screen sends it at most every 3 s while typing; a failure does not matter.
#[tauri::command]
pub async fn friends_typing(app: AppHandle, key: String) {
    let st = app.state::<AppState>();
    if !is_active(&st) {
        return;
    }
    let me = st.net.key();
    if let Ok(c) = st.friends.client() {
        if let Err(e) = c.typing(&me, &key).await {
            tracing::debug!(code = ?e.code, "friends: could not report that we are typing");
        }
    }
}

/// The pace of `sync`: every 10 s with a chat open, every 60 s otherwise.
#[tauri::command]
pub fn friends_pace(state: State<'_, AppState>, chat_open: bool) {
    state.friends.pace(chat_open);
}

/// The texts of the system notifications, already translated (Rust writes no prose).
#[tauri::command]
pub fn friends_texts(st: State<'_, AppState>, texts: NoticeTexts) {
    // Also for the notifications with the app closed (`friends::background`), which lack the screen.
    if cfg!(target_os = "android") {
        if let Err(e) = crate::friends::background::save_texts(&st.paths.data, &texts) {
            tracing::info!(code = ?e.code, "friends: the notification texts were not saved");
        }
    }
    notifications::set_texts(texts);
}

/// The server's privacy policy, in the system browser (the web view does not go out to
/// the internet). The consent screen links to it (D0).
#[tauri::command]
pub fn friends_privacy(app: AppHandle, lang: String) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let url = crate::friends::client::page("/privacy", &lang);
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))
}
