//! Asking for the combos of a list of cards: our server first (`POST /api/v1/combos`, in its
//! `docs/api.md`) and, if it does not answer, Commander Spellbook's own `estimate-bracket`, which
//! gives only the whole combos of the list (their estimate of the bracket is not used: ours has to
//! be the same whoever answers).
//!
//! | Our server | What is done |
//! |---|---|
//! | Cannot be reached, or takes too long | Commander Spellbook |
//! | 404, 5xx (also while it has no combos or is being updated) or not the expected JSON | Commander Spellbook |
//! | 429 | Wait, and ask it again |
//! | 400, 413 | It is our fault: neither |
//!
//! After a failure our server is left alone for `REST`.

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use reqwest::{Client, Response, StatusCode};
use serde::Deserialize;
use tapete_core::stats::combos::{ComboResult, DeckCombo};

use super::Question;
use crate::error::{self, AppError, AppResult, ErrorCode};

const SPELLBOOK: &str = "https://backend.commanderspellbook.com";
const TIMEOUT: Duration = Duration::from_secs(10);
/// Commander Spellbook carries every detail of each combo: some decks have hundreds.
const MAX_ANSWER: usize = 16 * 1024 * 1024;
/// Our server, after not answering.
const REST_MS: i64 = 10 * 60 * 1000;
/// How long to wait after a 429 that does not say.
const RETRY_AFTER: u64 = 60;

/// Who answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Tapete,
    Spellbook,
}

#[derive(Debug)]
pub struct Answer {
    pub combos: Vec<DeckCombo>,
    pub as_of: Option<String>,
    pub source: Source,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerAnswer {
    as_of: String,
    combos: Vec<DeckCombo>,
}

// What is read of Commander Spellbook's answer.
#[derive(Deserialize)]
struct Estimate {
    combos: Vec<Classified>,
}
#[derive(Deserialize)]
struct Classified {
    combo: Variant,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Variant {
    id: String,
    uses: Vec<Use>,
    #[serde(default)]
    requires: Vec<Need>,
    #[serde(default)]
    produces: Vec<Produces>,
    #[serde(default)]
    mana_value_needed: f64,
    #[serde(default)]
    notable_prerequisites: String,
    popularity: Option<u32>,
    #[serde(default)]
    bracket_tag: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Use {
    card: UsedCard,
    quantity: u32,
    #[serde(default)]
    must_be_commander: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UsedCard {
    oracle_id: Option<String>,
}
#[derive(Deserialize)]
struct Need {
    template: Named,
    quantity: u32,
}
#[derive(Deserialize)]
struct Named {
    name: String,
}
#[derive(Deserialize)]
struct Produces {
    feature: ComboResult,
}

impl Variant {
    /// The same as our server makes of it (`lib/combos/match.ts`).
    fn into_combo(self) -> Option<DeckCombo> {
        let pieces = self.uses.iter().map(|u| u.quantity).sum::<u32>()
            + self.requires.iter().map(|n| n.quantity).sum::<u32>();
        Some(DeckCombo {
            commander: self
                .uses
                .iter()
                .zip(0u32..)
                .filter(|(u, _)| u.must_be_commander)
                .map(|(_, i)| i)
                .collect(),
            cards: self
                .uses
                .into_iter()
                .map(|u| u.card.oracle_id)
                .collect::<Option<_>>()?,
            id: self.id,
            pieces,
            needs: self.requires.into_iter().map(|n| n.template.name).collect(),
            mana: self.mana_value_needed.max(0.0).round() as u32,
            conditional: !self.notable_prerequisites.trim().is_empty(),
            popularity: self.popularity.unwrap_or(0),
            tag: self.bracket_tag,
            results: self.produces.into_iter().map(|p| p.feature).collect(),
        })
    }
}

/// What our server's failure means.
enum Failure {
    /// Ask Commander Spellbook.
    Down,
    /// Nothing else to do: too many requests, or a request that is wrong.
    Stop(AppError),
}

pub struct CombosClient {
    http: Client,
    tapete: String,
    spellbook: String,
    /// Until when our server is left alone (ms).
    rests_until: AtomicI64,
}

impl CombosClient {
    pub fn create() -> AppResult<CombosClient> {
        Self::with(crate::friends::client::base(), SPELLBOOK.to_string())
    }

    fn with(tapete: String, spellbook: String) -> AppResult<CombosClient> {
        let http = crate::tls::reqwest(Client::builder())
            .user_agent(crate::tls::USER_AGENT)
            .timeout(TIMEOUT)
            .connect_timeout(Duration::from_secs(5))
            .build()
            .map_err(error::network_error)?;
        Ok(CombosClient {
            http,
            tapete,
            spellbook,
            rests_until: AtomicI64::new(0),
        })
    }

    /// The combos of these cards. With `only_ours`, Commander Spellbook is never asked (the library,
    /// which asks for every deck).
    pub async fn ask(&self, q: &Question, only_ours: bool) -> AppResult<Answer> {
        let now = crate::store::now_ms();
        if now >= self.rests_until.load(Ordering::SeqCst) {
            match self.ask_server(q).await {
                Ok(a) => return Ok(a),
                Err(Failure::Stop(e)) => return Err(e),
                Err(Failure::Down) => {
                    tracing::info!("combos: our server does not answer");
                    self.rests_until.store(now + REST_MS, Ordering::SeqCst);
                }
            }
        }
        if only_ours {
            return Err(AppError::new(ErrorCode::Network).with("reason", "other"));
        }
        self.ask_spellbook(q).await
    }

    async fn ask_server(&self, q: &Question) -> Result<Answer, Failure> {
        let r = self
            .http
            .post(format!("{}/api/v1/combos", self.tapete))
            .json(&serde_json::json!({ "cards": q.cards, "commanders": q.commanders }))
            .send()
            .await
            .map_err(|e| {
                error::network_error(e);
                Failure::Down
            })?;
        match r.status() {
            s if s.is_success() => {}
            StatusCode::TOO_MANY_REQUESTS => return Err(Failure::Stop(limited(&r))),
            s @ (StatusCode::BAD_REQUEST | StatusCode::PAYLOAD_TOO_LARGE) => {
                return Err(Failure::Stop(error::http_status_error(s)))
            }
            s => {
                error::http_status_error(s);
                return Err(Failure::Down);
            }
        }
        let a: ServerAnswer = read(r).await.map_err(|_| Failure::Down)?;
        Ok(Answer {
            combos: a.combos,
            as_of: Some(a.as_of),
            source: Source::Tapete,
        })
    }

    async fn ask_spellbook(&self, q: &Question) -> AppResult<Answer> {
        let cards = |ids: &[String]| -> Vec<serde_json::Value> {
            ids.iter()
                .map(|i| serde_json::json!({ "card": i, "quantity": 1 }))
                .collect()
        };
        let main: Vec<String> = q
            .cards
            .iter()
            .filter(|c| !q.commanders.contains(c))
            .cloned()
            .collect();
        // Without knowing who leads it, the combos that ask for a commander come too.
        let r = self
            .http
            .post(format!(
                "{}/estimate-bracket?unknown_commanders=true",
                self.spellbook
            ))
            .json(&serde_json::json!({ "main": cards(&main), "commanders": cards(&q.commanders) }))
            .send()
            .await
            .map_err(error::network_error)?;
        match r.status() {
            s if s.is_success() => {}
            StatusCode::TOO_MANY_REQUESTS => return Err(limited(&r)),
            s => return Err(error::http_status_error(s)),
        }
        let e: Estimate = read(r).await?;
        Ok(Answer {
            combos: e
                .combos
                .into_iter()
                .filter_map(|c| c.combo.into_combo())
                .collect(),
            as_of: None,
            source: Source::Spellbook,
        })
    }
}

/// Too many requests, with the seconds to wait in `retryAfter`.
fn limited(r: &Response) -> AppError {
    let wait = r
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(RETRY_AFTER);
    AppError::new(ErrorCode::RateLimited).with("retryAfter", wait.clamp(1, 600))
}

/// The JSON of an answer, read in parts with a cap.
async fn read<T: serde::de::DeserializeOwned>(mut r: Response) -> AppResult<T> {
    let odd = |e: &dyn std::fmt::Display| {
        AppError::new(ErrorCode::Network)
            .with("reason", "response")
            .with("detail", e)
    };
    let mut bytes = Vec::new();
    while let Some(chunk) = r.chunk().await.map_err(error::network_error)? {
        if bytes.len() + chunk.len() > MAX_ANSWER {
            return Err(odd(&"too long"));
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|e| odd(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// A server that always answers the same and writes down what it is asked.
    async fn server(status: u16, body: &str) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (log, body) = (asked.clone(), body.to_string());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                let mut text = Vec::new();
                let mut part = [0u8; 4096];
                // Until the whole body is there.
                loop {
                    let n = s.read(&mut part).await.unwrap_or(0);
                    text.extend_from_slice(&part[..n]);
                    let t = String::from_utf8_lossy(&text).to_lowercase();
                    let whole = t.find("\r\n\r\n").is_some_and(|i| {
                        let length = t
                            .lines()
                            .find_map(|l| l.strip_prefix("content-length: "))
                            .and_then(|l| l.trim().parse::<usize>().ok())
                            .unwrap_or(0);
                        text.len() >= i + 4 + length
                    });
                    if n == 0 || whole {
                        break;
                    }
                }
                log.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&text).to_string());
                let _ = s
                    .write_all(
                        format!(
                            "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\nretry-after: 7\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                            body.len()
                        )
                        .as_bytes(),
                    )
                    .await;
            }
        });
        (url, asked)
    }

    const OURS: &str = include_str!("../../tests/combos/tapete.json");
    const THEIRS: &str = include_str!("../../tests/combos/spellbook.json");

    fn question() -> Question {
        Question {
            cards: vec!["a".into(), "b".into(), "lead".into()],
            commanders: vec!["lead".into()],
        }
    }

    #[tokio::test]
    async fn our_server_answers_and_nobody_else_is_asked() {
        let (ours, asked) = server(200, OURS).await;
        let (theirs, not_asked) = server(200, THEIRS).await;
        let c = CombosClient::with(ours, theirs).unwrap();
        let a = c.ask(&question(), false).await.unwrap();
        assert_eq!(a.source, Source::Tapete);
        assert!(a.as_of.is_some() && !a.combos.is_empty());
        assert!(not_asked.lock().unwrap().is_empty());
        // Only the identifiers go out.
        let asked = asked.lock().unwrap();
        let (head, body) = asked[0].split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("POST /api/v1/combos "));
        assert!(!head.to_lowercase().contains("x-tapete"));
        let body: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(
            body,
            serde_json::json!({ "cards": ["a", "b", "lead"], "commanders": ["lead"] })
        );
    }

    #[tokio::test]
    async fn if_ours_is_down_commander_spellbook_is_asked() {
        for (status, body) in [
            (404, "<html>"),
            (500, "{}"),
            (503, r#"{"code":"combos_unavailable","params":{}}"#),
            (200, "<html>a captive portal</html>"),
        ] {
            let (ours, asked) = server(status, body).await;
            let (theirs, _) = server(200, THEIRS).await;
            let c = CombosClient::with(ours, theirs).unwrap();
            let a = c.ask(&question(), false).await.unwrap();
            assert_eq!(a.source, Source::Spellbook, "{status}");
            // For a while ours is left alone.
            c.ask(&question(), false).await.unwrap();
            assert_eq!(asked.lock().unwrap().len(), 1, "{status}");
            // The library never asks them.
            assert!(c.ask(&question(), true).await.is_err());
        }
        // Nobody is listening.
        let (theirs, asked) = server(200, THEIRS).await;
        let c = CombosClient::with("http://127.0.0.1:9".into(), theirs).unwrap();
        c.ask(&question(), false).await.unwrap();
        let asked = asked.lock().unwrap();
        let body: serde_json::Value =
            serde_json::from_str(asked[0].split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(
            body,
            serde_json::json!({
                "main": [{ "card": "a", "quantity": 1 }, { "card": "b", "quantity": 1 }],
                "commanders": [{ "card": "lead", "quantity": 1 }],
            })
        );
    }

    #[tokio::test]
    async fn a_limit_or_our_own_mistake_does_not_go_to_them() {
        for (status, code) in [
            (429, ErrorCode::RateLimited),
            (400, ErrorCode::Network),
            (413, ErrorCode::Network),
        ] {
            let (ours, _) = server(status, "{}").await;
            let (theirs, not_asked) = server(200, THEIRS).await;
            let c = CombosClient::with(ours, theirs).unwrap();
            let e = c.ask(&question(), false).await.unwrap_err();
            assert_eq!(e.code, code);
            if status == 429 {
                assert_eq!(e.params["retryAfter"], "7");
            }
            assert!(not_asked.lock().unwrap().is_empty());
        }
    }

    /// The same deck, asked of the two on 16 December 2026.
    #[tokio::test]
    async fn both_say_the_same_of_a_deck() {
        let by_id = |v: Vec<DeckCombo>| {
            let mut v = v;
            for c in &mut v {
                c.results.sort_by(|a, b| a.name.cmp(&b.name));
            }
            v.sort_by(|a, b| a.id.cmp(&b.id));
            v
        };
        let ours: ServerAnswer = serde_json::from_str(OURS).unwrap();
        let theirs: Estimate = serde_json::from_str(THEIRS).unwrap();
        let theirs = theirs
            .combos
            .into_iter()
            .filter_map(|c| c.combo.into_combo())
            .collect();
        let (ours, theirs) = (by_id(ours.combos), by_id(theirs));
        assert_eq!(ours.len(), 4);
        for (a, b) in ours.iter().zip(&theirs) {
            let (mut x, mut y) = (a.cards.clone(), b.cards.clone());
            x.sort();
            y.sort();
            assert_eq!((&a.id, x), (&b.id, y));
            assert_eq!(a.results, b.results);
            assert_eq!(
                (a.pieces, a.mana, a.conditional, &a.tag, &a.needs),
                (b.pieces, b.mana, b.conditional, &b.tag, &b.needs)
            );
        }
        assert_eq!(ours.len(), theirs.len());
    }
}
