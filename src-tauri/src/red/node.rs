//! **El nodo de iroh**: el `Endpoint` con el que la app se conecta a los
//! demás. Se levanta solo cuando hace falta (al crear o unirse a una
//! partida en red) y se cierra al salir de ella o de la app.
//!
//! Los protocolos (ALPN): `proxy-builder/mesa/1` (la partida),
//! `proxy-builder/img/1` (las imágenes propias de cada jugador) y
//! `proxy-builder/deck/1` (pasar decks entre equipos, `pasar/`). (Hubo un
//! `proxy-builder/ping/1` para la malla de las salas del servidor, que se retiró sin
//! llegar a desplegarse: plan Tapete, D7.) **Un solo nodo por instalación**
//! para todos: dos nodos con la misma clave se pisarían en el relé. Quien
//! atiende lo que entra reparte por ALPN: `anfitrion::atender` mientras hay
//! una partida y `pasar/` el resto del tiempo (`pasar::ceder`).
//!
//! Relés: con `PB_RELAY` (solo en debug), el que diga (`none` = sin relé,
//! para LAN y pruebas; una URL = solo ese). Si no, con el relé propio de
//! producción (`RELE_PROPIO`), el propio **y** los de n0 detrás, de último
//! recurso (por si el propio cae); mientras no haya dominio, solo los de n0.

use std::sync::Arc;

use iroh::endpoint::presets;
use iroh::{Endpoint, RelayConfig, RelayMap, RelayMode, RelayUrl, SecretKey};

use crate::error::{AppError, AppResult, ErrorCode};

pub const ALPN_TABLE: &[u8] = b"proxy-builder/mesa/1";
pub const ALPN_IMG: &[u8] = b"proxy-builder/img/1";
/// Pasar un deck de un equipo a otro (`pasar/`). Su versión va en el ALPN.
pub const ALPN_DECK: &[u8] = b"proxy-builder/deck/1";

/// Por dónde pasa la conexión cuando no hay camino directo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relay {
    /// Sin relé: solo direcciones directas (LAN, pruebas).
    None,
    /// Los relés públicos de n0 (y su búsqueda de direcciones por clave).
    N0,
    /// Solo uno propio (en debug, `PB_RELAY=<url>`, para probar el servidor).
    Own(RelayUrl),
    /// El de producción: el propio y, detrás, los de n0 (Q-E1).
    OwnAndN0(RelayUrl),
}

/// El relé propio de producción (`server/docs/despliegue.md`); mientras no
/// haya dominio, ninguno y se usan los de n0.
const OWN_RELAY: Option<&str> = None;

/// Los relés del propio y los de n0 en un mapa: iroh se queda con el que
/// mejor responda, y si el propio cae, los de n0 siguen valiendo.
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

/// El relé que toca: `PB_RELAY` en debug (`none` o una URL), si no n0.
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
            tracing::warn!(valor = v, "PB_RELAY no es una URL: se usan los relés de n0");
        }
    }
    for_production(OWN_RELAY)
}

/// Los relés de producción con este relé propio (o sin él).
fn for_production(own: Option<&str>) -> Relay {
    match own.and_then(|u| u.parse::<RelayUrl>().ok()) {
        Some(url) => Relay::OwnAndN0(url),
        None => Relay::N0,
    }
}

pub(crate) fn net_error(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::Network).with("detalle", e.to_string())
}

/// Levanta un nodo con esta clave y estos relés.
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
    // Los certificados del relé, los de esta plataforma (`tls.rs`, como
    // los clientes HTTP).
    let ep = b
        .ca_tls_config(crate::tls::iroh())
        .secret_key(key)
        .alpns(alpns)
        .bind()
        .await
        .map_err(net_error)?;
    tracing::info!(id = %ep.id().fmt_short(), relay = ?relay, "nodo de red levantado");
    Ok(ep)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Dos nodos en el mismo proceso, sin relé (direcciones locales).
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
            assert!(map.contains(&u), "falta {u}");
        }
        assert_eq!(map.len(), n0.len() + 1);
        // Si el propio fuera uno de n0, no se repite.
        let one = n0.urls::<Vec<RelayUrl>>().remove(0);
        assert_eq!(map_with_n0(&one).len(), n0.len());
    }

    #[test]
    fn production_uses_own_then_n0_or_only_n0() {
        assert_eq!(for_production(None), Relay::N0);
        // Una URL rota tampoco rompe nada.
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
            conn.close(0u32.into(), b"fin");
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
        conn.close(0u32.into(), b"fin");
        assert_eq!(server.await.unwrap(), ALPN_DECK.to_vec());
    }
}
