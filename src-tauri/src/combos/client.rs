//! Asking for the combos of a list of cards: our server first (`POST /api/v1/combos`, in its
//! `docs/api.md`) and, if it does not answer, Commander Spellbook's own `find-my-combos`, by pages:
//! it mixes the whole combos of the list with those that only lack a card, which are left out.
//!
//! 🛑 What is read of their answer has no value by default: a field that is gone is an error («not
//! checked» on screen, and its name in the log), never a combo told wrong.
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
/// Commander Spellbook takes some 7 s for a page of a deck full of combos.
const TIMEOUT_SPELLBOOK: Duration = Duration::from_secs(30);
/// Commander Spellbook carries every detail of each combo: a page is some 5 MB.
const MAX_ANSWER: usize = 16 * 1024 * 1024;
/// The combos of a page (what they admit) and how many pages are asked for. A deck with more is not
/// told halfway: it is an error.
const PAGE: usize = 1000;
const MAX_PAGES: usize = 8;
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
/// `null` is an answer, but without the field it is an error (an `Option` alone admits both).
fn nullable<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(d)
}

#[derive(Deserialize)]
struct Page {
    #[serde(deserialize_with = "nullable")]
    next: Option<String>,
    results: Found,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    included: Vec<serde_json::Value>,
    /// Whole too, but they ask for another commander.
    included_by_changing_commanders: Vec<serde_json::Value>,
}
#[derive(Deserialize)]
struct Reviewed {
    status: String,
}
#[derive(Deserialize)]
struct Legalities {
    commander: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Variant {
    id: String,
    spoiler: bool,
    legalities: Legalities,
    uses: Vec<Use>,
    requires: Vec<Need>,
    produces: Vec<Produces>,
    mana_value_needed: f64,
    notable_prerequisites: String,
    /// Only to put the most played ones first; those nobody plays have none.
    #[serde(deserialize_with = "nullable")]
    popularity: Option<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Use {
    card: UsedCard,
    quantity: u32,
    must_be_commander: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UsedCard {
    #[serde(deserialize_with = "nullable")]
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
    feature: Feature,
}
/// Apart from `ComboResult`, which admits one without its status.
#[derive(Deserialize)]
struct Feature {
    name: String,
    status: String,
}

impl Page {
    /// The combos of the page that the deck has whole. Without knowing who leads it, those that ask
    /// for a commander too.
    fn combos(self, knows_commanders: bool) -> serde_json::Result<Vec<DeckCombo>> {
        let mut whole = self.results.included;
        if !knows_commanders {
            whole.extend(self.results.included_by_changing_commanders);
        }
        let mut out = Vec::new();
        for v in whole {
            // Those that are not reviewed come half filled in: they are not looked at.
            if Reviewed::deserialize(&v)?.status != "OK" {
                continue;
            }
            let v = Variant::deserialize(&v)?;
            if !v.spoiler && v.legalities.commander {
                out.extend(v.into_combo());
            }
        }
        Ok(out)
    }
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
            results: self
                .produces
                .into_iter()
                .map(|p| ComboResult {
                    name: p.feature.name,
                    status: p.feature.status,
                })
                .collect(),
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
        let deck = serde_json::json!({ "main": cards(&main), "commanders": cards(&q.commanders) });
        let mut combos = Vec::new();
        for page in 0..MAX_PAGES {
            let r = self
                .http
                .post(format!(
                    "{}/find-my-combos?limit={PAGE}&offset={}",
                    self.spellbook,
                    page * PAGE
                ))
                .timeout(TIMEOUT_SPELLBOOK)
                .json(&deck)
                .send()
                .await
                .map_err(error::network_error)?;
            match r.status() {
                s if s.is_success() => {}
                StatusCode::TOO_MANY_REQUESTS => return Err(limited(&r)),
                s => return Err(error::http_status_error(s)),
            }
            let p: Page = read(r).await?;
            let is_last = p.next.is_none();
            combos.extend(
                p.combos(!q.commanders.is_empty())
                    .map_err(|e| odd_answer(&e))?,
            );
            if is_last {
                return Ok(Answer {
                    combos,
                    as_of: None,
                    source: Source::Spellbook,
                });
            }
        }
        Err(odd_answer(&"more combos than can be asked for"))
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

/// An answer that is not the expected one. It goes to the log: on screen it is only «not checked».
fn odd_answer(why: &dyn std::fmt::Display) -> AppError {
    tracing::warn!("combos: the answer is not the expected one: {why}");
    AppError::new(ErrorCode::Network)
        .with("reason", "response")
        .with("detail", why)
}

/// The JSON of an answer, read in parts with a cap.
async fn read<T: serde::de::DeserializeOwned>(mut r: Response) -> AppResult<T> {
    let mut bytes = Vec::new();
    while let Some(chunk) = r.chunk().await.map_err(error::network_error)? {
        if bytes.len() + chunk.len() > MAX_ANSWER {
            return Err(odd_answer(&"too long"));
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|e| odd_answer(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// A server that always answers the same and writes down what it is asked.
    async fn server(status: u16, body: &str) -> (String, Arc<Mutex<Vec<String>>>) {
        let body = body.to_string();
        server_of(status, move |_| body.clone()).await
    }

    /// The same, with an answer for each question.
    async fn server_of(
        status: u16,
        answer: impl Fn(&str) -> String + Send + 'static,
    ) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = asked.clone();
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
                let text = String::from_utf8_lossy(&text).to_string();
                let body = answer(&text);
                log.lock().unwrap().push(text);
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
        let (head, body) = asked[0].split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("POST /find-my-combos?limit=1000&offset=0 "));
        let body: serde_json::Value = serde_json::from_str(body).unwrap();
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

    /// The same deck, asked of ours on 16 December 2026 and of theirs on 1 January 2027.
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
        let theirs: Page = serde_json::from_str(THEIRS).unwrap();
        let theirs = theirs.combos(true).unwrap();
        let (ours, theirs) = (by_id(ours.combos), by_id(theirs));
        assert_eq!(ours.len(), 4);
        for (a, b) in ours.iter().zip(&theirs) {
            let (mut x, mut y) = (a.cards.clone(), b.cards.clone());
            x.sort();
            y.sort();
            assert_eq!((&a.id, x), (&b.id, y));
            assert_eq!(a.results, b.results);
            assert_eq!(
                (a.pieces, a.mana, a.conditional, &a.needs),
                (b.pieces, b.mana, b.conditional, &b.needs)
            );
        }
        assert_eq!(ours.len(), theirs.len());
    }

    fn theirs() -> serde_json::Value {
        serde_json::from_str(THEIRS).unwrap()
    }

    /// Takes a field away from wherever it is.
    fn without(v: &mut serde_json::Value, field: &str) {
        match v {
            serde_json::Value::Object(o) => {
                o.remove(field);
                o.values_mut().for_each(|x| without(x, field));
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(|x| without(x, field)),
            _ => {}
        }
    }

    /// 🛑 A field that is gone never gives fewer combos, nor others: it gives an error.
    #[tokio::test]
    async fn a_field_that_is_gone_is_an_error_with_its_name() {
        for field in [
            "next",
            "results",
            "included",
            "includedByChangingCommanders",
            "id",
            "status",
            "spoiler",
            "legalities",
            "uses",
            "oracleId",
            "quantity",
            "mustBeCommander",
            "requires",
            "produces",
            "feature",
            "manaValueNeeded",
            "notablePrerequisites",
            "popularity",
        ] {
            let mut body = theirs();
            without(&mut body, field);
            let (url, _) = server(200, &body.to_string()).await;
            let c = CombosClient::with("http://127.0.0.1:9".into(), url).unwrap();
            let e = c.ask(&question(), false).await.unwrap_err();
            assert_eq!(e.params["reason"], "response", "{field}");
            assert!(
                e.params["detail"].contains(field),
                "{field}: {:?}",
                e.params
            );
        }
        // What they think of each combo is not read.
        let mut body = theirs();
        without(&mut body, "bracket");
        let p: Page = serde_json::from_value(body).unwrap();
        assert_eq!(p.combos(true).unwrap().len(), 4);
    }

    #[test]
    fn only_the_whole_reviewed_and_legal_ones() {
        let with = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut body = theirs();
            change(&mut body["results"]["included"][0]);
            let p: Page = serde_json::from_value(body).unwrap();
            p.combos(true).unwrap().len()
        };
        assert_eq!(with(&|_| {}), 4);
        assert_eq!(with(&|v| v["spoiler"] = true.into()), 3);
        assert_eq!(with(&|v| v["legalities"]["commander"] = false.into()), 3);
        // The examples come half filled in.
        assert_eq!(
            with(&|v| {
                v["status"] = "E".into();
                v["manaValueNeeded"] = serde_json::Value::Null;
            }),
            3
        );
        // One that asks for another commander only counts if nobody knows who leads the deck.
        let mut body = theirs();
        let one = body["results"]["included"][0].take();
        body["results"]["included"] = serde_json::json!([]);
        body["results"]["includedByChangingCommanders"] = serde_json::json!([one]);
        for (knows, n) in [(true, 0), (false, 1)] {
            let p: Page = serde_json::from_value(body.clone()).unwrap();
            assert_eq!(p.combos(knows).unwrap().len(), n);
        }
    }

    #[tokio::test]
    async fn every_page_is_asked_for_or_it_is_an_error() {
        let paged = |last: usize| {
            move |question: &str| {
                let mut body = theirs();
                let is_last = question.contains(&format!("offset={} ", last * PAGE));
                body["next"] = if is_last {
                    serde_json::Value::Null
                } else {
                    "https://x/?offset=1".into()
                };
                body.to_string()
            }
        };
        let (url, asked) = server_of(200, paged(2)).await;
        let c = CombosClient::with("http://127.0.0.1:9".into(), url).unwrap();
        let a = c.ask(&question(), false).await.unwrap();
        assert_eq!((a.combos.len(), asked.lock().unwrap().len()), (12, 3));

        let (url, asked) = server_of(200, paged(MAX_PAGES)).await;
        let c = CombosClient::with("http://127.0.0.1:9".into(), url).unwrap();
        assert!(c.ask(&question(), false).await.is_err());
        assert_eq!(asked.lock().unwrap().len(), MAX_PAGES);
    }

    /// Against the two real ones: that their answers are still what is expected. By hand, with
    /// `cargo test -p tapete combos::client -- --ignored`.
    #[tokio::test]
    #[ignore = "asks the internet"]
    async fn the_real_ones_still_answer_as_expected() {
        let ours: ServerAnswer = serde_json::from_str(OURS).unwrap();
        let mut cards: Vec<String> = ours.combos.into_iter().flat_map(|c| c.cards).collect();
        cards.sort();
        cards.dedup();
        let q = Question {
            cards,
            commanders: Vec::new(),
        };
        let c = CombosClient::with("http://127.0.0.1:9".into(), SPELLBOOK.to_string()).unwrap();
        let theirs = c.ask(&q, false).await.unwrap();
        assert!(theirs.combos.len() >= 4, "{}", theirs.combos.len());
        let c = CombosClient::create().unwrap();
        let ours = c.ask(&q, true).await.unwrap();
        assert!(ours.combos.len() >= 4, "{}", ours.combos.len());
    }
}
