//! **End-to-end encrypted messages** between friends (Tapete plan, Phase D2). The server
//! stores and delivers bytes it cannot read.
//!
//! - **The encryption key** is an X25519 one **derived** from the identity's ed25519
//!   seed (HKDF-SHA256, empty salt, `info = "tapete/cifrado/v1"`): it always goes with the
//!   identity (exporting and importing the identity carries it) and on Android it stays under the
//!   same Keystore sealing. It is published signed with the ed25519 one
//!   (`TAPETE-v1-cifrado\n<hex>`) and the friend's is checked (`verify_strict`) before using it.
//! - **Each message**: `crypto_box` (X25519 + XSalsa20-Poly1305, libsodium's) between the two
//!   keys, with a random nonce. On the wire: `[version 1][24-byte nonce][box]`. Inside, a
//!   small JSON ([`Letter`]): text or invitation to a game, and the time.
//!
//! Limits, stated as such in the documentation: there is no forward secrecy (whoever steals a
//! device's identity can read the old messages they have saved), and the server knows
//! who talks to whom and when, though not what they say.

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
/// The most the server accepts per message (`maxMessageBytes`), already encrypted.
pub const MAX_CIPHERTEXT: usize = 4096;
/// The longest a text message can be (plan D4).
pub const MAX_TEXT_LENGTH: usize = 2000;

/// The secret part of the encryption key, derived from the identity.
pub fn secret(identity: &SecretKey) -> Sec {
    let hk = Hkdf::<Sha256>::new(Some(&[]), &identity.to_bytes());
    let mut okm = [0u8; 32];
    // 32 bytes always fit in HKDF-SHA256 (up to 255 × 32).
    let _ = hk.expand(INFO, &mut okm);
    Sec::from(okm)
}

/// The public encryption key (what is published in `hello`).
pub fn public_key(identity: &SecretKey) -> [u8; 32] {
    *secret(identity).public_key().as_bytes()
}

fn key_message(encryption_key_hex: &str) -> String {
    format!("{KEY_PREFIX}\n{encryption_key_hex}")
}

/// The encryption key in hex and its signature with the identity's ed25519.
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

/// A friend's ed25519 key (identity), from its hex.
pub fn identity_of(key_hex: &str) -> Option<PublicKey> {
    PublicKey::from_bytes(&from_hex::<32>(key_hex)?).ok()
}

/// A friend's encryption key, only if their identity signed it (`verify_strict`).
pub fn friend_key(identity_hex: &str, key_hex: &str, signature_hex: &str) -> Option<Pub> {
    let identity = identity_of(identity_hex)?;
    let signature = Signature::from_bytes(&from_hex::<64>(signature_hex)?);
    identity
        .verify(key_message(key_hex).as_bytes(), &signature)
        .ok()?;
    Some(Pub::from(from_hex::<32>(key_hex)?))
}

/// What goes inside a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(remote = "Self", tag = "type", rename_all = "camelCase")]
pub enum Content {
    #[serde(alias = "texto")]
    Text {
        #[serde(alias = "texto")]
        text: String,
    },
    /// An invitation to a game: the direct code that carries only the relay (`message_code`),
    /// never the QR one with the IPs.
    #[serde(alias = "invitacion")]
    Invitation {
        #[serde(alias = "codigo")]
        code: String,
    },
}
table_engine::legacy_tags!(Content, [("tipo", "type")]);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Letter {
    #[serde(flatten)]
    pub content: Content,
    /// When it was written (ms since 1970, the sender's clock).
    #[serde(rename = "sentAt", alias = "enviado")]
    pub sent_at: i64,
}

fn invalid(reason: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput).with("reason", reason)
}

/// Encrypts a letter for a friend.
pub fn close(me: &SecretKey, to: &Pub, letter: &Letter) -> AppResult<Vec<u8>> {
    if let Content::Text { text } = &letter.content {
        if text.chars().count() > MAX_TEXT_LENGTH {
            return Err(invalid("message_too_long"));
        }
    }
    let plain = serde_json::to_vec(letter).map_err(|e| invalid(&e.to_string()))?;
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut nonce)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    let boxed = SalsaBox::new(to, &secret(me))
        .encrypt(Nonce::from_slice(&nonce), plain.as_slice())
        .map_err(|_| AppError::new(ErrorCode::Internal).with("detail", "encrypt"))?;
    let mut out = Vec::with_capacity(1 + 24 + boxed.len());
    out.push(VERSION);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&boxed);
    if out.len() > MAX_CIPHERTEXT {
        return Err(invalid("message_too_long"));
    }
    Ok(out)
}

/// Opens a letter from a friend. `None` if it is not for me, was altered or they did not write it.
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

/// The "safety number" of a friendship: 12 digits taken from the two identities and their
/// encryption keys, the same on both devices. If someone (a malicious server) changed
/// an encryption key, the number would change: comparing it in person or with the QR reveals it.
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

    fn letter(t: &str) -> Letter {
        Letter {
            content: Content::Text { text: t.into() },
            sent_at: 1_794_240_000_000,
        }
    }

    /// The vectors shared with the server: the derived key and its signature.
    #[test]
    fn encryption_key_vectors_match() {
        let v: Value =
            serde_json::from_str(include_str!("vectors/encryption-key-v1.json")).unwrap();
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
        let c = letter("hola 👋");
        let ciphertext = close(&ana, &public_of(&bea), &c).unwrap();
        assert_eq!(ciphertext[0], VERSION);
        assert_eq!(open(&bea, &public_of(&ana), &ciphertext), Some(c.clone()));
        // The same text twice, two different ciphertexts (new nonce).
        assert_ne!(ciphertext, close(&ana, &public_of(&bea), &c).unwrap());
        // Altered.
        let mut bad = ciphertext.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert_eq!(open(&bea, &public_of(&ana), &bad), None);
        // For another, or said to come from another.
        assert_eq!(open(&eva, &public_of(&ana), &ciphertext), None);
        assert_eq!(open(&bea, &public_of(&eva), &ciphertext), None);
        // Unknown version.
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
        assert!(close(&ana, &to, &letter(&"a".repeat(MAX_TEXT_LENGTH))).is_ok());
        assert!(close(&ana, &to, &letter(&"a".repeat(MAX_TEXT_LENGTH + 1))).is_err());
        // 2,000 characters of 4 bytes do not fit in the server's 4 KiB: it is said, not cut.
        assert!(close(&ana, &to, &letter(&"😀".repeat(MAX_TEXT_LENGTH))).is_err());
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
