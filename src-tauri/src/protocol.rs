//! **The `tapimg://` image protocol.** The preview requests here what it shows and Rust processes it
//! at that moment (and saves it in the cache). Since the frontend unmounts the images of the pages
//! that are not visible, only what is visible gets processed.
//!
//! Routes (and no others):
//! - `/r/<sha256>/<params base64url>/<width>` → processed thumbnail of a blob.
//! - `/t/<sha256 of URL>` → thumbnail of a Scryfall search result.
//! - `/d/<fingerprint>/<width>` → preview of a registered design (`design_register`).
//! - `/c/<fingerprint>/<width>` → that card without the art (`design_overlay`), for moving the art
//!   underneath while dragging.
//! - `/b/<sha256>/<side>` → a reduced piece of art from the store.
//! - `/m/<sha256>/<width>` and `/m/s/<Scryfall id>/<face>/<width>` → an image of the game table
//!   (`table/images.rs`).

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::Manager;

use crate::render::PreviewParams;
use crate::scryfall::client::CardApi;
use crate::state::AppState;
use crate::store::blobs::is_fingerprint;

pub const SCHEME: &str = "tapimg";
/// Accepted thumbnail widths (that of the trim, without bleed).
pub const WIDTHS: [u32; 6] = [146, 244, 488, 672, 745, 1000];
const MAX_PARAMS: usize = 2048;
/// Widths of the table images: the usual ones and that of the playmat.
pub const TABLE_WIDTHS: [u32; 7] = [146, 244, 488, 672, 745, 1000, 1920];

#[derive(Debug, PartialEq)]
pub enum Route {
    Render {
        blob: String,
        params: PreviewParams,
        width: u32,
    },
    Thumbnail {
        fingerprint: String,
    },
    Design {
        fingerprint: String,
        width: u32,
    },
    Layer {
        fingerprint: String,
        width: u32,
    },
    Art {
        blob: String,
        side: u32,
    },
    /// An extra image of a downloadable pack (`/x/<pack>/<n>`).
    Extra {
        pack: String,
        index: usize,
    },
    /// A font of an installed tweakcn theme (`/f/<fingerprint>.woff2`).
    Font {
        fingerprint: String,
    },
    /// An image of the game table.
    Table {
        image: crate::table::images::TableImage,
        width: u32,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum RouteError {
    Malformed,
    NotFound,
}

pub fn parse_route(path: &str) -> Result<Route, RouteError> {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    match parts.as_slice() {
        ["r", blob, params, width] => {
            if !is_fingerprint(blob) || params.len() > MAX_PARAMS {
                return Err(RouteError::Malformed);
            }
            let width: u32 = width.parse().map_err(|_| RouteError::Malformed)?;
            if !WIDTHS.contains(&width) {
                return Err(RouteError::Malformed);
            }
            let json = URL_SAFE_NO_PAD
                .decode(params)
                .map_err(|_| RouteError::Malformed)?;
            let params: PreviewParams =
                serde_json::from_slice(&json).map_err(|_| RouteError::Malformed)?;
            Ok(Route::Render {
                blob: (*blob).to_string(),
                params,
                width,
            })
        }
        ["t", fingerprint] if is_fingerprint(fingerprint) => Ok(Route::Thumbnail {
            fingerprint: (*fingerprint).to_string(),
        }),
        ["d", fingerprint, width] if is_fingerprint(fingerprint) => {
            let width: u32 = width.parse().map_err(|_| RouteError::Malformed)?;
            if !WIDTHS.contains(&width) {
                return Err(RouteError::Malformed);
            }
            Ok(Route::Design {
                fingerprint: (*fingerprint).to_string(),
                width,
            })
        }
        ["c", fingerprint, width] if is_fingerprint(fingerprint) => {
            let width: u32 = width.parse().map_err(|_| RouteError::Malformed)?;
            if !WIDTHS.contains(&width) {
                return Err(RouteError::Malformed);
            }
            Ok(Route::Layer {
                fingerprint: (*fingerprint).to_string(),
                width,
            })
        }
        ["b", blob, side] if is_fingerprint(blob) => {
            let side: u32 = side.parse().map_err(|_| RouteError::Malformed)?;
            if !crate::design::preview::ART_SIDES.contains(&side) {
                return Err(RouteError::Malformed);
            }
            Ok(Route::Art {
                blob: (*blob).to_string(),
                side,
            })
        }
        ["x", pack, n]
            if !pack.is_empty()
                && pack.len() <= 40
                && pack
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') =>
        {
            Ok(Route::Extra {
                pack: (*pack).to_string(),
                index: n.parse().map_err(|_| RouteError::Malformed)?,
            })
        }
        ["m", "s", id, face, width] if crate::table::images::is_scryfall_id(id) => {
            let width: u32 = width.parse().map_err(|_| RouteError::Malformed)?;
            let face: u8 = face.parse().map_err(|_| RouteError::Malformed)?;
            if !TABLE_WIDTHS.contains(&width) || face > 1 {
                return Err(RouteError::Malformed);
            }
            Ok(Route::Table {
                image: crate::table::images::TableImage::Scryfall((*id).to_string(), face),
                width,
            })
        }
        ["m", sha, width] if is_fingerprint(sha) => {
            let width: u32 = width.parse().map_err(|_| RouteError::Malformed)?;
            if !TABLE_WIDTHS.contains(&width) {
                return Err(RouteError::Malformed);
            }
            Ok(Route::Table {
                image: crate::table::images::TableImage::Custom((*sha).to_string()),
                width,
            })
        }
        ["f", file] => match file.strip_suffix(".woff2") {
            Some(h) if is_fingerprint(h) => Ok(Route::Font {
                fingerprint: h.to_string(),
            }),
            _ => Err(RouteError::Malformed),
        },
        _ => Err(RouteError::NotFound),
    }
}

fn response(st: StatusCode, kind: &str, body: Vec<u8>) -> Response<Vec<u8>> {
    let mut r = Response::builder()
        .status(st)
        .header(header::CONTENT_TYPE, kind)
        .header("X-Content-Type-Options", "nosniff")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
    if st == StatusCode::OK {
        // The URL carries everything that changes the image: it can stay cached forever.
        r = r.header(header::CACHE_CONTROL, "max-age=31536000, immutable");
    }
    r.body(body).unwrap_or_else(|_| Response::new(Vec::new()))
}

fn empty_response(st: StatusCode) -> Response<Vec<u8>> {
    response(st, "text/plain", Vec::new())
}

async fn handle<R: tauri::Runtime>(app: tauri::AppHandle<R>, path: String) -> Response<Vec<u8>> {
    let st = app.state::<AppState>();
    match parse_route(&path) {
        Err(RouteError::Malformed) => empty_response(StatusCode::BAD_REQUEST),
        Err(RouteError::NotFound) => empty_response(StatusCode::NOT_FOUND),
        Ok(Route::Render {
            blob,
            params,
            width,
        }) => {
            let _permit = st.renders.acquire().await;
            let app2 = app.clone();
            let r = tauri::async_runtime::spawn_blocking(move || {
                app2.state::<AppState>().thumbnail(&blob, &params, width)
            })
            .await;
            match r {
                Ok(Ok(bytes)) => response(StatusCode::OK, "image/jpeg", bytes),
                Ok(Err(e)) if e.code == crate::error::ErrorCode::NotFound => {
                    empty_response(StatusCode::NOT_FOUND)
                }
                _ => empty_response(StatusCode::INTERNAL_SERVER_ERROR),
            }
        }
        Ok(Route::Design { fingerprint, width }) => {
            let _permit = st.renders.acquire().await;
            let app2 = app.clone();
            let r = tauri::async_runtime::spawn_blocking(move || {
                crate::design::preview::image(&app2.state::<AppState>(), &fingerprint, width)
            })
            .await;
            match r {
                Ok(Ok(bytes)) => response(StatusCode::OK, "image/png", bytes),
                Ok(Err(e)) if e.code == crate::error::ErrorCode::NotFound => {
                    empty_response(StatusCode::NOT_FOUND)
                }
                _ => empty_response(StatusCode::INTERNAL_SERVER_ERROR),
            }
        }
        Ok(Route::Layer { fingerprint, width }) => {
            let _permit = st.renders.acquire().await;
            let app2 = app.clone();
            let r = tauri::async_runtime::spawn_blocking(move || {
                crate::design::preview::layer_image(&app2.state::<AppState>(), &fingerprint, width)
            })
            .await;
            match r {
                Ok(Ok(bytes)) => response(StatusCode::OK, "image/png", bytes),
                Ok(Err(e)) if e.code == crate::error::ErrorCode::NotFound => {
                    empty_response(StatusCode::NOT_FOUND)
                }
                _ => empty_response(StatusCode::INTERNAL_SERVER_ERROR),
            }
        }
        Ok(Route::Extra { pack, index }) => {
            match crate::design::downloadable_packs::extra_by_index(&st, &pack, index) {
                Ok(b) => response(StatusCode::OK, "image/png", b),
                Err(_) => empty_response(StatusCode::NOT_FOUND),
            }
        }
        Ok(Route::Table { image, width }) => {
            let serve = |image: crate::table::images::TableImage| {
                let app2 = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    crate::table::images::serve(&app2.state::<AppState>(), &image, width)
                })
            };
            let mut r = serve(image.clone()).await;
            // Online, another player's one is fetched now (what is visible first).
            if matches!(&r, Ok(Err(e)) if e.code == crate::error::ErrorCode::NotFound)
                && crate::net::images::ensure(&app, &image).await.is_ok()
            {
                r = serve(image).await;
            }
            match r {
                Ok(Ok(bytes)) => response(StatusCode::OK, "image/jpeg", bytes),
                Ok(Err(e)) if e.code == crate::error::ErrorCode::NotFound => {
                    empty_response(StatusCode::NOT_FOUND)
                }
                _ => empty_response(StatusCode::INTERNAL_SERVER_ERROR),
            }
        }
        Ok(Route::Font { fingerprint }) => {
            match crate::themes::font(&st.paths.data, &fingerprint) {
                Ok(b) => response(StatusCode::OK, "font/woff2", b),
                Err(_) => empty_response(StatusCode::NOT_FOUND),
            }
        }
        Ok(Route::Art { blob, side }) => {
            let _permit = st.renders.acquire().await;
            let app2 = app.clone();
            let r = tauri::async_runtime::spawn_blocking(move || {
                crate::design::preview::reduced_art(&app2.state::<AppState>(), &blob, side)
            })
            .await;
            match r {
                Ok(Ok((bytes, kind))) => response(StatusCode::OK, kind, bytes),
                Ok(Err(e)) if e.code == crate::error::ErrorCode::NotFound => {
                    empty_response(StatusCode::NOT_FOUND)
                }
                _ => empty_response(StatusCode::INTERNAL_SERVER_ERROR),
            }
        }
        Ok(Route::Thumbnail { fingerprint }) => {
            let path = st
                .renders_dir()
                .join("t")
                .join(format!("{fingerprint}.jpg"));
            if let Ok(b) = std::fs::read(&path) {
                let kind = if b.starts_with(&[0x89, b'P', b'N', b'G']) {
                    "image/png"
                } else {
                    "image/jpeg"
                };
                return response(StatusCode::OK, kind, b);
            }
            let url = st
                .thumbnails
                .lock()
                .ok()
                .and_then(|m| m.get(&fingerprint).cloned());
            let Some(url) = url else {
                return empty_response(StatusCode::NOT_FOUND);
            };
            // The Scryfall ones, through its client; those from other sources, only through the
            // closed-list one, and re-encoded.
            let fetched = if url.starts_with("https://cards.scryfall.io/") {
                st.scryfall.download(&url).await
            } else {
                match st.external.download(&url, crate::sources::MAX_IMAGE).await {
                    Ok(b) => crate::sources::sanitize_image(&b),
                    Err(e) => Err(e),
                }
            };
            match fetched {
                Ok(b) => {
                    let _ = crate::store::blobs::write_atomic(&path, &b);
                    let kind = if b.starts_with(&[0x89, b'P', b'N', b'G']) {
                        "image/png"
                    } else {
                        "image/jpeg"
                    };
                    response(StatusCode::OK, kind, b)
                }
                Err(_) => empty_response(StatusCode::BAD_GATEWAY),
            }
        }
    }
}

/// What is registered in the `Builder`.
pub fn handler<R: tauri::Runtime>(
    ctx: tauri::UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    let app = ctx.app_handle().clone();
    let path = request.uri().path().to_string();
    tauri::async_runtime::spawn(async move {
        responder.respond(handle(app, path).await);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use tapete_core::model::{BleedMode, CardEdits, CardSize, EdgeDarkening};

    fn params_b64() -> String {
        let p = PreviewParams {
            edits: CardEdits::default(),
            edge: EdgeDarkening::default(),
            back: false,
            bleed_mm: 1.0,
            bleed_mode: BleedMode::Clamp,
            fill_corners: false,
            card: CardSize::MTG,
            seal: None,
            seal_style: None,
        };
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&p).unwrap())
    }

    #[test]
    fn good_route_parses() {
        let h = "a".repeat(64);
        let r = parse_route(&format!("/r/{h}/{}/488", params_b64())).unwrap();
        assert!(matches!(r, Route::Render { width: 488, .. }));
        assert!(matches!(
            parse_route(&format!("/t/{h}")),
            Ok(Route::Thumbnail { .. })
        ));
        assert_eq!(
            parse_route(&format!("/d/{h}/745")),
            Ok(Route::Design {
                fingerprint: h.clone(),
                width: 745
            })
        );
        assert_eq!(
            parse_route(&format!("/c/{h}/488")),
            Ok(Route::Layer {
                fingerprint: h.clone(),
                width: 488
            })
        );
        assert_eq!(
            parse_route(&format!("/b/{h}/2000")),
            Ok(Route::Art {
                blob: h.clone(),
                side: 2000
            })
        );
        assert_eq!(
            parse_route(&format!("/b/{h}/1234")),
            Err(RouteError::Malformed)
        );
        assert_eq!(
            parse_route(&format!("/c/{h}/7")),
            Err(RouteError::Malformed)
        );
    }

    #[test]
    fn extra_route_parses() {
        assert_eq!(
            parse_route("/x/balatro/12"),
            Ok(Route::Extra {
                pack: "balatro".into(),
                index: 12
            })
        );
    }

    #[test]
    fn table_routes_parse() {
        let h = "a".repeat(64);
        let id = "0000579f-7b35-4ed3-b44c-db2a538066fe";
        assert!(matches!(
            parse_route(&format!("/m/{h}/488")),
            Ok(Route::Table { width: 488, .. })
        ));
        assert!(matches!(
            parse_route(&format!("/m/{h}/1920")),
            Ok(Route::Table { width: 1920, .. })
        ));
        assert!(matches!(
            parse_route(&format!("/m/s/{id}/1/244")),
            Ok(Route::Table { width: 244, .. })
        ));
        for bad_route in [
            format!("/m/{h}/500"),
            format!("/m/{h}"),
            format!("/m/s/{id}/2/244"),
            "/m/s/../0/244".to_string(),
            format!("/m/s/{}/0/244", "z".repeat(36)),
            "/m/../../x/488".to_string(),
        ] {
            assert!(parse_route(&bad_route).is_err(), "{bad_route}");
        }
    }

    #[test]
    fn font_route_parses() {
        let h = "a".repeat(64);
        assert_eq!(
            parse_route(&format!("/f/{h}.woff2")),
            Ok(Route::Font {
                fingerprint: h.clone()
            })
        );
    }

    #[test]
    fn odd_routes_are_rejected() {
        let h = "a".repeat(64);
        let p = params_b64();
        for bad_route in [
            format!("/r/{h}/{p}/500"),
            format!("/r/{}/{p}/488", "a".repeat(63)),
            format!("/r/{}/{p}/488", "A".repeat(64)),
            format!("/r/{h}/no-es-base64!/488"),
            format!("/r/{h}/{p}/488/x"),
            format!("/r/../{p}/488"),
            format!("/t/{}", "g".repeat(64)),
            "/t/..".to_string(),
            format!("/d/{h}/500"),
            format!("/d/{}/745", "z".repeat(64)),
            format!("/d/{h}"),
            "/home/estigio/secreto.png".to_string(),
            "/r/%2e%2e".to_string(),
            "/x/../0".to_string(),
            "/x/balatro/-1".to_string(),
            "/x/balatro/uno".to_string(),
            "/x/bala%2Ftro/1".to_string(),
            format!("/f/{h}"),
            format!("/f/{h}.ttf"),
            "/f/../fuentes.woff2".to_string(),
        ] {
            assert!(parse_route(&bad_route).is_err(), "{bad_route}");
        }
        assert_eq!(
            parse_route(&format!("/r/{h}/{}/488", "A".repeat(3000))),
            Err(RouteError::Malformed)
        );
    }
}
