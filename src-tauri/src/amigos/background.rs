//! **Avisos con la app cerrada** (plan Tapete, D4b): en Android, WorkManager despierta cada ~15
//! minutos el `Worker` de `plugins/android-extra` (`AvisosAmigos.kt`), que abre la clave con el
//! cofre del Keystore y llama aquí por JNI (`Nativo.comprobar`).
//!
//! 🛑 Aquí **solo se mira**: `GET /sync` sin cursor, sin `ack` y sin tocar la base de datos. Los
//! mensajes se quedan en el servidor hasta que la app se abre y los recoge como siempre (el
//! bucle de `sincronizar.rs`); por eso un aviso de aquí nunca se pierde ni se duplica en la
//! conversación. Se descifra solo para saber si es un mensaje o una invitación: el aviso es
//! «Mensaje de <apodo>», **nunca** el texto.
//!
//! Lo que se comparte con la app, en `app_data_dir/amigos/`:
//! - `textos-avisos.json`: los textos ya traducidos que manda la pantalla (`amigos_textos`). Rust
//!   no escribe prosa: sin ellos no se avisa.
//! - `alias.json`: los nombres que la persona puso a sus amigos (`amigos_alias`), que salen en el
//!   aviso en lugar del suyo, como con la app abierta.
//! - `avisados.json`: los ids de los mensajes ya avisados que siguen en el servidor (así un
//!   mensaje sin recoger no avisa cada 15 minutos).

use std::collections::BTreeMap;
use std::path::Path;

use base64::Engine;
use iroh::SecretKey;
use serde::{Deserialize, Serialize};

use super::client::{FriendsClient, Sync};
use super::encryption::{self, Content};
use super::notifications::{body, NoticeTexts};
use crate::error::{AppError, AppResult, ErrorCode};

const FOLDER: &str = "amigos";
const TEXTS: &str = "textos-avisos.json";
const NOTIFIED: &str = "avisados.json";
const ALIAS: &str = "alias.json";

/// Un aviso para el sistema, ya escrito.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemNotification {
    /// La identidad del amigo: un aviso por amigo (el siguiente sustituye al anterior).
    #[serde(rename = "amigo")]
    pub friend: String,
    #[serde(rename = "titulo")]
    pub title: String,
    #[serde(rename = "cuerpo")]
    pub body: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Notified {
    ids: Vec<String>,
}

/// Guarda los textos de los avisos para cuando la app esté cerrada.
pub fn save_texts(data: &Path, t: &NoticeTexts) -> AppResult<()> {
    let folder = data.join(FOLDER);
    std::fs::create_dir_all(&folder)?;
    let json =
        serde_json::to_vec(t).map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    std::fs::write(folder.join(TEXTS), json)?;
    Ok(())
}

/// Guarda los nombres puestos a los amigos para cuando la app esté cerrada.
pub fn save_aliases(data: &Path, alias: &BTreeMap<String, String>) -> AppResult<()> {
    let folder = data.join(FOLDER);
    std::fs::create_dir_all(&folder)?;
    let json = serde_json::to_vec(alias)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    std::fs::write(folder.join(ALIAS), json)?;
    Ok(())
}

fn read<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
}

/// Lo que hay que avisar de esta respuesta de `sync`, y los ids que quedan avisados (solo los que
/// siguen en el servidor, así la lista nunca crece más que lo que hay sin recoger).
pub(crate) fn notifications_for(
    key: &SecretKey,
    s: &Sync,
    texts: &NoticeTexts,
    alias: &BTreeMap<String, String>,
    notified: &[String],
) -> (Vec<SystemNotification>, Vec<String>) {
    // Por amigo, si lo último nuevo es una invitación (como `avisar::mensajes_nuevos`).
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
        // Lo que no se abre no se avisa (la app lo descartará igual al recogerlo).
        let Some(card) = encryption::open(key, &from, &bytes) else {
            continue;
        };
        remaining.push(m.id.clone());
        let invitation = matches!(card.content, Content::Invitation { .. });
        match per_friend.iter_mut().find(|(k, _)| *k == m.from) {
            Some(p) => p.1 = invitation,
            None => per_friend.push((m.from.clone(), invitation)),
        }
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

/// Una vuelta en segundo plano: mira el servidor y devuelve los avisos que hay que enseñar.
pub async fn check(data: &Path, key: &SecretKey) -> AppResult<Vec<SystemNotification>> {
    let folder = data.join(FOLDER);
    let Some(texts) = read::<NoticeTexts>(&folder.join(TEXTS)) else {
        return Ok(Vec::new());
    };
    let notified = read::<Notified>(&folder.join(NOTIFIED)).unwrap_or_default();
    let s = FriendsClient::create(super::client::base())?
        .sync(key, None)
        .await?;
    let alias = read::<BTreeMap<String, String>>(&folder.join(ALIAS)).unwrap_or_default();
    let (notices, remaining) = notifications_for(key, &s, &texts, &alias, &notified.ids);
    if remaining != notified.ids {
        let json = serde_json::to_vec(&Notified { ids: remaining }).unwrap_or_default();
        std::fs::write(folder.join(NOTIFIED), json)?;
    }
    Ok(notices)
}

/// La entrada desde Kotlin: `Nativo.comprobar(datos, clave)` → JSON con los avisos, o `null` si
/// algo falló (se vuelve a probar en la siguiente vuelta).
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_estigio_proxybuilder_extra_Nativo_comprobar<'l>(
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
    // Un pánico no puede cruzar a Java: se queda en `null`.
    let r = std::panic::catch_unwind(|| {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()?;
        match rt.block_on(check(Path::new(&data), &key)) {
            Ok(a) => serde_json::to_string(&a).ok(),
            Err(e) => {
                tracing::info!(codigo = ?e.code, "amigos: la comprobación en segundo plano falló");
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
            message_from: "Mensaje de {apodo}".into(),
            invitation_from: "{apodo} te invita a una partida".into(),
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
                        code: "PB1-x".into(),
                    },
                ),
            ],
        );
        let (notices, remaining) = notifications_for(&me, &s, &texts(), &BTreeMap::new(), &[]);
        let bodies: Vec<_> = notices.iter().map(|a| a.body.as_str()).collect();
        assert_eq!(bodies, ["Mensaje de Ana", "Bea te invita a una partida"]);
        assert!(notices.iter().all(|a| !a.body.contains("secreto")));
        assert_eq!(remaining, ["1", "2", "3"]);

        // La siguiente vuelta, con lo mismo sin recoger, no avisa otra vez.
        let (notices, remaining2) =
            notifications_for(&me, &s, &texts(), &BTreeMap::new(), &remaining);
        assert!(notices.is_empty());
        assert_eq!(remaining2, remaining);

        // Lo recogido por la app (ya no está en el servidor) sale de la lista.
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
        // Cifrado para otra persona: no se abre con mi clave.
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
        // Sin `textos-avisos.json` no llega a llamar al servidor.
        let r = rt.block_on(check(dir.path(), &SecretKey::generate()));
        assert_eq!(r.unwrap(), Vec::new());
        save_texts(dir.path(), &texts()).unwrap();
        assert!(dir.path().join("amigos/textos-avisos.json").exists());
    }
}
