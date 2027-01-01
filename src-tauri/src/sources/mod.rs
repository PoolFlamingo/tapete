//! **Card sources other than Scryfall.** Today, the Cockatrice token database (`cockatrice`):
//! tokens Scryfall does not have ("Kelp").
//!
//! Everything downloaded from these sources goes through `ExternalFetcher`, an HTTP client with a
//! closed list: https only, only specific sites and paths (also on every redirect), with a size cap
//! read in parts and never saving the bytes as they are (images are decoded and re-encoded).

pub mod cockatrice;
pub mod mtgio;
pub mod mtgjson;

use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::Url;
use tapete_core::imaging::{decode, encode};

use tapete_core::model::{
    BackSpec, CardEdits, CardMeta, CardSource, CardSourceKind, DeckCard, ExternalRef, ImageOrigin,
};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;

/// The only thing that can be downloaded from outside: site and start of the path.
const ALLOWED: &[(&str, &str)] = &[
    // The Cockatrice token catalog.
    ("raw.githubusercontent.com", "/Cockatrice/Magic-Token/"),
    // The images of the tokens Scryfall does not have (those the catalog links to, 2026-10-19).
    (
        "raw.githubusercontent.com",
        "/SlightlyCircuitous/image-storage/",
    ),
    ("cdn.staticneo.com", "/w/mtg/"),
    ("i.imgur.com", "/"),
    // Names in other languages (`mtgio`, `mtgjson`).
    ("api.magicthegathering.io", "/v1/cards"),
    // The downloadable frame packs (`design/downloadable_packs.rs`).
    ("raw.githubusercontent.com", "/PoolFlamingo/tapete-packs/"),
    ("mtgjson.com", "/api/v5/"),
    // The tweakcn themes and their Google Fonts fonts (`themes.rs`).
    ("tweakcn.com", "/r/themes/"),
    ("fonts.googleapis.com", "/css"),
    ("fonts.gstatic.com", "/s/"),
    // The Scryfall images of other players' cards at the online table (`net/images.rs`): without
    // going through the API or its limiter.
    ("cards.scryfall.io", "/"),
    // Gatherer, the catalogue of Wizards: the sharp image of the cards Scryfall only has in low
    // resolution (`scryfall/image.rs`). The first one redirects to the second.
    ("gatherer.wizards.com", "/Handlers/Image.ashx"),
    ("gatherer-static.wizards.com", "/Cards/"),
    // The Iconify icons of the picker (`icons.rs`).
    ("api.iconify.design", "/"),
];

const BROWSER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36";

/// Cap of an image.
pub const MAX_IMAGE: usize = 15 * 1024 * 1024;
/// Maximum side of an image before decoding it (like the blob store).
const MAX_SIDE: usize = 12_000;
/// From what size a PNG is turned into JPEG (those from outside are usually large photos).
const LARGE_PNG: usize = 2 * 1024 * 1024;
/// Size large images are left at (that of the Scryfall ones).
const WIDTH: u32 = 745;
const HEIGHT: u32 = 1040;

/// Can this URL be requested?
pub fn is_allowed(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.host_str().is_some_and(|h| {
            ALLOWED
                .iter()
                .any(|(host, path)| h == *host && url.path().starts_with(path))
        })
}

/// The URL of a source, completed (some come without a scheme: "//i.imgur.com/…") and checked
/// against the list.
pub fn allowed_url(text: &str) -> AppResult<Url> {
    let text = text.trim();
    let full_url = if text.starts_with("//") {
        format!("https:{text}")
    } else {
        text.to_string()
    };
    let url = Url::parse(&full_url).map_err(|_| not_allowed(text))?;
    if !is_allowed(&url) {
        return Err(not_allowed(text));
    }
    Ok(url)
}

fn not_allowed(url: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput)
        .with("reason", "host")
        .with("url", url)
}

use crate::error::network_error;

/// The HTTP client for outside sources.
pub struct ExternalFetcher {
    http: reqwest::Client,
}

impl ExternalFetcher {
    pub fn new() -> AppResult<ExternalFetcher> {
        let http = crate::tls::reqwest(reqwest::Client::builder())
            .user_agent(crate::tls::USER_AGENT)
            .timeout(Duration::from_secs(20))
            // Every hop is checked again: a redirect does not lead out of the list.
            .redirect(Policy::custom(|attempt| {
                if attempt.previous().len() >= 3 {
                    attempt.error("demasiadas redirecciones")
                } else if is_allowed(attempt.url()) {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .build()
            .map_err(network_error)?;
        Ok(ExternalFetcher { http })
    }

    /// The bytes of an allowed URL, at most `cap` (read in parts: whatever goes past the cap cuts
    /// off the download).
    pub async fn download(&self, url: &str, cap: usize) -> AppResult<Vec<u8>> {
        self.download_with(url, cap, None).await
    }

    /// Like `download`, presenting itself as a browser: Google Fonts only gives woff2 to those it
    /// knows.
    pub async fn download_as_browser(&self, url: &str, cap: usize) -> AppResult<Vec<u8>> {
        self.download_with(url, cap, Some(BROWSER_AGENT)).await
    }

    async fn download_with(&self, url: &str, cap: usize, ua: Option<&str>) -> AppResult<Vec<u8>> {
        let url = allowed_url(url)?;
        let mut request = self.http.get(url.clone());
        if let Some(ua) = ua {
            request = request.header(reqwest::header::USER_AGENT, ua);
        }
        let mut r = request.send().await.map_err(network_error)?;
        if !is_allowed(r.url()) {
            return Err(not_allowed(r.url().as_str()));
        }
        if !r.status().is_success() {
            return Err(if r.status() == reqwest::StatusCode::NOT_FOUND {
                AppError::new(ErrorCode::NotFound)
                    .with("url", url.as_str())
                    .with("status", r.status().as_u16())
            } else {
                crate::error::http_status_error(r.status()).with("url", url.as_str())
            });
        }
        if r.content_length().is_some_and(|n| n as usize > cap) {
            return Err(too_large(url.as_str()));
        }
        let mut out = Vec::new();
        while let Some(chunk) = r.chunk().await.map_err(network_error)? {
            if out.len() + chunk.len() > cap {
                return Err(too_large(url.as_str()));
            }
            out.extend_from_slice(&chunk);
        }
        Ok(out)
    }

    /// Downloads an allowed URL to a file, in parts (without holding it whole in memory), at most
    /// `cap`. Returns its SHA-256 in hexadecimal. `on_progress(downloaded, total)` as it arrives.
    pub async fn download_to_file(
        &self,
        url: &str,
        path: &std::path::Path,
        cap: u64,
        mut progress: impl FnMut(u64, Option<u64>) + Send,
    ) -> AppResult<String> {
        use sha2::{Digest, Sha256};
        use std::io::Write;
        let url = allowed_url(url)?;
        let mut r = self
            .http
            .get(url.clone())
            .timeout(Duration::from_secs(600))
            .send()
            .await
            .map_err(network_error)?;
        if !is_allowed(r.url()) {
            return Err(not_allowed(r.url().as_str()));
        }
        if !r.status().is_success() {
            return Err(crate::error::http_status_error(r.status()).with("url", url.as_str()));
        }
        let total = r.content_length();
        if total.is_some_and(|n| n > cap) {
            return Err(too_large(url.as_str()));
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut h = Sha256::new();
        let mut downloaded = 0u64;
        while let Some(chunk) = r.chunk().await.map_err(network_error)? {
            downloaded += chunk.len() as u64;
            if downloaded > cap {
                drop(f);
                let _ = std::fs::remove_file(path);
                return Err(too_large(url.as_str()));
            }
            h.update(&chunk);
            f.write_all(&chunk)?;
            progress(downloaded, total);
        }
        f.flush()?;
        Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }
}

fn too_large(url: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput)
        .with("reason", "too_big")
        .with("url", url)
}

/// An outside image ready for the store: decoded and re-encoded (never the bytes as they are). JPEG
/// at 95 % if it came as JPEG or if it is a large PNG (reduced to 745 × 1040 at most); otherwise,
/// PNG.
pub fn sanitize_image(bytes: &[u8]) -> AppResult<Vec<u8>> {
    let measures = imagesize::blob_size(bytes)
        .map_err(|_| AppError::new(ErrorCode::Image).with("reason", "not_an_image"))?;
    if measures.width > MAX_SIDE || measures.height > MAX_SIDE {
        return Err(AppError::new(ErrorCode::Image).with("reason", "image_too_big"));
    }
    let img = decode::decode(bytes)?;
    let is_jpeg = bytes.starts_with(&[0xFF, 0xD8]);
    let is_large = bytes.len() > LARGE_PNG || img.height() > 1500;
    if is_jpeg || is_large {
        let img = if img.width() > WIDTH || img.height() > HEIGHT {
            image::imageops::resize(&img, WIDTH, HEIGHT, image::imageops::FilterType::Lanczos3)
        } else {
            img
        };
        Ok(encode::jpeg(&img, 95)?)
    } else {
        Ok(encode::png(&img)?)
    }
}

/// Like `sanitize_image`, but keeping the proportion (a landscape playmat is not deformed) and
/// always as JPEG 85: it is reduced, if needed, to fit in `max_width` × `max_height`.
pub fn sanitize_image_to(bytes: &[u8], max_width: u32, max_height: u32) -> AppResult<Vec<u8>> {
    let measures = imagesize::blob_size(bytes)
        .map_err(|_| AppError::new(ErrorCode::Image).with("reason", "not_an_image"))?;
    if measures.width > MAX_SIDE || measures.height > MAX_SIDE {
        return Err(AppError::new(ErrorCode::Image).with("reason", "image_too_big"));
    }
    let img = decode::decode(bytes)?;
    let (w, h) = (img.width().max(1), img.height().max(1));
    let scale = (f64::from(max_width) / f64::from(w))
        .min(f64::from(max_height) / f64::from(h))
        .min(1.0);
    let img = if scale < 1.0 {
        let nw = ((f64::from(w) * scale).round() as u32).max(1);
        let nh = ((f64::from(h) * scale).round() as u32).max(1);
        image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Lanczos3)
    } else {
        img
    };
    Ok(encode::jpeg(&img, 85)?)
}

/// A Cockatrice token for the search grids (thumbnail through the protocol, which downloads it with
/// `ExternalFetcher`).
pub fn cockatrice_summary(
    state: &AppState,
    f: &cockatrice::CockatriceToken,
) -> crate::commands::cards::CardSummary {
    let (set, url) = f
        .images
        .first()
        .cloned()
        .map_or((String::new(), None), |(s, u)| (s, Some(u)));
    crate::commands::cards::CardSummary {
        id: f.id.clone(),
        name: f.name.clone(),
        printed_name: None,
        lang: "en".into(),
        set: set.to_lowercase(),
        set_name: "Cockatrice".into(),
        collector_number: String::new(),
        thumb: url
            .and_then(|u| allowed_url(&u).ok())
            .map(|u| crate::commands::cards::register_thumbnail(state, u.as_str())),
        highres: false,
        image_status: None,
        is_dfc: false,
        type_line: Some(f.type_line()),
        source: Some(CardSourceKind::Cockatrice),
    }
}

/// The English names of a card written in another language (Scryfall code), through the sources
/// that are not Scryfall: the MTGJSON index if it was downloaded (in Settings) and, otherwise,
/// magicthegathering.io (online, slow). Empty if not found or there is no network.
pub async fn english_names(state: &AppState, name: &str, language: &str) -> Vec<String> {
    // First the MTGJSON index, if it was downloaded (local and fast).
    if let Some(v) = mtgjson::english_names(&state.paths.cache, name, language) {
        return v;
    }
    mtgio::english_names(&state.external, name, language).await
}

/// The Cockatrice tokens for these texts, as search results: those with exactly that name (`exact`)
/// or those that carry it in the name. Without a catalog (no network the first time) there are
/// none: it is not an error.
pub async fn search_cockatrice(
    state: &AppState,
    texts: &[String],
    exact: bool,
) -> Vec<crate::commands::cards::CardSummary> {
    let catalog = match cockatrice::catalog(&state.external, &state.paths.cache).await {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!(code = ?e.code, "without the Cockatrice catalog");
            return Vec::new();
        }
    };
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for t in texts {
        let found = if exact {
            catalog.exact_matches(t)
        } else {
            catalog.search(t)
        };
        for f in found {
            if seen.insert(f.id.clone()) {
                out.push(cockatrice_summary(state, f));
            }
        }
    }
    out
}

/// What a card linked to a Cockatrice token (or added from there) knows about itself.
pub fn cockatrice_meta(f: &cockatrice::CockatriceToken) -> CardMeta {
    CardMeta {
        name: f.name.clone(),
        set: f.images.first().map(|(s, _)| s.to_lowercase()),
        lang: Some("en".into()),
        layout: Some("token".into()),
        type_line: Some(f.type_line()),
        ..CardMeta::default()
    }
}

/// A Cockatrice token as a deck card: a custom one with the image downloaded from there and the
/// link to the token. Tries its images in order.
pub async fn cockatrice_card(state: &AppState, id: &str) -> AppResult<DeckCard> {
    let catalog = cockatrice::catalog(&state.external, &state.paths.cache).await?;
    let f = catalog
        .by_id(id)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("token", id))?
        .clone();
    let mut error = AppError::new(ErrorCode::NotFound)
        .with("reason", "no_image")
        .with("token", &f.name);
    for (_, url) in &f.images {
        let cleaned = match state.external.download(url, MAX_IMAGE).await {
            Ok(b) => sanitize_image(&b),
            Err(e) => Err(e),
        };
        match cleaned {
            Ok(bytes) => {
                let front = state
                    .blobs
                    .put_bytes(&state.db, &bytes, ImageOrigin::Upload)?;
                return Ok(DeckCard {
                    id: uuid::Uuid::new_v4().to_string(),
                    source: CardSource::Custom {
                        scryfall_id: None,
                        external: Some(ExternalRef {
                            source: CardSourceKind::Cockatrice,
                            id: f.id.clone(),
                        }),
                    },
                    front: Some(front),
                    back: BackSpec::DeckDefault,
                    edits: CardEdits::default(),
                    locked: false,
                    meta: cockatrice_meta(&f),
                    design: None,
                    mark: None,
                    own_data: None,
                });
            }
            Err(e) => error = e,
        }
    }
    Err(error)
}

#[cfg(test)]
mod tests {
    #[test]
    fn sanitizing_to_size_keeps_ratio() {
        let img = image::RgbaImage::from_pixel(2400, 1000, image::Rgba([10, 200, 30, 255]));
        let png = tapete_core::imaging::encode::png(&img).unwrap();
        let jpg = super::sanitize_image_to(&png, 2560, 1600).unwrap();
        assert!(jpg.starts_with(&[0xFF, 0xD8]));
        let m = imagesize::blob_size(&jpg).unwrap();
        assert_eq!((m.width, m.height), (2400, 1000));
        let jpg = super::sanitize_image_to(&png, 745, 1040).unwrap();
        let m = imagesize::blob_size(&jpg).unwrap();
        assert_eq!((m.width, m.height), (745, 310));
        assert!(super::sanitize_image_to(b"no soy una imagen", 745, 1040).is_err());
    }

    use super::*;

    #[test]
    fn only_listed_urls() {
        for enabled in [
            "https://raw.githubusercontent.com/SlightlyCircuitous/image-storage/refs/heads/main/Kelp.jpeg",
            "https://raw.githubusercontent.com/Cockatrice/Magic-Token/master/tokens.xml",
            "https://cdn.staticneo.com/w/mtg/a/b.jpg",
            "//i.imgur.com/zvrInRn.jpg",
            "https://gatherer.wizards.com/Handlers/Image.ashx?multiverseid=1&type=card",
            "https://gatherer-static.wizards.com/Cards/medium/AB12.webp",
        ] {
            assert!(allowed_url(enabled).is_ok(), "{enabled}");
        }
        for no in [
            "http://i.imgur.com/zvrInRn.jpg",
            "https://raw.githubusercontent.com/otro/repo/x.png",
            "https://i.imgur.com.malo.com/x.png",
            "https://i.imgur.com:8443/x.png",
            "https://cdn.staticneo.com/otra/x.png",
            "https://gatherer.wizards.com/assets/card_back.webp",
            "file:///etc/passwd",
            "nada",
        ] {
            let e = allowed_url(no).unwrap_err();
            assert_eq!(e.code, ErrorCode::InvalidInput, "{no}");
        }
    }

    #[test]
    fn images_are_reencoded() {
        let png = crate::store::blobs::tests::png(30, 42, 7);
        let clean = sanitize_image(&png).unwrap();
        assert!(clean.starts_with(&[0x89, b'P', b'N', b'G']));
        let jpg = encode::jpeg(&decode::decode(&png).unwrap(), 90).unwrap();
        let clean = sanitize_image(&jpg).unwrap();
        assert!(clean.starts_with(&[0xFF, 0xD8]));
        let e = sanitize_image(b"<html>no soy una imagen</html>").unwrap_err();
        assert_eq!(e.code, ErrorCode::Image);
    }
}
