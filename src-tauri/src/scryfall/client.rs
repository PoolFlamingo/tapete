//! **The only door to Scryfall.**
//!
//! - Every request to `api.scryfall.com` goes through the limiter (≥ 100 ms between requests); the
//!   `*.scryfall.io` images have no such limit, but go at most 6 at a time.
//! - Searches and collections (`/cards/search`, `/cards/collection`, `/cards/named`,
//!   `/cards/random`) also go through a slower one (≥ 600 ms, under two per second with room for the
//!   network's jitter): at 3–5 per second Scryfall answered
//!   429 after about 25 searches and blocked the app for a minute (the prices of the cheapest
//!   printing of a whole library are many searches in a row). After a 429 on one of them nothing
//!   more is sent to those endpoints for a minute (`COOLDOWN`): Scryfall's answer asks for it and
//!   warns that insisting ends in a network block. They fail at once with `RateLimited` and each
//!   caller goes on with what it has (the cache, the chosen printing's price).
//! - 429 and 5xx are retried up to 3 times (0.5 s, 1 s, 2 s), respecting `Retry-After`.
//! - Every real request stays in the log (`tracing`), so that it can be checked that a saved deck
//!   downloads nothing.
//! - Searches are remembered for an hour in memory (`searches`).
//!
//! The `CardApi` trait allows testing the resolution with a fake Scryfall.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use reqwest::{Client, StatusCode};
use serde::de::DeserializeOwned;
use tokio::sync::Semaphore;

use super::models::{
    Catalog, Collection, Identifier, Ruling, Rulings, ScryCard, SearchPage, SetInfo, SetList,
};
use super::rate::RateLimiter;
use super::search_cache::{self, SearchCache};
use crate::error::{http_status_error, network_error, AppError, AppResult, ErrorCode};

const API: &str = "https://api.scryfall.com";
const MAX_RETRIES: u32 = 3;
const CONCURRENT_DOWNLOADS: usize = 6;
/// How long a search is remembered.
const SEARCH_TTL: Duration = Duration::from_secs(60 * 60);

/// What the app needs from Scryfall.
pub trait CardApi: Send + Sync {
    fn collection(&self, ids: &[Identifier]) -> impl Future<Output = AppResult<Collection>> + Send;
    fn card(&self, id: &str) -> impl Future<Output = AppResult<Option<ScryCard>>> + Send;
    /// `GET /cards/{set}/{number}/{language}`.
    fn card_lang(
        &self,
        set: &str,
        number: &str,
        lang: &str,
    ) -> impl Future<Output = AppResult<Option<ScryCard>>> + Send;
    /// Search with the Scryfall syntax; `prints` = all printings
    /// (`unique=prints&include_multilingual=true`). Follows the pages (175 each) up to `limit`.
    fn search(
        &self,
        q: &str,
        prints: bool,
        limit: usize,
    ) -> impl Future<Output = AppResult<Vec<ScryCard>>> + Send;
    fn download(&self, url: &str) -> impl Future<Output = AppResult<Vec<u8>>> + Send;
    /// The image of a printing in Gatherer, by its id there (`ScryCard::multiverse_ids`). `None` if
    /// there is none or it did not answer: it is only to improve the one there already is.
    fn gatherer(&self, _id: u64) -> impl Future<Output = Option<Vec<u8>>> + Send {
        async { None }
    }
}

/// Images asked of Gatherer at once.
const GATHERER_AT_ONCE: usize = 4;
/// It is an improvement, not something to wait for.
const GATHERER_WAIT: Duration = Duration::from_secs(12);
/// How long it is left alone after not answering: a whole deck would wait for each card.
const GATHERER_REST: Duration = Duration::from_secs(120);

/// Spacing of the Scryfall endpoints with a stricter limit (under two per second: two requests
/// sent 500 ms apart can arrive closer together).
const HEAVY_SPACING: Duration = Duration::from_millis(600);
/// How long those endpoints are left alone after a 429 ("try again after 60 seconds").
const COOLDOWN: Duration = Duration::from_secs(60);

/// Is this one of the endpoints with the stricter limit?
fn is_heavy(path: &str) -> bool {
    [
        "/cards/search",
        "/cards/collection",
        "/cards/named",
        "/cards/random",
    ]
    .iter()
    .any(|p| path.starts_with(p))
}

pub struct Scryfall {
    http: Client,
    limiter: RateLimiter,
    /// For the endpoints of `is_heavy`, on top of `limiter`.
    heavy: RateLimiter,
    /// Until when the endpoints of `is_heavy` are not called, after a 429.
    cooldown: std::sync::Mutex<Option<std::time::Instant>>,
    downloads: Arc<Semaphore>,
    searches: SearchCache,
    external: crate::sources::ExternalFetcher,
    gatherer: Semaphore,
    /// Until when Gatherer is not asked, after not answering.
    gatherer_rests: std::sync::Mutex<Option<std::time::Instant>>,
}

impl Scryfall {
    pub fn new() -> AppResult<Scryfall> {
        let http = crate::tls::reqwest(Client::builder())
            .user_agent(crate::tls::USER_AGENT)
            .timeout(Duration::from_secs(30))
            // Generous: on Windows TLS also asks for the certificate revocation (up to 10 s if the
            // network slows it down) within this time limit.
            .connect_timeout(Duration::from_secs(20))
            .build()
            .map_err(network_error)?;
        Ok(Scryfall {
            http,
            limiter: RateLimiter::new(Duration::from_millis(100)),
            heavy: RateLimiter::new(HEAVY_SPACING),
            cooldown: std::sync::Mutex::new(None),
            downloads: Arc::new(Semaphore::new(CONCURRENT_DOWNLOADS)),
            searches: SearchCache::new(SEARCH_TTL, search_cache::cards_for_memory()),
            external: crate::sources::ExternalFetcher::new()?,
            gatherer: Semaphore::new(GATHERER_AT_ONCE),
            gatherer_rests: std::sync::Mutex::new(None),
        })
    }

    /// Makes a request with rate limiting and retries. `None` if it is 404.
    async fn send(
        &self,
        build_request: impl Fn() -> reqwest::RequestBuilder,
        rate_limited: bool,
    ) -> AppResult<Option<reqwest::Response>> {
        let mut delay = Duration::from_millis(500);
        for attempt in 0..=MAX_RETRIES {
            let request = build_request()
                .header(reqwest::header::ACCEPT, "application/json;q=0.9,*/*;q=0.8")
                .build()
                .map_err(network_error)?;
            let heavy = rate_limited && is_heavy(request.url().path());
            if heavy && self.cooling_down() {
                return Err(AppError::new(ErrorCode::RateLimited));
            }
            if rate_limited {
                if heavy {
                    self.heavy.wait_turn().await;
                }
                self.limiter.wait_turn().await;
            }
            let (method, url) = (request.method().clone(), request.url().clone());
            let r = self.http.execute(request).await.map_err(network_error)?;
            let app_state = r.status();
            tracing::info!(%method, host = url.host_str().unwrap_or(""), path = url.path(), status = app_state.as_u16(), "network");
            if app_state == StatusCode::NOT_FOUND {
                return Ok(None);
            }
            if app_state.is_success() {
                return Ok(Some(r));
            }
            if heavy && app_state == StatusCode::TOO_MANY_REQUESTS {
                if let Ok(mut c) = self.cooldown.lock() {
                    *c = Some(std::time::Instant::now() + COOLDOWN);
                }
                tracing::warn!("Scryfall rate limit: searches paused for a minute");
                return Err(AppError::new(ErrorCode::RateLimited));
            }
            let retryable =
                app_state == StatusCode::TOO_MANY_REQUESTS || app_state.is_server_error();
            if !retryable || attempt == MAX_RETRIES {
                return Err(if app_state == StatusCode::TOO_MANY_REQUESTS {
                    AppError::new(ErrorCode::RateLimited)
                } else {
                    http_status_error(app_state)
                });
            }
            let retry_after = r
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
                .map(Duration::from_secs);
            tokio::time::sleep(retry_after.unwrap_or(delay)).await;
            delay *= 2;
        }
        Err(AppError::new(ErrorCode::Network))
    }

    /// Is it still the minute after a 429?
    fn cooling_down(&self) -> bool {
        self.cooldown
            .lock()
            .map(|c| c.is_some_and(|until| std::time::Instant::now() < until))
            .unwrap_or(false)
    }

    async fn json<T: DeserializeOwned>(
        &self,
        build_request: impl Fn() -> reqwest::RequestBuilder,
    ) -> AppResult<Option<T>> {
        match self.send(build_request, true).await? {
            None => Ok(None),
            Some(r) => Ok(Some(r.json::<T>().await.map_err(network_error)?)),
        }
    }

    /// Search in any language but one per card (not all its printings): `include_multilingual=true`
    /// without `unique=prints`. It follows as many pages as needed up to `limit`.
    pub async fn search_multilingual(&self, q: &str, limit: usize) -> AppResult<Vec<ScryCard>> {
        self.search_pages(q, &[("include_multilingual", "true")], limit)
            .await
    }

    /// `/cards/search` with these parameters, following the pages up to `limit`. If the same one
    /// was made recently, what came back then.
    async fn search_pages(
        &self,
        q: &str,
        extra: &[(&str, &str)],
        limit: usize,
    ) -> AppResult<Vec<ScryCard>> {
        let key = format!("{q}\n{extra:?}\n{limit}");
        if let Some(cards) = self.searches.read(&key) {
            return Ok(cards);
        }
        let mut out = Vec::new();
        let first_one = format!("{API}/cards/search");
        let mut page: Option<SearchPage> = self
            .json(|| self.http.get(&first_one).query(&[("q", q)]).query(extra))
            .await?;
        while let Some(p) = page {
            out.extend(p.data);
            if out.len() >= limit || !p.has_more {
                break;
            }
            let Some(next) = p.next_page else { break };
            page = self.json(|| self.http.get(&next)).await?;
        }
        out.truncate(limit);
        self.searches.save(key, out.clone());
        Ok(out)
    }

    /// One page of `/cards/search`, for whoever asks for more as they scroll down (the frontend
    /// already keeps the ones it has: it does not go through `searches`). Without results, an empty
    /// page.
    pub async fn search_page(
        &self,
        q: &str,
        extra: &[(&str, &str)],
        page: u32,
    ) -> AppResult<SearchPage> {
        let url = format!("{API}/cards/search");
        let page = page.to_string();
        let p: Option<SearchPage> = self
            .json(|| {
                self.http
                    .get(&url)
                    .query(&[("q", q), ("page", page.as_str())])
                    .query(extra)
            })
            .await?;
        Ok(p.unwrap_or_default())
    }

    /// The rulings of a card. Without any, the empty list.
    pub async fn rulings(&self, id: &str) -> AppResult<Vec<Ruling>> {
        let url = format!("{API}/cards/{}/rulings", urlencode(id));
        let l: Option<Rulings> = self.json(|| self.http.get(&url)).await?;
        Ok(l.map(|l| l.data).unwrap_or_default())
    }

    pub async fn autocomplete(&self, q: &str) -> AppResult<Vec<String>> {
        let url = format!("{API}/cards/autocomplete");
        let c: Option<Catalog> = self
            .json(|| {
                self.http
                    .get(&url)
                    .query(&[("q", q), ("include_extras", "true")])
            })
            .await?;
        Ok(c.map(|c| c.data).unwrap_or_default())
    }

    /// All card names (`/catalog/card-names`).
    pub async fn card_names(&self) -> AppResult<Vec<String>> {
        let url = format!("{API}/catalog/card-names");
        let c: Option<Catalog> = self.json(|| self.http.get(&url)).await?;
        Ok(c.map(|c| c.data).unwrap_or_default())
    }

    /// The mana and text symbols (`/symbology`): code and SVG.
    pub async fn symbology(&self) -> AppResult<Vec<CardSymbol>> {
        let url = format!("{API}/symbology");
        let l: Option<SymbolList> = self.json(|| self.http.get(&url)).await?;
        Ok(l.map(|l| l.data).unwrap_or_default())
    }

    pub async fn sets(&self) -> AppResult<Vec<SetInfo>> {
        let url = format!("{API}/sets");
        let l: Option<SetList> = self.json(|| self.http.get(&url)).await?;
        Ok(l.map(|l| l.data.into_iter().map(SetInfo::from).collect())
            .unwrap_or_default())
    }
}

/// A symbol from `/symbology`.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
pub struct CardSymbol {
    pub symbol: String,
    pub svg_uri: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct SymbolList {
    data: Vec<CardSymbol>,
}

impl CardApi for Scryfall {
    async fn collection(&self, ids: &[Identifier]) -> AppResult<Collection> {
        let url = format!("{API}/cards/collection");
        let body = serde_json::json!({ "identifiers": ids });
        Ok(self
            .json(|| self.http.post(&url).json(&body))
            .await?
            .unwrap_or_default())
    }

    async fn card(&self, id: &str) -> AppResult<Option<ScryCard>> {
        // The id may come from a received deck: it must not turn into another path.
        if !crate::table::images::is_scryfall_id(id) {
            return Ok(None);
        }
        let url = format!("{API}/cards/{id}");
        self.json(|| self.http.get(&url)).await
    }

    async fn card_lang(&self, set: &str, number: &str, lang: &str) -> AppResult<Option<ScryCard>> {
        let url = format!(
            "{API}/cards/{}/{}/{}",
            urlencode(set),
            urlencode(number),
            urlencode(lang)
        );
        self.json(|| self.http.get(&url)).await
    }

    async fn search(&self, q: &str, prints: bool, limit: usize) -> AppResult<Vec<ScryCard>> {
        let extra: &[(&str, &str)] = if prints {
            &[("unique", "prints"), ("include_multilingual", "true")]
        } else {
            &[]
        };
        self.search_pages(q, extra, limit).await
    }

    async fn download(&self, url: &str) -> AppResult<Vec<u8>> {
        let _permit = self
            .downloads
            .acquire()
            .await
            .map_err(|_| AppError::new(ErrorCode::Internal))?;
        let r = self
            .send(|| self.http.get(url), false)
            .await?
            .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("url", url))?;
        Ok(r.bytes().await.map_err(network_error)?.to_vec())
    }

    async fn gatherer(&self, id: u64) -> Option<Vec<u8>> {
        let _permit = self.gatherer.acquire().await.ok()?;
        let resting = |r: &std::sync::Mutex<Option<std::time::Instant>>| {
            r.lock()
                .is_ok_and(|r| r.is_some_and(|until| std::time::Instant::now() < until))
        };
        if resting(&self.gatherer_rests) {
            return None;
        }
        let url =
            format!("https://gatherer.wizards.com/Handlers/Image.ashx?multiverseid={id}&type=card");
        let asked = self.external.download(&url, crate::sources::MAX_IMAGE);
        let failed = match tokio::time::timeout(GATHERER_WAIT, asked).await {
            Ok(Ok(bytes)) => return Some(bytes),
            // An id it does not know leads to the picture of a back, out of the list.
            Ok(Err(e)) => !matches!(e.code, ErrorCode::NotFound | ErrorCode::InvalidInput),
            Err(_) => true,
        };
        if failed {
            tracing::warn!("Gatherer does not answer: left alone for a while");
            if let Ok(mut r) = self.gatherer_rests.lock() {
                *r = Some(std::time::Instant::now() + GATHERER_REST);
            }
        }
        None
    }
}

/// Encodes a path segment (sets and numbers may carry `★` or `-`).
fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_and_collections_go_slower() {
        assert!(is_heavy("/cards/search"));
        assert!(is_heavy("/cards/collection"));
        assert!(!is_heavy("/cards/m3c/82/en"));
        assert!(!is_heavy("/sets"));
    }

    #[test]
    fn path_is_encoded() {
        assert_eq!(urlencode("2063★"), "2063%E2%98%85");
        assert_eq!(urlencode("DOM-168"), "DOM-168");
    }

    /// Live test against Scryfall: `cargo test -- --ignored scryfall_live`.
    #[tokio::test]
    #[ignore]
    async fn scryfall_live() {
        let s = Scryfall::new().unwrap();
        let c = s
            .collection(&[Identifier::SetNumber {
                set: "cmm".into(),
                collector_number: "410".into(),
            }])
            .await
            .unwrap();
        assert_eq!(c.data[0].name, "Sol Ring");
        let spanish = s.card_lang("cmm", "410", "es").await.unwrap();
        println!("cmm 410 es: {:?}", spanish.map(|c| c.lang));
        let prints = s.search("!\"Sol Ring\" lang:es", true, 20).await.unwrap();
        assert!(prints.iter().all(|c| c.lang == "es"));
        assert!(!s.autocomplete("sol ri").await.unwrap().is_empty());
        // Tokens have printings too, and a set is not cut at the first page.
        let q = crate::commands::cards::printings_query("Food", &Some("en".into()), false);
        assert!(s.search(&q, true, 500).await.unwrap().len() > 50);
        assert!(s.search("e:ltr", false, 1_000).await.unwrap().len() > 200);
    }
}
