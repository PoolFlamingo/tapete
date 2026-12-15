//! **The direct code** (without a server): what the host passes to the others
//! so they can join. It carries its iroh address (`EndpointAddr`: its key and
//! how to reach it) and a 16-byte secret the host asks for in the
//! `Hello`: without it nobody is admitted. It is text: `TP1-` + base64url of the JSON.
//!
//! The one for **transferring decks** (`transfer/`) has the same format with another prefix,
//! `TPD1-`: pasting one in place of the other gives a clear error (`reason`
//! `deck_code` or `game_code`) and not a strange connection.

use base64::Engine;
use iroh::EndpointAddr;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult, ErrorCode};

const PREFIX: &str = "TP1-";
/// The one for transferring a deck to another device.
const DECK_PREFIX: &str = "TPD1-";
/// The ones up to 4.2: not written any more, still read (the rest of the code is the same).
const LEGACY_PREFIX: &str = "PB1-";
const LEGACY_DECK_PREFIX: &str = "PBD1-";

/// What follows the prefix of a game code, current or earlier.
pub fn game_code_body(t: &str) -> Option<&str> {
    t.strip_prefix(PREFIX)
        .or_else(|| t.strip_prefix(LEGACY_PREFIX))
}

fn deck_code_body(t: &str) -> Option<&str> {
    t.strip_prefix(DECK_PREFIX)
        .or_else(|| t.strip_prefix(LEGACY_DECK_PREFIX))
}
/// The longest paste that is accepted.
const MAX: usize = 4_096;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Code {
    #[serde(rename = "a")]
    pub addr: EndpointAddr,
    /// The secret, in hexadecimal (32 characters).
    #[serde(rename = "s")]
    pub secret: String,
}

/// A new 16-byte secret from the system generator, in hexadecimal.
/// 🛑 Without entropy there is no secret: it gives an error, never a guessable one.
/// The same game code without the host's IPs: only its key, the relay and the secret. It is the
/// one that goes inside an invitation to a friend (Tapete plan, D5): the IP is not given to anyone
/// who has not already entered the game. Without a relay it does not work remotely: error `no_relay`.
pub fn relay_only(t: &str) -> AppResult<String> {
    let mut c = Code::from_text(t)?;
    c.addr
        .addrs
        .retain(|a| matches!(a, iroh::TransportAddr::Relay(_)));
    if c.addr.addrs.is_empty() {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "no_relay"));
    }
    c.to_text()
}

pub fn new_secret() -> AppResult<String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e.to_string()))?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// Compares two secrets without stopping at the first difference.
pub fn same_secret(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

impl Code {
    pub fn to_text(&self) -> AppResult<String> {
        self.to_text_with(PREFIX)
    }

    /// The code for transferring a deck (`TPD1-…`).
    pub fn to_deck_text(&self) -> AppResult<String> {
        self.to_text_with(DECK_PREFIX)
    }

    fn to_text_with(&self, prefix: &str) -> AppResult<String> {
        let j = serde_json::to_vec(self)
            .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
        Ok(format!(
            "{prefix}{}",
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(j)
        ))
    }

    /// A game code (`TP1-…`). A deck transfer one gives `deck_code`.
    pub fn from_text(t: &str) -> AppResult<Code> {
        Self::from_text_with(t, game_code_body, deck_code_body, "deck_code")
    }

    /// A deck transfer code (`TPD1-…`). A game one gives
    /// `game_code`.
    pub fn from_deck_text(t: &str) -> AppResult<Code> {
        Self::from_text_with(t, deck_code_body, game_code_body, "game_code")
    }

    fn from_text_with(
        t: &str,
        body: fn(&str) -> Option<&str>,
        other: fn(&str) -> Option<&str>,
        other_reason: &str,
    ) -> AppResult<Code> {
        let bad = || AppError::new(ErrorCode::InvalidInput).with("reason", "code");
        let t: String = t.chars().filter(|c| !c.is_whitespace()).collect();
        if t.len() > MAX {
            return Err(bad());
        }
        let body = match body(&t) {
            Some(c) => c,
            None if other(&t).is_some() => {
                return Err(AppError::new(ErrorCode::InvalidInput).with("reason", other_reason))
            }
            None => return Err(bad()),
        };
        let j = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(body)
            .map_err(|_| bad())?;
        let c: Code = serde_json::from_slice(&j).map_err(|_| bad())?;
        if c.secret.len() != 32 || !c.secret.chars().all(|x| x.is_ascii_hexdigit()) {
            return Err(bad());
        }
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invitation_has_relay_never_ips() {
        let k = iroh::SecretKey::generate();
        let relay_url: iroh::RelayUrl = "https://rele.ejemplo/".parse().unwrap();
        let c = Code {
            addr: EndpointAddr::new(k.public()).with_addrs([
                iroh::TransportAddr::Ip("192.168.1.20:4242".parse().unwrap()),
                iroh::TransportAddr::Ip("[2001:db8::1]:4242".parse().unwrap()),
                iroh::TransportAddr::Relay(relay_url.clone()),
            ]),
            secret: "ab".repeat(16),
        };
        let only = Code::from_text(&relay_only(&c.to_text().unwrap()).unwrap()).unwrap();
        assert_eq!(only.addr.id, k.public());
        assert_eq!(only.secret, c.secret);
        assert_eq!(only.addr.ip_addrs().count(), 0);
        assert_eq!(only.addr.relay_urls().collect::<Vec<_>>(), [&relay_url]);
        // Without a relay it is no good for inviting remotely.
        let without = Code {
            addr: EndpointAddr::new(k.public())
                .with_addrs([iroh::TransportAddr::Ip("10.0.0.1:1".parse().unwrap())]),
            secret: "ab".repeat(16),
        };
        let e = relay_only(&without.to_text().unwrap()).unwrap_err();
        assert_eq!(e.params.get("reason").map(String::as_str), Some("no_relay"));
    }

    #[test]
    fn codes_round_trip_and_bad_ones_fail() {
        let k = iroh::SecretKey::generate();
        let c = Code {
            addr: EndpointAddr::new(k.public()),
            secret: new_secret().unwrap(),
        };
        let t = c.to_text().unwrap();
        assert!(t.starts_with("TP1-"));
        // With spaces or line breaks when pasting it, the same.
        let pasted = format!("  {}\n{} ", &t[..10], &t[10..]);
        assert_eq!(Code::from_text(&pasted).unwrap(), c);
        for bad in [
            "",
            "TP1-",
            "TP2-abc",
            "TP1-%%%",
            &format!("TP1-{}", "a".repeat(5_000)),
        ] {
            assert!(Code::from_text(bad).is_err(), "{bad}");
        }
    }

    /// The codes of 4.2 and earlier had another prefix: they are still read.
    #[test]
    fn codes_with_the_earlier_prefix_are_read() {
        let c = Code {
            addr: EndpointAddr::new(iroh::SecretKey::generate().public()),
            secret: new_secret().unwrap(),
        };
        let game = c.to_text().unwrap().replace("TP1-", "PB1-");
        let deck = c.to_deck_text().unwrap().replace("TPD1-", "PBD1-");
        assert_eq!(Code::from_text(&game).unwrap(), c);
        assert_eq!(Code::from_deck_text(&deck).unwrap(), c);
        assert_eq!(
            Code::from_text(&deck).unwrap_err().params["reason"],
            "deck_code"
        );
        assert_eq!(
            Code::from_deck_text(&game).unwrap_err().params["reason"],
            "game_code"
        );
    }

    #[test]
    fn secrets() {
        let a = new_secret().unwrap();
        assert_eq!(a.len(), 32);
        assert_ne!(a, new_secret().unwrap());
        assert!(same_secret(&a, &a.clone()));
        assert!(!same_secret(&a, &new_secret().unwrap()));
        assert!(!same_secret(&a, "corto"));
    }

    #[test]
    fn deck_and_game_codes_are_not_confused() {
        let k = iroh::SecretKey::generate();
        let c = Code {
            addr: EndpointAddr::new(k.public()),
            secret: new_secret().unwrap(),
        };
        let deck = c.to_deck_text().unwrap();
        let game = c.to_text().unwrap();
        assert!(deck.starts_with("TPD1-"));
        assert_eq!(Code::from_deck_text(&deck).unwrap(), c);
        // Each one in its place.
        let e = Code::from_text(&deck).unwrap_err();
        assert_eq!(e.params["reason"], "deck_code");
        let e = Code::from_deck_text(&game).unwrap_err();
        assert_eq!(e.params["reason"], "game_code");
        // And what is neither, the usual error.
        assert_eq!(
            Code::from_deck_text("TP2-abc").unwrap_err().params["reason"],
            "code"
        );
        assert_eq!(
            Code::from_text("TPD2-abc").unwrap_err().params["reason"],
            "code"
        );
    }
}
