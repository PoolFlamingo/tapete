//! **The signature of each request to the Tapete server** (contract v1, the server's
//! `docs/api.md`): four `X-Tapete-*` headers with the ed25519 key of the app's identity (the
//! same as iroh's: there is no other key to keep or to seal on Android).
//!
//! What is signed, in UTF-8 and without a final `\n`:
//!
//! ```text
//! TAPETE-v1
//! <METHOD>
//! <PATH?query as it travels>
//! <timestamp in seconds>
//! <nonce: 16 bytes in hex>
//! <sha256 in hex of the raw body>
//! ```
//!
//! 🛑 The vectors in `vectors/signature-v1.json` are an **identical copy** of the server's
//! (`tests/vectors/` in `tapete-server`, same file names): if they do not match, the app and the
//! server do not understand each other.

use iroh::SecretKey;
use sha2::{Digest, Sha256};

pub const PREFIX: &str = "TAPETE-v1";

/// The headers a signed request carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedHeaders {
    pub key: String,
    pub timestamp: String,
    pub nonce: String,
    pub signature: String,
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

/// The string that is signed.
pub fn string_to_sign(
    method: &str,
    path: &str,
    timestamp: u64,
    nonce: &str,
    body: &[u8],
) -> String {
    format!(
        "{PREFIX}\n{}\n{path}\n{timestamp}\n{nonce}\n{}",
        method.to_ascii_uppercase(),
        sha256_hex(body)
    )
}

/// Signs a request with a given nonce and time (the tests fix them).
pub fn sign_with(
    key: &SecretKey,
    method: &str,
    path: &str,
    body: &[u8],
    timestamp: u64,
    nonce: [u8; 16],
) -> SignedHeaders {
    let nonce = hex(&nonce);
    let c = string_to_sign(method, path, timestamp, &nonce, body);
    SignedHeaders {
        key: hex(key.public().as_bytes()),
        timestamp: timestamp.to_string(),
        nonce,
        signature: hex(&key.sign(c.as_bytes()).to_bytes()),
    }
}

/// Signs a request now, with a new nonce.
pub fn sign(key: &SecretKey, method: &str, path: &str, body: &[u8]) -> SignedHeaders {
    let mut nonce = [0u8; 16];
    // Without system randomness there is no reliable nonce: better a server failure
    // (`replayed_nonce`) than always sending the same one.
    let _ = getrandom::fill(&mut nonce);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    sign_with(key, method, path, body, now, nonce)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::Value;

    pub(crate) fn from_hex<const N: usize>(s: &str) -> [u8; N] {
        let mut out = [0u8; N];
        for (i, b) in out.iter_mut().enumerate() {
            *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap();
        }
        out
    }

    fn vectors() -> Value {
        serde_json::from_str(include_str!("vectors/signature-v1.json")).unwrap()
    }

    /// The vectors shared with the server: the app's string and signature are, byte for
    /// byte, those the server expects.
    #[test]
    fn server_vectors_match() {
        let v = vectors();
        assert_eq!(v["format"], "tapete-signature-v1");
        assert_eq!(v["prefix"], PREFIX);
        let mut valid_count = 0;
        for test_case in v["cases"].as_array().unwrap() {
            let name = test_case["name"].as_str().unwrap();
            let body = test_case["body"].as_str().unwrap().as_bytes();
            assert_eq!(
                sha256_hex(body),
                test_case["bodySha256"].as_str().unwrap(),
                "{name}"
            );
            let ts: u64 = test_case["timestamp"].as_str().unwrap().parse().unwrap();
            let c = string_to_sign(
                test_case["method"].as_str().unwrap(),
                test_case["path"].as_str().unwrap(),
                ts,
                test_case["nonce"].as_str().unwrap(),
                body,
            );
            if test_case["valid"].as_bool().unwrap() {
                valid_count += 1;
                let seed: [u8; 32] = from_hex(test_case["seed"].as_str().unwrap());
                let key = SecretKey::from_bytes(&seed);
                assert_eq!(
                    hex(key.public().as_bytes()),
                    test_case["publicKey"].as_str().unwrap(),
                    "{name}"
                );
                assert_eq!(c, test_case["canonicalString"].as_str().unwrap(), "{name}");
                let h = sign_with(
                    &key,
                    test_case["method"].as_str().unwrap(),
                    test_case["path"].as_str().unwrap(),
                    body,
                    ts,
                    from_hex(test_case["nonce"].as_str().unwrap()),
                );
                assert_eq!(
                    h.signature,
                    test_case["signature"].as_str().unwrap(),
                    "{name}"
                );
                assert_eq!(h.nonce, test_case["nonce"].as_str().unwrap(), "{name}");
                assert_eq!(
                    h.timestamp,
                    test_case["timestamp"].as_str().unwrap(),
                    "{name}"
                );
            } else if test_case["reason"] == "bad_signature" || test_case["reason"] == "bad_key" {
                // What the server rejects `verify_strict` does not accept either.
                let public_key_bytes: [u8; 32] = from_hex(test_case["publicKey"].as_str().unwrap());
                let signature: [u8; 64] = from_hex(test_case["signature"].as_str().unwrap());
                let ok = iroh::PublicKey::from_bytes(&public_key_bytes).is_ok_and(|k| {
                    k.verify(c.as_bytes(), &iroh::Signature::from_bytes(&signature))
                        .is_ok()
                });
                assert!(!ok, "{name}");
            }
        }
        assert!(valid_count >= 4);
    }

    #[test]
    fn every_request_has_a_new_nonce() {
        let k = SecretKey::from_bytes(&[7; 32]);
        let a = sign(&k, "get", "/api/v1/sync", b"");
        let b = sign(&k, "GET", "/api/v1/sync", b"");
        assert_ne!(a.nonce, b.nonce);
        assert_eq!(a.nonce.len(), 32);
        assert_eq!(a.signature.len(), 128);
        assert_eq!(a.key.len(), 64);
    }
}
