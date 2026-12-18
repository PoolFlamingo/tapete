//! **Test against a real Tapete server** (plan D8). It does not run with the rest: it needs the
//! server running (`pnpm dev` in `tapete-server`, port 1530):
//!
//! ```text
//! TAPETE_SERVER=http://127.0.0.1:1530 cargo test --lib friends::server_tests -- --ignored
//! ```
//!
//! Two new identities introduce themselves, become friends, send each other an encrypted message and
//! invitation, collect them, confirm them and see the delivery receipt.

use base64::Engine;
use iroh::SecretKey;

use super::client::{base, FriendsClient, Hello};
use super::encryption::{self, Content, Letter};
use super::presence::{Announcement, FriendPresence, GameKind, GameSplit, Playing, Presence};

fn identity() -> SecretKey {
    let mut s = [0u8; 32];
    getrandom::fill(&mut s).unwrap();
    SecretKey::from_bytes(&s)
}

async fn sign_up(c: &FriendsClient, k: &SecretKey, nickname: &str) -> String {
    let (key, signature) = encryption::signed_key(k);
    c.hello(
        k,
        &Hello {
            nickname,
            platform: "linux",
            version: "4.1.0",
            encryption_key: &key,
            encryption_key_signature: &signature,
        },
    )
    .await
    .unwrap()
    .friend_code
}

#[tokio::test]
#[ignore]
async fn two_devices_become_friends_and_chat_encrypted() {
    let c = FriendsClient::create(base()).unwrap();
    let ana = identity();
    let bea = identity();
    let _ana_code = sign_up(&c, &ana, "Ana prueba").await;
    let bea_code = sign_up(&c, &bea, "Bea prueba").await;
    assert!(bea_code.starts_with("TAP-"));

    // Ana requests, Bea accepts.
    let r = c.request_friend(&ana, &bea_code).await.unwrap();
    assert_eq!(r.status, "pending");
    let s = c.sync(&bea, None).await.unwrap();
    let request = s.requests.incoming.first().expect("Ana's request").clone();
    assert_eq!(request.nickname, "Ana prueba");
    c.respond(&bea, &request.id, true).await.unwrap();

    // Ana sees Bea as a friend, with her encryption key signed.
    let s = c.sync(&ana, None).await.unwrap();
    let friend = s
        .friends
        .iter()
        .find(|f| f.nickname == "Bea prueba")
        .unwrap()
        .clone();
    let to = encryption::friend_key(
        &friend.key,
        &friend.encryption_key,
        &friend.encryption_key_signature,
    )
    .expect("Bea's key comes signed by Bea");

    // Ana writes and then invites.
    for (i, content) in [
        Content::Text {
            text: "hola 👋".into(),
        },
        Content::Invitation {
            code: "TP1-prueba".into(),
        },
    ]
    .into_iter()
    .enumerate()
    {
        let data = encryption::close(
            &ana,
            &to,
            &Letter {
                content,
                sent_at: 1,
            },
        )
        .unwrap();
        let client_id = format!("{i:032x}");
        c.send_message(&ana, &friend.key, &data, &client_id)
            .await
            .unwrap();
        // Retrying with the same id does not duplicate.
        c.send_message(&ana, &friend.key, &data, &client_id)
            .await
            .unwrap();
    }

    // Bea collects them, opens them and confirms them.
    let s = c.sync(&bea, None).await.unwrap();
    assert_eq!(s.messages.len(), 2, "no duplicates");
    let ana_friend = s
        .friends
        .iter()
        .find(|f| f.nickname == "Ana prueba")
        .unwrap();
    let from = encryption::friend_key(
        &ana_friend.key,
        &ana_friend.encryption_key,
        &ana_friend.encryption_key_signature,
    )
    .unwrap();
    let letters: Vec<Letter> = s
        .messages
        .iter()
        .map(|m| {
            let data = base64::engine::general_purpose::STANDARD
                .decode(&m.ciphertext)
                .unwrap();
            encryption::open(&bea, &from, &data).expect("it opens")
        })
        .collect();
    assert!(matches!(&letters[0].content, Content::Text { text } if text == "hola 👋"));
    assert!(matches!(&letters[1].content, Content::Invitation { code } if code == "TP1-prueba"));
    let ids: Vec<String> = s.messages.iter().map(|m| m.id.clone()).collect();
    c.to_acknowledge(&bea, &ids).await.unwrap();
    assert!(c.sync(&bea, None).await.unwrap().messages.is_empty());

    // Ana sees the two delivery receipts with their ids.
    let s = c.sync(&ana, None).await.unwrap();
    let mut delivered: Vec<String> = s
        .deliveries
        .iter()
        .filter_map(|d| d.client_id.clone())
        .collect();
    delivered.sort();
    assert_eq!(delivered, [format!("{:032x}", 0), format!("{:032x}", 1)]);

    // Cleanup: both are deleted from the server.
    c.delete_me(&ana).await.unwrap();
    c.delete_me(&bea).await.unwrap();
}

/// The notifications with the app closed (D4b): they notify once, without the text, and take
/// nothing (the messages stay there for when the app is opened).
#[tokio::test]
#[ignore]
async fn background_check_notifies_once_and_collects_nothing() {
    let c = FriendsClient::create(base()).unwrap();
    let ana = identity();
    let bea = identity();
    sign_up(&c, &ana, "Ana fondo").await;
    let bea_code = sign_up(&c, &bea, "Bea fondo").await;
    c.request_friend(&ana, &bea_code).await.unwrap();
    let s = c.sync(&bea, None).await.unwrap();
    c.respond(&bea, &s.requests.incoming[0].id, true)
        .await
        .unwrap();
    let s = c.sync(&ana, None).await.unwrap();
    let friend = s.friends[0].clone();
    let to = encryption::friend_key(
        &friend.key,
        &friend.encryption_key,
        &friend.encryption_key_signature,
    )
    .unwrap();
    let data = encryption::close(
        &ana,
        &to,
        &Letter {
            content: Content::Text {
                text: "no debe salir en el aviso".into(),
            },
            sent_at: 1,
        },
    )
    .unwrap();
    c.send_message(&ana, &friend.key, &data, &format!("{:032x}", 7))
        .await
        .unwrap();

    let dir = tempfile::tempdir().unwrap();
    super::background::save_texts(
        dir.path(),
        &super::notifications::NoticeTexts {
            title: "Tapete".into(),
            message_from: "Mensaje de {nickname}".into(),
            invitation_from: "{nickname} te invita".into(),
        },
    )
    .unwrap();
    let notices = super::background::check(dir.path(), &bea).await.unwrap();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].body, "Mensaje de Ana fondo");
    // The next round does not repeat.
    assert!(super::background::check(dir.path(), &bea)
        .await
        .unwrap()
        .is_empty());
    // And the message is still on the server for the app.
    assert_eq!(c.sync(&bea, None).await.unwrap().messages.len(), 1);

    c.delete_me(&ana).await.unwrap();
    c.delete_me(&bea).await.unwrap();
}

/// The statuses: the names both sides use are the same, and an invisible friend looks offline.
#[tokio::test]
#[ignore]
async fn a_friend_sees_the_status_and_never_that_one_is_invisible() {
    let c = FriendsClient::create(base()).unwrap();
    let ana = identity();
    let bea = identity();
    sign_up(&c, &ana, "Ana estado").await;
    let bea_code = sign_up(&c, &bea, "Bea estado").await;
    c.request_friend(&ana, &bea_code).await.unwrap();
    let s = c.sync(&bea, None).await.unwrap();
    c.respond(&bea, &s.requests.incoming[0].id, true)
        .await
        .unwrap();

    // With `/events` open: the game is only seen like that.
    let live = c.open_live(&ana).await.unwrap();
    let playing = Announcement {
        presence: Presence::Busy,
        text: Some("Busco mesa 🎲".into()),
        activity: Some(GameKind::Online),
        game_mode: Some(GameSplit::TwoVsTwo),
    };
    c.presence(&ana, &playing).await.unwrap();
    let s = c.sync(&bea, None).await.unwrap();
    let f = &s.friends[0];
    assert_eq!(
        FriendPresence::of(f.online, f.presence.as_deref()),
        FriendPresence::Busy
    );
    assert_eq!(f.status_text.as_deref(), Some("Busco mesa 🎲"));
    assert_eq!(
        Playing::read(f.activity.as_deref(), f.game_mode.as_deref()),
        Some(Playing {
            kind: GameKind::Online,
            mode: Some(GameSplit::TwoVsTwo)
        })
    );

    let hidden = Announcement {
        presence: Presence::Invisible,
        text: None,
        activity: None,
        game_mode: None,
    };
    c.presence(&ana, &hidden).await.unwrap();
    let seen = c.sync(&bea, None).await.unwrap().friends[0]
        .last_seen
        .clone();
    let mine = c.sync(&ana, None).await.unwrap();
    assert_eq!(mine.me.presence.as_deref(), Some("invisible"));
    let s = c.sync(&bea, None).await.unwrap();
    assert!(!s.friends[0].online);
    assert_eq!(s.friends[0].last_seen, seen, "the time does not move");
    assert_eq!(s.friends[0].activity, None);
    drop(live);

    c.delete_me(&ana).await.unwrap();
    c.delete_me(&bea).await.unwrap();
}
