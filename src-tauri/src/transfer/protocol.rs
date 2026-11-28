//! **The deck transfer protocol** (`proxy-builder/deck/1`).
//!
//! One bidirectional stream per exchange. Frames of `u32` (big endian)
//! length + JSON, like the table's (`net/protocol.rs`), and after a
//! `Package` go, unframed, exactly `size` bytes of the `.pbdeck`.
//!
//! ```text
//! sender                              receiver
//!   Hello { version, secret?, pass?, nickname } →
//!                                     ← Ready { nickname }  |  Rejection { reason }
//!   Offer { decks } →
//!                                     ← Reply { decisions }
//!   Package { index, size, fingerprint } + bytes →    (for each accepted deck)
//!                                     ← Done { index, ok, reason? }
//!   Finished →
//!                                     ← Goodbye
//! ```
//!
//! Limits (whatever exceeds them is cut and the connection closes): 64 KiB per frame
//! (the offer too) and 32 decks per offer. **A package has no fixed limit**:
//! the receiver's free space rules (`fits_when_receiving`), and the receiver has also seen
//! the weight and accepted.
//!
//! 🛑 Everything arriving from another device is untrusted input: frames with a
//! limit before reading them, typed JSON, the validated offer (`validate_offer`) and
//! the checked package (size and SHA-256 here, and `package::import` afterwards).

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use super::types::{Choice, OfferedDeck};
use crate::net::protocol::{read_frame, write_frame, FrameError};

/// The protocol version. 2: English names in every message (4.1.2); the ALPN is the same.
pub const VERSION: u32 = 2;
/// `Rejection { reason: "version" }` as a version 1 sender reads it, so that it says the
/// versions do not match instead of failing in a confusing way.
pub const OLD_VERSION_REJECTION: &[u8] = br#"{"t":"rechazo","motivo":"version"}"#;
/// The biggest a control frame can be, the offer included.
pub const FRAME_CAP: usize = 64 * 1024;
pub const MAX_DECKS: usize = 32;
pub const MAX_NAME: usize = 120;
pub const MAX_NICKNAME: usize = 32;
/// The longest the cover in base64 can be.
pub const MAX_COVER: usize = 6 * 1024;
const CHUNK: usize = 64 * 1024;

/// From sender to receiver.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self", tag = "type", rename_all = "camelCase")]
pub enum ToReceiver {
    #[serde(alias = "hola")]
    Hello {
        version: u32,
        /// That of the text code or the QR; without it, the meeting has to be
        /// accepted by hand (the 8-digit code).
        #[serde(default)]
        #[serde(alias = "secreto")]
        secret: Option<String>,
        /// The pass of the local network announcement (`discover::Announcement`): it says that
        /// whoever is calling has seen this device in the "nearby" list. With it
        /// the meeting still has to be accepted by hand.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[serde(alias = "pase")]
        pass: Option<String>,
        #[serde(alias = "apodo")]
        nickname: String,
    },
    #[serde(alias = "oferta")]
    Offer { decks: Vec<OfferedDeck> },
    /// It is followed by `size` unframed bytes.
    #[serde(alias = "paquete")]
    Package {
        #[serde(alias = "indice")]
        index: u32,
        #[serde(alias = "tamano")]
        size: u64,
        /// SHA-256 of the whole package, in hexadecimal.
        #[serde(alias = "huella")]
        fingerprint: String,
    },
    #[serde(alias = "fin")]
    Finished,
}
table_engine::legacy_tags!(ToReceiver, [("t", "type")]);

/// From receiver to sender.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self", tag = "type", rename_all = "camelCase")]
pub enum ToSender {
    #[serde(alias = "listo")]
    Ready {
        #[serde(alias = "apodo")]
        nickname: String,
    },
    /// Not accepted (`reason`: `version`, `code`, `not_admitted`, `busy`,
    /// `declined`, `expired`).
    #[serde(alias = "rechazo")]
    Rejection {
        #[serde(alias = "motivo")]
        reason: String,
    },
    /// One choice for each deck of the offer, in the same order.
    #[serde(alias = "respuesta")]
    Reply {
        #[serde(alias = "decisiones")]
        decisions: Vec<Choice>,
    },
    #[serde(alias = "hecho")]
    Done {
        #[serde(alias = "indice")]
        index: u32,
        ok: bool,
        #[serde(default)]
        #[serde(alias = "motivo")]
        reason: Option<String>,
    },
    #[serde(alias = "adios")]
    Goodbye,
}
table_engine::legacy_tags!(ToSender, [("t", "type")]);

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

/// Is it a one-line text without control characters?
fn sane_text(t: &str, max: usize) -> bool {
    !t.trim().is_empty() && t.chars().count() <= max && !t.chars().any(char::is_control)
}

/// Checks the outside offer: how many decks, names and lineages. The weight is only
/// shown: what counts is the package's (`receive::receive_one`). It does not touch
/// the cover (whoever shows it cleans it, in Rust).
pub fn validate_offer(decks: &[OfferedDeck]) -> Result<(), &'static str> {
    if decks.is_empty() || decks.len() > MAX_DECKS {
        return Err("decks");
    }
    for d in decks {
        if !sane_text(&d.name, MAX_NAME) {
            return Err("name");
        }
        if d.cards > 100_000 {
            return Err("cards");
        }
        if d.lineage
            .as_deref()
            .is_some_and(|l| l.is_empty() || l.len() > 64 || !l.chars().all(is_id_char))
        {
            return Err("lineage");
        }
        if d.cover.as_deref().is_some_and(|p| p.len() > MAX_COVER) {
            return Err("cover");
        }
    }
    Ok(())
}

fn is_id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// An outside nickname, cleaned (to show it): without line breaks or control
/// characters and with a reasonable length.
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

/// Without a single byte in this time, the sender is considered lost (a stopped sender
/// does not leave "Receive" busy without end). It is generous: over mobile data and
/// a speed-capped relay there are stalls of many seconds; if the
/// connection really dies, QUIC says so sooner.
pub fn idle_timeout() -> std::time::Duration {
    #[cfg(test)]
    {
        // The relay speed tests need the real one.
        if std::env::var_os("PB_PLAZO_REAL").is_none() {
            return std::time::Duration::from_millis(300);
        }
    }
    std::time::Duration::from_secs(120)
}

/// Copies exactly `size` bytes from `r` to `w` in chunks, computing their
/// SHA-256 and reporting progress. If the other side cuts earlier, it is an error;
/// if [`idle_timeout`] passes without anything arriving, a `TimedOut` `Io`.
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

/// Sends a whole file in chunks, reporting progress.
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
            other => panic!("expected a timeout: {other:?}"),
        }
        // Slow but without stopping altogether, it arrives whole.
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
        // And if it cuts earlier, it is a cut.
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
        // A frame claiming to measure more than the limit is not even read.
        a.write_all(&((FRAME_CAP as u32) + 1).to_be_bytes())
            .await
            .unwrap();
        let e = read::<_, ToReceiver>(&mut b).await.unwrap_err();
        assert!(matches!(e, FrameError::TooLarge(_)));
        // Nor is it written.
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
        assert_eq!(validate_offer(&[deck("  ")]), Err("name"));
        assert_eq!(validate_offer(&[deck("a\nb")]), Err("name"));
        assert_eq!(
            validate_offer(&[deck(&"x".repeat(MAX_NAME + 1))]),
            Err("name")
        );
        // The weight has no limit: whoever receives decides on seeing it.
        let mut d = deck("g");
        d.size = 40 * 1024 * 1024 * 1024;
        assert_eq!(validate_offer(&[d]), Ok(()));
        let mut d = deck("l");
        d.lineage = Some("x'; --".into());
        assert_eq!(validate_offer(&[d]), Err("lineage"));
        let mut d = deck("p");
        d.cover = Some("A".repeat(MAX_COVER + 1));
        assert_eq!(validate_offer(&[d]), Err("cover"));
    }

    #[test]
    fn hello_without_pass_still_works_for_older_apps() {
        // A 3.5 neither sends nor reads it: the field is optional both ways.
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
        assert!(!without.contains("pass"));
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
        // `Cursor` is not tokio's AsyncRead; an intermediate duplex is used.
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
        // If the other one cuts too early, error.
        let (mut tx, mut rx) = tokio::io::duplex(1 << 20);
        tx.write_all(&data[..1000]).await.unwrap();
        drop(tx);
        let mut destination = Vec::new();
        assert!(receive_bytes(&mut rx, &mut destination, 5_000, |_| {})
            .await
            .is_err());
    }
}
