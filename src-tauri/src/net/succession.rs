//! **El traspaso del anfitrión sin servidor** (Fase K). Con código directo
//! no hay nadie que vigile: lo hacen los propios jugadores.
//!
//! - **Preparados:** cada jugador sabe quién es quién (`NodoJugador`: asiento,
//!   nodo y dirección), por la `Bienvenida`; los espectadores, por su primera
//!   vista. Y cada jugador tiene la partida entera, así que cualquiera puede
//!   seguirla con su copia y el mismo secreto (el código sigue valiendo).
//! - **Buscar** (`buscar`, en el invitado que pierde al anfitrión): tras
//!   `INTENTOS_ANTES` intentos con el de antes, se prueban los demás
//!   jugadores por orden de asiento. Quien llega a su propio turno pasa a
//!   anfitrión (`hacerse_anfitrion`).
//! - **Mayoría:** un anfitrión de código directo solo deja jugar con más de
//!   la mitad de los jugadores conectados (contándose él), y se para si se
//!   queda con menos de la mitad (`vigilar`). Dos grupos que no se ven no
//!   pueden tener los dos la mayoría, así que nunca hay dos partidas a la vez.
//!   Para que no se crucen, activarse tarda más (`ACTIVAR_TRAS`) que pararse
//!   (`PARAR_TRAS`).
//! - **Juntarse:** un anfitrión parado prueba cada `CEDER_CADA` a unirse a
//!   otro: a uno de asiento anterior aunque tampoco tenga la mayoría, a uno
//!   posterior solo si ya juega (`solo_si_activo`). Así nunca se unen dos el
//!   uno al otro. Al unirse, suelta a los suyos, que buscan de nuevo.
//! - Con dos jugadores, el que queda nunca tiene la mayoría (1 de 2): espera a
//!   que vuelva el otro.
//!
//! Con el servidor de salas no se usa nada de esto: elige él (`servidor/sala.rs`).

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use iroh::{Endpoint, EndpointAddr, EndpointId};
use mesa::PlayerId;

use super::code::Code;
use super::guest::{connect, continue_with, FirstReply, JoinInfo};
use super::host::{handle, watch_absent, Host, MULLIGAN_TIMEOUT};
use super::protocol::{PlayerNode, RoomRole};
use super::table::{NetNotice, Table};
use crate::error::ErrorCode;
use crate::table::session::NetSession;

/// La unidad de los plazos (en los tests, mucho más corta).
pub const UNIT: Duration = if cfg!(test) {
    Duration::from_millis(40)
} else {
    Duration::from_secs(1)
};
/// Intentos con el anfitrión de antes (1 + 2 + 4 unidades) antes de buscar otro.
pub const ATTEMPTS_BEFORE: u32 = 3;
/// Lo que se prueba con cada candidato.
const CANDIDATE_TIMEOUT: Duration = UNIT.saturating_mul(10);
/// Lo que espera cada intento de conexión.
pub const ATTEMPT_TIMEOUT: Duration = UNIT.saturating_mul(3);
/// Con menos de la mitad, el anfitrión se para tras esto…
const STOP_AFTER: Duration = UNIT.saturating_mul(2);
/// … y con la mayoría se activa tras esto (más: que no se crucen).
const ACTIVATE_AFTER: Duration = UNIT.saturating_mul(4);
/// Cada cuánto prueba un anfitrión parado a unirse a otro.
const YIELD_EVERY: Duration = UNIT.saturating_mul(5);
const WATCH_EVERY: Duration = Duration::from_millis(if cfg!(test) { 20 } else { 500 });

/// Si esta unión puede buscar otro anfitrión sola (código directo).
pub fn can_hand_over_game(u: &JoinInfo) -> bool {
    !u.code.secret.is_empty()
}

/// La dirección de un jugador: la que dio (si es de su nodo) o, si no, solo
/// su nodo (iroh lo busca).
pub fn address_of(n: &PlayerNode) -> Option<EndpointAddr> {
    let node = n.node.parse::<EndpointId>().ok()?;
    let given = n
        .address
        .as_deref()
        .and_then(|d| serde_json::from_str::<EndpointAddr>(d).ok())
        .filter(|a| a.id == node);
    Some(given.unwrap_or_else(|| EndpointAddr::from(node)))
}

/// Lo que dice un anfitrión que se va a propósito (`DelHost::Traspaso`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handover {
    /// El asiento del que se va: ya no cuenta para la mayoría.
    pub gone: PlayerId,
    /// Quien sigue de anfitrión.
    pub successor: PlayerId,
}

/// Los candidatos a seguir de anfitrión, por orden de asiento, sin el que
/// se fue. Si el anfitrión dijo quién sigue, ese va el primero.
pub fn candidates(
    nodes: &[PlayerNode],
    without: &str,
    successor: Option<PlayerId>,
) -> Vec<PlayerNode> {
    let mut v: Vec<PlayerNode> = nodes
        .iter()
        .filter(|n| n.node != without)
        .cloned()
        .collect();
    v.sort_by_key(|n| (Some(n.player) != successor, n.player));
    v
}

/// Lo que encontró un invitado que perdió al anfitrión.
pub enum Search {
    /// Conectado con el anfitrión que sigue.
    Connected(FirstReply),
    /// Esta app sigue de anfitrión.
    Host,
}

/// Lo que hace falta saber de la partida para buscar: los nodos, la época,
/// el asiento de esta app (si juega) y el último evento que tiene.
fn data<M: Table>(table: &M) -> Option<(Vec<PlayerNode>, u32, Option<PlayerId>, u64)> {
    table
        .with_session(|m| {
            let s = m.as_ref()?;
            match &s.net {
                Some(NetSession::Guest(i)) => {
                    Some((i.nodes.clone(), i.epoch, Some(s.me), s.game().seq))
                }
                _ => None,
            }
        })
        .or_else(|| {
            table.spectator_view(|m| {
                m.as_ref()
                    .map(|v| (v.nodes.clone(), v.epoch, None, v.view.version))
            })
        })
}

/// El invitado no recupera al anfitrión: prueba con los demás jugadores por
/// orden de asiento; si le toca a él, sigue de anfitrión.
pub async fn find<M: Table>(
    ep: &Endpoint,
    u: &mut JoinInfo,
    table: &M,
    handover: Option<Handover>,
) -> Option<Search> {
    if !can_hand_over_game(u) {
        return None;
    }
    let (nodes, epoch, me, _) = data(table)?;
    let lost = u.code.addr.id.to_string();
    let mine = ep.id().to_string();
    let successor = handover.map(|t| t.successor);
    for (k, c) in candidates(&nodes, &lost, successor).iter().enumerate() {
        let candidate_epoch = epoch.saturating_add(1 + k as u32);
        if c.node == mine {
            // Los espectadores no siguen de anfitrión: no tienen la partida.
            let Some(me) = me.filter(|_| u.role == RoomRole::Player) else {
                continue;
            };
            take_over_as_host(
                ep,
                u,
                table,
                candidate_epoch,
                me,
                &nodes,
                handover.map(|t| t.gone),
            );
            return Some(Search::Host);
        }
        let Some(addr) = address_of(c) else {
            continue;
        };
        table.notify(NetNotice::SearchingHost {
            candidate: c.player,
        });
        let mut v = u.clone();
        v.code.addr = addr;
        let until = Instant::now() + CANDIDATE_TIMEOUT;
        while Instant::now() < until {
            let last = data(table).map(|d| d.3);
            match tokio::time::timeout(
                ATTEMPT_TIMEOUT,
                connect(ep, &v, last, candidate_epoch, false),
            )
            .await
            {
                Ok(Ok(first_one)) => {
                    *u = v;
                    table.notify(NetNotice::NewHost {
                        player: c.player,
                        is_me: false,
                    });
                    return Some(Search::Connected(first_one));
                }
                // No lo deja entrar: no es él.
                Ok(Err(e)) if e.code == ErrorCode::Rejected => break,
                _ => tokio::time::sleep(UNIT).await,
            }
        }
    }
    None
}

/// Esta app (un invitado) sigue la partida de anfitrión, con su copia y el
/// mismo secreto. Empieza parada hasta tener la mayoría.
fn take_over_as_host<M: Table>(
    ep: &Endpoint,
    u: &JoinInfo,
    table: &M,
    epoch: u32,
    me: PlayerId,
    nodes: &[PlayerNode],
    gone: Option<PlayerId>,
) {
    let host_state = Host::inherit(
        epoch,
        u.code.secret.clone(),
        u.nickname.clone(),
        ep.id(),
        me,
        nodes,
    );
    // Quien se fue a propósito no vuelve a votar: con él fuera, dos jugadores
    // (o uno solo) siguen la partida sin esperar a nadie.
    if let Some(gone) = gone {
        host_state.mark_gone(gone);
    }
    table.with_session(|m| {
        if let Some(s) = m.as_mut() {
            s.net = Some(NetSession::Host(host_state.clone()));
        }
    });
    watch_absent(&host_state, table.clone(), MULLIGAN_TIMEOUT);
    // `atender` también lanza el vigía de la mayoría.
    let task = tokio::spawn(handle(ep.clone(), host_state.clone(), table.clone())).abort_handle();
    let code = Code {
        addr: ep.addr(),
        secret: u.code.secret.clone(),
    }
    .to_text()
    .unwrap_or_default();
    table.become_host(host_state, task, code);
    table.notify(NetNotice::NewHost {
        player: me,
        is_me: true,
    });
    tracing::info!(epoch, jugador = me.0, "esta app sigue de anfitrión");
}

/// El vigía de un anfitrión de código directo: se para sin la mayoría, se
/// activa con ella y, parado, prueba a unirse a otro.
pub async fn watch<M: Table>(host_state: Weak<Host>, ep: Endpoint, table: M) {
    let mut minority_since: Option<Instant> = None;
    let mut majority_since: Option<Instant> = None;
    let mut last_attempt: Option<Instant> = None;
    let mut reported: Option<(bool, usize, usize)> = None;
    loop {
        tokio::time::sleep(WATCH_EVERY).await;
        let Some(a) = host_state.upgrade() else {
            return;
        };
        if a.is_finished() {
            return;
        }
        if !a.started() {
            continue;
        }
        if a.is_active() {
            if a.is_minority() {
                let from = *minority_since.get_or_insert_with(Instant::now);
                if from.elapsed() >= STOP_AFTER {
                    tracing::warn!("el anfitrión se queda sin la mayoría: se para");
                    a.set_active(false);
                    minority_since = None;
                }
            } else {
                minority_since = None;
            }
        } else if a.has_majority() {
            let from = *majority_since.get_or_insert_with(Instant::now);
            if from.elapsed() >= ACTIVATE_AFTER {
                tracing::info!("el anfitrión tiene la mayoría: se juega");
                a.set_active(true);
                majority_since = None;
            }
        } else {
            majority_since = None;
            let is_due = last_attempt.is_none_or(|t| t.elapsed() >= YIELD_EVERY);
            if is_due {
                last_attempt = Some(Instant::now());
                if yield_node(&a, &ep, &table).await {
                    return;
                }
            }
        }
        let (total, connected) = a.head_count();
        let now = (a.is_active(), connected, total);
        if reported != Some(now) {
            reported = Some(now);
            table.notify(NetNotice::Majority {
                active: now.0,
                connected: u32::try_from(connected).unwrap_or(u32::MAX),
                total: u32::try_from(total).unwrap_or(u32::MAX),
            });
        }
    }
}

/// Un anfitrión parado prueba a unirse a otro: a uno de asiento anterior
/// aunque esté parado, a uno posterior solo si ya juega. Si lo logra, suelta
/// a los suyos y sigue de invitado.
async fn yield_node<M: Table>(host_state: &Arc<Host>, ep: &Endpoint, table: &M) -> bool {
    let seq = table.with_session(|m| m.as_ref().map(|s| s.game().seq));
    for n in host_state.nodes(ep.id()) {
        if n.player == host_state.my_player {
            continue;
        }
        let Some(addr) = address_of(&n) else {
            continue;
        };
        let u = JoinInfo {
            code: Code {
                addr,
                secret: host_state.secret().to_string(),
            },
            nickname: host_state.nickname(),
            role: RoomRole::Player,
            deck: None,
        };
        let only_if_active = n.player > host_state.my_player;
        let r = tokio::time::timeout(
            ATTEMPT_TIMEOUT,
            connect(ep, &u, seq, host_state.epoch, only_if_active),
        )
        .await;
        if let Ok(Ok(first_one)) = r {
            tracing::info!(jugador = n.player.0, "el anfitrión parado se une a otro");
            host_state.release();
            let connection = continue_with(ep.clone(), u, table.clone(), first_one);
            table.become_guest(connection, RoomRole::Player);
            table.notify(NetNotice::NewHost {
                player: n.player,
                is_me: false,
            });
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(j: u8, n: &str) -> PlayerNode {
        PlayerNode {
            player: PlayerId(j),
            node: n.into(),
            address: None,
        }
    }

    #[test]
    fn candidates_go_by_seat_without_the_leaver() {
        let v = vec![node(2, "c"), node(0, "a"), node(1, "b")];
        let c: Vec<String> = candidates(&v, "a", None)
            .into_iter()
            .map(|n| n.node)
            .collect();
        assert_eq!(c, vec!["b", "c"]);
        let c: Vec<String> = candidates(&v, "b", None)
            .into_iter()
            .map(|n| n.node)
            .collect();
        assert_eq!(c, vec!["a", "c"]);
        // Si el anfitrión que se va dice quién sigue, ese va el primero.
        let c: Vec<String> = candidates(&v, "a", Some(PlayerId(2)))
            .into_iter()
            .map(|n| n.node)
            .collect();
        assert_eq!(c, vec!["c", "b"]);
    }

    #[test]
    fn another_nodes_address_is_rejected() {
        let a = iroh::SecretKey::generate().public();
        let b = iroh::SecretKey::generate().public();
        let mut n = node(1, &a.to_string());
        n.address = serde_json::to_string(&EndpointAddr::from(b)).ok();
        assert_eq!(address_of(&n).map(|d| d.id), Some(a));
        n.node = "no es un nodo".into();
        assert!(address_of(&n).is_none());
    }
}
