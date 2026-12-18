//! **Notifications with the app closed** (Tapete plan, D4b): on Android, WorkManager wakes the
//! `Worker` of `plugins/android-extra` (`FriendNotificationsWorker.kt`) every ~15 minutes; it opens the key with
//! the Keystore vault and calls here through JNI (`NativeBridge.checkNotifications`).
//!
//! 🛑 Here we **only look**: `GET /sync` without a cursor, without `ack` and without touching the
//! database. The messages stay on the server until the app opens and collects them as usual (the
//! loop of `sync_now.rs`); that is why a notification from here is never lost or duplicated in the
//! conversation. It is decrypted only to know whether it is a message or an invitation: the
//! notification is "Message from <nickname>", **never** the text.
//!
//! What is shared with the app, in `app_data_dir/friends/` (see `data_folders`):
//! - `notification-texts.json`: the already translated texts the screen sends (`friends_texts`). Rust
//!   writes no prose: without them nothing is notified.
//! - `aliases.json`: the names the person gave their friends (`friend_aliases`), which appear in the
//!   notification instead of theirs, as with the app open.
//! - `notified.json`: the ids of the already notified messages still on the server (so that an
//!   uncollected message does not notify every 15 minutes).

use std::collections::BTreeMap;
use std::path::Path;

use base64::Engine;
use iroh::SecretKey;
use serde::{Deserialize, Serialize};

use super::client::{FriendsClient, Sync};
use super::encryption::{self, Content};
use super::notifications::{body, NoticeTexts};
use crate::data_folders;
use crate::error::{AppError, AppResult, ErrorCode};

pub(crate) const TEXTS: &str = "notification-texts.json";
pub(crate) const NOTIFIED: &str = "notified.json";
pub(crate) const ALIAS: &str = "aliases.json";

/// Where the files the background check reads are kept.
pub(crate) fn folder(data: &Path) -> std::path::PathBuf {
    data_folders::folder(data, data_folders::FRIENDS)
}

/// One of those files, with its 4.1 name while the app has not renamed it yet.
fn file(data: &Path, name: &str) -> std::path::PathBuf {
    data_folders::entry(data, data_folders::FRIENDS, name)
}

/// A notification for the system, already written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemNotification {
    /// The friend's identity: one notification per friend (the next one replaces the previous one).
    pub friend: String,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Notified {
    pub(crate) ids: Vec<String>,
}

/// Saves the notification texts for when the app is closed.
pub fn save_texts(data: &Path, t: &NoticeTexts) -> AppResult<()> {
    std::fs::create_dir_all(folder(data))?;
    let json =
        serde_json::to_vec(t).map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    std::fs::write(file(data, TEXTS), json)?;
    Ok(())
}

/// Saves the names given to friends for when the app is closed.
pub fn save_aliases(data: &Path, alias: &BTreeMap<String, String>) -> AppResult<()> {
    std::fs::create_dir_all(folder(data))?;
    let json = serde_json::to_vec(alias)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    std::fs::write(file(data, ALIAS), json)?;
    Ok(())
}

pub(crate) fn read<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
}

/// What has to be notified from this `sync` response, and the ids left as notified (only those
/// still on the server, so the list never grows beyond what is uncollected).
pub(crate) fn notifications_for(
    key: &SecretKey,
    s: &Sync,
    texts: &NoticeTexts,
    alias: &BTreeMap<String, String>,
    notified: &[String],
) -> (Vec<SystemNotification>, Vec<String>) {
    // Per friend, whether the latest new thing is an invitation (like `notifications::new_messages`).
    let mut per_friend: Vec<(String, bool)> = Vec::new();
    let mut remaining = Vec::new();
    for m in &s.messages {
        if notified.contains(&m.id) {
            remaining.push(m.id.clone());
            continue;
        }
        let Some(friend) = s.friends.iter().find(|f| f.key == m.from) else {
            continue;
        };
        let Some(from) = encryption::friend_key(
            &friend.key,
            &friend.encryption_key,
            &friend.encryption_key_signature,
        ) else {
            continue;
        };
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(&m.ciphertext) else {
            continue;
        };
        // What does not open is not notified (the app will discard it anyway when collecting it).
        let Some(letter) = encryption::open(key, &from, &bytes) else {
            continue;
        };
        remaining.push(m.id.clone());
        let invitation = matches!(letter.content, Content::Invitation { .. });
        match per_friend.iter_mut().find(|(k, _)| *k == m.from) {
            Some(p) => p.1 = invitation,
            None => per_friend.push((m.from.clone(), invitation)),
        }
    }
    // «Do not disturb»: they count as notified, so that they do not all come out on leaving it.
    if s.me.presence.as_deref() == Some("busy") {
        return (Vec::new(), remaining);
    }
    let notices = per_friend
        .into_iter()
        .filter_map(|(k, invitation)| {
            let nickname = match alias.get(&k) {
                Some(a) => a,
                None => &s.friends.iter().find(|f| f.key == k)?.nickname,
            };
            Some(SystemNotification {
                title: texts.title.clone(),
                body: body(texts, nickname, invitation),
                friend: k,
            })
        })
        .collect();
    (notices, remaining)
}

/// One background round: looks at the server and returns the notifications to show.
pub async fn check(data: &Path, key: &SecretKey) -> AppResult<Vec<SystemNotification>> {
    let Some(texts) = read::<NoticeTexts>(&file(data, TEXTS)) else {
        return Ok(Vec::new());
    };
    let notified = read::<Notified>(&file(data, NOTIFIED)).unwrap_or_default();
    let s = FriendsClient::create(super::client::base())?
        .sync(key, None)
        .await?;
    let alias = read::<BTreeMap<String, String>>(&file(data, ALIAS)).unwrap_or_default();
    let (notices, remaining) = notifications_for(key, &s, &texts, &alias, &notified.ids);
    if remaining != notified.ids {
        let json = serde_json::to_vec(&Notified { ids: remaining }).unwrap_or_default();
        std::fs::write(file(data, NOTIFIED), json)?;
    }
    Ok(notices)
}

/// The entry point from Kotlin: `NativeBridge.checkNotifications(dataDir, key)` → JSON with the notifications, or
/// `null` if something failed (it is tried again in the next round).
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_estigio_tapete_extra_NativeBridge_checkNotifications<'l>(
    mut env: jni::JNIEnv<'l>,
    _class: jni::objects::JClass<'l>,
    data: jni::objects::JString<'l>,
    key: jni::objects::JByteArray<'l>,
) -> jni::sys::jstring {
    let Ok(data) = env.get_string(&data).map(String::from) else {
        return std::ptr::null_mut();
    };
    let Ok(mut bytes) = env.convert_byte_array(&key) else {
        return std::ptr::null_mut();
    };
    let key = <[u8; 32]>::try_from(bytes.as_slice())
        .ok()
        .map(|b| SecretKey::from_bytes(&b));
    bytes.fill(0);
    let Some(key) = key else {
        return std::ptr::null_mut();
    };
    // A panic cannot cross into Java: it stays as `null`.
    let r = std::panic::catch_unwind(|| {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()?;
        match rt.block_on(check(Path::new(&data), &key)) {
            Ok(a) => serde_json::to_string(&a).ok(),
            Err(e) => {
                tracing::info!(code = ?e.code, "friends: the background check failed");
                None
            }
        }
    });
    match r.ok().flatten().and_then(|j| env.new_string(j).ok()) {
        Some(s) => s.into_raw(),
        None => std::ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::client::{ServerFriend, ServerMessage};
    use super::super::encryption::Letter;
    use super::*;

    fn texts() -> NoticeTexts {
        NoticeTexts {
            title: "Tapete".into(),
            message_from: "Mensaje de {nickname}".into(),
            invitation_from: "{nickname} te invita a una partida".into(),
        }
    }

    fn friend(key: &SecretKey, nickname: &str) -> ServerFriend {
        let (encryption_hex, signature_hex) = encryption::signed_key(key);
        ServerFriend {
            key: super::super::sync_now::signature_hex(key),
            nickname: nickname.into(),
            encryption_key: encryption_hex,
            encryption_key_signature: signature_hex,
            online: false,
            presence: None,
            status_text: None,
            activity: None,
            game_mode: None,
            last_seen: None,
        }
    }

    fn message(id: &str, from: &SecretKey, to: &SecretKey, content: Content) -> ServerMessage {
        let (encryption_hex, signature_hex) = encryption::signed_key(to);
        let destination = encryption::friend_key(
            &super::super::sync_now::signature_hex(to),
            &encryption_hex,
            &signature_hex,
        )
        .unwrap();
        let data = encryption::close(
            from,
            &destination,
            &Letter {
                content,
                sent_at: 1,
            },
        )
        .unwrap();
        ServerMessage {
            id: id.into(),
            from: super::super::sync_now::signature_hex(from),
            ciphertext: base64::engine::general_purpose::STANDARD.encode(data),
        }
    }

    fn sync(friends: Vec<ServerFriend>, messages: Vec<ServerMessage>) -> Sync {
        Sync {
            friends,
            messages,
            ..Sync::default()
        }
    }

    #[test]
    fn notifies_once_per_friend_without_text_or_repeats() {
        let me = SecretKey::generate();
        let ana = SecretKey::generate();
        let bea = SecretKey::generate();
        let text = |t: &str| Content::Text { text: t.into() };
        let s = sync(
            vec![friend(&ana, "Ana"), friend(&bea, "Bea")],
            vec![
                message("1", &ana, &me, text("secreto")),
                message("2", &ana, &me, text("otro secreto")),
                message(
                    "3",
                    &bea,
                    &me,
                    Content::Invitation {
                        code: "TP1-x".into(),
                    },
                ),
            ],
        );
        let (notices, remaining) = notifications_for(&me, &s, &texts(), &BTreeMap::new(), &[]);
        let bodies: Vec<_> = notices.iter().map(|a| a.body.as_str()).collect();
        assert_eq!(bodies, ["Mensaje de Ana", "Bea te invita a una partida"]);
        assert!(notices.iter().all(|a| !a.body.contains("secreto")));
        assert_eq!(remaining, ["1", "2", "3"]);

        // The next round, with the same thing uncollected, does not notify again.
        let (notices, remaining2) =
            notifications_for(&me, &s, &texts(), &BTreeMap::new(), &remaining);
        assert!(notices.is_empty());
        assert_eq!(remaining2, remaining);

        // What the app collected (no longer on the server) leaves the list.
        let s = sync(
            vec![friend(&ana, "Ana")],
            vec![message("4", &ana, &me, text("hola"))],
        );
        let (notices, remaining) =
            notifications_for(&me, &s, &texts(), &BTreeMap::new(), &remaining);
        assert_eq!(notices.len(), 1);
        assert_eq!(remaining, ["4"]);
    }

    #[test]
    fn do_not_disturb_notifies_nothing_then_or_later() {
        let me = SecretKey::generate();
        let ana = SecretKey::generate();
        let mut s = sync(
            vec![friend(&ana, "Ana")],
            vec![message("1", &ana, &me, Content::Text { text: "x".into() })],
        );
        s.me.presence = Some("busy".into());
        let (notices, remaining) = notifications_for(&me, &s, &texts(), &BTreeMap::new(), &[]);
        assert!(notices.is_empty());
        assert_eq!(remaining, ["1"]);
        s.me.presence = Some("online".into());
        let (notices, _) = notifications_for(&me, &s, &texts(), &BTreeMap::new(), &remaining);
        assert!(notices.is_empty());
    }

    #[test]
    fn notification_uses_the_name_i_gave() {
        let me = SecretKey::generate();
        let ana = SecretKey::generate();
        let s = sync(
            vec![friend(&ana, "Ana")],
            vec![message("1", &ana, &me, Content::Text { text: "x".into() })],
        );
        let alias = BTreeMap::from([(
            super::super::sync_now::signature_hex(&ana),
            "Mi hermana".to_string(),
        )]);
        let (notices, _) = notifications_for(&me, &s, &texts(), &alias, &[]);
        assert_eq!(notices[0].body, "Mensaje de Mi hermana");
    }

    #[test]
    fn undecryptable_messages_do_not_notify() {
        let me = SecretKey::generate();
        let ana = SecretKey::generate();
        let other = SecretKey::generate();
        // Encrypted for someone else: it does not open with my key.
        let s = sync(
            vec![friend(&ana, "Ana")],
            vec![message(
                "1",
                &ana,
                &other,
                Content::Text { text: "x".into() },
            )],
        );
        let (notices, remaining) = notifications_for(&me, &s, &texts(), &BTreeMap::new(), &[]);
        assert!(notices.is_empty());
        assert!(remaining.is_empty());
    }

    #[test]
    fn without_screen_texts_nothing_notifies() {
        let dir = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        // Without `notification-texts.json` it does not even call the server.
        let r = rt.block_on(check(dir.path(), &SecretKey::generate()));
        assert_eq!(r.unwrap(), Vec::new());
        save_texts(dir.path(), &texts()).unwrap();
        assert!(dir.path().join("friends/notification-texts.json").exists());
    }
}
