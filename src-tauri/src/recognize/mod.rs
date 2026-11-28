//! **Identifying a real card from a photo** (one from the gallery, one dropped on desktop or, on
//! Android, the live scanner).
//!
//! 1. `proxy_core::photo::detect` looks for the card in the photo and `rectify` leaves it flat and
//!    upright (without a card in sight, the whole photo).
//! 2. The usual OCR (`commands::identify::read_image`) reads title and footer, and `propose` looks
//!    for the card as with a custom one. If nothing comes out, the card was upside down: it is
//!    rotated and read again.
//! 3. The printing (`printing`): that of the footer (set and number) if it can be read; otherwise,
//!    that with the most similar art among those of that name.

pub mod live;
pub mod printing;

use base64::Engine;
use image::RgbaImage;
use proxy_core::photo::{self, Point};
use serde::Serialize;
use ts_rs::TS;

use crate::commands::cards::CardSummary;
use crate::commands::identify::{propose, read_image, CardIdentify, Confidence};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;

/// Width of the thumbnail of the rectified card the frontend sees.
const THUMBNAIL_WIDTH: u32 = 300;

/// How the printing was found out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MatchedBy {
    /// The footer: set and number read.
    #[serde(rename = "pie")]
    Footer,
    /// The most similar art among the printings of the name.
    #[serde(rename = "imagen")]
    Artwork,
    /// Only the name (no network to compare, or no images).
    #[serde(rename = "nombre")]
    Name,
    /// No card was recognized.
    #[serde(rename = "nada")]
    Nothing,
}

/// A candidate printing and how far its art is from the photo (0 = identical; 1 = nothing alike;
/// `null` if it was not compared).
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScoredPrinting {
    #[serde(rename = "carta")]
    pub card: CardSummary,
    #[serde(rename = "distancia")]
    pub distance: Option<f32>,
}

/// What has been taken out of a photo.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecognizedCard {
    /// Where the card was in the photo, in fractions of its width and height (`null`: it was not
    /// seen and the whole photo was used).
    #[serde(rename = "esquinas")]
    pub corners: Option<[Point; 4]>,
    /// The rectified card, small (`data:image/jpeg;base64,…`).
    #[serde(rename = "miniatura")]
    pub thumbnail: String,
    /// What was read: the footer names and then the title.
    #[serde(rename = "lectura")]
    pub read_lines: Vec<String>,
    /// Proposed cards (names), the most likely first.
    #[serde(rename = "candidatas")]
    pub candidates: Vec<CardSummary>,
    /// The proposed printing (Scryfall id).
    #[serde(rename = "mejor")]
    pub best: Option<String>,
    #[serde(rename = "confianza")]
    pub confidence: Confidence,
    /// The printings of the proposed name, the most likely first.
    #[serde(rename = "impresiones")]
    pub printings: Vec<ScoredPrinting>,
    #[serde(rename = "por")]
    pub matched_by: MatchedBy,
}

/// The whole photo stretched to card shape (none was seen; it may already be a scan).
fn whole_photo(img: &RgbaImage) -> RgbaImage {
    image::imageops::resize(
        img,
        photo::WIDTH,
        photo::HEIGHT,
        image::imageops::FilterType::Triangle,
    )
}

/// Finds and rectifies the card. Heavy: it runs on a separate thread.
pub(crate) fn prepare(img: &RgbaImage) -> (Option<[Point; 4]>, RgbaImage) {
    let corners = photo::detect(img);
    let card = corners
        .as_ref()
        .and_then(|e| photo::rectify(img, e))
        .unwrap_or_else(|| whole_photo(img));
    let (w, h) = (img.width().max(1) as f32, img.height().max(1) as f32);
    let fractions = corners.map(|e| {
        e.map(|p| Point {
            x: p.x / w,
            y: p.y / h,
        })
    });
    (fractions, card)
}

fn thumbnail(card: &RgbaImage) -> String {
    let height = THUMBNAIL_WIDTH * card.height() / card.width().max(1);
    let p = image::imageops::resize(
        card,
        THUMBNAIL_WIDTH,
        height.max(1),
        image::imageops::FilterType::Triangle,
    );
    match proxy_core::imaging::encode::jpeg(&p, 80) {
        Ok(b) => format!(
            "data:image/jpeg;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(b)
        ),
        Err(_) => String::new(),
    }
}

fn internal_error(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::Internal).with("detalle", e.to_string())
}

/// Did this reading give anything?
fn found_something(r: &CardIdentify) -> bool {
    r.confidence != Confidence::None || r.footer.is_some()
}

/// Reads the card and proposes; if nothing comes out, reads it upside down.
async fn read_and_propose(
    state: &AppState,
    card: RgbaImage,
) -> AppResult<(RgbaImage, CardIdentify)> {
    let reading = read_image(state, card.clone()).await?;
    let r = propose(state, reading, &[], false).await?;
    if found_something(&r) {
        return Ok((card, r));
    }
    let rotated_card = photo::rotate180(&card);
    let reading = read_image(state, rotated_card.clone()).await?;
    let r2 = propose(state, reading, &[], false).await?;
    Ok(
        if found_something(&r2) || r2.candidates.len() > r.candidates.len() {
            (rotated_card, r2)
        } else {
            (card, r)
        },
    )
}

/// Identifies the card of a photo.
pub async fn recognize(state: &AppState, img: RgbaImage) -> AppResult<RecognizedCard> {
    let start = std::time::Instant::now();
    let (corners, card) = tauri::async_runtime::spawn_blocking(move || prepare(&img))
        .await
        .map_err(internal_error)?;
    tracing::info!(
        card_found = corners.is_some(),
        detect_ms = start.elapsed().as_millis() as u64,
        "recognize: photo"
    );
    recognize_rectified(state, corners, card).await
}

/// Identifies an already found and rectified card (`corners`, in fractions of the photo, only to
/// show them).
pub async fn recognize_rectified(
    state: &AppState,
    corners: Option<[Point; 4]>,
    card: RgbaImage,
) -> AppResult<RecognizedCard> {
    let start = std::time::Instant::now();
    let (card, ident) = read_and_propose(state, card).await?;
    let read_done = start.elapsed();
    let (best, printings, matched_by) = printing::choose(state, &card, &ident).await;
    tracing::info!(
        leer_ms = read_done.as_millis() as u64,
        printing_ms = (start.elapsed() - read_done).as_millis() as u64,
        matched_by_value = ?matched_by,
        "reconocer"
    );
    let confidence = match matched_by {
        // The footer gives the exact card (and it matches the name read).
        MatchedBy::Footer => Confidence::Exact,
        _ => ident.confidence,
    };
    Ok(RecognizedCard {
        corners,
        thumbnail: thumbnail(&card),
        read_lines: ident.lines,
        candidates: ident.candidates,
        best,
        confidence,
        printings,
        matched_by,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_card_the_whole_photo_is_used() {
        let img = RgbaImage::from_pixel(400, 300, image::Rgba([90, 90, 90, 255]));
        let (corners, card) = prepare(&img);
        assert!(corners.is_none());
        assert_eq!((card.width(), card.height()), (photo::WIDTH, photo::HEIGHT));
    }

    #[test]
    fn corners_are_photo_fractions() {
        // A light 63 × 88 card on a dark background.
        let img = RgbaImage::from_fn(1000, 1000, |x, y| {
            if (300..615).contains(&x) && (280..720).contains(&y) {
                image::Rgba([230, 225, 210, 255])
            } else {
                image::Rgba([30, 30, 35, 255])
            }
        });
        let (corners, _) = prepare(&img);
        let e = corners.expect("card");
        assert!(e
            .iter()
            .all(|p| (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y)));
        assert!(
            (e[0].x - 0.30).abs() < 0.02 && (e[0].y - 0.28).abs() < 0.02,
            "{e:?}"
        );
    }

    /// Step 0 of the plan: how long OCR takes to read a rectified card, to decide whether it is
    /// enough for the live scanner. By hand and on the phone: `PB_DATOS=<folder with modelos/>
    /// PB_FOTO=<photo> cargo test --lib benchmark_ocr -- --ignored --nocapture` (on Android, the
    /// test binary compiled with `--target aarch64-linux-android --no-run` and `adb push`).
    #[test]
    #[ignore]
    fn benchmark_ocr() {
        let data = std::path::PathBuf::from(std::env::var("PB_DATOS").expect("PB_DATOS"));
        let photo = std::fs::read(std::env::var("PB_FOTO").expect("PB_FOTO")).expect("photo");
        let img = proxy_core::imaging::decode::decode(&photo).expect("decode");
        let t = std::time::Instant::now();
        let (corners, card) = prepare(&img);
        println!(
            "detect and rectify: {:?} (card: {})",
            t.elapsed(),
            corners.is_some()
        );
        let height = card.height();
        let strip = |y0: f32, y1: f32| {
            let (a, b) = ((y0 * height as f32) as u32, (y1 * height as f32) as u32);
            image::imageops::crop_imm(&card, 0, a, card.width(), b - a).to_image()
        };
        let mut timings: Vec<(&str, Vec<std::time::Duration>)> = vec![
            ("carta entera", vec![]),
            ("título", vec![]),
            ("pie", vec![]),
        ];
        for _ in 0..20 {
            for (name, v) in &mut timings {
                let img = match *name {
                    "título" => strip(0.0, crate::ocr::TITLE_BAND),
                    "pie" => strip(0.88, 1.0),
                    _ => card.clone(),
                };
                let t = std::time::Instant::now();
                let l = crate::ocr::read_card(&data, &img).expect("ocr");
                v.push(t.elapsed());
                if v.len() == 1 {
                    println!(
                        "{name}: {:?}",
                        l.lines.iter().map(|x| &x.text).collect::<Vec<_>>()
                    );
                }
            }
        }
        for (name, mut v) in timings {
            v.sort();
            println!("{name}: median {:?}", v[v.len() / 2]);
        }
    }

    /// The whole chain against the real Scryfall (network), in a temporary folder:
    /// `PB_MODELOS=<modelos/ folder of the OCR> PB_FOTO=<photo> cargo test --lib
    /// recognizes_a_real_photo -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn recognizes_a_real_photo() {
        let models = std::path::PathBuf::from(std::env::var("PB_MODELOS").expect("PB_MODELOS"));
        let photo = std::fs::read(std::env::var("PB_FOTO").expect("PB_FOTO")).expect("photo");
        let dir = tempfile::tempdir().expect("tmp");
        let data = dir.path().join("data");
        std::fs::create_dir_all(data.join("modelos")).expect("models");
        for f in std::fs::read_dir(&models).expect("models") {
            let f = f.expect("file").path();
            if let Some(n) = f.file_name() {
                std::fs::copy(&f, data.join("modelos").join(n)).expect("copy");
            }
        }
        let state = AppState::open(crate::state::Paths {
            data,
            cache: dir.path().join("cache"),
        })
        .expect("state");
        let img = proxy_core::imaging::decode::decode(&photo).expect("decode");
        let t = std::time::Instant::now();
        let r = tauri::async_runtime::block_on(recognize(&state, img)).expect("recognize");
        println!("{:?} en {:?}", r.matched_by, t.elapsed());
        println!("read: {:?}", r.read_lines);
        println!("confidence: {:?}, best: {:?}", r.confidence, r.best);
        for i in r.printings.iter().take(60) {
            println!(
                "  {} · {} {} {} → {:?}",
                i.card.name, i.card.set, i.card.collector_number, i.card.lang, i.distance
            );
        }
        assert!(r.best.is_some());
    }

    #[test]
    fn thumbnail_is_a_jpeg_data_url() {
        let m = thumbnail(&RgbaImage::from_pixel(
            630,
            880,
            image::Rgba([1, 2, 3, 255]),
        ));
        assert!(m.starts_with("data:image/jpeg;base64,"));
    }
}
