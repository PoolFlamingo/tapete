//! **Fuentes de cartas aparte de Scryfall.** Hoy, la base de fichas de
//! Cockatrice (`cockatrice`): fichas que Scryfall no tiene («Kelp»).
//!
//! Todo lo que se baja de estas fuentes pasa por `Externo`, un cliente HTTP
//! con lista cerrada: solo https, solo unos sitios y rutas concretos (también
//! en cada redirección), con tope de tamaño leído por partes y sin guardar
//! nunca los bytes tal cual (las imágenes se decodifican y se vuelven a
//! codificar).

pub mod cockatrice;
pub mod mtgio;
pub mod mtgjson;

use std::time::Duration;

use proxy_core::imaging::{decode, encode};
use reqwest::redirect::Policy;
use reqwest::Url;

use proxy_core::model::{
    BackSpec, CardEdits, CardMeta, CardSource, CardSourceKind, DeckCard, ExternalRef, ImageOrigin,
};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;

/// Lo único que se puede bajar de fuera: sitio y principio de la ruta.
const ALLOWED: &[(&str, &str)] = &[
    // El catálogo de fichas de Cockatrice.
    ("raw.githubusercontent.com", "/Cockatrice/Magic-Token/"),
    // Las imágenes de las fichas que Scryfall no tiene (las que enlaza el
    // catálogo, 19/10/2026).
    (
        "raw.githubusercontent.com",
        "/SlightlyCircuitous/image-storage/",
    ),
    ("cdn.staticneo.com", "/w/mtg/"),
    ("i.imgur.com", "/"),
    // Nombres en otros idiomas (`mtgio`, `mtgjson`).
    ("api.magicthegathering.io", "/v1/cards"),
    // Los packs de marcos descargables (`diseno/descargables.rs`).
    (
        "raw.githubusercontent.com",
        "/PoolFlamingo/proxy-builder-packs/",
    ),
    ("mtgjson.com", "/api/v5/"),
    // Los temas de tweakcn y sus letras de Google Fonts (`temas.rs`).
    ("tweakcn.com", "/r/themes/"),
    ("fonts.googleapis.com", "/css"),
    ("fonts.gstatic.com", "/s/"),
    // Las imágenes de Scryfall de las cartas de los demás en la mesa en red
    // (`red/imagenes.rs`): sin pasar por la API ni por su limitador.
    ("cards.scryfall.io", "/"),
    // Los iconos de Iconify del selector (`iconos.rs`).
    ("api.iconify.design", "/"),
];

const BROWSER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36";

/// Tope de una imagen.
pub const MAX_IMAGE: usize = 15 * 1024 * 1024;
/// Lado máximo de una imagen antes de decodificarla (como el almacén de blobs).
const MAX_SIDE: usize = 12_000;
/// Desde cuánto se pasa a JPEG un PNG (los de fuera suelen ser fotos grandes).
const LARGE_PNG: usize = 2 * 1024 * 1024;
/// Medida a la que se dejan las imágenes grandes (la de las de Scryfall).
const WIDTH: u32 = 745;
const HEIGHT: u32 = 1040;

/// ¿Se puede pedir esta URL?
pub fn is_allowed(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.host_str().is_some_and(|h| {
            ALLOWED
                .iter()
                .any(|(host, path)| h == *host && url.path().starts_with(path))
        })
}

/// La URL de una fuente, completada (las hay sin esquema: «//i.imgur.com/…»)
/// y comprobada contra la lista.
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
        .with("motivo", "host")
        .with("url", url)
}

use crate::error::network_error;

/// El cliente HTTP para las fuentes de fuera.
pub struct ExternalFetcher {
    http: reqwest::Client,
}

impl ExternalFetcher {
    pub fn new() -> AppResult<ExternalFetcher> {
        let http = crate::tls::reqwest(reqwest::Client::builder())
            .user_agent(crate::tls::USER_AGENT)
            .timeout(Duration::from_secs(20))
            // Cada salto se vuelve a comprobar: una redirección no saca de la lista.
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

    /// Los bytes de una URL permitida, como mucho `tope` (leídos por partes:
    /// lo que pase del tope corta la descarga).
    pub async fn download(&self, url: &str, cap: usize) -> AppResult<Vec<u8>> {
        self.download_with(url, cap, None).await
    }

    /// Como `bajar`, presentándose como un navegador: Google Fonts solo da
    /// woff2 a los que conoce.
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
                    .with("estado", r.status().as_u16())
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

    /// Baja una URL permitida a un fichero, por partes (sin tenerla entera en
    /// memoria), como mucho `tope`. Devuelve su SHA-256 en hexadecimal.
    /// `progreso(bajados, total)` según llega.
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
        .with("motivo", "grande")
        .with("url", url)
}

/// Una imagen de fuera lista para el almacén: decodificada y vuelta a
/// codificar (nunca los bytes tal cual). JPEG al 95 % si venía en JPEG o si es
/// un PNG grande (reducido a 745 × 1040 como mucho); si no, PNG.
pub fn sanitize_image(bytes: &[u8]) -> AppResult<Vec<u8>> {
    let measures = imagesize::blob_size(bytes)
        .map_err(|_| AppError::new(ErrorCode::Image).with("motivo", "no_es_imagen"))?;
    if measures.width > MAX_SIDE || measures.height > MAX_SIDE {
        return Err(AppError::new(ErrorCode::Image).with("motivo", "demasiado_grande"));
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

/// Como `limpiar_imagen`, pero guardando la proporción (un tapete apaisado
/// no se deforma) y siempre en JPEG 85: se reduce, si hace falta, para caber
/// en `ancho_max` × `alto_max`.
pub fn sanitize_image_to(bytes: &[u8], max_width: u32, max_height: u32) -> AppResult<Vec<u8>> {
    let measures = imagesize::blob_size(bytes)
        .map_err(|_| AppError::new(ErrorCode::Image).with("motivo", "no_es_imagen"))?;
    if measures.width > MAX_SIDE || measures.height > MAX_SIDE {
        return Err(AppError::new(ErrorCode::Image).with("motivo", "demasiado_grande"));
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

/// Una ficha de Cockatrice para las rejillas de búsqueda (miniatura por el
/// protocolo, que la baja con `Externo`).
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

/// Los nombres en inglés de una carta escrita en otro idioma (código de
/// Scryfall), por las fuentes que no son Scryfall: el índice de MTGJSON si se
/// descargó (en Ajustes) y, si no, magicthegathering.io (en línea, lento).
/// Vacío si no se encuentra o no hay red.
pub async fn english_names(state: &AppState, name: &str, language: &str) -> Vec<String> {
    // Primero el índice de MTGJSON, si se descargó (local y rápido).
    if let Some(v) = mtgjson::english_names(&state.paths.cache, name, language) {
        return v;
    }
    mtgio::english_names(&state.external, name, language).await
}

/// Las fichas de Cockatrice para estos textos, como resultados de búsqueda:
/// las que se llaman así (`exactas`) o las que lo llevan en el nombre. Sin
/// catálogo (sin red la primera vez) no hay ninguna: no es un error.
pub async fn search_cockatrice(
    state: &AppState,
    texts: &[String],
    exact: bool,
) -> Vec<crate::commands::cards::CardSummary> {
    let catalog = match cockatrice::catalog(&state.external, &state.paths.cache).await {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!(codigo = ?e.code, "sin el catálogo de Cockatrice");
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

/// Lo que sabe de sí una carta vinculada a una ficha de Cockatrice (o
/// añadida desde allí).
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

/// Una ficha de Cockatrice como carta del deck: una propia con la imagen
/// bajada de allí y el vínculo a la ficha. Prueba sus imágenes por orden.
pub async fn cockatrice_card(state: &AppState, id: &str) -> AppResult<DeckCard> {
    let catalog = cockatrice::catalog(&state.external, &state.paths.cache).await?;
    let f = catalog
        .by_id(id)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("ficha", id))?
        .clone();
    let mut error = AppError::new(ErrorCode::NotFound)
        .with("motivo", "sin_imagen")
        .with("ficha", &f.name);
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
        let png = proxy_core::imaging::encode::png(&img).unwrap();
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
        ] {
            assert!(allowed_url(enabled).is_ok(), "{enabled}");
        }
        for no in [
            "http://i.imgur.com/zvrInRn.jpg",
            "https://raw.githubusercontent.com/otro/repo/x.png",
            "https://i.imgur.com.malo.com/x.png",
            "https://i.imgur.com:8443/x.png",
            "https://cdn.staticneo.com/otra/x.png",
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
