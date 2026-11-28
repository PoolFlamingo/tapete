//! **La única puerta a Scryfall.**
//!
//! - Toda petición a `api.scryfall.com` pasa por el limitador (≥ 100 ms entre
//!   peticiones); las imágenes de `*.scryfall.io` no tienen ese límite, pero
//!   van como mucho de 6 en 6.
//! - 429 y 5xx se reintentan hasta 3 veces (0,5 s, 1 s, 2 s), respetando
//!   `Retry-After`.
//! - Cada petición real queda en el registro (`tracing`), para poder comprobar
//!   que un deck guardado no descarga nada.
//! - Las búsquedas se recuerdan una hora en memoria (`busquedas`).
//!
//! El trait `CardApi` permite probar la resolución con un Scryfall de mentira.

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
/// Tope de resultados al seguir páginas de una búsqueda.
const SEARCH_CAP: usize = 175;
/// Cuánto se recuerda una búsqueda.
const SEARCH_TTL: Duration = Duration::from_secs(60 * 60);

/// Lo que la app necesita de Scryfall.
pub trait CardApi: Send + Sync {
    fn collection(&self, ids: &[Identifier]) -> impl Future<Output = AppResult<Collection>> + Send;
    fn card(&self, id: &str) -> impl Future<Output = AppResult<Option<ScryCard>>> + Send;
    /// `GET /cards/{set}/{número}/{idioma}`.
    fn card_lang(
        &self,
        set: &str,
        number: &str,
        lang: &str,
    ) -> impl Future<Output = AppResult<Option<ScryCard>>> + Send;
    /// Búsqueda con la sintaxis de Scryfall; `prints` = todas las impresiones
    /// (`unique=prints&include_multilingual=true`). Sigue las páginas hasta un tope.
    fn search(
        &self,
        q: &str,
        prints: bool,
        limit: usize,
    ) -> impl Future<Output = AppResult<Vec<ScryCard>>> + Send;
    fn download(&self, url: &str) -> impl Future<Output = AppResult<Vec<u8>>> + Send;
}

pub struct Scryfall {
    http: Client,
    limiter: RateLimiter,
    downloads: Arc<Semaphore>,
    searches: SearchCache,
}

impl Scryfall {
    pub fn new() -> AppResult<Scryfall> {
        let http = crate::tls::reqwest(Client::builder())
            .user_agent(crate::tls::USER_AGENT)
            .timeout(Duration::from_secs(30))
            // Holgado: en Windows el TLS también pide la revocación del
            // certificado (hasta 10 s si la red la frena) dentro de este plazo.
            .connect_timeout(Duration::from_secs(20))
            .build()
            .map_err(network_error)?;
        Ok(Scryfall {
            http,
            limiter: RateLimiter::new(Duration::from_millis(100)),
            downloads: Arc::new(Semaphore::new(CONCURRENT_DOWNLOADS)),
            searches: SearchCache::new(SEARCH_TTL, search_cache::cards_for_memory()),
        })
    }

    /// Hace una petición con ritmo y reintentos. `None` si es 404.
    async fn send(
        &self,
        build_request: impl Fn() -> reqwest::RequestBuilder,
        rate_limited: bool,
    ) -> AppResult<Option<reqwest::Response>> {
        let mut delay = Duration::from_millis(500);
        for attempt in 0..=MAX_RETRIES {
            if rate_limited {
                self.limiter.wait_turn().await;
            }
            let request = build_request()
                .header(reqwest::header::ACCEPT, "application/json;q=0.9,*/*;q=0.8")
                .build()
                .map_err(network_error)?;
            let (method, url) = (request.method().clone(), request.url().clone());
            let r = self.http.execute(request).await.map_err(network_error)?;
            let app_state = r.status();
            tracing::info!(%method, host = url.host_str().unwrap_or(""), ruta = url.path(), estado = app_state.as_u16(), "red");
            if app_state == StatusCode::NOT_FOUND {
                return Ok(None);
            }
            if app_state.is_success() {
                return Ok(Some(r));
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

    async fn json<T: DeserializeOwned>(
        &self,
        build_request: impl Fn() -> reqwest::RequestBuilder,
    ) -> AppResult<Option<T>> {
        match self.send(build_request, true).await? {
            None => Ok(None),
            Some(r) => Ok(Some(r.json::<T>().await.map_err(network_error)?)),
        }
    }

    /// Búsqueda en cualquier idioma pero una por carta (no todas sus
    /// impresiones): `include_multilingual=true` sin `unique=prints`. Sin el
    /// tope de `search`: sigue las páginas que haga falta hasta `limit`.
    pub async fn search_multilingual(&self, q: &str, limit: usize) -> AppResult<Vec<ScryCard>> {
        self.search_pages(q, &[("include_multilingual", "true")], limit)
            .await
    }

    /// `/cards/search` con estos parámetros, siguiendo las páginas hasta
    /// `limit`. Si se hizo la misma hace poco, lo de entonces.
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

    /// Una página de `/cards/search`, para quien va pidiendo más según se baja
    /// (la pantalla ya guarda las que tiene: no pasa por `busquedas`). Sin
    /// resultados, una página vacía.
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

    /// Las aclaraciones de reglas de una carta. Sin ninguna, la lista vacía.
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

    /// Todos los nombres de carta (`/catalog/card-names`).
    pub async fn card_names(&self) -> AppResult<Vec<String>> {
        let url = format!("{API}/catalog/card-names");
        let c: Option<Catalog> = self.json(|| self.http.get(&url)).await?;
        Ok(c.map(|c| c.data).unwrap_or_default())
    }

    /// Los símbolos de maná y de texto (`/symbology`): código y SVG.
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

/// Un símbolo de `/symbology`.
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
        // El id puede venir de un deck recibido: que no se convierta en otra ruta.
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
        self.search_pages(q, extra, limit.min(SEARCH_CAP)).await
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
}

/// Codifica un trozo de ruta (sets y números pueden llevar `★` o `-`).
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
    fn path_is_encoded() {
        assert_eq!(urlencode("2063★"), "2063%E2%98%85");
        assert_eq!(urlencode("DOM-168"), "DOM-168");
    }

    /// Prueba en vivo contra Scryfall: `cargo test -- --ignored scryfall_en_vivo`.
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
    }
}
