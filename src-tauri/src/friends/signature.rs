//! **La firma de cada petición al servidor de Tapete** (contrato v1, `docs/api.md` del
//! servidor): cuatro cabeceras `X-Tapete-*` con la clave ed25519 de la identidad de la app (la
//! misma de iroh: no hay otra clave que guardar ni que sellar en Android).
//!
//! Se firma, en UTF-8 y sin `\n` final:
//!
//! ```text
//! TAPETE-v1
//! <MÉTODO>
//! <RUTA?query tal cual viaja>
//! <timestamp en segundos>
//! <nonce: 16 bytes en hex>
//! <sha256 en hex del cuerpo crudo>
//! ```
//!
//! 🛑 Los vectores de `vectores/firma-v1.json` son una **copia idéntica** de los del servidor
//! (`tests/vectores/` de `tapete-server`): si no casan, la app y el servidor no se entienden.

use iroh::SecretKey;
use sha2::{Digest, Sha256};

pub const PREFIX: &str = "TAPETE-v1";

/// Las cabeceras que lleva una petición firmada.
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

/// La cadena que se firma.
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

/// Firma una petición con un nonce y una hora dados (los tests los fijan).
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

/// Firma una petición ahora, con un nonce nuevo.
pub fn sign(key: &SecretKey, method: &str, path: &str, body: &[u8]) -> SignedHeaders {
    let mut nonce = [0u8; 16];
    // Sin aleatoriedad del sistema no hay nonce fiable: mejor un fallo del servidor
    // (`replayed_nonce`) que mandar siempre el mismo.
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
        serde_json::from_str(include_str!("vectores/firma-v1.json")).unwrap()
    }

    /// Los vectores compartidos con el servidor: la cadena y la firma de la app son, byte a
    /// byte, las que el servidor espera.
    #[test]
    fn server_vectors_match() {
        let v = vectors();
        assert_eq!(v["formato"], "tapete-firma-v1");
        assert_eq!(v["prefijo"], PREFIX);
        let mut valid_count = 0;
        for test_case in v["casos"].as_array().unwrap() {
            let name = test_case["nombre"].as_str().unwrap();
            let body = test_case["cuerpo"].as_str().unwrap().as_bytes();
            assert_eq!(
                sha256_hex(body),
                test_case["cuerpoSha256"].as_str().unwrap(),
                "{name}"
            );
            let ts: u64 = test_case["timestamp"].as_str().unwrap().parse().unwrap();
            let c = string_to_sign(
                test_case["metodo"].as_str().unwrap(),
                test_case["ruta"].as_str().unwrap(),
                ts,
                test_case["nonce"].as_str().unwrap(),
                body,
            );
            if test_case["valida"].as_bool().unwrap() {
                valid_count += 1;
                let seed: [u8; 32] = from_hex(test_case["semilla"].as_str().unwrap());
                let key = SecretKey::from_bytes(&seed);
                assert_eq!(
                    hex(key.public().as_bytes()),
                    test_case["clavePublica"].as_str().unwrap(),
                    "{name}"
                );
                assert_eq!(c, test_case["cadenaCanonica"].as_str().unwrap(), "{name}");
                let h = sign_with(
                    &key,
                    test_case["metodo"].as_str().unwrap(),
                    test_case["ruta"].as_str().unwrap(),
                    body,
                    ts,
                    from_hex(test_case["nonce"].as_str().unwrap()),
                );
                assert_eq!(h.signature, test_case["firma"].as_str().unwrap(), "{name}");
                assert_eq!(h.nonce, test_case["nonce"].as_str().unwrap(), "{name}");
                assert_eq!(
                    h.timestamp,
                    test_case["timestamp"].as_str().unwrap(),
                    "{name}"
                );
            } else if test_case["motivo"] == "bad_signature" || test_case["motivo"] == "bad_key" {
                // Lo que el servidor rechaza tampoco lo da por bueno `verify_strict`.
                let public_key_bytes: [u8; 32] =
                    from_hex(test_case["clavePublica"].as_str().unwrap());
                let signature: [u8; 64] = from_hex(test_case["firma"].as_str().unwrap());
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
