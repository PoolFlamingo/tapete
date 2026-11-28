//! **Enviar decks**: el lado de quien manda.
//!
//! Se elige a quién (uno de los equipos cerca o un código `PBD1-…` pegado o
//! leído de un QR), qué decks y en qué modo (`package::Modo`). Después: `Hola` →
//! `Oferta` (lo que cuenta cada deck, ≤ 64 KiB) → espera lo que elija quien
//! recibe → un paquete `.pbdeck` por cada deck aceptado, hecho en la caché
//! justo antes de mandarlo y borrado al acabar.
//!
//! Se puede cancelar en cualquier momento; el otro lado lo ve y no importa
//! nada de lo que no haya llegado entero.

use std::time::Duration;

use base64::Engine;
use iroh::endpoint::Connection;
use iroh::Endpoint;
use tokio::task::AbortHandle;
use tokio::time::timeout;

use super::discover;
use super::protocol::{
    clean_nickname, hex, read, send_bytes, write, ToReceiver, ToSender, FRAME_CAP, MAX_DECKS,
    VERSION,
};
use super::types::{
    Choice, OfferedDeck, OpResult, OpStatus, Progress, RemoteDevice, SendTarget, SenderPhase,
    SenderState,
};
use super::{
    cut_reason, lock, TempFolder, TransferEnv, CLOSE_CANCELLED, CLOSE_DONE, CLOSE_UNEXPECTED,
};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::net::code::Code;
use crate::net::node::ALPN_DECK;
use crate::package::{self, Mode};
use crate::store::{decks, lineage};

/// Lo que dura un intento de llamar al otro equipo.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// Lo que se insiste con un código. Quien lo mandó por mensaje puede tener aún la
/// app de mensajes delante, y Android deja sin red a la nuestra mientras: en
/// cuanto vuelva, se encuentran.
const CODE_RETRY_WINDOW: Duration = Duration::from_secs(3 * 60);
/// Entre un intento y otro.
const BETWEEN_ATTEMPTS: Duration = Duration::from_secs(3);
const READY_TIMEOUT: Duration = Duration::from_secs(30);
/// Con el código de 8 cifras, la persona del otro lado tiene que aceptar.
const ACCEPT_TIMEOUT: Duration = Duration::from_secs(90);
const REPLY_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// Lo que puede tardar en importar un deck grande quien lo recibe.
const DONE_TIMEOUT: Duration = Duration::from_secs(60 * 60);
const GOODBYE_TIMEOUT: Duration = Duration::from_secs(15);
const NOTICE_EVERY: Duration = Duration::from_millis(100);
/// Las portadas se quitan si la oferta no cabe con ellas.
const OFFER_WITHOUT_COVERS: usize = FRAME_CAP - 4 * 1024;

/// El envío en marcha (uno por app).
pub(crate) struct DeckSender {
    pub gen: u64,
    pub state: SenderState,
    pub conn: Option<Connection>,
    pub task: Option<AbortHandle>,
}

fn is_final(f: SenderPhase) -> bool {
    matches!(
        f,
        SenderPhase::Finished | SenderPhase::Cancelled | SenderPhase::Error
    )
}

fn mutate<E: TransferEnv, R>(e: &E, gen: u64, f: impl FnOnce(&mut DeckSender) -> R) -> Option<R> {
    let (r, snap) = {
        let mut g = lock(&e.app_state().pasar.sender);
        let r = g.as_mut().filter(|r| r.gen == gen)?;
        let out = f(r);
        (out, r.state.clone())
    };
    e.emit_sender(&snap);
    Some(r)
}

pub fn state<E: TransferEnv>(e: &E) -> Option<SenderState> {
    lock(&e.app_state().pasar.sender)
        .as_ref()
        .map(|r| r.state.clone())
}

/// Quita el envío terminado (para empezar otro o cerrar la pantalla).
pub fn forget<E: TransferEnv>(e: &E) {
    let mut g = lock(&e.app_state().pasar.sender);
    if g.as_ref().is_some_and(|r| is_final(r.state.phase)) {
        *g = None;
    }
}

/// Cancela el envío en marcha.
pub fn cancel<E: TransferEnv>(e: &E) {
    let (gen, conn, task) = {
        let mut g = lock(&e.app_state().pasar.sender);
        match g.as_mut() {
            Some(r) if !is_final(r.state.phase) => (r.gen, r.conn.take(), r.task.take()),
            _ => return,
        }
    };
    if let Some(c) = conn {
        c.close(CLOSE_CANCELLED.into(), b"cancelado");
    }
    if let Some(t) = task {
        t.abort();
    }
    mutate(e, gen, |r| r.state.phase = SenderPhase::Cancelled);
}

/// Un fallo de red sin error de fondo (lo apunta `error::red_sin_http`).
fn network_error(reason: &str) -> AppError {
    crate::error::non_http_network_error(reason, None)
}

/// Los motivos de `Hecho` que se le creen al otro equipo; cualquier otro
/// texto de fuera pasa a `importar`.
fn done_reason(m: Option<String>) -> &'static str {
    match m.as_deref() {
        Some("huella") => "huella",
        _ => "importar",
    }
}

/// Empieza a enviar `ids` a `destino`. Vuelve en cuanto está lanzado; lo que
/// pase llega por `pasar://emisor`.
pub async fn send<E: TransferEnv>(
    e: &E,
    ep: Endpoint,
    destination: SendTarget,
    ids: Vec<String>,
    mode: Mode,
) -> AppResult<()> {
    let st = e.app_state();
    if ids.is_empty() || ids.len() > MAX_DECKS {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "decks"));
    }
    // Los decks tienen que existir ya, antes de llamar a nadie.
    for id in &ids {
        decks::open(&st.db, id)?;
    }
    // A quién.
    let target = match destination {
        SendTarget::Code { text } => {
            let c = Code::from_deck_text(&text)?;
            DialTarget {
                addr: c.addr,
                secret: Some(c.secret),
                pass: None,
            }
        }
        SendTarget::Nearby { id } => {
            let (addr, pass) = lock(&st.pasar.search)
                .as_ref()
                .and_then(|b| b.destination(&id))
                .ok_or_else(|| network_error("no_esta"))?;
            DialTarget {
                addr,
                secret: None,
                pass,
            }
        }
    };
    if target.addr.id == ep.id() {
        return Err(network_error("uno_mismo"));
    }
    let gen = st.pasar.next_generation();
    {
        let mut g = lock(&st.pasar.sender);
        if g.as_ref().is_some_and(|r| !is_final(r.state.phase)) {
            return Err(AppError::new(ErrorCode::Busy).with("motivo", "enviando"));
        }
        *g = Some(DeckSender {
            gen,
            state: SenderState {
                phase: SenderPhase::Connecting,
                remote: None,
                digits: None,
                decks: Vec::new(),
                progress: None,
                results: Vec::new(),
                error: None,
            },
            conn: None,
            task: None,
        });
    }
    // Lo que quedara de un intercambio anterior (si no se está recibiendo).
    if lock(&st.pasar.receiver).is_none() {
        let _ = std::fs::remove_dir_all(super::temp_folder(st));
    }
    let e2 = e.clone();
    let task = tokio::spawn(async move {
        e2.keep_screen_on(true);
        let r = session(&e2, gen, ep, target, ids, mode).await;
        e2.keep_screen_on(false);
        match r {
            Ok(()) => {
                mutate(&e2, gen, |r| {
                    if !is_final(r.state.phase) {
                        r.state.phase = SenderPhase::Finished;
                    }
                    r.state.progress = None;
                    r.conn = None;
                });
            }
            Err(Ending::Cancelled) => {
                mutate(&e2, gen, |r| {
                    // Un corte de la red no es que nadie haya cancelado.
                    let cut = r.conn.as_ref().and_then(cut_reason);
                    if !is_final(r.state.phase) {
                        match cut {
                            Some(m) => {
                                r.state.phase = SenderPhase::Error;
                                r.state.error = Some(network_error(m));
                            }
                            None => r.state.phase = SenderPhase::Cancelled,
                        }
                    }
                    r.conn = None;
                });
            }
            Err(Ending::Error(err)) => {
                tracing::warn!(codigo = ?err.code, params = ?err.params, "pasar: se corta el envío");
                mutate(&e2, gen, |r| {
                    if !is_final(r.state.phase) {
                        r.state.phase = SenderPhase::Error;
                        r.state.error = Some(err);
                    }
                    r.conn = None;
                });
            }
        }
    })
    .abort_handle();
    mutate(e, gen, |r| {
        // Si ya lo han cancelado mientras arrancaba, no sigue por su cuenta.
        if is_final(r.state.phase) {
            task.abort();
        } else {
            r.task = Some(task);
        }
    });
    Ok(())
}

/// A quién se llama y con qué se presenta.
struct DialTarget {
    addr: iroh::EndpointAddr,
    /// El del código: entra sin preguntar.
    secret: Option<String>,
    /// El del anuncio de la red local: la otra persona tiene que aceptar.
    pass: Option<String>,
}

/// Llama al otro equipo. Con un código se insiste un rato (`INSISTIR_CON_CODIGO`);
/// en la lista de «cerca», si no contesta es que ya no está.
async fn dial(ep: &Endpoint, target: &DialTarget) -> Result<Connection, Ending> {
    let retry_window = if target.secret.is_some() {
        CODE_RETRY_WINDOW
    } else {
        Duration::ZERO
    };
    let until = tokio::time::Instant::now() + retry_window;
    loop {
        let failure =
            match timeout(CONNECT_TIMEOUT, ep.connect(target.addr.clone(), ALPN_DECK)).await {
                Ok(Ok(c)) => return Ok(c),
                Ok(Err(err)) => Some(err),
                Err(_) => None,
            };
        if tokio::time::Instant::now() >= until {
            return Err(Ending::Error(crate::error::non_http_network_error(
                "conexion",
                failure
                    .as_ref()
                    .map(|e| e as &(dyn std::error::Error + 'static)),
            )));
        }
        tokio::time::sleep(BETWEEN_ATTEMPTS).await;
    }
}

enum Ending {
    Cancelled,
    Error(AppError),
}

impl From<crate::net::protocol::FrameError> for Ending {
    fn from(e: crate::net::protocol::FrameError) -> Self {
        match e {
            // El otro cortó (o se fue la red): para esta pantalla es que
            // se canceló desde allí.
            crate::net::protocol::FrameError::Io(_) => Ending::Cancelled,
            other => Ending::Error(
                AppError::new(ErrorCode::InvalidInput)
                    .with("motivo", "protocolo")
                    .with("detalle", other),
            ),
        }
    }
}

impl From<AppError> for Ending {
    fn from(e: AppError) -> Self {
        Ending::Error(e)
    }
}

/// El nombre de un deck en una oferta de fuera no puede tener saltos de línea
/// ni ser vacío: el de aquí tampoco los lleva, pero por si acaso.
fn name_for_offer(n: &str) -> String {
    let clean = clean_long_nickname(n);
    if clean.is_empty() {
        "—".into()
    } else {
        clean
    }
}

fn clean_long_nickname(n: &str) -> String {
    n.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(super::protocol::MAX_NAME)
        .collect()
}

/// La portada del deck para la oferta: un JPEG pequeño en base64.
fn cover_of(
    current_state: &crate::state::AppState,
    deck: &proxy_core::model::Deck,
) -> Option<String> {
    let chosen = decks::cover_of(&current_state.db, &deck.id).ok().flatten();
    let card = chosen
        .as_deref()
        .and_then(|id| deck.cards.iter().find(|c| c.id == id && c.front.is_some()))
        .or_else(|| deck.cards.iter().find(|c| c.front.is_some()))?;
    let f = card.front.as_ref()?;
    let (bytes, _) = current_state.read_blob(&f.blob).ok()?;
    let jpeg = package::thumbnail(&bytes)?;
    Some(base64::engine::general_purpose::STANDARD.encode(jpeg))
}

/// Lo que se cuenta de cada deck.
pub(crate) fn offer_of<E: TransferEnv>(
    e: &E,
    ids: &[String],
    mode: Mode,
) -> AppResult<Vec<OfferedDeck>> {
    let st = e.app_state();
    let mut out = Vec::new();
    for id in ids {
        let deck = decks::open(&st.db, id)?;
        let lineage = lineage::of(&st.db, id)?;
        let has = proxy_core::share::proxy_summary(&deck).has();
        let without = package::estimated_size(&deck, &st.blobs, &st.db, Mode::WithoutProxies);
        let sends_proxies = has && mode != Mode::WithoutProxies;
        out.push(OfferedDeck {
            name: name_for_offer(&deck.name),
            cards: deck.cards.len() as u32,
            proxies: sends_proxies,
            size: if sends_proxies {
                package::estimated_size(&deck, &st.blobs, &st.db, mode)
            } else {
                without
            },
            originals_size: without,
            lineage: Some(lineage.lineage),
            updated_at: Some(lineage.updated_at),
            cover: cover_of(st, &deck),
            optimized: sends_proxies && mode == Mode::Optimized,
        });
    }
    Ok(out)
}

async fn session<E: TransferEnv>(
    e: &E,
    gen: u64,
    ep: Endpoint,
    target: DialTarget,
    ids: Vec<String>,
    mode: Mode,
) -> Result<(), Ending> {
    let st = e.app_state();
    let conn = dial(&ep, &target).await?;
    let needs_acceptance = target.secret.is_none();
    mutate(e, gen, |r| r.conn = Some(conn.clone()));
    let remote_id = conn.remote_id();
    let digits = discover::digits(ep.id(), remote_id);
    let me = super::device_name(e);

    let (mut tx, mut rx) = conn.open_bi().await.map_err(|_| Ending::Cancelled)?;
    write(
        &mut tx,
        &ToReceiver::Hello {
            version: VERSION,
            secret: target.secret,
            pass: target.pass,
            nickname: me,
        },
    )
    .await?;
    if needs_acceptance {
        mutate(e, gen, |r| {
            r.state.phase = SenderPhase::AwaitingAcceptance;
            r.state.digits = Some(digits.clone());
        });
    }
    let wait = if needs_acceptance {
        ACCEPT_TIMEOUT
    } else {
        READY_TIMEOUT
    };
    let reply = match timeout(wait, read::<_, ToSender>(&mut rx)).await {
        Ok(Ok(r)) => r,
        Ok(Err(crate::net::protocol::FrameError::Io(_))) => {
            // Sin respuesta y con la conexión cerrada por el otro: no espera
            // un deck, o es otro intercambio.
            return Err(match conn.close_reason() {
                Some(iroh::endpoint::ConnectionError::ApplicationClosed(c))
                    if c.error_code == CLOSE_UNEXPECTED.into() =>
                {
                    Ending::Error(network_error("no_espera"))
                }
                _ => Ending::Cancelled,
            });
        }
        Ok(Err(err)) => return Err(err.into()),
        Err(_) => return Err(Ending::Error(network_error("tiempo"))),
    };
    let other_nickname = match reply {
        ToSender::Ready { nickname } => clean_nickname(&nickname),
        ToSender::Rejection { reason } => {
            let m = match reason.as_str() {
                m @ ("version" | "codigo" | "no_admite" | "caducado" | "rechazado" | "ocupado") => {
                    m
                }
                _ => "rechazado",
            };
            return Err(Ending::Error(network_error(m)));
        }
        _ => return Err(Ending::Error(network_error("protocolo"))),
    };
    mutate(e, gen, |r| {
        r.state.remote = Some(RemoteDevice {
            nickname: other_nickname,
            fingerprint: discover::fingerprint(&remote_id),
        });
        r.state.digits = Some(digits.clone());
    });

    // La oferta.
    let mut offer = super::blocking(|| offer_of(e, &ids, mode))?;
    let mut frame = serde_json::to_vec(&ToReceiver::Offer {
        decks: offer.clone(),
    })
    .map_err(|er| Ending::Error(AppError::new(ErrorCode::Internal).with("detalle", er)))?;
    if frame.len() > OFFER_WITHOUT_COVERS {
        for d in &mut offer {
            d.cover = None;
        }
        frame = serde_json::to_vec(&ToReceiver::Offer {
            decks: offer.clone(),
        })
        .map_err(|er| Ending::Error(AppError::new(ErrorCode::Internal).with("detalle", er)))?;
    }
    if frame.len() > FRAME_CAP {
        return Err(Ending::Error(
            AppError::new(ErrorCode::InvalidInput).with("motivo", "oferta_grande"),
        ));
    }
    crate::net::protocol::write_frame(&mut tx, &frame, FRAME_CAP).await?;
    mutate(e, gen, |r| {
        r.state.decks = offer.clone();
        r.state.phase = SenderPhase::AwaitingReply;
    });

    // Lo que elige el otro.
    let decisions = tokio::select! {
        r = timeout(REPLY_TIMEOUT, read::<_, ToSender>(&mut rx)) => match r {
            Ok(Ok(ToSender::Reply { decisions: decisiones })) => decisiones,
            Ok(Ok(_)) => return Err(Ending::Error(network_error("protocolo"))),
            Ok(Err(err)) => return Err(err.into()),
            Err(_) => return Err(Ending::Error(network_error("tiempo"))),
        },
        _ = conn.closed() => return Err(Ending::Cancelled),
    };
    if decisions.len() != offer.len() {
        return Err(Ending::Error(network_error("protocolo")));
    }

    let accepted = decisions.iter().filter(|d| **d != Choice::No).count() as u32;
    let mut results: Vec<OpResult> = offer
        .iter()
        .zip(&decisions)
        .filter(|(_, d)| **d == Choice::No)
        .map(|(o, _)| OpResult {
            name: o.name.clone(),
            deck_id: None,
            state: OpStatus::Rejected,
            error: None,
            missing_images: 0,
            replaced: false,
        })
        .collect();
    mutate(e, gen, |r| {
        r.state.phase = SenderPhase::Preparing;
        r.state.results = results.clone();
    });

    // Los paquetes.
    let mut done_decks = 0u32;
    for (i, (id, choice)) in ids.iter().zip(&decisions).enumerate() {
        if *choice == Choice::No {
            continue;
        }
        let name = offer[i].name.clone();
        // Lo que el emisor decidió manda: nunca más proxies de los que quiso.
        let deck_mode = if *choice == Choice::OriginalsOnly {
            Mode::WithoutProxies
        } else {
            mode
        };
        let temporary = TempFolder::create(st).map_err(|er| Ending::Error(er.into()))?;
        let path = temporary.0.join("deck.pbdeck");
        // Comprimir puede llevar un rato: se ve cómo va y se puede cancelar.
        let notify = |done_count: u32, total: u32| {
            mutate(e, gen, |r| {
                if is_final(r.state.phase) {
                    return false;
                }
                r.state.phase = SenderPhase::Preparing;
                r.state.progress = Some(Progress {
                    index: i as u32,
                    name: name.clone(),
                    done_count: u64::from(done_count),
                    total: u64::from(total),
                    decks_done: done_decks,
                    decks_total: accepted,
                });
                true
            })
            .unwrap_or(false)
        };
        let (size, fingerprint) = super::blocking(|| -> AppResult<(u64, String)> {
            let deck = decks::open(&st.db, id)?;
            let size =
                package::export_to_file(&deck, &path, &st.blobs, &st.db, deck_mode, &notify)?;
            Ok((size, fingerprint_of(&path)?))
        })?;
        mutate(e, gen, |r| r.state.phase = SenderPhase::Sending);
        crate::net::protocol::write_frame(
            &mut tx,
            &serde_json::to_vec(&ToReceiver::Package {
                index: i as u32,
                size,
                fingerprint,
            })
            .map_err(|er| Ending::Error(AppError::new(ErrorCode::Internal).with("detalle", er)))?,
            FRAME_CAP,
        )
        .await?;
        let mut file = tokio::fs::File::open(&path)
            .await
            .map_err(|er| Ending::Error(er.into()))?;
        let mut last = std::time::Instant::now() - NOTICE_EVERY;
        let name_copy = name.clone();
        send_bytes(&mut file, &mut tx, size, |done| {
            if last.elapsed() >= NOTICE_EVERY || done == size {
                last = std::time::Instant::now();
                mutate(e, gen, |r| {
                    r.state.progress = Some(Progress {
                        index: i as u32,
                        name: name_copy.clone(),
                        done_count: done,
                        total: size,
                        decks_done: done_decks,
                        decks_total: accepted,
                    });
                });
            }
        })
        .await?;
        drop(file);
        drop(temporary);
        // Quien recibe lo importa y avisa.
        let done = match timeout(DONE_TIMEOUT, read::<_, ToSender>(&mut rx)).await {
            Ok(Ok(ToSender::Done { index, ok, reason })) if index == i as u32 => (ok, reason),
            Ok(Ok(_)) => return Err(Ending::Error(network_error("protocolo"))),
            Ok(Err(err)) => return Err(err.into()),
            Err(_) => return Err(Ending::Error(network_error("tiempo"))),
        };
        results.push(OpResult {
            name,
            deck_id: None,
            state: if done.0 {
                OpStatus::Done
            } else {
                OpStatus::Failed
            },
            error: (!done.0).then(|| {
                AppError::new(ErrorCode::InvalidInput).with("motivo", done_reason(done.1))
            }),
            missing_images: 0,
            replaced: false,
        });
        done_decks += 1;
        mutate(e, gen, |r| r.state.results = results.clone());
    }
    mutate(e, gen, |r| r.state.progress = None);

    // El final.
    write(&mut tx, &ToReceiver::Finished).await?;
    let _ = tx.finish();
    let _ = timeout(GOODBYE_TIMEOUT, read::<_, ToSender>(&mut rx)).await;
    conn.close(CLOSE_DONE.into(), b"fin");
    Ok(())
}

/// El SHA-256 de un fichero, en hexadecimal.
fn fingerprint_of(path: &std::path::Path) -> AppResult<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outside_reasons_use_a_closed_list() {
        assert_eq!(done_reason(Some("huella".into())), "huella");
        assert_eq!(done_reason(Some("importar".into())), "importar");
        assert_eq!(done_reason(None), "importar");
        assert_eq!(done_reason(Some("<script>\u{1b}[31m".into())), "importar");
    }
}
