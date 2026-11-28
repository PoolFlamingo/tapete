//! **The iroh node**: the `Endpoint` the app connects to the
//! others with. It is brought up only when needed (on creating or joining a
//! networked game) and closes on leaving it or the app.
//!
//! The protocols (ALPN): `proxy-builder/mesa/1` (the game),
//! `proxy-builder/img/1` (each player's custom images) and
//! `proxy-builder/deck/1` (transferring decks between devices, `transfer/`). (There was a
//! `proxy-builder/ping/1` for the mesh of the server rooms, which was removed without
//! ever being deployed: Tapete plan, D7.) **A single node per installation**
//! for all of them: two nodes with the same key would step on each other at the relay. Whoever
//! serves what comes in routes by ALPN: `host::handle` while there is a
//! game and `transfer/` the rest of the time (`transfer::yield_node`).
//!
//! Relays: with `PB_RELAY` (debug only), whatever it says (`none` = no relay,
//! for LAN and tests; a URL = only that one). If not, with our own production
//! relay (`OWN_RELAY`), our own **and** n0's behind it, as a last
//! resort (in case ours goes down); while there is no domain, only n0's.

use std::sync::Arc;

use iroh::endpoint::presets;
use iroh::{Endpoint, RelayConfig, RelayMap, RelayMode, RelayUrl, SecretKey};

use crate::error::{AppError, AppResult, ErrorCode};

pub const ALPN_TABLE: &[u8] = b"proxy-builder/mesa/1";
pub const ALPN_IMG: &[u8] = b"proxy-builder/img/1";
/// Transferring a deck from one device to another (`transfer/`). Its version goes in the ALPN.
pub const ALPN_DECK: &[u8] = b"proxy-builder/deck/1";

/// Where the connection goes through when there is no direct path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relay {
    /// No relay: only direct addresses (LAN, tests).
    None,
    /// n0's public relays (and their address lookup by key).
    N0,
    /// Only our own (in debug, `PB_RELAY=<url>`, to test the server).
    Own(RelayUrl),
    /// The production one: our own and, behind it, n0's (Q-E1).
    OwnAndN0(RelayUrl),
}

/// Our own production relay (`docs/deployment.md` of the server); while there is
/// no domain, none, and n0's are used.
const OWN_RELAY: Option<&str> = None;

/// Our own relays and n0's in one map: iroh keeps whichever
/// responds best, and if ours goes down, n0's are still valid.
pub fn map_with_n0(own: &RelayUrl) -> RelayMap {
    let mut relays: Vec<Arc<RelayConfig>> = vec![Arc::new(RelayConfig::from(own.clone()))];
    relays.extend(
        iroh::defaults::prod::default_relay_map()
            .relays::<Vec<_>>()
            .into_iter()
            .filter(|c| c.url != *own),
    );
    RelayMap::from_iter(relays)
}

/// The relay that applies: `PB_RELAY` in debug (`none` or a URL), otherwise n0.
pub fn relay_from_env() -> Relay {
    if cfg!(debug_assertions) {
        if let Ok(v) = std::env::var("PB_RELAY") {
            let v = v.trim();
            if v.eq_ignore_ascii_case("none") {
                return Relay::None;
            }
            if let Ok(url) = v.parse::<RelayUrl>() {
                return Relay::Own(url);
            }
            tracing::warn!(value = v, "PB_RELAY is not a URL: using the n0 relays");
        }
    }
    for_production(OWN_RELAY)
}

/// The production relays with this own relay (or without it).
fn for_production(own: Option<&str>) -> Relay {
    match own.and_then(|u| u.parse::<RelayUrl>().ok()) {
        Some(url) => Relay::OwnAndN0(url),
        None => Relay::N0,
    }
}

pub(crate) fn net_error(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::Network).with("detail", e.to_string())
}

/// Brings up a node with this key and these relays.
pub async fn create(key: SecretKey, relay: Relay) -> AppResult<Endpoint> {
    let alpns = vec![ALPN_TABLE.to_vec(), ALPN_IMG.to_vec(), ALPN_DECK.to_vec()];
    let b = match &relay {
        Relay::None => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled),
        Relay::N0 => Endpoint::builder(presets::N0),
        Relay::Own(url) => {
            Endpoint::builder(presets::N0).relay_mode(RelayMode::custom([url.clone()]))
        }
        Relay::OwnAndN0(url) => {
            Endpoint::builder(presets::N0).relay_mode(RelayMode::Custom(map_with_n0(url)))
        }
    };
    // The relay certificates, those of this platform (`tls.rs`, like
    // the HTTP clients).
    let ep = b
        .ca_tls_config(crate::tls::iroh())
        .secret_key(key)
        .alpns(alpns)
        .bind()
        .await
        .map_err(net_error)?;
    tracing::info!(id = %ep.id().fmt_short(), relay = ?relay, "network node up");
    Ok(ep)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Two nodes in the same process, without a relay (local addresses).
    pub async fn two() -> (Endpoint, Endpoint) {
        let a = create(SecretKey::generate(), Relay::None).await.unwrap();
        let b = create(SecretKey::generate(), Relay::None).await.unwrap();
        (a, b)
    }

    #[test]
    fn own_relay_comes_with_n0_relays() {
        let own: RelayUrl = "https://relay.ejemplo.test".parse().unwrap();
        let map = map_with_n0(&own);
        let n0 = iroh::defaults::prod::default_relay_map();
        assert!(map.contains(&own));
        for u in n0.urls::<Vec<RelayUrl>>() {
            assert!(map.contains(&u), "missing {u}");
        }
        assert_eq!(map.len(), n0.len() + 1);
        // If ours were one of n0's, it is not repeated.
        let one = n0.urls::<Vec<RelayUrl>>().remove(0);
        assert_eq!(map_with_n0(&one).len(), n0.len());
    }

    #[test]
    fn production_uses_own_then_n0_or_only_n0() {
        assert_eq!(for_production(None), Relay::N0);
        // A broken URL does not break anything either.
        assert_eq!(for_production(Some("no es una url")), Relay::N0);
        let url: RelayUrl = "https://relay.ejemplo.test".parse().unwrap();
        assert_eq!(
            for_production(Some("https://relay.ejemplo.test")),
            Relay::OwnAndN0(url)
        );
    }

    #[tokio::test]
    async fn two_nodes_connect_on_every_protocol() {
        let (a, b) = two().await;
        let dir = a.addr();
        let server = tokio::spawn(async move {
            let mut seen = Vec::new();
            for _ in 0..2 {
                let conn = a.accept().await.unwrap().await.unwrap();
                seen.push(conn.alpn().to_vec());
                let (mut tx, mut rx) = conn.accept_bi().await.unwrap();
                let mut buf = [0u8; 4];
                rx.read_exact(&mut buf).await.unwrap();
                tx.write_all(&buf).await.unwrap();
                tx.finish().unwrap();
                conn.closed().await;
            }
            seen
        });
        for alpn in [ALPN_TABLE, ALPN_IMG] {
            let conn = b.connect(dir.clone(), alpn).await.unwrap();
            let (mut tx, mut rx) = conn.open_bi().await.unwrap();
            tx.write_all(b"hola").await.unwrap();
            let mut buf = [0u8; 4];
            rx.read_exact(&mut buf).await.unwrap();
            assert_eq!(&buf, b"hola");
            conn.close(0u32.into(), b"done");
        }
        let seen = server.await.unwrap();
        assert_eq!(seen, vec![ALPN_TABLE.to_vec(), ALPN_IMG.to_vec()]);
    }

    #[tokio::test]
    async fn two_nodes_connect_on_deck_alpn() {
        let (a, b) = two().await;
        let dir = a.addr();
        let server = tokio::spawn(async move {
            let conn = a.accept().await.unwrap().await.unwrap();
            let alpn = conn.alpn().to_vec();
            let (mut tx, mut rx) = conn.accept_bi().await.unwrap();
            let mut buf = [0u8; 4];
            rx.read_exact(&mut buf).await.unwrap();
            tx.write_all(&buf).await.unwrap();
            tx.finish().unwrap();
            conn.closed().await;
            alpn
        });
        let conn = b.connect(dir, ALPN_DECK).await.unwrap();
        let (mut tx, mut rx) = conn.open_bi().await.unwrap();
        tx.write_all(b"deck").await.unwrap();
        let mut buf = [0u8; 4];
        rx.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"deck");
        conn.close(0u32.into(), b"done");
        assert_eq!(server.await.unwrap(), ALPN_DECK.to_vec());
    }
}
