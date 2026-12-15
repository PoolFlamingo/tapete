//! **The iroh node**: the `Endpoint` the app connects to the
//! others with. It is brought up only when needed (on creating or joining a
//! networked game) and closes on leaving it or the app.
//!
//! The protocols (ALPN): `tapete/table/1` (the game), `tapete/img/1` (each player's custom
//! images) and `tapete/deck/1` (transferring decks between devices, `transfer/`). 🛑 Up to 4.2
//! they had other names ([`LEGACY_TABLE`]…): every connection offers both (`connect`) and the node
//! accepts both, so two versions still play together. Compare with `is_table`, `is_img` and
//! `is_deck`, never with the constant. **A single node per installation**
//! for all of them: two nodes with the same key would step on each other at the relay. Whoever
//! serves what comes in routes by ALPN: `host::handle` while there is a
//! game and `transfer/` the rest of the time (`transfer::yield_node`).
//!
//! Relays: with `TAPETE_RELAY` (debug only), whatever it says (`none` = no relay,
//! for LAN and tests; a URL = only that one). If not, our own production relay
//! (`OWN_RELAY`) **and** n0's behind it, as a last resort (in case ours goes down).
//!
//! 🛑 Our relay is only a relay: it does not do QUIC address discovery. It has no UDP
//! port nor certificate of its own (TLS is put by the proxy in front of it), so it goes in
//! the map as `RelayConfig::new(url, None)` (`own_config`), never `RelayConfig::from(url)`
//! or `RelayMode::custom([url])`: those turn the discovery on and every client would try
//! it against ours and fail. n0's relays, behind it, do that discovery.

use std::sync::Arc;

use iroh::endpoint::{presets, ConnectOptions, Connection};
use iroh::{Endpoint, EndpointAddr, RelayConfig, RelayMap, RelayMode, RelayUrl, SecretKey};

use crate::error::{AppError, AppResult, ErrorCode};

pub const ALPN_TABLE: &[u8] = b"tapete/table/1";
pub const ALPN_IMG: &[u8] = b"tapete/img/1";
/// Transferring a deck from one device to another (`transfer/`). Its version goes in the ALPN.
pub const ALPN_DECK: &[u8] = b"tapete/deck/1";

/// The names up to 4.2: the same protocols, still offered and accepted.
pub const LEGACY_TABLE: &[u8] = b"proxy-builder/mesa/1";
pub const LEGACY_IMG: &[u8] = b"proxy-builder/img/1";
pub const LEGACY_DECK: &[u8] = b"proxy-builder/deck/1";

pub fn is_table(alpn: &[u8]) -> bool {
    alpn == ALPN_TABLE || alpn == LEGACY_TABLE
}

pub fn is_img(alpn: &[u8]) -> bool {
    alpn == ALPN_IMG || alpn == LEGACY_IMG
}

pub fn is_deck(alpn: &[u8]) -> bool {
    alpn == ALPN_DECK || alpn == LEGACY_DECK
}

/// The earlier name of a protocol.
fn legacy_of(alpn: &[u8]) -> Option<&'static [u8]> {
    [
        (ALPN_TABLE, LEGACY_TABLE),
        (ALPN_IMG, LEGACY_IMG),
        (ALPN_DECK, LEGACY_DECK),
    ]
    .into_iter()
    .find_map(|(now, then)| (now == alpn).then_some(then))
}

/// Connects offering the protocol under its name and the one it had up to 4.2: the other side
/// picks (`Connection::alpn` says which).
pub async fn connect(ep: &Endpoint, addr: EndpointAddr, alpn: &[u8]) -> AppResult<Connection> {
    let options = ConnectOptions::new()
        .with_additional_alpns(legacy_of(alpn).map(<[u8]>::to_vec).into_iter().collect());
    ep.connect_with_opts(addr, alpn, options)
        .await
        .map_err(net_error)?
        .await
        .map_err(net_error)
}

/// Where the connection goes through when there is no direct path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relay {
    /// No relay: only direct addresses (LAN, tests).
    None,
    /// n0's public relays (and their address lookup by key).
    N0,
    /// Only our own (in debug, `TAPETE_RELAY=<url>`, to test the server).
    Own(RelayUrl),
    /// The production one: our own and, behind it, n0's (Q-E1).
    OwnAndN0(RelayUrl),
}

/// Our own production relay: `iroh-relay` on the Zodhub server behind its proxy (the same
/// one serves JUDLEX under another name). n0's go behind it (`map_with_n0`), so nothing
/// breaks while it is unreachable, and apps that do not know it still reach a device
/// that uses it (a relay URL travels in each device's address).
const OWN_RELAY: Option<&str> = Some("https://relay.tapete.zodhub.app");

/// Our relay as iroh needs it: without QUIC address discovery (see the module).
fn own_config(url: &RelayUrl) -> Arc<RelayConfig> {
    Arc::new(RelayConfig::new(url.clone(), None))
}

/// Only our relay (`TAPETE_RELAY=<url>` in debug, to test it on its own).
fn own_only(url: &RelayUrl) -> RelayMap {
    RelayMap::from_iter([own_config(url)])
}

/// Our own relays and n0's in one map: iroh keeps whichever
/// responds best, and if ours goes down, n0's are still valid.
pub fn map_with_n0(own: &RelayUrl) -> RelayMap {
    let mut relays: Vec<Arc<RelayConfig>> = vec![own_config(own)];
    relays.extend(
        iroh::defaults::prod::default_relay_map()
            .relays::<Vec<_>>()
            .into_iter()
            .filter(|c| c.url != *own),
    );
    RelayMap::from_iter(relays)
}

/// The relay that applies: `TAPETE_RELAY` in debug (`none` or a URL), otherwise n0.
pub fn relay_from_env() -> Relay {
    if cfg!(debug_assertions) {
        if let Ok(v) = std::env::var("TAPETE_RELAY") {
            let v = v.trim();
            if v.eq_ignore_ascii_case("none") {
                return Relay::None;
            }
            if let Ok(url) = v.parse::<RelayUrl>() {
                return Relay::Own(url);
            }
            tracing::warn!(value = v, "TAPETE_RELAY is not a URL: using the n0 relays");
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
    // The current names first: whoever accepts picks by its own order.
    let alpns = [
        ALPN_TABLE,
        ALPN_IMG,
        ALPN_DECK,
        LEGACY_TABLE,
        LEGACY_IMG,
        LEGACY_DECK,
    ]
    .map(<[u8]>::to_vec)
    .to_vec();
    let b = match &relay {
        Relay::None => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled),
        Relay::N0 => Endpoint::builder(presets::N0),
        Relay::Own(url) => {
            Endpoint::builder(presets::N0).relay_mode(RelayMode::Custom(own_only(url)))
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

    /// Ours never asks for QUIC address discovery (it has no UDP port); n0's keep it.
    #[test]
    fn own_relay_has_no_quic_address_discovery() {
        let own: RelayUrl = "https://relay.ejemplo.test".parse().unwrap();
        let alone = own_only(&own);
        assert_eq!(alone.len(), 1);
        assert!(alone.get(&own).unwrap().quic.is_none());
        let map = map_with_n0(&own);
        assert!(map.get(&own).unwrap().quic.is_none());
        for u in iroh::defaults::prod::default_relay_map().urls::<Vec<RelayUrl>>() {
            assert!(map.get(&u).unwrap().quic.is_some(), "{u} lost its QUIC");
        }
    }

    /// The relay the app ships with: a valid URL, so production is ours plus n0's.
    #[test]
    fn production_relay_is_ours() {
        let url: RelayUrl = "https://relay.tapete.zodhub.app".parse().unwrap();
        assert_eq!(for_production(OWN_RELAY), Relay::OwnAndN0(url));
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

    /// Our production relay really carries a connection: two nodes with no IP
    /// transport (everything has to go through the relay) and only our relay in
    /// their map, as `TAPETE_RELAY=<OWN_RELAY>` leaves them. Needs the network: run with
    /// `cargo test --lib own_relay_carries_a_game -- --ignored`.
    #[tokio::test]
    #[ignore = "needs the network and our relay"]
    async fn own_relay_carries_a_game() {
        let own: RelayUrl = OWN_RELAY.unwrap().parse().unwrap();
        async fn through(own: &RelayUrl) -> Endpoint {
            Endpoint::builder(presets::N0)
                .relay_mode(RelayMode::Custom(own_only(own)))
                .clear_ip_transports()
                .ca_tls_config(crate::tls::iroh())
                .secret_key(SecretKey::generate())
                .alpns(vec![ALPN_TABLE.to_vec()])
                .bind()
                .await
                .unwrap()
        }
        let (a, b) = (through(&own).await, through(&own).await);
        tokio::time::timeout(std::time::Duration::from_secs(20), async {
            a.online().await;
            b.online().await;
        })
        .await
        .expect("our relay did not take the nodes in");
        let addr = a.addr();
        let relays: Vec<_> = addr.relay_urls().cloned().collect();
        assert_eq!(
            relays,
            vec![own.clone()],
            "the node's home relay is not ours"
        );
        assert_eq!(
            addr.ip_addrs().count(),
            0,
            "there should be no direct address"
        );
        let server = tokio::spawn(async move {
            let conn = a.accept().await.unwrap().await.unwrap();
            let (mut tx, mut rx) = conn.accept_bi().await.unwrap();
            let mut buf = [0u8; 4];
            rx.read_exact(&mut buf).await.unwrap();
            tx.write_all(&buf).await.unwrap();
            tx.finish().unwrap();
            conn.closed().await;
        });
        let started = std::time::Instant::now();
        let conn = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            b.connect(addr, ALPN_TABLE),
        )
        .await
        .expect("no connection through our relay in 20 s")
        .unwrap();
        let (mut tx, mut rx) = conn.open_bi().await.unwrap();
        tx.write_all(b"hola").await.unwrap();
        let mut buf = [0u8; 4];
        rx.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"hola");
        eprintln!("round trip through {own}: {:?}", started.elapsed());
        conn.close(0u32.into(), b"done");
        server.await.unwrap();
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

    /// A 4.2 node only knows the earlier names: both directions still connect, and two current
    /// ones use the new name.
    #[tokio::test]
    async fn a_4_2_node_still_connects_both_ways() {
        async fn old() -> Endpoint {
            Endpoint::builder(presets::Minimal)
                .relay_mode(RelayMode::Disabled)
                .ca_tls_config(crate::tls::iroh())
                .alpns(vec![
                    LEGACY_TABLE.to_vec(),
                    LEGACY_IMG.to_vec(),
                    LEGACY_DECK.to_vec(),
                ])
                .bind()
                .await
                .unwrap()
        }
        /// What each side sees as the protocol.
        async fn negotiated(from: &Endpoint, to: &Endpoint, alpn: &[u8], new: bool) -> Vec<u8> {
            let (there, here) =
                tokio::join!(async { to.accept().await.unwrap().await.unwrap() }, async {
                    if new {
                        connect(from, to.addr(), alpn).await.unwrap()
                    } else {
                        from.connect(to.addr(), alpn).await.unwrap()
                    }
                });
            assert_eq!(there.alpn(), here.alpn());
            here.alpn().to_vec()
        }
        let (a, b) = two().await;
        let before = old().await;
        for (now, then) in [
            (ALPN_TABLE, LEGACY_TABLE),
            (ALPN_IMG, LEGACY_IMG),
            (ALPN_DECK, LEGACY_DECK),
        ] {
            assert_eq!(negotiated(&a, &b, now, true).await, now);
            assert_eq!(negotiated(&a, &before, now, true).await, then);
            assert_eq!(negotiated(&before, &a, then, false).await, then);
        }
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
