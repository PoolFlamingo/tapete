//! **A guest player**: connects to the host with the code, sends its
//! deck and, when the game starts, keeps a whole copy (the
//! `Welcome`) that it updates with each event, in `seq` order. The
//! screen receives the same as in solo play (the session's view and patches).
//!
//! - Their intents carry an increasing `id` and are kept until the
//!   event that confirms them arrives (or their rejection); on reconnecting they are resent and the
//!   host drops those it already applied.
//! - A gap in the `seq`s → asks from the missing one. An event that does not
//!   fit or a different fingerprint → asks for the whole game.
//! - If it drops: up to 5 attempts with a growing wait (1, 2, 4, 8, 16 s);
//!   meanwhile, the screen knows it is reconnecting. With a direct
//!   code, after 3 attempts the host that carries on is looked for
//!   (`succession::find`, Phase K).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use iroh::endpoint::{Connection, RecvStream, SendStream};
use iroh::Endpoint;
use table_engine::action::Action;
use table_engine::setup::TableDeck;
use tokio::sync::{mpsc, Mutex};

use super::code::Code;
use super::node::{net_error, ALPN_TABLE};
use super::protocol::{
    app_version, read_from_host, write_to_host, FromHost, PlayerNode, RoomRole, ToHost, PROTOCOL,
};
use super::spectator::{PatchOutcome, SpectatorView};
use super::table::{NetNotice, Table};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::table::session::{Received, Session};

const ATTEMPTS: u32 = 5;
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);

/// What the guest session keeps to talk to the host.
pub struct Guest {
    pub epoch: u32,
    /// Which join it belongs to (an old loop does not touch another's session).
    pub join: u64,
    pub(crate) tx: mpsc::UnboundedSender<ToHost>,
    /// The number of the last intent sent. 🛑 It starts at the clock, never at 0: the host drops
    /// whatever is not above the last one it saw from this player, and an app that was closed and
    /// comes back to the game would have its first plays thrown away in silence.
    next: u64,
    /// Intents sent and not yet confirmed.
    pub pending: BTreeMap<u64, Action>,
    /// Who is who (to carry on as host if the current one leaves).
    pub nodes: Vec<PlayerNode>,
    /// Whoever is waiting for the host's answer to a deck change (`ChangeDeck`).
    pub deck_change: Option<tokio::sync::oneshot::Sender<Result<(), String>>>,
}

impl Guest {
    pub fn create(epoch: u32, join: u64, tx: mpsc::UnboundedSender<ToHost>) -> Self {
        Guest {
            epoch,
            join,
            tx,
            next: crate::table::session::now_ms(),
            pending: BTreeMap::new(),
            nodes: Vec::new(),
            deck_change: None,
        }
    }

    /// Sends the host the deck this player wants for the next game; the answer arrives
    /// through the channel it returns (`DeckChanged` for this seat, or `DeckChangeRefused`).
    pub fn ask_deck_change(
        &mut self,
        deck: table_engine::setup::TableDeck,
    ) -> AppResult<tokio::sync::oneshot::Receiver<Result<(), String>>> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.tx
            .send(ToHost::ChangeDeck { deck })
            .map_err(|_| AppError::new(ErrorCode::Network).with("reason", "disconnected"))?;
        self.deck_change = Some(tx);
        Ok(rx)
    }

    /// Sends an intent to the host.
    pub fn send(&mut self, action: Action) -> AppResult<()> {
        self.next += 1;
        let id = self.next;
        self.pending.insert(id, action.clone());
        self.tx
            .send(ToHost::Intent { id, action })
            .map_err(|_| AppError::new(ErrorCode::Network).with("reason", "disconnected"))
    }

    pub fn confirmed(&mut self, id: u64) {
        self.pending.remove(&id);
    }

    /// After reconnecting: those that were never confirmed.
    pub fn resend(&self) {
        for (id, action) in &self.pending {
            let _ = self.tx.send(ToHost::Intent {
                id: *id,
                action: action.clone(),
            });
        }
    }
}

/// What a game is entered with.
#[derive(Clone)]
pub struct JoinInfo {
    pub code: Code,
    pub nickname: String,
    pub role: RoomRole,
    /// The deck (spectators bring none).
    pub deck: Option<TableDeck>,
}

static JOINS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Whether the table session is this join's (or there is none yet).
fn is_mine<M: Table>(table: &M, join: u64) -> bool {
    table.with_session(|m| match m.as_ref().map(|s| &s.net) {
        None => true,
        Some(Some(crate::table::session::NetSession::Guest(i))) => i.join == join,
        Some(_) => false,
    })
}

/// The freshly made connection and the host's first response.
pub(super) type FirstReply = (Connection, SendStream, RecvStream, FromHost);

/// How a connection with the host ended.
enum Ending {
    /// It dropped: try to return.
    Dropped,
    Closed,
    Refused(String),
    /// The host left on purpose and says who carries on (Phase K).
    Handover(super::succession::Handover),
}

/// Connects, sends the `Hello` and waits for the first response (if it is a
/// rejection, an error with its reason).
pub(super) async fn connect(
    ep: &Endpoint,
    u: &JoinInfo,
    last_seq: Option<u64>,
    epoch: u32,
    only_if_active: bool,
) -> AppResult<FirstReply> {
    let conn = super::node::connect(ep, u.code.addr.clone(), ALPN_TABLE).await?;
    let (mut tx, mut rx) = conn.open_bi().await.map_err(net_error)?;
    write_to_host(
        &mut tx,
        &ToHost::Hello {
            protocol: PROTOCOL,
            app_version: app_version(),
            catalog_version: table_engine::CATALOG_VERSION,
            role: u.role,
            nickname: u.nickname.clone(),
            secret: Some(u.code.secret.clone()),
            last_seq,
            epoch,
            address: serde_json::to_string(&ep.addr()).ok(),
            only_if_active,
        },
    )
    .await
    .map_err(net_error)?;
    let first_one = tokio::time::timeout(REPLY_TIMEOUT, read_from_host(&mut rx))
        .await
        .map_err(|_| AppError::new(ErrorCode::Network).with("reason", "no_reply"))?
        .map_err(net_error)?;
    if let FromHost::Rejection { id: None, reason } = &first_one {
        return Err(AppError::new(ErrorCode::Rejected).with("reason", reason.clone()));
    }
    Ok((conn, tx, rx, first_one))
}

/// A join in progress: where to send and the task that serves it.
#[derive(Debug)]
pub struct GuestLink {
    pub tx: mpsc::UnboundedSender<ToHost>,
    pub task: tokio::task::AbortHandle,
    /// The current connection with the host (changes on reconnecting): images
    /// are requested through it.
    pub current: Arc<std::sync::Mutex<Option<Connection>>>,
    /// Leaves on purpose: the loop does not reconnect.
    leaving: Arc<std::sync::atomic::AtomicBool>,
    /// The name set after joining: on reconnecting it enters with it.
    nickname: Arc<std::sync::Mutex<Option<String>>>,
}

impl GuestLink {
    /// Changes its name in the waiting room: tells the host,
    /// which tells everyone. Returns the already cleaned name.
    pub fn change_nickname(&self, nickname: &str) -> String {
        let clean = super::host::clean_player_nickname(nickname);
        if clean.is_empty() {
            return clean;
        }
        if let Ok(mut a) = self.nickname.lock() {
            *a = Some(clean.clone());
        }
        let _ = self.tx.send(ToHost::Nickname {
            nickname: clean.clone(),
        });
        clean
    }

    /// Changes the deck being played with, in the waiting room.
    pub fn change_deck(&self, deck: TableDeck) {
        let _ = self.tx.send(ToHost::Preparation { deck });
    }

    pub fn connection(&self) -> Option<Connection> {
        match self.current.lock() {
            Ok(g) => g.clone(),
            Err(e) => e.into_inner().clone(),
        }
    }

    /// Says goodbye to the host and stops serving it.
    pub async fn leave_game(self) {
        self.leaving
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = self.tx.send(ToHost::Goodbye);
        // A moment so that the goodbye goes out before cutting.
        tokio::time::sleep(Duration::from_millis(150)).await;
        self.task.abort();
    }
}

/// Joins a game: connects (or returns why not) and leaves a task
/// serving the host until it ends.
pub async fn join_game<M: Table>(ep: Endpoint, u: JoinInfo, table: M) -> AppResult<GuestLink> {
    let (conn, mut tx, rx, first_one) = connect(&ep, &u, None, 1, false).await?;
    if let Some(deck) = &u.deck {
        write_to_host(&mut tx, &ToHost::Preparation { deck: deck.clone() })
            .await
            .map_err(net_error)?;
    }
    Ok(continue_with(ep, u, table, (conn, tx, rx, first_one)))
}

/// Leaves a task serving a host already connected to (on
/// joining or, in a handover, the former host joining the new one).
pub(super) fn continue_with<M: Table>(
    ep: Endpoint,
    u: JoinInfo,
    table: M,
    first_one: FirstReply,
) -> GuestLink {
    let (conn, tx, rx, first_one) = first_one;
    let (output, input) = mpsc::unbounded_channel::<ToHost>();
    let input = Arc::new(Mutex::new(input));
    let join = JOINS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let for_leaving = output.clone();
    let current = Arc::new(std::sync::Mutex::new(Some(conn.clone())));
    let leaving = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let nickname = Arc::new(std::sync::Mutex::new(None));
    let task = tokio::spawn(accept_loop(
        ep,
        u,
        table,
        join,
        Channels {
            output,
            input,
            connection: current.clone(),
            leaving: leaving.clone(),
            nickname: nickname.clone(),
        },
        (conn, tx, rx, first_one),
    ));
    GuestLink {
        tx: for_leaving,
        task: task.abort_handle(),
        current,
        leaving,
        nickname,
    }
}

/// What the loop of a join shares with whoever launched it.
struct Channels {
    output: mpsc::UnboundedSender<ToHost>,
    input: Arc<Mutex<mpsc::UnboundedReceiver<ToHost>>>,
    connection: Arc<std::sync::Mutex<Option<Connection>>>,
    leaving: Arc<std::sync::atomic::AtomicBool>,
    nickname: Arc<std::sync::Mutex<Option<String>>>,
}

async fn accept_loop<M: Table>(
    ep: Endpoint,
    mut u: JoinInfo,
    table: M,
    join: u64,
    channels: Channels,
    first_one: (Connection, SendStream, RecvStream, FromHost),
) {
    let Channels {
        output,
        input,
        connection,
        leaving,
        nickname,
    } = channels;
    let mut current = Some(first_one);
    loop {
        let Some((conn, tx, rx, m)) = current.take() else {
            return;
        };
        let mut handover = None;
        if let Ok(mut c) = connection.lock() {
            *c = Some(conn.clone());
        }
        let end = handle(&conn, tx, rx, m, &table, join, &output, &input, &u).await;
        // Without a connection until it returns (the server room looks at it to
        // report that the host dropped).
        if let Ok(mut c) = connection.lock() {
            *c = None;
        }
        // Another join (or this app became host), or it is leaving: this one no longer rules.
        if !is_mine(&table, join) || leaving.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        match end {
            Ending::Closed => {
                table.remember_rejoin(None);
                close(&table);
                table.notify(NetNotice::Closed);
                return;
            }
            Ending::Refused(reason) => {
                table.remember_rejoin(None);
                table.notify(NetNotice::Refused { reason });
                return;
            }
            Ending::Handover(t) => handover = Some(t),
            Ending::Dropped => {}
        }
        // If they changed their name in the room, they return with the new one.
        if let Some(a) = nickname.lock().ok().and_then(|a| a.clone()) {
            u.nickname = a;
        }
        // Reconnect, with the last event held. With a direct
        // code fewer attempts are made: then the host that carries on is looked for. If
        // it left on purpose, nobody is waited for: the one that carries on is looked for.
        let attempts = if handover.is_some() {
            0
        } else if super::succession::can_hand_over_game(&u) {
            super::succession::ATTEMPTS_BEFORE
        } else {
            ATTEMPTS
        };
        for attempt in 1..=attempts {
            if !is_mine(&table, join) {
                return;
            }
            table.notify(NetNotice::Reconnecting { attempt });
            tokio::time::sleep(super::succession::UNIT * (1 << (attempt - 1))).await;
            let (last, epoch) = table
                .with_session(|m| {
                    m.as_ref().map(|s| {
                        let epoch = match &s.net {
                            Some(crate::table::session::NetSession::Guest(i)) => i.epoch,
                            _ => 1,
                        };
                        (Some(s.game().seq), epoch)
                    })
                })
                .or_else(|| {
                    table.spectator_view(|m| m.as_ref().map(|v| (Some(v.view.version), v.epoch)))
                })
                .unwrap_or((None, 1));
            let attempt = tokio::time::timeout(
                super::succession::ATTEMPT_TIMEOUT,
                connect(&ep, &u, last, epoch, false),
            )
            .await
            .unwrap_or_else(|_| Err(AppError::new(ErrorCode::Network)));
            match attempt {
                Ok(c) => {
                    table.notify(NetNotice::Connected);
                    current = Some(c);
                    break;
                }
                Err(e) if e.code == ErrorCode::Rejected => {
                    let reason = e.params.get("reason").cloned().unwrap_or_default();
                    table.remember_rejoin(None);
                    table.notify(NetNotice::Refused { reason });
                    return;
                }
                Err(_) => {}
            }
        }
        if current.is_none() && is_mine(&table, join) {
            match super::succession::find(&ep, &mut u, &table, handover).await {
                Some(super::succession::Search::Connected(c)) => current = Some(c),
                // This app carries on as host: this loop is no longer needed.
                Some(super::succession::Search::Host) => return,
                None => {}
            }
        }
        if current.is_none() {
            if is_mine(&table, join) {
                table.notify(NetNotice::Lost);
            }
            return;
        }
    }
}

/// It reaches whoever was waiting for the answer to their deck change.
fn answer_deck_change(s: &mut crate::table::session::Session, r: Result<(), String>) {
    if let Some(crate::table::session::NetSession::Guest(i)) = &mut s.net {
        if let Some(tx) = i.deck_change.take() {
            let _ = tx.send(r);
        }
    }
}

/// The host closed the game: the screen is told and it is forgotten.
fn close<M: Table>(table: &M) {
    table.with_session(|m| {
        if let Some(s) = m.as_mut() {
            s.close();
        }
        *m = None;
    });
    table.spectator_view(|m| {
        if let Some(v) = m.as_mut() {
            v.close();
        }
        *m = None;
    });
}

/// Serves a connection with the host until it drops or closes.
#[allow(clippy::too_many_arguments)]
async fn handle<M: Table>(
    conn: &Connection,
    mut tx: SendStream,
    mut rx: RecvStream,
    first_one: FromHost,
    table: &M,
    join: u64,
    output: &mpsc::UnboundedSender<ToHost>,
    input: &Arc<Mutex<mpsc::UnboundedReceiver<ToHost>>>,
    u: &JoinInfo,
) -> Ending {
    // What goes out to the host, through its own task.
    let input2 = input.clone();
    let writer = tokio::spawn(async move {
        let mut e = input2.lock().await;
        while let Some(m) = e.recv().await {
            if write_to_host(&mut tx, &m).await.is_err() {
                break;
            }
        }
    });
    // The streams the host opens request images from this app.
    let images = tokio::spawn(super::images::serve_connection(
        conn.clone(),
        table.clone(),
        None,
    ));
    // The others' images, in advance (without waiting for them to be played).
    let preload = tokio::spawn(super::images::preload_guest(table.clone(), conn.clone()));
    // Heartbeats, links and live movement, by datagrams (E7, E10).
    let latency = tokio::spawn(super::latency::handle_guest(
        conn.clone(),
        table.clone(),
        std::sync::Arc::new(super::latency::now_ms),
        super::latency::HEARTBEAT_EVERY,
    ));
    // After returning, the intents that were never confirmed.
    table.with_session(|m| {
        if let Some(Some(crate::table::session::NetSession::Guest(i))) = m.as_ref().map(|s| &s.net)
        {
            i.resend();
        }
    });
    let mut next = Some(first_one);
    let end = loop {
        let m = match next.take() {
            Some(m) => m,
            None => match read_from_host(&mut rx).await {
                Ok(m) => m,
                Err(e) => {
                    tracing::info!(error = %e, "the connection with the host dropped");
                    break Ending::Dropped;
                }
            },
        };
        if let Some(end) = receive(m, table, join, output, u) {
            break end;
        }
    };
    writer.abort();
    images.abort();
    preload.abort();
    latency.abort();
    if !matches!(end, Ending::Dropped) {
        conn.close(0u32.into(), b"done");
    }
    end
}

/// What the guest does with a message from the host.
fn receive<M: Table>(
    m: FromHost,
    table: &M,
    join: u64,
    output: &mpsc::UnboundedSender<ToHost>,
    u: &JoinInfo,
) -> Option<Ending> {
    match m {
        FromHost::Room { players } => table.notify(NetNotice::Room { players }),
        FromHost::Welcome {
            epoch,
            me,
            game,
            nodes,
        } => {
            let fresh = table.with_session(|m| match m.as_mut() {
                Some(s) if matches!(s.net, Some(crate::table::session::NetSession::Guest(_))) => {
                    if let Some(crate::table::session::NetSession::Guest(i)) = &mut s.net {
                        // It may be another join (the host changed): from
                        // now on, this one.
                        i.epoch = epoch;
                        i.nodes = nodes;
                        i.join = join;
                        i.tx = output.clone();
                    }
                    s.receive_game(*game, me);
                    false
                }
                _ => {
                    let mut inv = Guest::create(epoch, join, output.clone());
                    inv.nodes = nodes;
                    // The former host that carries on as a guest (Phase K): the
                    // screen was already subscribed to its session.
                    let channel = m.as_mut().and_then(Session::take_channel);
                    let mut fresh = Session::as_guest(*game, me, inv);
                    let existed = channel.is_some();
                    if let Some(c) = channel {
                        fresh.subscribe(c);
                    }
                    *m = Some(fresh);
                    !existed
                }
            });
            if fresh {
                table.notify(NetNotice::Started);
            }
            // From here on, if it drops, it can return (`rejoin.rs`); with the code
            // of the current host, which after a handover is another one.
            if u.role == RoomRole::Player {
                table.remember_rejoin(Some(u));
            }
        }
        FromHost::Event {
            epoch,
            event,
            confirms,
            fingerprint,
        } => {
            let r = table.with_session(|m| {
                let s = m.as_mut()?;
                if let Some(crate::table::session::NetSession::Guest(i)) = &s.net {
                    if epoch < i.epoch {
                        return Some(Received::Discarded);
                    }
                }
                let r = s.receive(*event, fingerprint.as_deref());
                if let (Some(id), Received::Applied) = (confirms, r) {
                    s.confirmed(id);
                }
                Some(r)
            });
            match r {
                Some(Received::Gap(from)) => {
                    let _ = output.send(ToHost::Ask { from_seq: from });
                }
                // Have it send the whole game.
                Some(Received::OutOfSync) => {
                    let _ = output.send(ToHost::Ask { from_seq: 0 });
                }
                _ => {}
            }
        }
        FromHost::Rejection { id: None, reason } => return Some(Ending::Refused(reason)),
        FromHost::Rejection { id, reason } => table.with_session(|m| {
            if let Some(s) = m.as_mut() {
                s.refused(id, reason);
            }
        }),
        FromHost::SpectatorView { epoch, view, nodes } => {
            let fresh = table.spectator_view(|m| {
                let fresh = match m.as_mut() {
                    Some(v) => {
                        v.full_view(epoch, *view);
                        false
                    }
                    None => {
                        *m = Some(SpectatorView::create(epoch, *view));
                        true
                    }
                };
                if let Some(v) = m.as_mut().filter(|_| !nodes.is_empty()) {
                    v.nodes = nodes;
                }
                fresh
            });
            if fresh {
                table.notify(NetNotice::Started);
            }
        }
        FromHost::SpectatorPatch {
            epoch,
            patch,
            event,
        } => {
            let r = table.spectator_view(|m| {
                m.as_mut()
                    .map(|v| v.patch(epoch, *patch, event.map(|e| *e)))
            });
            if r == Some(PatchOutcome::Gap) {
                let _ = output.send(ToHost::Ask { from_seq: 0 });
            }
        }
        // Nobody with this protocol sends them (there is no sideboard since 12).
        FromHost::Sideboard { .. } | FromHost::SideboardRefused { .. } => {}
        FromHost::DeckChanged { player, deck } => table.with_session(|m| {
            if let Some(s) = m.as_mut() {
                if player == s.me {
                    answer_deck_change(s, Ok(()));
                }
                s.deck_changed(player, deck);
            }
        }),
        FromHost::DeckChangeRefused { reason } => table.with_session(|m| {
            if let Some(s) = m.as_mut() {
                answer_deck_change(s, Err(reason));
            }
        }),
        FromHost::Match {
            current_match,
            first,
            deck_change,
        } => table.with_session(|m| {
            if let Some(s) = m.as_mut() {
                s.current_match = current_match;
                s.config.first = first;
                s.config.deck_change = deck_change;
            }
        }),
        FromHost::Closed => return Some(Ending::Closed),
        FromHost::Handover { player, successor } => {
            return Some(Ending::Handover(super::succession::Handover {
                gone: player,
                successor,
            }))
        }
    }
    None
}
