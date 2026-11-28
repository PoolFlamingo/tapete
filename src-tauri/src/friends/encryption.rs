//! **Mensajes cifrados de extremo a extremo** entre amigos (plan Tapete, Fase D2). El servidor
//! guarda y reparte bytes que no puede leer.
//!
//! - **La clave de cifrado** es una X25519 que se **deriva** de la semilla ed25519 de la
//!   identidad (HKDF-SHA256, sal vacía, `info = "tapete/cifrado/v1"`): va siempre con la
//!   identidad (exportar e importar la identidad la lleva) y en Android queda bajo el mismo
//!   sellado del Keystore. Se publica firmada con la ed25519 (`TAPETE-v1-cifrado\n<hex>`) y la
//!   del amigo se comprueba (`verify_strict`) antes de usarla.
//! - **Cada mensaje**: `crypto_box` (X25519 + XSalsa20-Poly1305, el de libsodium) entre las dos
//!   claves, con un nonce aleatorio. En el cable: `[versión 1][nonce de 24][caja]`. Dentro, un
//!   JSON pequeño ([`Carta`]): texto o invitación a una partida, y la hora.
//!
//! Límites, dichos tal cual en la documentación: no hay secreto hacia delante (quien robe la
//! identidad de un equipo puede leer los mensajes viejos que haya guardado), y el servidor sabe
//! quién habla con quién y cuándo, aunque no qué se dicen.

use crypto_box::aead::Aead;
use crypto_box::{Nonce, PublicKey as Pub, SalsaBox, SecretKey as Sec};
use hkdf::Hkdf;
use iroh::{PublicKey, SecretKey, Signature};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::signature::hex;
use crate::error::{AppError, AppResult, ErrorCode};

pub const KEY_PREFIX: &str = "TAPETE-v1-cifrado";
const INFO: &[u8] = b"tapete/cifrado/v1";
const VERSION: u8 = 1;
/// Lo más que admite el servidor por mensaje (`maxMessageBytes`), ya cifrado.
pub const MAX_CIPHERTEXT: usize = 4096;
/// Lo más largo de un mensaje de texto (plan D4).
pub const MAX_TEXT_LENGTH: usize = 2000;

/// La parte secreta de la clave de cifrado, derivada de la identidad.
pub fn secret(identity: &SecretKey) -> Sec {
    let hk = Hkdf::<Sha256>::new(Some(&[]), &identity.to_bytes());
    let mut okm = [0u8; 32];
    // 32 bytes caben siempre en HKDF-SHA256 (hasta 255 × 32).
    let _ = hk.expand(INFO, &mut okm);
    Sec::from(okm)
}

/// La clave pública de cifrado (lo que se publica en `hello`).
pub fn public_key(identity: &SecretKey) -> [u8; 32] {
    *secret(identity).public_key().as_bytes()
}

fn key_message(encryption_key_hex: &str) -> String {
    format!("{KEY_PREFIX}\n{encryption_key_hex}")
}

/// La clave de cifrado en hex y su firma con la ed25519 de la identidad.
pub fn signed_key(identity: &SecretKey) -> (String, String) {
    let key = hex(&public_key(identity));
    let signature = hex(&identity.sign(key_message(&key).as_bytes()).to_bytes());
    (key, signature)
}

fn from_hex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != 2 * N || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// La clave ed25519 (identidad) de un amigo, de su hex.
pub fn identity_of(key_hex: &str) -> Option<PublicKey> {
    PublicKey::from_bytes(&from_hex::<32>(key_hex)?).ok()
}

/// La clave de cifrado de un amigo, solo si la firmó su identidad (`verify_strict`).
pub fn friend_key(identity_hex: &str, key_hex: &str, signature_hex: &str) -> Option<Pub> {
    let identity = identity_of(identity_hex)?;
    let signature = Signature::from_bytes(&from_hex::<64>(signature_hex)?);
    identity
        .verify(key_message(key_hex).as_bytes(), &signature)
        .ok()?;
    Some(Pub::from(from_hex::<32>(key_hex)?))
}

/// Lo que va dentro de un mensaje.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "camelCase")]
pub enum Content {
    #[serde(rename = "texto")]
    Text {
        #[serde(rename = "texto")]
        text: String,
    },
    /// Una invitación a una partida: el código directo que lleva solo el relé (`codigoMensaje`),
    /// nunca el del QR con las IP.
    #[serde(rename = "invitacion")]
    Invitation {
        #[serde(rename = "codigo")]
        code: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Letter {
    #[serde(flatten)]
    pub content: Content,
    /// Cuándo se escribió (ms desde 1970, el reloj de quien lo manda).
    #[serde(rename = "enviado")]
    pub sent_at: i64,
}

fn invalid(reason: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput).with("motivo", reason)
}

/// Cifra una carta para un amigo.
pub fn close(me: &SecretKey, to: &Pub, card: &Letter) -> AppResult<Vec<u8>> {
    if let Content::Text { text } = &card.content {
        if text.chars().count() > MAX_TEXT_LENGTH {
            return Err(invalid("mensaje_largo"));
        }
    }
    let plain = serde_json::to_vec(card).map_err(|e| invalid(&e.to_string()))?;
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut nonce)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    let boxed = SalsaBox::new(to, &secret(me))
        .encrypt(Nonce::from_slice(&nonce), plain.as_slice())
        .map_err(|_| AppError::new(ErrorCode::Internal).with("detalle", "cifrar"))?;
    let mut out = Vec::with_capacity(1 + 24 + boxed.len());
    out.push(VERSION);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&boxed);
    if out.len() > MAX_CIPHERTEXT {
        return Err(invalid("mensaje_largo"));
    }
    Ok(out)
}

/// Abre una carta de un amigo. `None` si no es para mí, se alteró o no la escribió él.
pub fn open(me: &SecretKey, from: &Pub, data: &[u8]) -> Option<Letter> {
    let (&version, rest) = data.split_first()?;
    if version != VERSION || rest.len() < 24 {
        return None;
    }
    let (nonce, boxed) = rest.split_at(24);
    let plain = SalsaBox::new(from, &secret(me))
        .decrypt(Nonce::from_slice(nonce), boxed)
        .ok()?;
    serde_json::from_slice(&plain).ok()
}

/// El «número de seguridad» de una amistad: 12 cifras sacadas de las dos identidades y sus
/// claves de cifrado, iguales en los dos equipos. Si alguien (un servidor malicioso) cambiara
/// una clave de cifrado, el número cambiaría: compararlo en persona o con el QR lo descubre.
pub fn safety_number_of(a: (&str, &str), b: (&str, &str)) -> String {
    let (first, second) = if a.0 <= b.0 { (a, b) } else { (b, a) };
    let h = Sha256::digest(
        format!(
            "tapete/seguridad/v1\n{}\n{}\n{}\n{}",
            first.0, first.1, second.0, second.1
        )
        .as_bytes(),
    );
    let n = h
        .iter()
        .take(8)
        .fold(0u64, |acc, b| (acc << 8) | u64::from(*b))
        % 1_000_000_000_000;
    let s = format!("{n:012}");
    format!("{} {} {}", &s[0..4], &s[4..8], &s[8..12])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::friends::signature::tests::from_hex as hexa;
    use serde_json::Value;

    fn card(t: &str) -> Letter {
        Letter {
            content: Content::Text { text: t.into() },
            sent_at: 1_794_240_000_000,
        }
    }

    /// Los vectores compartidos con el servidor: la clave derivada y su firma.
    #[test]
    fn encryption_key_vectors_match() {
        let v: Value =
            serde_json::from_str(include_str!("vectores/clave-cifrado-v1.json")).unwrap();
        assert_eq!(v["formato"], "tapete-clave-cifrado-v1");
        assert_eq!(v["prefijo"], KEY_PREFIX);
        assert_eq!(v["derivacion"]["info"], "tapete/cifrado/v1");
        for test_case in v["casos"].as_array().unwrap() {
            let name = test_case["nombre"].as_str().unwrap();
            let seed: [u8; 32] = hexa(test_case["semilla"].as_str().unwrap());
            let id = SecretKey::from_bytes(&seed);
            let key_hex = test_case["claveCifrado"].as_str().unwrap();
            let signature_hex = test_case["firma"].as_str().unwrap();
            let ok = friend_key(
                test_case["clavePublica"].as_str().unwrap(),
                key_hex,
                signature_hex,
            )
            .is_some();
            assert_eq!(ok, test_case["valida"].as_bool().unwrap(), "{name}");
            if test_case["valida"].as_bool().unwrap() && name.starts_with("derivada") {
                assert_eq!(
                    hex(&secret(&id).to_bytes()),
                    test_case["secretoCifrado"].as_str().unwrap(),
                    "{name}"
                );
                let (c, f) = signed_key(&id);
                assert_eq!(c, key_hex, "{name}");
                assert_eq!(f, signature_hex, "{name}");
                assert_eq!(test_case["mensaje"].as_str().unwrap(), key_message(&c));
            }
        }
    }

    #[test]
    fn same_identity_gives_same_key() {
        let a = SecretKey::from_bytes(&[3; 32]);
        assert_eq!(public_key(&a), public_key(&SecretKey::from_bytes(&[3; 32])));
        assert_ne!(public_key(&a), public_key(&SecretKey::from_bytes(&[4; 32])));
    }

    #[test]
    fn round_trips_and_rejects_tampered_or_foreign() {
        let ana = SecretKey::from_bytes(&[1; 32]);
        let bea = SecretKey::from_bytes(&[2; 32]);
        let eva = SecretKey::from_bytes(&[9; 32]);
        let public_of = |k: &SecretKey| Pub::from(public_key(k));
        let c = card("hola 👋");
        let ciphertext = close(&ana, &public_of(&bea), &c).unwrap();
        assert_eq!(ciphertext[0], VERSION);
        assert_eq!(open(&bea, &public_of(&ana), &ciphertext), Some(c.clone()));
        // Dos veces el mismo texto, dos cifrados distintos (nonce nuevo).
        assert_ne!(ciphertext, close(&ana, &public_of(&bea), &c).unwrap());
        // Alterado.
        let mut bad = ciphertext.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert_eq!(open(&bea, &public_of(&ana), &bad), None);
        // Para otra, o dicho que viene de otra.
        assert_eq!(open(&eva, &public_of(&ana), &ciphertext), None);
        assert_eq!(open(&bea, &public_of(&eva), &ciphertext), None);
        // Versión desconocida.
        let mut v2 = ciphertext;
        v2[0] = 2;
        assert_eq!(open(&bea, &public_of(&ana), &v2), None);
    }

    #[test]
    fn an_invitation_travels_unchanged() {
        let ana = SecretKey::from_bytes(&[1; 32]);
        let bea = SecretKey::from_bytes(&[2; 32]);
        let c = Letter {
            content: Content::Invitation {
                code: "PB1-abc".into(),
            },
            sent_at: 5,
        };
        let x = close(&ana, &Pub::from(public_key(&bea)), &c).unwrap();
        assert_eq!(open(&bea, &Pub::from(public_key(&ana)), &x), Some(c));
    }

    #[test]
    fn long_messages_are_not_sent() {
        let ana = SecretKey::from_bytes(&[1; 32]);
        let to = Pub::from(public_key(&SecretKey::from_bytes(&[2; 32])));
        assert!(close(&ana, &to, &card(&"a".repeat(MAX_TEXT_LENGTH))).is_ok());
        assert!(close(&ana, &to, &card(&"a".repeat(MAX_TEXT_LENGTH + 1))).is_err());
        // 2.000 caracteres de 4 bytes no caben en los 4 KiB del servidor: se dice, no se corta.
        assert!(close(&ana, &to, &card(&"😀".repeat(MAX_TEXT_LENGTH))).is_err());
    }

    #[test]
    fn safety_number_matches_both_sides_and_changes_with_key() {
        let a = ("aa", "11");
        let b = ("bb", "22");
        let n = safety_number_of(a, b);
        assert_eq!(n, safety_number_of(b, a));
        assert_eq!(n.len(), 14);
        assert_ne!(n, safety_number_of(a, ("bb", "23")));
    }
}
