//! **The `sync` loop** (plan D1): at once when a notice arrives through `/events` (`live.rs`),
//! every 60 s with the app open, every 10 s with a chat open if `/events` is not connected,
//! nothing in the background on the phone, and with a growing wait if the server fails.
//!
//! Each round: `hello` if the nickname, the version or the key changed; what my friends see of me
//! if it changed (`presence.rs`, always before `sync`, which shows me as connected); retries what was left
//! unsent; requests `sync`, decrypts and saves the messages, confirms them (`ack`: the server
//! deletes them), records the delivery receipts and leaves the state for the screen
//! (`friends://state`). New messages go in `friends://messages` (the keys of the friends who wrote).

use std::sync::atomic::Ordering;
use std::time::Duration;

use base64::Engine;
use iroh::SecretKey;
use tauri::{AppHandle, Emitter, Manager};

use super::client::{Hello, ServerFriend, Sync};
use super::encryption::{self, Content, Letter};
use super::presence::{self, FriendPresence, Playing};
use super::{now_ms, FriendView, FriendsState, NoticeView, RequestView};
use super::{ACTIVE, CODE, CURSOR, HELLO};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::{friends as friends_store, settings};

const NORMAL: Duration = Duration::from_secs(60);
const WITH_CHAT: Duration = Duration::from_secs(10);
const MAX_BACKOFF: Duration = Duration::from_secs(600);

pub fn is_active(st: &AppState) -> bool {
    settings::get(&st.db, ACTIVE).ok().flatten().as_deref() == Some("1")
}

fn nickname(app: &AppHandle) -> String {
    let a = crate::transfer::device_name(app);
    if a.trim().is_empty() {
        "Tapete".to_string()
    } else {
        a.chars().take(32).collect()
    }
}

/// A friends setting; empty is like not having it (that is how they are cleared on leaving or on
/// changing key).
fn read(st: &AppState, key: &str) -> AppResult<Option<String>> {
    Ok(settings::get(&st.db, key)?.filter(|v| !v.is_empty()))
}

/// `hello` if something of what is published changed (or it was never done).
async fn introduce_self(app: &AppHandle, st: &AppState, key: &SecretKey) -> AppResult<()> {
    let (encryption_hex, signature_hex) = encryption::signed_key(key);
    let nickname = nickname(app);
    let version = app.package_info().version.to_string();
    let fingerprint = format!(
        "{nickname}\n{version}\n{encryption_hex}\n{}",
        super::client::base()
    );
    if settings::get(&st.db, HELLO)?.as_deref() == Some(fingerprint.as_str())
        && read(st, CODE)?.is_some()
    {
        return Ok(());
    }
    let r = st
        .friends
        .client()?
        .hello(
            key,
            &Hello {
                nickname: &nickname,
                platform: super::client::platform(),
                version: &version,
                encryption_key: &encryption_hex,
                encryption_key_signature: &signature_hex,
            },
        )
        .await?;
    settings::set(&st.db, CODE, &r.friend_code)?;
    settings::set(&st.db, HELLO, &fingerprint)?;
    Ok(())
}

/// Sends (or sends again) an already saved message. `true` if the server has it.
pub(crate) async fn send_stored(
    st: &AppState,
    key: &SecretKey,
    friend: &ServerFriend,
    letter: &Letter,
    client_id: &str,
) -> AppResult<bool> {
    let Some(to) = encryption::friend_key(
        &friend.key,
        &friend.encryption_key,
        &friend.encryption_key_signature,
    ) else {
        friends_store::set_status(&st.db, client_id, "failed")?;
        return Err(AppError::new(ErrorCode::Server).with("code", "bad_encryption_key"));
    };
    let data = encryption::close(key, &to, letter)?;
    match st
        .friends
        .client()?
        .send_message(key, &friend.key, &data, client_id)
        .await
    {
        Ok(r) => {
            friends_store::mark_sent(&st.db, client_id, &r.id)?;
            Ok(true)
        }
        // No network: it stays pending and the next round retries it.
        Err(e) if e.code == ErrorCode::Network => Ok(false),
        // The server said no (you are not friends, inbox full…): it is not retried on its own.
        Err(e) => {
            friends_store::set_status(&st.db, client_id, "failed")?;
            Err(e)
        }
    }
}

fn letter_of(m: &friends_store::Message) -> Letter {
    Letter {
        content: if m.kind == "invitation" {
            Content::Invitation {
                code: m.text.clone(),
            }
        } else {
            Content::Text {
                text: m.text.clone(),
            }
        },
        sent_at: m.sent,
    }
}

/// What is done with a `sync` response: returns the friends with new messages and the
/// ids that have to be confirmed.
pub(crate) fn process(
    st: &AppState,
    key: &SecretKey,
    s: &Sync,
) -> AppResult<(Vec<String>, Vec<String>)> {
    let mut new_ones: Vec<String> = Vec::new();
    let mut to_acknowledge = Vec::new();
    for m in &s.messages {
        to_acknowledge.push(m.id.clone());
        let Some(friend) = s.friends.iter().find(|f| f.key == m.from) else {
            continue;
        };
        let Some(from) = encryption::friend_key(
            &friend.key,
            &friend.encryption_key,
            &friend.encryption_key_signature,
        ) else {
            tracing::warn!(
                "friends: message from someone whose encryption key is not properly signed"
            );
            continue;
        };
        let Ok(data) = base64::engine::general_purpose::STANDARD.decode(&m.ciphertext) else {
            continue;
        };
        let Some(letter) = encryption::open(key, &from, &data) else {
            tracing::warn!("friends: a message could not be opened (altered or from another key)");
            continue;
        };
        if friends_store::save_received(&st.db, &m.from, &letter, &m.id, now_ms())?
            && !new_ones.contains(&m.from)
        {
            new_ones.push(m.from.clone());
        }
    }
    for e in &s.deliveries {
        if let Some(c) = &e.client_id {
            friends_store::set_status(&st.db, c, "delivered")?;
        }
    }
    Ok((new_ones, to_acknowledge))
}

/// The state for the screen from the last response.
pub(crate) fn view(st: &AppState, key: &SecretKey, s: &Sync) -> AppResult<FriendsState> {
    let unread = friends_store::unread(&st.db)?;
    let personal = friends_store::personal(&st.db)?;
    let me = signature_hex(key);
    let (my_encryption, _) = encryption::signed_key(key);
    let mut friends = Vec::new();
    for f in &s.friends {
        let valid = encryption::friend_key(&f.key, &f.encryption_key, &f.encryption_key_signature)
            .is_some();
        let trust = if valid {
            friends_store::record_key(&st.db, &f.key, &f.encryption_key)?
        } else {
            friends_store::Trust::default()
        };
        friends.push(FriendView {
            key: f.key.clone(),
            nickname: f.nickname.clone(),
            alias: personal.get(&f.key).and_then(|p| p.alias.clone()),
            note: personal.get(&f.key).and_then(|p| p.note.clone()),
            presence: FriendPresence::of(f.online, f.presence.as_deref()),
            status_text: f.status_text.clone().filter(|t| !t.is_empty()),
            game: Playing::read(f.activity.as_deref(), f.game_mode.as_deref()),
            seen: f.last_seen.clone(),
            key_valid: valid,
            verified: trust.verified,
            key_changed: trust.changed,
            safety_number: encryption::safety_number_of(
                (&me, &my_encryption),
                (&f.key, &f.encryption_key),
            ),
            unread: unread.get(&f.key).copied().unwrap_or(0),
        });
    }
    let request = |r: &super::client::ServerRequest| RequestView {
        id: r.id.clone(),
        key: r.key.clone(),
        nickname: r.nickname.clone(),
        created: r.created_at.clone(),
    };
    Ok(FriendsState {
        active: true,
        code: Some(s.me.friend_code.clone()).filter(|c| !c.is_empty()),
        key: me,
        me: presence::mine(st),
        away: presence::away_by_itself(st),
        friends,
        incoming: s.requests.incoming.iter().map(request).collect(),
        outgoing: s.requests.outgoing.iter().map(request).collect(),
        blocked: s.blocked.clone(),
        notices: s
            .notices
            .iter()
            .map(|a| NoticeView {
                id: a.id.clone(),
                level: a.level.clone(),
                texts: a.text.clone(),
            })
            .collect(),
        error: None,
        synced_at: Some(now_ms()),
    })
}

pub(crate) fn signature_hex(key: &SecretKey) -> String {
    super::signature::hex(key.public().as_bytes())
}

/// What the screen sees without having synced yet (or after leaving).
pub fn initial_state(st: &AppState) -> FriendsState {
    FriendsState {
        active: is_active(st),
        code: read(st, CODE).ok().flatten(),
        key: signature_hex(&st.net.key()),
        me: presence::mine(st),
        away: presence::away_by_itself(st),
        ..FriendsState::default()
    }
}

pub(crate) fn publish(app: &AppHandle, mut e: FriendsState) {
    if let Some(st) = app.try_state::<AppState>() {
        e.me = presence::mine(&st);
        e.away = presence::away_by_itself(&st);
        if let Ok(mut g) = st.friends.state.lock() {
            *g = e.clone();
        }
    }
    let _ = app.emit("friends://state", e);
}

/// A whole round. Returns the friends who wrote something new.
pub async fn sync_now(app: &AppHandle) -> AppResult<Vec<String>> {
    let st = app.state::<AppState>();
    if !is_active(&st) {
        return Ok(Vec::new());
    }
    let _turn_guard = st.friends.turn.lock().await;
    let key = st.net.key();
    introduce_self(app, &st, &key).await?;
    presence::announce_first(&st, &key).await?;

    // What was left unsent for lack of network.
    let pending = friends_store::pending(&st.db)?;
    if !pending.is_empty() {
        let friends = st
            .friends
            .friends
            .lock()
            .map(|a| a.clone())
            .unwrap_or_default();
        for (m, client_id) in pending {
            if let Some(a) = friends.get(&m.friend) {
                let _ = send_stored(&st, &key, a, &letter_of(&m), &client_id).await;
            }
        }
    }

    let mut new_ones: Vec<String> = Vec::new();
    let mut cursor = read(&st, CURSOR)?;
    let mut last: Option<Sync> = None;
    // With more than 100 pending, the server says `moreMessages`: more are requested after confirming.
    for _ in 0..10 {
        let s = st.friends.client()?.sync(&key, cursor.as_deref()).await?;
        if let Ok(mut a) = st.friends.friends.lock() {
            *a = s
                .friends
                .iter()
                .map(|f| (f.key.clone(), f.clone()))
                .collect();
        }
        let (n, to_acknowledge) = process(&st, &key, &s)?;
        for k in n {
            if !new_ones.contains(&k) {
                new_ones.push(k);
            }
        }
        if !to_acknowledge.is_empty() {
            st.friends
                .client()?
                .to_acknowledge(&key, &to_acknowledge)
                .await?;
        }
        settings::set(&st.db, CURSOR, &s.cursor)?;
        cursor = Some(s.cursor.clone());
        let more = s.more_messages;
        last = Some(s);
        if !more {
            break;
        }
    }
    if let Some(s) = last {
        publish(app, view(&st, &key, &s)?);
    }
    if !new_ones.is_empty() {
        let _ = app.emit("friends://messages", &new_ones);
        super::notifications::new_messages(app, &new_ones);
    }
    Ok(new_ones)
}

/// The app's identity has changed (`net_identity_import`): to the server it is another
/// person, with their code, their friends and their cursor. What belongs to the previous key is
/// forgotten (the saved conversations stay) and it introduces itself again in the next round.
pub async fn key_replaced(app: &AppHandle) -> AppResult<()> {
    let st = app.state::<AppState>();
    // After the round in progress, which still writes the previous key's cursor.
    let _turn_guard = st.friends.turn.lock().await;
    for k in [CODE, CURSOR, HELLO] {
        settings::set(&st.db, k, "")?;
    }
    presence::forget_told(&st).await;
    if let Ok(mut a) = st.friends.friends.lock() {
        a.clear();
    }
    publish(app, initial_state(&st));
    // `/events` is signed with the key: it opens again with the new one.
    st.friends.cut_off.notify_waiters();
    st.friends.now_please();
    Ok(())
}

/// Starts the loop (and the live listener) if the person accepted using the server and it is not
/// already running.
pub fn start(app: AppHandle) {
    super::live::start(app.clone());
    presence::start(app.clone());
    let st = app.state::<AppState>();
    if !is_active(&st) || st.friends.running.swap(true, Ordering::SeqCst) {
        return;
    }
    // With the app closed, WorkManager (D4b). Scheduling it again does not duplicate it.
    if let Err(e) = crate::android::friend_notifications(&app, Some(&st.paths.data)) {
        tracing::info!(code = ?e.code, "friends: the background notifications were not scheduled");
    }
    tauri::async_runtime::spawn(async move {
        let mut failures: u32 = 0;
        let mut wait = Duration::ZERO;
        loop {
            {
                let st = app.state::<AppState>();
                tokio::select! {
                    _ = tokio::time::sleep(wait) => {}
                    _ = st.friends.wake.notified() => {}
                }
                if !is_active(&st) {
                    st.friends.running.store(false, Ordering::SeqCst);
                    return;
                }
                if st.friends.in_background.load(Ordering::SeqCst) {
                    wait = NORMAL;
                    continue;
                }
            }
            let r = sync_now(&app).await;
            let st = app.state::<AppState>();
            match r {
                Ok(_) => {
                    failures = 0;
                    // With `/events` connected, new things arrive at once: no need to hurry.
                    wait = if st.friends.chat_open.load(Ordering::SeqCst)
                        && !st.friends.live_connected.load(Ordering::SeqCst)
                    {
                        WITH_CHAT
                    } else {
                        NORMAL
                    };
                }
                Err(e) => {
                    failures = failures.saturating_add(1);
                    // 60 s, 120 s, 240 s, 480 s and then 10 min.
                    wait = NORMAL
                        .saturating_mul(1 << failures.min(5).saturating_sub(1))
                        .min(MAX_BACKOFF);
                    tracing::info!(code = ?e.code, ?wait, "friends: sync failed");
                    let mut current = st.friends.state();
                    current.active = true;
                    current.error = Some(e);
                    publish(&app, current);
                }
            }
        }
    });
}
