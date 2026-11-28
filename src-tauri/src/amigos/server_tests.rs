//! **Prueba contra un servidor de Tapete de verdad** (plan D8). No va con el resto: necesita el
//! servidor corriendo (`pnpm dev` en `tapete-server`, puerto 1530):
//!
//! ```text
//! PB_TAPETE=http://127.0.0.1:1530 cargo test --lib amigos::pruebas_servidor -- --ignored
//! ```
//!
//! Dos identidades nuevas se presentan, se hacen amigas, se mandan un mensaje y una invitación
//! cifrados, los recogen, los confirman y ven el acuse de entrega.

use base64::Engine;
use iroh::SecretKey;

use super::client::{base, FriendsClient, Hello};
use super::encryption::{self, Content, Letter};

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

    // Ana pide, Bea acepta.
    let r = c.request_friend(&ana, &bea_code).await.unwrap();
    assert_eq!(r.status, "pending");
    let s = c.sync(&bea, None).await.unwrap();
    let request = s
        .requests
        .incoming
        .first()
        .expect("la solicitud de Ana")
        .clone();
    assert_eq!(request.nickname, "Ana prueba");
    c.respond(&bea, &request.id, true).await.unwrap();

    // Ana ve a Bea de amiga, con su clave de cifrado firmada.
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
    .expect("la clave de Bea viene firmada por Bea");

    // Ana escribe y luego invita.
    for (i, content) in [
        Content::Text {
            text: "hola 👋".into(),
        },
        Content::Invitation {
            code: "PB1-prueba".into(),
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
        // Reintentar con el mismo id no duplica.
        c.send_message(&ana, &friend.key, &data, &client_id)
            .await
            .unwrap();
    }

    // Bea los recoge, los abre y los confirma.
    let s = c.sync(&bea, None).await.unwrap();
    assert_eq!(s.messages.len(), 2, "sin duplicados");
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
    let cards: Vec<Letter> = s
        .messages
        .iter()
        .map(|m| {
            let data = base64::engine::general_purpose::STANDARD
                .decode(&m.ciphertext)
                .unwrap();
            encryption::open(&bea, &from, &data).expect("se abre")
        })
        .collect();
    assert!(matches!(&cards[0].content, Content::Text { text: texto } if texto == "hola 👋"));
    assert!(
        matches!(&cards[1].content, Content::Invitation { code: codigo } if codigo == "PB1-prueba")
    );
    let ids: Vec<String> = s.messages.iter().map(|m| m.id.clone()).collect();
    c.to_acknowledge(&bea, &ids).await.unwrap();
    assert!(c.sync(&bea, None).await.unwrap().messages.is_empty());

    // Ana ve los dos acuses de entrega con sus ids.
    let s = c.sync(&ana, None).await.unwrap();
    let mut delivered: Vec<String> = s
        .deliveries
        .iter()
        .filter_map(|d| d.client_id.clone())
        .collect();
    delivered.sort();
    assert_eq!(delivered, [format!("{:032x}", 0), format!("{:032x}", 1)]);

    // Limpieza: las dos se borran del servidor.
    c.delete_me(&ana).await.unwrap();
    c.delete_me(&bea).await.unwrap();
}

/// Los avisos con la app cerrada (D4b): avisan una vez, sin el texto, y no se llevan nada (los
/// mensajes siguen ahí para cuando se abra la app).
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
            message_from: "Mensaje de {apodo}".into(),
            invitation_from: "{apodo} te invita".into(),
        },
    )
    .unwrap();
    let notices = super::background::check(dir.path(), &bea).await.unwrap();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].body, "Mensaje de Ana fondo");
    // La siguiente vuelta no repite.
    assert!(super::background::check(dir.path(), &bea)
        .await
        .unwrap()
        .is_empty());
    // Y el mensaje sigue en el servidor para la app.
    assert_eq!(c.sync(&bea, None).await.unwrap().messages.len(), 1);

    c.delete_me(&ana).await.unwrap();
    c.delete_me(&bea).await.unwrap();
}
