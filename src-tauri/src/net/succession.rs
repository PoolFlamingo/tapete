//! **Host handover without a server** (Phase K). With a direct code
//! there is nobody watching: the players themselves do it.
//!
//! - **Prepared:** each player knows who is who (`PlayerNode`: seat,
//!   node and address), from the `Welcome`; spectators, from their first
//!   view. And each player has the whole game, so anyone can
//!   carry it on with their copy and the same secret (the code stays valid).
//! - **Looking** (`find`, on the guest that loses the host): after
//!   `ATTEMPTS_BEFORE` attempts with the former one, the other players are tried
//!   in seat order. Whoever reaches their own turn becomes
//!   host (`take_over_as_host`).
//! - **Majority:** a direct code host only allows playing with more than
//!   half of the players connected (counting itself), and stops if it is
//!   left with less than half (`watch`). Two groups that cannot see each other cannot
//!   both have the majority, so there are never two games at once.
//!   So that they do not cross, activating takes longer (`ACTIVATE_AFTER`) than stopping
//!   (`STOP_AFTER`).
//! - **Coming together:** a stopped host tries every `YIELD_EVERY` to join
//!   another: one with an earlier seat even if it does not have the majority either, one with a
//!   later seat only if it is already playing (`only_if_active`). This way two never join each
//!   other. On joining, it lets go of its own, which look again.
//! - With two players, the one left never has the majority (1 of 2): it waits for
//!   the other to return.
//!
//! With the room server none of this is used: it chooses (`servidor/sala.rs`).

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use iroh::{Endpoint, EndpointAddr, EndpointId};
use table_engine::PlayerId;

use super::code::Code;
use super::guest::{connect, continue_with, FirstReply, JoinInfo};
use super::host::{handle, watch_absent, Host, MULLIGAN_TIMEOUT};
use super::protocol::{PlayerNode, RoomRole};
use super::table::{NetNotice, Table};
use crate::error::ErrorCode;
use crate::table::session::NetSession;

/// The unit of the time limits (in tests, much shorter).
pub const UNIT: Duration = if cfg!(test) {
    Duration::from_millis(40)
} else {
    Duration::from_secs(1)
};
/// Attempts with the former host (1 + 2 + 4 units) before looking for another.
pub const ATTEMPTS_BEFORE: u32 = 3;
/// How long each candidate is tried.
const CANDIDATE_TIMEOUT: Duration = UNIT.saturating_mul(10);
/// How long each connection attempt waits.
pub const ATTEMPT_TIMEOUT: Duration = UNIT.saturating_mul(3);
/// With less than half, the host stops after this…
const STOP_AFTER: Duration = UNIT.saturating_mul(2);
/// … and with the majority it activates after this (longer: so they do not cross).
const ACTIVATE_AFTER: Duration = UNIT.saturating_mul(4);
/// How often a stopped host tries to join another.
const YIELD_EVERY: Duration = UNIT.saturating_mul(5);
const WATCH_EVERY: Duration = Duration::from_millis(if cfg!(test) { 20 } else { 500 });

/// Whether this join can look for another host on its own (direct code).
pub fn can_hand_over_game(u: &JoinInfo) -> bool {
    !u.code.secret.is_empty()
}

/// A player's address: the one they gave (if it is their node's) or, if not, only
/// their node (iroh looks it up).
pub fn address_of(n: &PlayerNode) -> Option<EndpointAddr> {
    let node = n.node.parse::<EndpointId>().ok()?;
    let given = n
        .address
        .as_deref()
        .and_then(|d| serde_json::from_str::<EndpointAddr>(d).ok())
        .filter(|a| a.id == node);
    Some(given.unwrap_or_else(|| EndpointAddr::from(node)))
}

/// What a host leaving on purpose says (`FromHost::Handover`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handover {
    /// The seat of the one leaving: it no longer counts for the majority.
    pub gone: PlayerId,
    /// Who carries on as host.
    pub successor: PlayerId,
}

/// The candidates to carry on as host, in seat order, without the one that
/// left. If the host said who carries on, that one goes first.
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

/// What a guest that lost the host found.
pub enum Search {
    /// Connected with the host that carries on.
    Connected(FirstReply),
    /// This app carries on as host.
    Host,
}

/// What needs to be known about the game to look: the nodes, the epoch,
/// this app's seat (if playing) and the last event it has.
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

/// The guest does not recover the host: it tries the other players in
/// seat order; if it is its turn, it carries on as host.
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
            // Spectators do not carry on as host: they do not have the game.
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
                // It does not let them in: it is not the one.
                Ok(Err(e)) if e.code == ErrorCode::Rejected => break,
                _ => tokio::time::sleep(UNIT).await,
            }
        }
    }
    None
}

/// This app (a guest) carries on the game as host, with its copy and the
/// same secret. It starts stopped until it has the majority.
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
    // Whoever left on purpose does not vote again: with them out, two players
    // (or just one) carry on the game without waiting for anyone.
    if let Some(gone) = gone {
        host_state.mark_gone(gone);
    }
    table.with_session(|m| {
        if let Some(s) = m.as_mut() {
            s.net = Some(NetSession::Host(host_state.clone()));
        }
    });
    watch_absent(&host_state, table.clone(), MULLIGAN_TIMEOUT);
    // `handle` also launches the majority watchdog.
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
    tracing::info!(epoch, player = me.0, "this app carries on as host");
}

/// The watchdog of a direct code host: it stops without the majority,
/// activates with it and, while stopped, tries to join another.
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
                    tracing::warn!("the host loses the majority: stopping");
                    a.set_active(false);
                    minority_since = None;
                }
            } else {
                minority_since = None;
            }
        } else if a.has_majority() {
            let from = *majority_since.get_or_insert_with(Instant::now);
            if from.elapsed() >= ACTIVATE_AFTER {
                tracing::info!("the host has the majority: playing");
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

/// A stopped host tries to join another: one with an earlier seat
/// even if stopped, one with a later seat only if already playing. If it succeeds, it lets go
/// of its own and carries on as a guest.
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
            tracing::info!(player = n.player.0, "the stopped host joins another");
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
        // If the host leaving says who carries on, that one goes first.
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
