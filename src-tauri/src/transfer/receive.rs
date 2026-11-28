//! **Recibir un deck**: el lado de quien espera.
//!
//! «Recibir» abre un modo de espera de 15 minutos: un código `PBD1-…` con su
//! QR (el secreto vale una sola vez) y, si hay mDNS, un anuncio en la red
//! local. El código vale desde cualquier sitio con internet; da tiempo a mandarlo
//! por mensaje y a que la otra persona lo pegue. Entra **una** conexión a la vez,
//! y solo si trae el secreto o si trae el pase del anuncio y la persona acepta
//! el código de 8 cifras. Después:
//!
//! 1. llega la **oferta** (los decks, con su peso y si traen proxies), se
//!    enseña con lo que ya hay aquí del mismo linaje y la persona elige por
//!    deck: con proxies, solo cartas originales o no, y si ya existe,
//!    reemplazar o guardar los dos;
//! 2. se piden solo los aceptados y llegan uno a uno, a un fichero de la
//!    caché, con su tamaño y su SHA-256 comprobados;
//! 3. cada uno se importa con `package::import_con` (que no se fía de nada).
//!
//! 🛑 Nada llega a la biblioteca a medias: un paquete se importa solo si ha
//! llegado entero y con su huella; si se corta, se borra lo que hubiera en la
//! caché y el deck que se estaba recibiendo no existe. Los que ya se habían
//! recibido enteros antes del corte se quedan (cada uno es un deck completo).

use std::time::Duration;

use iroh::endpoint::Connection;
use iroh::Endpoint;
use iroh::EndpointId;
use tokio::sync::oneshot;
use tokio::task::AbortHandle;
use tokio::time::timeout;

use super::discover::{self, Announcement};
use super::protocol::{
    clean_nickname, read, receive_bytes, validate_offer, write, ToReceiver, ToSender, VERSION,
};
use super::types::{
    Choice, Conflict, Decision, Newer, OfferedDeck, OpResult, OpStatus, Progress, ReceiverPhase,
    ReceiverState, RemoteDevice, Resolution, ReviewedDeck,
};
use super::{
    cut_reason, fits_when_receiving, lock, register, unregister, Reply, TempFolder, TransferEnv,
    CLOSE_CANCELLED, CLOSE_DONE, CLOSE_NO_SPACE, CLOSE_UNEXPECTED,
};
use crate::android::MulticastUse;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::net::code::{new_secret, same_secret, Code};
use crate::package::{self, ImportOptions, ImportTarget};
use crate::store::{decks, lineage, now_ms};

/// Cuánto dura el código (y el anuncio) si nadie llega.
pub const EXPIRY: Duration = Duration::from_secs(15 * 60);
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
const OFFER_TIMEOUT: Duration = Duration::from_secs(60);
const DECISION_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// Quien envía hace cada paquete justo antes de mandarlo, y comprimir un deck
/// grande puede llevar mucho en un móvil. Si se va, la conexión se cierra y se
/// nota antes.
const PACKAGE_TIMEOUT: Duration = Duration::from_secs(60 * 60);
const END_TIMEOUT: Duration = Duration::from_secs(20);
/// Cada cuánto se avisa de cómo va un paquete.
const NOTICE_EVERY: Duration = Duration::from_millis(100);

/// El modo «Recibir» abierto (uno por app).
pub(crate) struct DeckReceiver {
    pub gen: u64,
    pub ep_id: EndpointId,
    /// El secreto del código, hasta que alguien lo usa.
    pub secret: Option<String>,
    /// El pase del anuncio de la red local, si se anuncia.
    pub pass: Option<String>,
    pub state: ReceiverState,
    /// Hay un intercambio en curso (no entra otro).
    pub busy: bool,
    pub request: Option<Reply<bool>>,
    pub decisions: Option<Reply<Vec<Decision>>>,
    pub conn: Option<Connection>,
    pub announcement: Option<Announcement>,
    pub tasks: Vec<AbortHandle>,
}

impl DeckReceiver {
    fn stop(&mut self) {
        self.announcement = None;
        for t in self.tasks.drain(..) {
            t.abort();
        }
    }
}

fn is_final(f: ReceiverPhase) -> bool {
    matches!(
        f,
        ReceiverPhase::Finished
            | ReceiverPhase::Cancelled
            | ReceiverPhase::Expired
            | ReceiverPhase::Error
    )
}

/// Cambia el estado del modo (si sigue siendo el mismo, `gen`) y avisa.
fn mutate<E: TransferEnv, R>(e: &E, gen: u64, f: impl FnOnce(&mut DeckReceiver) -> R) -> Option<R> {
    let (r, snap) = {
        let mut g = lock(&e.app_state().pasar.receiver);
        let r = g.as_mut().filter(|r| r.gen == gen)?;
        let out = f(r);
        (out, r.state.clone())
    };
    e.emit_receiver(&snap);
    Some(r)
}

/// ¿Está abierto «Recibir» esperando a alguien?
pub(crate) fn is_waiting<E: TransferEnv>(e: &E) -> bool {
    lock(&e.app_state().pasar.receiver)
        .as_ref()
        .is_some_and(|r| r.state.phase == ReceiverPhase::Waiting && !r.busy)
}

pub fn state<E: TransferEnv>(e: &E) -> Option<ReceiverState> {
    lock(&e.app_state().pasar.receiver)
        .as_ref()
        .map(|r| r.state.clone())
}

/// Abre «Recibir»: el código, su QR y el anuncio en la red local. Cierra el
/// que hubiera.
pub async fn open<E: TransferEnv>(
    e: &E,
    ep: Endpoint,
    nickname: &str,
    with_relay: bool,
) -> AppResult<ReceiverState> {
    close(e);
    let st = e.app_state();
    let ticket = st.pasar.new_receive_request();
    // Con relé, el código lleva el suyo: se espera (un poco) a tenerlo.
    if with_relay {
        let _ = timeout(Duration::from_secs(5), ep.online()).await;
    }
    // Mientras se esperaba, han cerrado la pantalla (u otro «Recibir» ha
    // tomado el relevo): nada de dejar uno abierto que no ve nadie.
    if st.pasar.receive_request() != ticket {
        return Err(AppError::new(ErrorCode::Cancelled));
    }
    // Lo que quedara de un intercambio anterior (si no hay otro en marcha).
    if lock(&st.pasar.sender).is_none() {
        let _ = std::fs::remove_dir_all(super::temp_folder(st));
    }
    let secret = new_secret()?;
    let codes = code_and_qr(&ep, &secret, with_relay)?;
    e.multicast(MulticastUse::Receive, true);
    let pass = new_secret()?;
    let announcement = match Announcement::create(&ep, nickname, &pass) {
        Ok(a) => Some(a),
        Err(err) => {
            tracing::info!(codigo = ?err.code, "pasar: sin anuncio en la red local");
            None
        }
    };
    let gen = st.pasar.next_generation();
    let current_state = ReceiverState {
        phase: ReceiverPhase::Waiting,
        code: codes.text,
        qr: codes.qr,
        message_code: codes.message,
        expires: now_ms() + EXPIRY.as_millis() as i64,
        nearby: announcement.is_some(),
        remote_capable: codes.remote_capable,
        remote: None,
        digits: None,
        offer: Vec::new(),
        progress: None,
        results: Vec::new(),
        error: None,
    };
    let ep_id = ep.id();
    let expiry = {
        let e = e.clone();
        tokio::spawn(async move {
            tokio::time::sleep(EXPIRY).await;
            let mut free = false;
            mutate(&e, gen, |r| {
                if r.state.phase == ReceiverPhase::Waiting && !r.busy {
                    r.state.phase = ReceiverPhase::Expired;
                    r.secret = None;
                    r.stop();
                    free = true;
                }
            });
            if free {
                e.multicast(MulticastUse::Receive, false);
            }
        })
        .abort_handle()
    };
    let mut tasks = vec![expiry];
    // Aún sin internet (un móvil que acaba de coger cobertura): cuando llegue, el
    // código se pone al día. El secreto es el mismo, así que el de antes sigue
    // valiendo para quien ya lo tenga en la misma red.
    if with_relay && !current_state.remote_capable {
        let (e, ep, secret) = (e.clone(), ep.clone(), secret.clone());
        tasks.push(
            tokio::spawn(async move {
                ep.online().await;
                match code_and_qr(&ep, &secret, with_relay) {
                    Ok(c) => {
                        mutate(&e, gen, |r| {
                            r.state.code = c.text;
                            r.state.qr = c.qr;
                            r.state.message_code = c.message;
                            r.state.remote_capable = c.remote_capable;
                        });
                    }
                    Err(err) => {
                        tracing::warn!(codigo = ?err.code, "pasar: el código no se pudo renovar");
                    }
                }
            })
            .abort_handle(),
        );
    }
    let pass = announcement.is_some().then_some(pass);
    *lock(&st.pasar.receiver) = Some(DeckReceiver {
        gen,
        ep_id,
        secret: Some(secret),
        pass,
        state: current_state.clone(),
        busy: false,
        request: None,
        decisions: None,
        conn: None,
        announcement,
        tasks,
    });
    register(e, ep);
    e.emit_receiver(&current_state);
    Ok(current_state)
}

/// Los códigos con la dirección de ahora.
struct CodeSet {
    /// Con las IP: el del QR, para quien está delante.
    text: String,
    qr: String,
    /// Solo con el relé: el que se manda por mensaje. Sin relé en este equipo
    /// (`con_rele` a `false`: una prueba o una red sin internet) lleva las IP, que
    /// es lo único con lo que se puede llegar.
    message: String,
    remote_capable: bool,
}

fn code_and_qr(ep: &Endpoint, secret: &str, with_relay: bool) -> AppResult<CodeSet> {
    let addr = discover::trim_address(&ep.addr(), discover::MAX_IP);
    let remote_capable = addr.addrs.iter().any(iroh::TransportAddr::is_relay);
    let as_text = |addr: iroh::EndpointAddr| {
        Code {
            addr,
            secret: secret.to_string(),
        }
        .to_deck_text()
    };
    let message = as_text(if with_relay {
        discover::without_direct(&addr)
    } else {
        addr.clone()
    })?;
    let text = as_text(addr)?;
    let qr = discover::qr_svg(&text)?;
    Ok(CodeSet {
        text,
        qr,
        message,
        remote_capable,
    })
}

/// Cierra «Recibir»: corta lo que hubiera en curso y deja de anunciarse.
pub fn close<E: TransferEnv>(e: &E) {
    e.app_state().pasar.new_receive_request();
    let old = lock(&e.app_state().pasar.receiver).take();
    if let Some(mut r) = old {
        if let Some(c) = r.conn.take() {
            c.close(CLOSE_CANCELLED.into(), b"cerrado");
        }
        r.stop();
        e.multicast(MulticastUse::Receive, false);
        // Sin «Recibir», el bucle propio no atiende el nodo: así no corta lo
        // que llegue para la mesa.
        unregister(r.ep_id);
    }
}

/// Cancela lo que haya: un intercambio en curso queda «cancelado» (se ve el
/// resultado); sin intercambio, se cierra el modo.
pub fn cancel<E: TransferEnv>(e: &E) {
    let (gen, conn, has) = {
        let mut g = lock(&e.app_state().pasar.receiver);
        match g.as_mut() {
            None => return,
            Some(r) => (r.gen, r.conn.take(), r.busy),
        }
    };
    if !has {
        close(e);
        return;
    }
    if let Some(c) = conn {
        c.close(CLOSE_CANCELLED.into(), b"cancelado");
    }
    let mut free = false;
    let id = mutate(e, gen, |r| {
        if !is_final(r.state.phase) {
            r.state.phase = ReceiverPhase::Cancelled;
        }
        r.request = None;
        r.decisions = None;
        r.stop();
        free = true;
        r.ep_id
    });
    if let Some(id) = id {
        unregister(id);
    }
    if free {
        e.multicast(MulticastUse::Receive, false);
    }
}

/// Cambia el nombre con el que «Recibir» se anuncia en la red local.
pub fn rename<E: TransferEnv>(e: &E, name: &str) {
    if let Some(a) = lock(&e.app_state().pasar.receiver)
        .as_ref()
        .and_then(|r| r.announcement.as_ref())
    {
        a.change_nickname(name);
    }
}

/// Lo que elige la persona de la oferta.
pub fn respond<E: TransferEnv>(e: &E, decisions: Vec<Decision>) -> AppResult<()> {
    let tx = lock(&e.app_state().pasar.receiver)
        .as_mut()
        .and_then(|r| r.decisions.take())
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("motivo", "sin_oferta"))?;
    tx.send(decisions)
        .map_err(|_| AppError::new(ErrorCode::NotFound).with("motivo", "sin_oferta"))
}

// ── Un intercambio ──────────────────────────────────────────────────────

/// Cómo acaba un intercambio.
enum Exit {
    /// Se rechazó antes de empezar (código malo, otro equipo, …): se sigue
    /// esperando a quien toque.
    Rejection,
    Cancelled,
    Error(AppError),
    Finished,
}

impl From<crate::net::protocol::FrameError> for Exit {
    fn from(e: crate::net::protocol::FrameError) -> Self {
        // Un corte es que el otro canceló (o se fue la red).
        match e {
            // Sin bytes en `plazo_sin_bytes`: el emisor se quedó parado.
            crate::net::protocol::FrameError::Io(io)
                if io.kind() == std::io::ErrorKind::TimedOut =>
            {
                Exit::Error(crate::error::non_http_network_error("tiempo", None))
            }
            crate::net::protocol::FrameError::Io(io)
                if io.kind() == std::io::ErrorKind::StorageFull =>
            {
                bad("sin_espacio")
            }
            crate::net::protocol::FrameError::Io(_) => Exit::Cancelled,
            other => Exit::Error(
                AppError::new(ErrorCode::InvalidInput)
                    .with("motivo", "protocolo")
                    .with("detalle", other),
            ),
        }
    }
}

fn bad(reason: &str) -> Exit {
    Exit::Error(AppError::new(ErrorCode::InvalidInput).with("motivo", reason))
}

/// Reserva el modo para este intercambio. `None`: no se espera a nadie o ya
/// hay otro.
fn reserve<E: TransferEnv>(e: &E, conn: &Connection) -> Option<u64> {
    let (gen, snap) = {
        let mut g = lock(&e.app_state().pasar.receiver);
        let r = g.as_mut()?;
        if r.state.phase != ReceiverPhase::Waiting || r.busy {
            return None;
        }
        r.busy = true;
        r.conn = Some(conn.clone());
        (r.gen, r.state.clone())
    };
    e.emit_receiver(&snap);
    Some(gen)
}

pub(crate) async fn session<E: TransferEnv>(e: E, conn: Connection) {
    let Some(gen) = reserve(&e, &conn) else {
        conn.close(CLOSE_UNEXPECTED.into(), b"ocupado");
        return;
    };
    e.keep_screen_on(true);
    let output = inner(&e, gen, &conn).await;
    e.keep_screen_on(false);
    // Un corte de la red no es que nadie haya cancelado.
    let output = match (output, cut_reason(&conn)) {
        (Exit::Cancelled, Some(m)) => Exit::Error(crate::error::non_http_network_error(m, None)),
        (s, _) => s,
    };
    let mut free = false;
    match output {
        Exit::Rejection => {
            // Nadie entró: se sigue esperando (y ya puede llegar otro).
            mutate(&e, gen, |r| {
                r.busy = false;
                r.conn = None;
                r.request = None;
                r.state.phase = ReceiverPhase::Waiting;
                r.state.remote = None;
                r.state.digits = None;
            });
            // Que le dé tiempo a leer el rechazo antes de cerrar.
            tokio::time::sleep(Duration::from_millis(200)).await;
            conn.close(CLOSE_UNEXPECTED.into(), b"rechazado");
        }
        Exit::Finished => {
            conn.close(CLOSE_DONE.into(), b"fin");
            mutate(&e, gen, |r| {
                if !is_final(r.state.phase) {
                    r.state.phase = ReceiverPhase::Finished;
                }
                r.state.progress = None;
                r.conn = None;
                r.stop();
                free = true;
            });
        }
        Exit::Cancelled => {
            conn.close(CLOSE_CANCELLED.into(), b"cancelado");
            mutate(&e, gen, |r| {
                if !is_final(r.state.phase) {
                    r.state.phase = ReceiverPhase::Cancelled;
                }
                r.conn = None;
                r.stop();
                free = true;
            });
        }
        Exit::Error(err) => {
            tracing::warn!(codigo = ?err.code, params = ?err.params, "pasar: se corta lo que se recibía");
            // El que manda se entera de que no cabe: no es que hayan cancelado.
            let closing = if err.params.get("motivo").is_some_and(|m| m == "sin_espacio") {
                CLOSE_NO_SPACE
            } else {
                CLOSE_CANCELLED
            };
            conn.close(closing.into(), b"error");
            mutate(&e, gen, |r| {
                if !is_final(r.state.phase) {
                    r.state.phase = ReceiverPhase::Error;
                    r.state.error = Some(err);
                }
                r.conn = None;
                r.stop();
                free = true;
            });
        }
    }
    if free {
        e.multicast(MulticastUse::Receive, false);
    }
}

async fn reject(
    tx: &mut iroh::endpoint::SendStream,
    reason: &str,
) -> Result<(), crate::net::protocol::FrameError> {
    let r = write(
        tx,
        &ToSender::Rejection {
            reason: reason.into(),
        },
    )
    .await;
    let _ = tx.finish();
    r
}

async fn inner<E: TransferEnv>(e: &E, gen: u64, conn: &Connection) -> Exit {
    let me = conn.remote_id();
    let Ok(Ok((mut tx, mut rx))) = timeout(HELLO_TIMEOUT, conn.accept_bi()).await else {
        return Exit::Rejection;
    };
    // Lo primero, el Hola (con tope y plazo): sin él no se lee nada más.
    let hello: ToReceiver = match timeout(HELLO_TIMEOUT, read(&mut rx)).await {
        Ok(Ok(h)) => h,
        _ => return Exit::Rejection,
    };
    let ToReceiver::Hello {
        version,
        secret,
        pass,
        nickname,
    } = hello
    else {
        return Exit::Rejection;
    };
    if version != VERSION {
        let _ = reject(&mut tx, "version").await;
        return Exit::Rejection;
    }
    let remote = RemoteDevice {
        nickname: clean_nickname(&nickname),
        fingerprint: discover::fingerprint(&me),
    };

    // ¿Puede entrar?
    match secret {
        Some(s) => {
            let reason = {
                let mut g = lock(&e.app_state().pasar.receiver);
                match g.as_mut().filter(|r| r.gen == gen) {
                    None => Some("caducado"),
                    Some(r) if now_ms() >= r.state.expires => Some("caducado"),
                    Some(r) => match r.secret.as_deref() {
                        Some(good) if same_secret(good, &s) => {
                            // Un solo uso.
                            r.secret = None;
                            None
                        }
                        _ => Some("codigo"),
                    },
                }
            };
            if let Some(m) = reason {
                let _ = reject(&mut tx, m).await;
                return Exit::Rejection;
            }
        }
        None => {
            // Sin secreto solo vale con el pase del anuncio (quien lo trae ha
            // visto este equipo en la red local) y si la persona lo acepta.
            let admitted = lock(&e.app_state().pasar.receiver)
                .as_ref()
                .filter(|r| r.gen == gen)
                .and_then(|r| r.pass.as_deref())
                .zip(pass.as_deref())
                .is_some_and(|(good, given)| same_secret(good, given));
            if !admitted {
                let _ = reject(&mut tx, "no_admite").await;
                return Exit::Rejection;
            }
            let (question, reply) = oneshot::channel::<bool>();
            mutate(e, gen, |r| {
                r.request = Some(question);
                r.state.phase = ReceiverPhase::PendingRequest;
                r.state.remote = Some(remote.clone());
                r.state.digits = Some(discover::digits(r.ep_id, me));
            });
            let accepts = tokio::select! {
                r = timeout(REQUEST_TIMEOUT, reply) => matches!(r, Ok(Ok(true))),
                _ = conn.closed() => return Exit::Cancelled,
            };
            if !accepts {
                let _ = reject(&mut tx, "rechazado").await;
                return Exit::Rejection;
            }
        }
    }

    // Dentro. Desde aquí, lo que pase es un intercambio entero.
    let my_nickname = super::device_name(e);
    mutate(e, gen, |r| {
        r.state.phase = ReceiverPhase::Connected;
        r.state.remote = Some(remote.clone());
        r.state.digits = Some(discover::digits(r.ep_id, me));
    });
    if let Err(err) = write(
        &mut tx,
        &ToSender::Ready {
            nickname: my_nickname,
        },
    )
    .await
    {
        return err.into();
    }

    // La oferta.
    let offered_decks = match timeout(OFFER_TIMEOUT, read::<_, ToReceiver>(&mut rx)).await {
        Ok(Ok(ToReceiver::Offer { decks })) => decks,
        Ok(Ok(_)) => return bad("oferta"),
        Ok(Err(err)) => return err.into(),
        Err(_) => return bad("tiempo"),
    };
    if let Err(m) = validate_offer(&offered_decks) {
        return bad(m);
    }
    let reviewed: Vec<ReviewedDeck> = offered_decks
        .into_iter()
        .map(|mut d| {
            d.cover = d.cover.take().and_then(|p| sanitize_cover(&p));
            ReviewedDeck {
                conflict: conflict_of(e, &d),
                deck: d,
            }
        })
        .collect();

    // Qué quiere la persona.
    let (choose, waiting) = oneshot::channel::<Vec<Decision>>();
    mutate(e, gen, |r| {
        r.decisions = Some(choose);
        r.state.offer = reviewed.clone();
        r.state.phase = ReceiverPhase::Offer;
    });
    let decisions = tokio::select! {
        r = timeout(DECISION_TIMEOUT, waiting) => match r {
            Ok(Ok(d)) => d,
            _ => return Exit::Cancelled,
        },
        _ = conn.closed() => return Exit::Cancelled,
    };
    let plan = match plan_for(&reviewed, &decisions) {
        Ok(p) => p,
        Err(m) => return bad(m),
    };
    // Si lo aceptado (lo que dice la oferta) no cabe, se dice ya, no al final.
    let ticket: u64 = plan
        .iter()
        .zip(&reviewed)
        .map(|(p, d)| match p.choice {
            Choice::No => 0,
            Choice::OriginalsOnly => d.deck.originals_size,
            Choice::WithProxies => d.deck.size,
        })
        .fold(0, u64::saturating_add);
    if !fits_when_receiving(e.app_state(), ticket) {
        return bad("sin_espacio");
    }
    let choices: Vec<Choice> = plan.iter().map(|p| p.choice).collect();
    if let Err(err) = write(&mut tx, &ToSender::Reply { decisions: choices }).await {
        return err.into();
    }

    // Los paquetes, uno a uno.
    let accepted = plan.iter().filter(|p| p.choice != Choice::No).count() as u32;
    let mut results: Vec<OpResult> = Vec::new();
    for (i, p) in plan.iter().enumerate() {
        if p.choice == Choice::No {
            results.push(OpResult {
                name: reviewed[i].deck.name.clone(),
                deck_id: None,
                state: OpStatus::Rejected,
                error: None,
                missing_images: 0,
                replaced: false,
            });
        }
    }
    mutate(e, gen, |r| {
        r.state.phase = ReceiverPhase::Receiving;
        r.state.results = results.clone();
    });
    let mut done_decks = 0u32;
    for (i, p) in plan.iter().enumerate() {
        if p.choice == Choice::No {
            continue;
        }
        let name = reviewed[i].deck.name.clone();
        let r = receive_one(
            e,
            gen,
            &mut rx,
            &mut tx,
            i as u32,
            &name,
            p,
            (done_decks, accepted),
        )
        .await;
        match r {
            Ok(res) => {
                results.push(res);
                done_decks += 1;
                mutate(e, gen, |r| r.state.results = results.clone());
            }
            Err(s) => {
                // Lo que ya llegó entero se queda; se enseña lo hecho.
                mutate(e, gen, |r| r.state.results = results.clone());
                return s;
            }
        }
    }
    mutate(e, gen, |r| r.state.progress = None);

    // El final: el emisor dice `Fin` y se despide.
    match timeout(END_TIMEOUT, read::<_, ToReceiver>(&mut rx)).await {
        Ok(Ok(ToReceiver::Finished)) | Ok(Err(_)) | Err(_) => {}
        Ok(Ok(_)) => return bad("fin"),
    }
    let _ = write(&mut tx, &ToSender::Goodbye).await;
    let _ = tx.finish();
    let _ = timeout(Duration::from_secs(5), conn.closed()).await;
    Exit::Finished
}

/// Una decisión ya comprobada: qué hacer con cada deck de la oferta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportPlan {
    pub choice: Choice,
    /// El deck de aquí que se reemplaza, o `None` si se guarda uno nuevo.
    pub destination: ImportTarget,
}

/// Comprueba las decisiones de la persona contra la oferta (una por deck, sin
/// repetir, y la resolución de los que ya existen) y las pone en orden.
pub(crate) fn plan_for(
    offer: &[ReviewedDeck],
    decisions: &[Decision],
) -> Result<Vec<ImportPlan>, &'static str> {
    if decisions.len() != offer.len() {
        return Err("decisiones");
    }
    let mut plan: Vec<Option<ImportPlan>> = vec![None; offer.len()];
    for d in decisions {
        let i = d.index as usize;
        let deck = offer.get(i).ok_or("decisiones")?;
        if plan[i].is_some() {
            return Err("decisiones");
        }
        // «Solo originales» de un deck sin proxies es lo mismo que el deck.
        let choice = match d.choice {
            Choice::OriginalsOnly if !deck.deck.proxies => Choice::WithProxies,
            another => another,
        };
        let destination = match (&deck.conflict, d.resolution) {
            _ if choice == Choice::No => ImportTarget::NewDeck,
            (Some(c), Some(Resolution::Replace)) => ImportTarget::Replace(c.deck_id.clone()),
            (Some(_), Some(Resolution::KeepBoth)) => ImportTarget::KeepBoth,
            (Some(_), None) => return Err("falta_resolucion"),
            (None, _) => ImportTarget::NewDeck,
        };
        plan[i] = Some(ImportPlan {
            choice,
            destination,
        });
    }
    plan.into_iter()
        .collect::<Option<Vec<_>>>()
        .ok_or("decisiones")
}

#[allow(clippy::too_many_arguments)]
async fn receive_one<E: TransferEnv>(
    e: &E,
    gen: u64,
    rx: &mut iroh::endpoint::RecvStream,
    tx: &mut iroh::endpoint::SendStream,
    index: u32,
    name: &str,
    plan: &ImportPlan,
    (decks_done, decks_total): (u32, u32),
) -> Result<OpResult, Exit> {
    let frame = match timeout(PACKAGE_TIMEOUT, read::<_, ToReceiver>(rx)).await {
        Ok(Ok(t)) => t,
        Ok(Err(err)) => return Err(err.into()),
        Err(_) => return Err(bad("tiempo")),
    };
    let ToReceiver::Package {
        index: i,
        size,
        fingerprint,
    } = frame
    else {
        return Err(bad("paquete"));
    };
    if i != index
        || size == 0
        || fingerprint.len() != 64
        || !fingerprint.chars().all(|c| c.is_ascii_hexdigit())
    {
        return Err(bad("paquete"));
    }
    // Sin tope fijo: lo que manda es el disco. Se mira lo que de verdad va a
    // llegar, que puede no ser lo que decía la oferta.
    if !fits_when_receiving(e.app_state(), size) {
        return Err(bad("sin_espacio"));
    }
    let temporary = TempFolder::create(e.app_state()).map_err(|er| Exit::Error(er.into()))?;
    let path = temporary.0.join("deck.pbdeck");
    let mut file = tokio::fs::File::create(&path)
        .await
        .map_err(|er| Exit::Error(er.into()))?;
    // El avance, sin avisar más de 10 veces por segundo.
    let mut last = std::time::Instant::now() - NOTICE_EVERY;
    let name_copy = name.to_string();
    let arrival = receive_bytes(rx, &mut file, size, |done| {
        if last.elapsed() >= NOTICE_EVERY || done == size {
            last = std::time::Instant::now();
            mutate(e, gen, |r| {
                r.state.progress = Some(Progress {
                    index,
                    name: name_copy.clone(),
                    done_count: done,
                    total: size,
                    decks_done,
                    decks_total,
                });
            });
        }
    })
    .await;
    let actual = match arrival {
        Ok(h) => h,
        Err(err) => return Err(err.into()),
    };
    drop(file);
    if !actual.eq_ignore_ascii_case(&fingerprint) {
        let _ = write(
            tx,
            &ToSender::Done {
                index,
                ok: false,
                reason: Some("huella".into()),
            },
        )
        .await;
        return Err(bad("huella"));
    }

    // Importarlo. Si algo falla, el deck no existe y se sigue con el resto.
    let options = ImportOptions {
        only_originals: plan.choice == Choice::OriginalsOnly,
        destination: plan.destination.clone(),
    };
    let st = e.app_state();
    let imported = super::blocking(|| -> AppResult<_> {
        let f = std::fs::File::open(&path)?;
        package::import_with(std::io::BufReader::new(f), &st.blobs, &st.db, &options)
    });
    drop(temporary);
    let res = match imported {
        Ok(deck) => {
            let _ = write(
                tx,
                &ToSender::Done {
                    index,
                    ok: true,
                    reason: None,
                },
            )
            .await;
            OpResult {
                name: name.to_string(),
                deck_id: Some(deck.id.clone()),
                state: OpStatus::Done,
                error: None,
                missing_images: proxy_core::share::pending(&deck).len() as u32,
                replaced: matches!(plan.destination, ImportTarget::Replace(_)),
            }
        }
        Err(err) => {
            tracing::warn!(codigo = ?err.code, params = ?err.params, "pasar: no se pudo importar lo recibido");
            let _ = write(
                tx,
                &ToSender::Done {
                    index,
                    ok: false,
                    reason: Some("importar".into()),
                },
            )
            .await;
            OpResult {
                name: name.to_string(),
                deck_id: None,
                state: OpStatus::Failed,
                error: Some(err),
                missing_images: 0,
                replaced: false,
            }
        }
    };
    Ok(res)
}

/// El deck de aquí que ya es el mismo que el que llega (mismo linaje).
pub(crate) fn conflict_of<E: TransferEnv>(e: &E, d: &OfferedDeck) -> Option<Conflict> {
    conflict_in(&e.app_state().db, d)
}

pub(crate) fn conflict_in(db: &crate::store::db::Db, d: &OfferedDeck) -> Option<Conflict> {
    let l = d.lineage.as_deref()?;
    let (deck_id, updated_at) = lineage::decks_of(db, l).ok()?.into_iter().next()?;
    let name = decks::list(db)
        .ok()?
        .into_iter()
        .find(|x| x.id == deck_id)?
        .name;
    let newer = match d.updated_at {
        None => Newer::Unknown,
        Some(a) if a == updated_at => Newer::Same,
        Some(a) if a > updated_at => Newer::Incoming,
        Some(_) => Newer::Here,
    };
    Some(Conflict {
        deck_id,
        name,
        updated_at,
        newer,
    })
}

/// La portada de fuera, vuelta a hacer aquí: lo que ve la pantalla es siempre
/// un JPEG pequeño que ha generado esta app, nunca los bytes de otro equipo.
pub(crate) fn sanitize_cover(b64: &str) -> Option<String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    if bytes.len() > super::protocol::MAX_COVER {
        return None;
    }
    // Medidas de cabecera antes de decodificar: nada de imágenes enormes.
    let t = imagesize::blob_size(&bytes).ok()?;
    if t.width == 0 || t.height == 0 || t.width > 512 || t.height > 512 {
        return None;
    }
    let jpeg = package::thumbnail(&bytes)?;
    Some(base64::engine::general_purpose::STANDARD.encode(jpeg))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offered_deck(proxies: bool, conflict: bool) -> ReviewedDeck {
        ReviewedDeck {
            deck: OfferedDeck {
                name: "D".into(),
                cards: 1,
                proxies,
                size: 1,
                originals_size: 1,
                lineage: Some("l".into()),
                updated_at: Some(5),
                cover: None,
                optimized: false,
            },
            conflict: conflict.then(|| Conflict {
                deck_id: "local".into(),
                name: "D".into(),
                updated_at: 3,
                newer: Newer::Incoming,
            }),
        }
    }

    fn decision(i: u32, e: Choice, r: Option<Resolution>) -> Decision {
        Decision {
            index: i,
            choice: e,
            resolution: r,
        }
    }

    #[test]
    fn plan_requires_a_decision_per_deck_and_resolutions() {
        let offers = vec![
            offered_deck(true, false),
            offered_deck(true, true),
            offered_deck(false, false),
        ];
        let p = plan_for(
            &offers,
            &[
                decision(2, Choice::OriginalsOnly, None),
                decision(0, Choice::OriginalsOnly, None),
                decision(1, Choice::WithProxies, Some(Resolution::Replace)),
            ],
        )
        .unwrap();
        assert_eq!(p[0].choice, Choice::OriginalsOnly);
        assert_eq!(p[1].destination, ImportTarget::Replace("local".into()));
        // Sin proxies no hay «solo originales»: es el deck tal cual.
        assert_eq!(p[2].choice, Choice::WithProxies);
        // Guardar los dos.
        let p = plan_for(
            &offers[1..2],
            &[decision(0, Choice::WithProxies, Some(Resolution::KeepBoth))],
        )
        .unwrap();
        assert_eq!(p[0].destination, ImportTarget::KeepBoth);
        // «No» no necesita resolución.
        assert!(plan_for(&offers[1..2], &[decision(0, Choice::No, None)]).is_ok());
        // Faltan, sobran, se repiten o no existen.
        assert!(plan_for(&offers, &[decision(0, Choice::No, None)]).is_err());
        assert!(plan_for(
            &offers[..1],
            &[decision(0, Choice::No, None), decision(0, Choice::No, None)]
        )
        .is_err());
        assert!(plan_for(&offers[..1], &[decision(1, Choice::No, None)]).is_err());
        // Uno que existe y se acepta, sin decir qué hacer, no vale.
        assert_eq!(
            plan_for(&offers[1..2], &[decision(0, Choice::WithProxies, None)]).unwrap_err(),
            "falta_resolucion"
        );
    }

    #[test]
    fn outside_cover_is_rebuilt_or_dropped() {
        use base64::Engine;
        let b = base64::engine::general_purpose::STANDARD;
        assert!(sanitize_cover("esto no es base64 !!").is_none());
        assert!(sanitize_cover(&b.encode(b"no es una imagen")).is_none());
        // Una imagen de verdad pequeña se acepta y sale JPEG.
        let png = crate::store::blobs::tests::png(30, 42, 3);
        let s = sanitize_cover(&b.encode(&png)).unwrap();
        assert!(b.decode(s).unwrap().starts_with(&[0xff, 0xd8]));
        // Una grande, no.
        let large = crate::store::blobs::tests::png(600, 700, 3);
        assert!(!large.is_empty());
        assert!(sanitize_cover(&b.encode(&large)).is_none());
    }
}
