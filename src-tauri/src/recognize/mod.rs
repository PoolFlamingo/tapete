//! **Identificar una carta real por una foto** (la de la galería, la que se
//! suelta en el escritorio o, en Android, el escáner en vivo).
//!
//! 1. `proxy_core::foto::detectar` busca la carta en la foto y
//!    `enderezar` la deja plana y derecha (sin carta a la vista, la foto
//!    entera).
//! 2. El OCR de siempre (`commands::identify::leer_imagen`) lee título y pie,
//!    y `proponer` busca la carta como con una propia. Si no sale nada, la
//!    carta estaba boca abajo: se gira y se lee otra vez.
//! 3. La impresión (`impresion`): la del pie (colección y número) si se lee;
//!    si no, la de ilustración más parecida entre las de ese nombre.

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

/// Ancho de la miniatura de la carta enderezada que ve la pantalla.
const THUMBNAIL_WIDTH: u32 = 300;

/// Cómo se supo la impresión.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MatchedBy {
    /// El pie: colección y número leídos.
    #[serde(rename = "pie")]
    Footer,
    /// La ilustración más parecida entre las impresiones del nombre.
    #[serde(rename = "imagen")]
    Artwork,
    /// Solo el nombre (sin red para comparar, o sin imágenes).
    #[serde(rename = "nombre")]
    Name,
    /// No se reconoció ninguna carta.
    #[serde(rename = "nada")]
    Nothing,
}

/// Una impresión candidata y lo que se aleja su ilustración de la foto
/// (0 = igual; 1 = nada que ver; `null` si no se comparó).
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScoredPrinting {
    #[serde(rename = "carta")]
    pub card: CardSummary,
    #[serde(rename = "distancia")]
    pub distance: Option<f32>,
}

/// Lo que se ha sacado de una foto.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecognizedCard {
    /// Dónde estaba la carta en la foto, en fracciones de su ancho y alto
    /// (`null`: no se vio y se usó la foto entera).
    #[serde(rename = "esquinas")]
    pub corners: Option<[Point; 4]>,
    /// La carta enderezada, en pequeño (`data:image/jpeg;base64,…`).
    #[serde(rename = "miniatura")]
    pub thumbnail: String,
    /// Lo leído: los nombres del pie y luego el título.
    #[serde(rename = "lectura")]
    pub read_lines: Vec<String>,
    /// Cartas (nombres) propuestas, la más probable primero.
    #[serde(rename = "candidatas")]
    pub candidates: Vec<CardSummary>,
    /// La impresión propuesta (id de Scryfall).
    #[serde(rename = "mejor")]
    pub best: Option<String>,
    #[serde(rename = "confianza")]
    pub confidence: Confidence,
    /// Las impresiones del nombre propuesto, la más probable primero.
    #[serde(rename = "impresiones")]
    pub printings: Vec<ScoredPrinting>,
    #[serde(rename = "por")]
    pub matched_by: MatchedBy,
}

/// La foto entera estirada a carta (no se vio ninguna; puede ser ya un escaneo).
fn whole_photo(img: &RgbaImage) -> RgbaImage {
    image::imageops::resize(
        img,
        photo::WIDTH,
        photo::HEIGHT,
        image::imageops::FilterType::Triangle,
    )
}

/// Encuentra y endereza la carta. Pesado: va en un hilo aparte.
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

/// ¿Ha dado algo esta lectura?
fn found_something(r: &CardIdentify) -> bool {
    r.confidence != Confidence::None || r.footer.is_some()
}

/// Lee la carta y propone; si no sale nada, la lee boca abajo.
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

/// Identifica la carta de una foto.
pub async fn recognize(state: &AppState, img: RgbaImage) -> AppResult<RecognizedCard> {
    let start = std::time::Instant::now();
    let (corners, card) = tauri::async_runtime::spawn_blocking(move || prepare(&img))
        .await
        .map_err(internal_error)?;
    tracing::info!(
        carta = corners.is_some(),
        detectar_ms = start.elapsed().as_millis() as u64,
        "reconocer: foto"
    );
    recognize_rectified(state, corners, card).await
}

/// Identifica una carta ya encontrada y enderezada (`esquinas`, en fracciones
/// de la foto, solo para enseñarlas).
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
        impresion_ms = (start.elapsed() - read_done).as_millis() as u64,
        por = ?matched_by,
        "reconocer"
    );
    let confidence = match matched_by {
        // El pie da la carta exacta (y coincide con el nombre leído).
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
        // Una carta clara de 63 × 88 sobre fondo oscuro.
        let img = RgbaImage::from_fn(1000, 1000, |x, y| {
            if (300..615).contains(&x) && (280..720).contains(&y) {
                image::Rgba([230, 225, 210, 255])
            } else {
                image::Rgba([30, 30, 35, 255])
            }
        });
        let (corners, _) = prepare(&img);
        let e = corners.expect("carta");
        assert!(e
            .iter()
            .all(|p| (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y)));
        assert!(
            (e[0].x - 0.30).abs() < 0.02 && (e[0].y - 0.28).abs() < 0.02,
            "{e:?}"
        );
    }

    /// Paso 0 del plan: lo que tarda el OCR en leer una carta enderezada, para
    /// decidir si llega para el escáner en vivo. A mano y en el móvil:
    /// `PB_DATOS=<carpeta con modelos/> PB_FOTO=<foto> cargo test --lib
    /// mide_el_ocr -- --ignored --nocapture` (en Android, el binario de test
    /// compilado con `--target aarch64-linux-android --no-run` y `adb push`).
    #[test]
    #[ignore]
    fn benchmark_ocr() {
        let data = std::path::PathBuf::from(std::env::var("PB_DATOS").expect("PB_DATOS"));
        let photo = std::fs::read(std::env::var("PB_FOTO").expect("PB_FOTO")).expect("foto");
        let img = proxy_core::imaging::decode::decode(&photo).expect("decode");
        let t = std::time::Instant::now();
        let (corners, card) = prepare(&img);
        println!(
            "detectar y enderezar: {:?} (carta: {})",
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
            println!("{name}: mediana {:?}", v[v.len() / 2]);
        }
    }

    /// La cadena entera contra Scryfall de verdad (red), en una carpeta
    /// temporal: `PB_MODELOS=<carpeta modelos/ del OCR> PB_FOTO=<foto> cargo
    /// test --lib reconoce_una_foto_de_verdad -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn recognizes_a_real_photo() {
        let models = std::path::PathBuf::from(std::env::var("PB_MODELOS").expect("PB_MODELOS"));
        let photo = std::fs::read(std::env::var("PB_FOTO").expect("PB_FOTO")).expect("foto");
        let dir = tempfile::tempdir().expect("tmp");
        let data = dir.path().join("data");
        std::fs::create_dir_all(data.join("modelos")).expect("modelos");
        for f in std::fs::read_dir(&models).expect("modelos") {
            let f = f.expect("fichero").path();
            if let Some(n) = f.file_name() {
                std::fs::copy(&f, data.join("modelos").join(n)).expect("copiar");
            }
        }
        let state = AppState::open(crate::state::Paths {
            data,
            cache: dir.path().join("cache"),
        })
        .expect("estado");
        let img = proxy_core::imaging::decode::decode(&photo).expect("decode");
        let t = std::time::Instant::now();
        let r = tauri::async_runtime::block_on(recognize(&state, img)).expect("reconocer");
        println!("{:?} en {:?}", r.matched_by, t.elapsed());
        println!("leído: {:?}", r.read_lines);
        println!("confianza: {:?}, mejor: {:?}", r.confidence, r.best);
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
