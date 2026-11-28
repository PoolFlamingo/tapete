//! **Un jugador invitado**: se conecta al anfitrión con el código, manda su
//! deck y, cuando empieza la partida, guarda una copia entera (la
//! `Bienvenida`) que pone al día con cada evento, en orden de `seq`. La
//! pantalla recibe lo mismo que en solitario (vista y parches de la sesión).
//!
//! - Sus intenciones llevan un `id` creciente y se guardan hasta que llega el
//!   evento que las confirma (o su rechazo); al reconectar se reenvían y el
//!   anfitrión tira las que ya aplicó.
//! - Un hueco en los `seq` → pide desde el que falta. Un evento que no
//!   encaja o una huella distinta → pide la partida entera.
//! - Si se corta: hasta 5 intentos con espera creciente (1, 2, 4, 8, 16 s);
//!   mientras, la pantalla sabe que se está reconectando. Con código
//!   directo, a los 3 intentos se busca al anfitrión que sigue
//!   (`sucesion::buscar`, Fase K).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use iroh::endpoint::{Connection, RecvStream, SendStream};
use iroh::Endpoint;
use mesa::action::Action;
use mesa::setup::TableDeck;
use tokio::sync::{mpsc, Mutex};

use super::code::Code;
use super::node::{net_error, ALPN_TABLE};
use super::protocol::{
    app_version, read_from_host, write_to_host, FromHost, PlayerNode, RoomRole, ToHost, PROTOCOL,
};
use super::spectator::{PatchOutcome, SpectatorView};
use super::table::{NetNotice, Table};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::table::matches::SideboardView;
use crate::table::session::{Received, Session};

const ATTEMPTS: u32 = 5;
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);

/// Lo que guarda la sesión del invitado para hablar con el anfitrión.
pub struct Guest {
    pub epoch: u32,
    /// De qué unión es (un bucle viejo no toca la sesión de otra).
    pub join: u64,
    pub(crate) tx: mpsc::UnboundedSender<ToHost>,
    next: u64,
    /// Intenciones mandadas y aún sin confirmar.
    pub pending: BTreeMap<u64, Action>,
    /// Quién es quién (para seguir de anfitrión si el de ahora se va).
    pub nodes: Vec<PlayerNode>,
    /// Quien espera la respuesta del anfitrión sobre el banquillo.
    pub sideboard: Option<tokio::sync::oneshot::Sender<Result<SideboardView, String>>>,
}

impl Guest {
    pub fn create(epoch: u32, join: u64, tx: mpsc::UnboundedSender<ToHost>) -> Self {
        Guest {
            epoch,
            join,
            tx,
            next: 0,
            pending: BTreeMap::new(),
            nodes: Vec::new(),
            sideboard: None,
        }
    }

    /// Le pide algo del banquillo al anfitrión (`PideBanquillo` o
    /// `CambiaBanquillo`); la respuesta llega por el canal que devuelve.
    pub fn ask_sideboard(
        &mut self,
        question: ToHost,
    ) -> AppResult<tokio::sync::oneshot::Receiver<Result<SideboardView, String>>> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.tx
            .send(question)
            .map_err(|_| AppError::new(ErrorCode::Network).with("motivo", "desconectado"))?;
        self.sideboard = Some(tx);
        Ok(rx)
    }

    /// Manda una intención al anfitrión.
    pub fn send(&mut self, action: Action) -> AppResult<()> {
        self.next += 1;
        let id = self.next;
        self.pending.insert(id, action.clone());
        self.tx
            .send(ToHost::Intent { id, action })
            .map_err(|_| AppError::new(ErrorCode::Network).with("motivo", "desconectado"))
    }

    pub fn confirmed(&mut self, id: u64) {
        self.pending.remove(&id);
    }

    /// Tras volver a conectar: las que no llegaron a confirmarse.
    pub fn resend(&self) {
        for (id, action) in &self.pending {
            let _ = self.tx.send(ToHost::Intent {
                id: *id,
                action: action.clone(),
            });
        }
    }
}

/// Con qué se entra a una partida.
#[derive(Clone)]
pub struct JoinInfo {
    pub code: Code,
    pub nickname: String,
    pub role: RoomRole,
    /// El deck (los espectadores no traen).
    pub deck: Option<TableDeck>,
}

static JOINS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Si la sesión de la mesa es la de esta unión (o aún no hay ninguna).
fn is_mine<M: Table>(table: &M, join: u64) -> bool {
    table.with_session(|m| match m.as_ref().map(|s| &s.net) {
        None => true,
        Some(Some(crate::table::session::NetSession::Guest(i))) => i.join == join,
        Some(_) => false,
    })
}

/// La conexión recién hecha y la primera respuesta del anfitrión.
pub(super) type FirstReply = (Connection, SendStream, RecvStream, FromHost);

/// Cómo acabó una conexión con el anfitrión.
enum Ending {
    /// Se cortó: se intenta volver.
    Dropped,
    Closed,
    Refused(String),
    /// El anfitrión se fue a propósito y dice quién sigue (Fase K).
    Handover(super::succession::Handover),
}

/// Conecta, manda el `Hola` y espera la primera respuesta (si es un
/// rechazo, error con su motivo).
pub(super) async fn connect(
    ep: &Endpoint,
    u: &JoinInfo,
    last_seq: Option<u64>,
    epoch: u32,
    only_if_active: bool,
) -> AppResult<FirstReply> {
    let conn = ep
        .connect(u.code.addr.clone(), ALPN_TABLE)
        .await
        .map_err(net_error)?;
    let (mut tx, mut rx) = conn.open_bi().await.map_err(net_error)?;
    write_to_host(
        &mut tx,
        &ToHost::Hello {
            protocol: PROTOCOL,
            app_version: app_version(),
            catalog_version: mesa::CATALOG_VERSION,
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
        .map_err(|_| AppError::new(ErrorCode::Network).with("motivo", "sin_respuesta"))?
        .map_err(net_error)?;
    if let FromHost::Rejection { id: None, reason } = &first_one {
        return Err(AppError::new(ErrorCode::Rejected).with("motivo", reason.clone()));
    }
    Ok((conn, tx, rx, first_one))
}

/// Una unión en marcha: por dónde mandar y la tarea que la atiende.
#[derive(Debug)]
pub struct GuestLink {
    pub tx: mpsc::UnboundedSender<ToHost>,
    pub task: tokio::task::AbortHandle,
    /// La conexión de ahora con el anfitrión (cambia al reconectar): por
    /// ella se le piden las imágenes.
    pub current: Arc<std::sync::Mutex<Option<Connection>>>,
    /// Se va a propósito: el bucle no vuelve a conectar.
    leaving: Arc<std::sync::atomic::AtomicBool>,
    /// El nombre que se puso después de unirse: al reconectar se entra con él.
    nickname: Arc<std::sync::Mutex<Option<String>>>,
}

impl GuestLink {
    /// Cambia cómo se llama en la sala de espera: se lo dice al anfitrión,
    /// que se lo cuenta a todos. Devuelve el nombre ya limpio.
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

    /// Cambia el deck con el que se juega, en la sala de espera.
    pub fn change_deck(&self, deck: TableDeck) {
        let _ = self.tx.send(ToHost::Preparation { deck });
    }

    pub fn connection(&self) -> Option<Connection> {
        match self.current.lock() {
            Ok(g) => g.clone(),
            Err(e) => e.into_inner().clone(),
        }
    }

    /// Se despide del anfitrión y deja de atenderlo.
    pub async fn leave_game(self) {
        self.leaving
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = self.tx.send(ToHost::Goodbye);
        // Un momento para que el adiós salga antes de cortar.
        tokio::time::sleep(Duration::from_millis(150)).await;
        self.task.abort();
    }
}

/// Se une a una partida: conecta (o devuelve por qué no) y deja una tarea
/// atendiendo al anfitrión hasta que acabe.
pub async fn join_game<M: Table>(ep: Endpoint, u: JoinInfo, table: M) -> AppResult<GuestLink> {
    let (conn, mut tx, rx, first_one) = connect(&ep, &u, None, 1, false).await?;
    if let Some(deck) = &u.deck {
        write_to_host(&mut tx, &ToHost::Preparation { deck: deck.clone() })
            .await
            .map_err(net_error)?;
    }
    Ok(continue_with(ep, u, table, (conn, tx, rx, first_one)))
}

/// Deja una tarea atendiendo a un anfitrión con el que ya se conectó (al
/// unirse o, en un traspaso, el anfitrión de antes que se une al nuevo).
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

/// Lo que el bucle de una unión comparte con quien lo lanzó.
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
        // Sin conexión hasta que vuelva (la sala del servidor lo mira para
        // avisar de que el host se cayó).
        if let Ok(mut c) = connection.lock() {
            *c = None;
        }
        // Otra unión (o esta app pasó a anfitrión), o se va: esta ya no manda.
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
        // Si cambió su nombre en la sala, vuelve con el nuevo.
        if let Some(a) = nickname.lock().ok().and_then(|a| a.clone()) {
            u.nickname = a;
        }
        // Volver a conectar, con el último evento que se tiene. Con código
        // directo se prueba menos: luego se busca al anfitrión que sigue. Si
        // se fue a propósito, no se espera a nadie: se busca al que sigue.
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
                    let reason = e.params.get("motivo").cloned().unwrap_or_default();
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
                // Esta app sigue de anfitrión: este bucle ya no hace falta.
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

/// Le llega a quien esperaba lo del banquillo.
fn answer_sideboard<M: Table>(table: &M, r: Result<SideboardView, String>) {
    table.with_session(|m| {
        if let Some(Some(crate::table::session::NetSession::Guest(i))) =
            m.as_mut().map(|s| &mut s.net)
        {
            if let Some(tx) = i.sideboard.take() {
                let _ = tx.send(r);
            }
        }
    });
}

/// El anfitrión cerró la partida: la pantalla se entera y se olvida.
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

/// Atiende una conexión con el anfitrión hasta que se corta o se cierra.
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
    // Lo que sale hacia el anfitrión, por su propia tarea.
    let input2 = input.clone();
    let writer = tokio::spawn(async move {
        let mut e = input2.lock().await;
        while let Some(m) = e.recv().await {
            if write_to_host(&mut tx, &m).await.is_err() {
                break;
            }
        }
    });
    // Los streams que abra el anfitrión piden imágenes de esta app.
    let images = tokio::spawn(super::images::serve_connection(
        conn.clone(),
        table.clone(),
        None,
    ));
    // Las imágenes de los demás, de antemano (sin esperar a que se jueguen).
    let preload = tokio::spawn(super::images::preload_guest(table.clone(), conn.clone()));
    // Latidos, enlaces y movimiento en vivo, por datagramas (E7, E10).
    let latency = tokio::spawn(super::latency::handle_guest(
        conn.clone(),
        table.clone(),
        std::sync::Arc::new(super::latency::now_ms),
        super::latency::HEARTBEAT_EVERY,
    ));
    // Tras volver, las intenciones que no se llegaron a confirmar.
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
                    tracing::info!(error = %e, "se cortó la conexión con el anfitrión");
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
        conn.close(0u32.into(), b"fin");
    }
    end
}

/// Lo que hace el invitado con un mensaje del anfitrión.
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
                        // Puede ser otra unión (el anfitrión cambió): desde
                        // ahora, esta.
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
                    // El anfitrión de antes que sigue de invitado (Fase K): la
                    // pantalla ya estaba suscrita a su sesión.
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
            // Desde aquí, si se cae, puede volver (`vuelta.rs`); con el código
            // del anfitrión de ahora, que tras un traspaso es otro.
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
                // Que mande la partida entera.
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
        FromHost::Sideboard { view } => answer_sideboard(table, Ok(view)),
        FromHost::SideboardRefused { reason } => answer_sideboard(table, Err(reason)),
        FromHost::Match {
            current_match,
            first,
        } => table.with_session(|m| {
            if let Some(s) = m.as_mut() {
                s.current_match = current_match;
                s.config.first = first;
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
