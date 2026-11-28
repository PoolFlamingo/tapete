//! **El protocolo de pasar decks** (`proxy-builder/deck/1`).
//!
//! Un stream bidireccional por intercambio. Tramas de `u32` (big endian) de
//! longitud + JSON, como el de la mesa (`red/protocolo.rs`), y después de un
//! `Paquete` van, sin trama, exactamente `tamano` bytes del `.pbdeck`.
//!
//! ```text
//! emisor                              receptor
//!   Hola { version, secreto?, pase?, apodo } →
//!                                     ← Listo { apodo }  |  Rechazo { motivo }
//!   Oferta { decks } →
//!                                     ← Respuesta { decisiones }
//!   Paquete { indice, tamano, huella } + bytes →      (por cada deck aceptado)
//!                                     ← Hecho { indice, ok, motivo? }
//!   Fin →
//!                                     ← Adios
//! ```
//!
//! Topes (lo que pasa se corta y la conexión se cierra): 64 KiB por trama
//! (también la oferta) y 32 decks por oferta. **Un paquete no tiene tope fijo**:
//! manda el espacio libre de quien recibe (`hay_espacio`), que además ha visto
//! el peso y ha aceptado.
//!
//! 🛑 Todo lo que llega de otro equipo es entrada no confiable: tramas con
//! tope antes de leerlas, JSON tipado, la oferta validada (`validar_oferta`) y
//! el paquete comprobado (tamaño y SHA-256 aquí, y `package::import` después).

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use super::types::{Choice, OfferedDeck};
use crate::red::protocol::{read_frame, write_frame, FrameError};

/// La versión del protocolo (la del ALPN).
pub const VERSION: u32 = 1;
/// Lo más grande que puede ser una trama de control, la oferta incluida.
pub const FRAME_CAP: usize = 64 * 1024;
pub const MAX_DECKS: usize = 32;
pub const MAX_NAME: usize = 120;
pub const MAX_NICKNAME: usize = 32;
/// Lo más largo que puede ser la portada en base64.
pub const MAX_COVER: usize = 6 * 1024;
const CHUNK: usize = 64 * 1024;

/// De emisor a receptor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum ToReceiver {
    #[serde(rename = "hola")]
    Hello {
        version: u32,
        /// El del código en texto o el QR; sin él, hay que aceptar el
        /// encuentro a mano (el código de 8 cifras).
        #[serde(default)]
        #[serde(rename = "secreto")]
        secret: Option<String>,
        /// El pase del anuncio de la red local (`encontrar::Anuncio`): dice que
        /// quien llama ha visto a este equipo en la lista de «cerca». Con él
        /// aún hay que aceptar el encuentro a mano.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[serde(rename = "pase")]
        pass: Option<String>,
        #[serde(rename = "apodo")]
        nickname: String,
    },
    #[serde(rename = "oferta")]
    Offer { decks: Vec<OfferedDeck> },
    /// Va seguido de `tamano` bytes sin trama.
    #[serde(rename = "paquete")]
    Package {
        #[serde(rename = "indice")]
        index: u32,
        #[serde(rename = "tamano")]
        size: u64,
        /// SHA-256 del paquete entero, en hexadecimal.
        #[serde(rename = "huella")]
        fingerprint: String,
    },
    #[serde(rename = "fin")]
    Finished,
}

/// De receptor a emisor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum ToSender {
    #[serde(rename = "listo")]
    Ready {
        #[serde(rename = "apodo")]
        nickname: String,
    },
    /// No se acepta (`motivo`: `version`, `codigo`, `no_admite`, `ocupado`,
    /// `rechazado`, `caducado`).
    #[serde(rename = "rechazo")]
    Rejection {
        #[serde(rename = "motivo")]
        reason: String,
    },
    /// Una elección por cada deck de la oferta, en el mismo orden.
    #[serde(rename = "respuesta")]
    Reply {
        #[serde(rename = "decisiones")]
        decisions: Vec<Choice>,
    },
    #[serde(rename = "hecho")]
    Done {
        #[serde(rename = "indice")]
        index: u32,
        ok: bool,
        #[serde(default)]
        #[serde(rename = "motivo")]
        reason: Option<String>,
    },
    #[serde(rename = "adios")]
    Goodbye,
}

pub async fn write<W: AsyncWrite + Unpin, T: Serialize>(
    w: &mut W,
    m: &T,
) -> Result<(), FrameError> {
    write_frame(w, &serde_json::to_vec(m)?, FRAME_CAP).await
}

pub async fn read<R: AsyncRead + Unpin, T: DeserializeOwned>(r: &mut R) -> Result<T, FrameError> {
    let b = read_frame(r, FRAME_CAP).await?;
    Ok(serde_json::from_slice(&b)?)
}

/// ¿Es un texto de una línea sin caracteres de control?
fn sane_text(t: &str, max: usize) -> bool {
    !t.trim().is_empty() && t.chars().count() <= max && !t.chars().any(char::is_control)
}

/// Comprueba la oferta de fuera: cuántos decks, nombres y linajes. El peso solo
/// se enseña: lo que cuenta es el del paquete (`recibir::recibir_uno`). No toca
/// la portada (la limpia quien la enseña, en Rust).
pub fn validate_offer(decks: &[OfferedDeck]) -> Result<(), &'static str> {
    if decks.is_empty() || decks.len() > MAX_DECKS {
        return Err("decks");
    }
    for d in decks {
        if !sane_text(&d.name, MAX_NAME) {
            return Err("nombre");
        }
        if d.cards > 100_000 {
            return Err("cartas");
        }
        if d.lineage
            .as_deref()
            .is_some_and(|l| l.is_empty() || l.len() > 64 || !l.chars().all(is_id_char))
        {
            return Err("linaje");
        }
        if d.cover.as_deref().is_some_and(|p| p.len() > MAX_COVER) {
            return Err("portada");
        }
    }
    Ok(())
}

fn is_id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// Un apodo de fuera, limpio (para enseñarlo): sin saltos ni caracteres de
/// control y con un largo razonable.
pub fn clean_nickname(a: &str) -> String {
    let clean: String = a
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    clean.chars().take(MAX_NICKNAME).collect()
}

/// Sin un solo byte en este tiempo, quien manda se da por perdido (un emisor
/// parado no deja «Recibir» ocupado sin fin). Es holgado: por datos móviles y
/// por un relé con tope de velocidad hay parones de muchos segundos; si la
/// conexión se muere de verdad, QUIC lo dice antes.
pub fn idle_timeout() -> std::time::Duration {
    #[cfg(test)]
    {
        // Las pruebas de velocidad por el relé necesitan el de verdad.
        if std::env::var_os("PB_PLAZO_REAL").is_none() {
            return std::time::Duration::from_millis(300);
        }
    }
    std::time::Duration::from_secs(120)
}

/// Copia exactamente `tamano` bytes de `r` a `w` por trozos, calculando su
/// SHA-256 y avisando del avance. Si el otro lado corta antes, es un error;
/// si pasa [`plazo_sin_bytes`] sin que llegue nada, un `Io` de `TimedOut`.
pub async fn receive_bytes<R, W, F>(
    r: &mut R,
    w: &mut W,
    size: u64,
    mut advance: F,
) -> Result<String, FrameError>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
    F: FnMut(u64),
{
    let mut h = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    let mut is_missing = size;
    let mut done = 0u64;
    while is_missing > 0 {
        let n = usize::try_from(is_missing.min(CHUNK as u64)).unwrap_or(CHUNK);
        let mut read_count = 0;
        while read_count < n {
            let m = tokio::time::timeout(idle_timeout(), r.read(&mut buf[read_count..n]))
                .await
                .map_err(|_| std::io::Error::from(std::io::ErrorKind::TimedOut))??;
            if m == 0 {
                return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into());
            }
            read_count += m;
        }
        h.update(&buf[..n]);
        w.write_all(&buf[..n]).await?;
        is_missing -= n as u64;
        done += n as u64;
        advance(done);
    }
    w.flush().await?;
    Ok(hex(&h.finalize()))
}

/// Manda un fichero entero por trozos, avisando del avance.
pub async fn send_bytes<R, W, F>(
    r: &mut R,
    w: &mut W,
    size: u64,
    mut advance: F,
) -> Result<(), FrameError>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
    F: FnMut(u64),
{
    let mut buf = vec![0u8; CHUNK];
    let mut is_missing = size;
    let mut done = 0u64;
    while is_missing > 0 {
        let n = usize::try_from(is_missing.min(CHUNK as u64)).unwrap_or(CHUNK);
        r.read_exact(&mut buf[..n]).await?;
        w.write_all(&buf[..n]).await?;
        is_missing -= n as u64;
        done += n as u64;
        advance(done);
    }
    w.flush().await?;
    Ok(())
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_stalled_sender_times_out() {
        let (mut a, mut b) = tokio::io::duplex(1024);
        a.write_all(b"medio").await.unwrap();
        let mut outside = Vec::new();
        let r = receive_bytes(&mut b, &mut outside, 100, |_| {}).await;
        match r {
            Err(FrameError::Io(e)) => assert_eq!(e.kind(), std::io::ErrorKind::TimedOut),
            other => panic!("se esperaba un plazo: {other:?}"),
        }
        // Lento pero sin pararse del todo, llega entero.
        let (mut a, mut b) = tokio::io::duplex(1024);
        let sending = tokio::spawn(async move {
            for _ in 0..4 {
                a.write_all(b"12345").await.unwrap();
                tokio::time::sleep(idle_timeout() / 3).await;
            }
        });
        let mut outside = Vec::new();
        receive_bytes(&mut b, &mut outside, 20, |_| {})
            .await
            .unwrap();
        assert_eq!(outside.len(), 20);
        sending.await.unwrap();
        // Y si corta antes, es un corte.
        let (a, mut b) = tokio::io::duplex(1024);
        drop(a);
        let r = receive_bytes(&mut b, &mut Vec::new(), 10, |_| {}).await;
        assert!(
            matches!(r, Err(FrameError::Io(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof)
        );
    }

    fn deck(name: &str) -> OfferedDeck {
        OfferedDeck {
            name: name.into(),
            cards: 100,
            proxies: true,
            size: 10,
            originals_size: 5,
            lineage: Some("abc-123".into()),
            updated_at: Some(1),
            cover: None,
            optimized: false,
        }
    }

    #[tokio::test]
    async fn a_frame_round_trips_and_a_big_one_is_refused() {
        let (mut a, mut b) = tokio::io::duplex(1 << 20);
        let m = ToReceiver::Hello {
            version: VERSION,
            secret: Some("s".into()),
            pass: None,
            nickname: "Ana".into(),
        };
        write(&mut a, &m).await.unwrap();
        let read_back: ToReceiver = read(&mut b).await.unwrap();
        assert_eq!(read_back, m);
        // Una trama que dice medir más del tope ni se lee.
        a.write_all(&((FRAME_CAP as u32) + 1).to_be_bytes())
            .await
            .unwrap();
        let e = read::<_, ToReceiver>(&mut b).await.unwrap_err();
        assert!(matches!(e, FrameError::TooLarge(_)));
        // Ni se escribe.
        let huge = ToReceiver::Offer {
            decks: (0..2_000).map(|i| deck(&format!("deck {i}"))).collect(),
        };
        assert!(write(&mut a, &huge).await.is_err());
    }

    #[tokio::test]
    async fn broken_or_wrong_json_is_an_error() {
        let (mut a, mut b) = tokio::io::duplex(4096);
        write_frame(&mut a, b"{no es json", FRAME_CAP)
            .await
            .unwrap();
        assert!(matches!(
            read::<_, ToReceiver>(&mut b).await,
            Err(FrameError::Json(_))
        ));
        write_frame(&mut a, br#"{"t":"respuesta","decisiones":[]}"#, FRAME_CAP)
            .await
            .unwrap();
        assert!(read::<_, ToReceiver>(&mut b).await.is_err());
    }

    #[test]
    fn offer_is_validated() {
        assert_eq!(validate_offer(&[deck("Bien")]), Ok(()));
        assert_eq!(validate_offer(&[]), Err("decks"));
        let many: Vec<_> = (0..=MAX_DECKS).map(|i| deck(&i.to_string())).collect();
        assert_eq!(validate_offer(&many), Err("decks"));
        assert_eq!(validate_offer(&[deck("  ")]), Err("nombre"));
        assert_eq!(validate_offer(&[deck("a\nb")]), Err("nombre"));
        assert_eq!(
            validate_offer(&[deck(&"x".repeat(MAX_NAME + 1))]),
            Err("nombre")
        );
        // El peso no tiene tope: lo decide quien recibe al verlo.
        let mut d = deck("g");
        d.size = 40 * 1024 * 1024 * 1024;
        assert_eq!(validate_offer(&[d]), Ok(()));
        let mut d = deck("l");
        d.lineage = Some("x'; --".into());
        assert_eq!(validate_offer(&[d]), Err("linaje"));
        let mut d = deck("p");
        d.cover = Some("A".repeat(MAX_COVER + 1));
        assert_eq!(validate_offer(&[d]), Err("portada"));
    }

    #[test]
    fn hello_without_pass_still_works_for_older_apps() {
        // Una 3.5 no lo manda ni lo lee: el campo es opcional en los dos sentidos.
        let old = br#"{"t":"hola","version":1,"secreto":null,"apodo":"Ana"}"#;
        let h: ToReceiver = serde_json::from_slice(old).unwrap();
        assert!(matches!(h, ToReceiver::Hello { pass: None, .. }));
        let without = serde_json::to_string(&ToReceiver::Hello {
            version: VERSION,
            secret: None,
            pass: None,
            nickname: "Ana".into(),
        })
        .unwrap();
        assert!(!without.contains("pase"));
    }

    #[test]
    fn outside_nickname_is_cleaned() {
        assert_eq!(clean_nickname("  Ana \n\t  María  "), "Ana María");
        assert_eq!(clean_nickname("a\u{0}b\u{1b}[31m"), "ab[31m");
        assert_eq!(
            clean_nickname(&"z".repeat(100)).chars().count(),
            MAX_NICKNAME
        );
    }

    #[tokio::test]
    async fn bytes_arrive_whole_and_a_cut_is_an_error() {
        let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let (mut tx, mut rx) = tokio::io::duplex(1 << 20);
        let mut source = std::io::Cursor::new(data.clone());
        // `Cursor` no es AsyncRead de tokio; se usa un duplex intermedio.
        let (mut f_tx, mut f_rx) = tokio::io::duplex(1 << 20);
        f_tx.write_all(&data).await.unwrap();
        drop(f_tx);
        let _ = &mut source;
        let mut advances = Vec::new();
        send_bytes(&mut f_rx, &mut tx, data.len() as u64, |h| advances.push(h))
            .await
            .unwrap();
        let mut destination = Vec::new();
        let fingerprint = receive_bytes(&mut rx, &mut destination, data.len() as u64, |_| {})
            .await
            .unwrap();
        assert_eq!(destination, data);
        let expected = hex(&Sha256::digest(&data));
        assert_eq!(fingerprint, expected);
        assert_eq!(*advances.last().unwrap(), data.len() as u64);
        // Si el otro corta antes de tiempo, error.
        let (mut tx, mut rx) = tokio::io::duplex(1 << 20);
        tx.write_all(&data[..1000]).await.unwrap();
        drop(tx);
        let mut destination = Vec::new();
        assert!(receive_bytes(&mut rx, &mut destination, 5_000, |_| {})
            .await
            .is_err());
    }
}
