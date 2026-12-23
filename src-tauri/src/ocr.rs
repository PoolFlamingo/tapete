//! **OCR of the name of a custom card** (optional): reads the top band of the image, where the name
//! goes, and the small line at the bottom, where many custom cards put the original name ("0001 S
//! Jodah, Archmage Eternal" in the artist's place), to propose the real Scryfall card.
//!
//! Engine: `ocrs` (pure Rust, without system libraries). Its two models (~12 MB) are not inside the
//! app: they are downloaded the first time OCR is used to `app_data_dir/modelos/` (in ONNX, with
//! their SHA-256; the `.rten` ones that were downloaded before are still valid) and stay there.
//! Without OCR the app does not need them at all.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use image::RgbaImage;
use ocrs::{ImageSource, OcrEngine, OcrEngineParams};
use rten::Model;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::store::blobs::write_atomic;

/// An OCR model: the file, where it is downloaded from and its SHA-256.
struct ModelFile {
    name: &'static str,
    url: &'static str,
    sha256: &'static str,
}

/// The models that are downloaded. 🛑 The `ocrs` project stopped publishing the `.rten` files (since
/// November 2026 they give 403) and now publishes the same ones in ONNX, which `rten` reads with
/// the `onnx` feature of `ocrs`. With their SHA-256: if the file changes, it is not used.
const MODELS: [ModelFile; 2] = [
    ModelFile {
        name: "text-detection.onnx",
        url: "https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.onnx",
        sha256: "a917b23dbd9524b465df7e922641b3ff2981623df4ded5a0234004ef2fee7cfe",
    },
    ModelFile {
        name: "text-recognition.onnx",
        url: "https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.onnx",
        sha256: "86c145c2edb96c8caed5b1ebb8f44d706408922211451c309c625157dd6061c5",
    },
];

/// The `.rten` files the app downloaded before: if they are already there, they are still valid
/// (they are the same models) and nothing is downloaded.
const RTEN_MODELS: [&str; 2] = ["text-detection.rten", "text-recognition.rten"];

/// The most a model can weigh (the two are around 2.5 and 9.7 MB).
const MAX_MODEL_BYTES: usize = 32 * 1024 * 1024;

/// Proportion of the height that is read: the name and, in many custom cards, the original name in
/// small print right below.
pub const TITLE_BAND: f32 = 0.16;

/// From what height (of the center of the line) the footer starts: number, rarity and, in custom
/// ones, the original name.
pub const FOOTER_BAND: f32 = 0.94;

static ENGINE: OnceLock<OcrEngine> = OnceLock::new();

fn failure(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::Internal).with("ocr", e.to_string())
}

pub fn models_dir(data: &Path) -> PathBuf {
    crate::data_folders::folder(data, crate::data_folders::MODELS)
}

fn is_complete(dir: &Path, names: &[&str]) -> bool {
    names.iter().all(|n| {
        std::fs::metadata(dir.join(n))
            .map(|m| m.len() > 0)
            .unwrap_or(false)
    })
}

/// The two files that are loaded: the old `.rten` ones if they are there; otherwise, the `.onnx`
/// ones. `None` if there is no complete set.
fn files(data: &Path) -> Option<[PathBuf; 2]> {
    let dir = models_dir(data);
    let onnx = MODELS.map(|m| m.name);
    [RTEN_MODELS, onnx]
        .into_iter()
        .find(|names| is_complete(&dir, names))
        .map(|names| names.map(|n| dir.join(n)))
}

/// Are the models already on disk?
pub fn models_ready(data: &Path) -> bool {
    files(data).is_some()
}

fn fingerprint(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Downloads the missing models (checking their SHA-256).
pub async fn download_models(data: &Path) -> AppResult<()> {
    if models_ready(data) {
        return Ok(());
    }
    let dir = models_dir(data);
    let http = crate::tls::reqwest(reqwest::Client::builder())
        .user_agent(crate::tls::USER_AGENT)
        .build()
        .map_err(crate::error::network_error)?;
    for m in &MODELS {
        let destination = dir.join(m.name);
        if destination.exists() {
            continue;
        }
        let mut r = http
            .get(m.url)
            .send()
            .await
            .map_err(crate::error::network_error)?;
        tracing::info!(
            host = "ocrs-models",
            model = m.name,
            status = r.status().as_u16(),
            "network"
        );
        if !r.status().is_success() {
            return Err(crate::error::http_status_error(r.status()));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = r.chunk().await.map_err(crate::error::network_error)? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() > MAX_MODEL_BYTES {
                return Err(AppError::new(ErrorCode::Network).with("reason", "size"));
            }
        }
        // Exactly the expected model: another one (or a half-finished one) is not saved.
        if fingerprint(&bytes) != m.sha256 {
            return Err(AppError::new(ErrorCode::Network).with("reason", "fingerprint"));
        }
        write_atomic(&destination, &bytes)?;
    }
    Ok(())
}

fn engine(data: &Path) -> AppResult<&'static OcrEngine> {
    if let Some(m) = ENGINE.get() {
        return Ok(m);
    }
    let [detection, recognition] = files(data).ok_or_else(|| failure("no models"))?;
    let detection = Model::load_file(detection).map_err(failure)?;
    let recognition = Model::load_file(recognition).map_err(failure)?;
    let m = OcrEngine::new(OcrEngineParams {
        detection_model: Some(detection),
        recognition_model: Some(recognition),
        ..Default::default()
    })
    .map_err(failure)?;
    // If two threads arrive at once, the first one stays; the other is thrown away.
    let _ = ENGINE.set(m);
    ENGINE.get().ok_or_else(|| failure("motor"))
}

/// A line that was read, with where it is: `y` is the height of its center and `height` that of its
/// letters, both in proportion to the card height (0 = top); `x`, where it starts, in proportion to
/// the width (what is in the same row may arrive as several lines, in any order).
#[derive(Debug, Clone, PartialEq)]
pub struct OcrLine {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub height: f32,
}

/// What has been read in an image: the title lines and the names of the bottom line.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OcrReading {
    pub title: Vec<String>,
    pub footer: Vec<String>,
    pub rest: Vec<String>,
    /// The type line, if recognized (`find_type_line`).
    pub kind: Option<String>,
    /// It says "Token" or "Ficha" in the footer or in the type line.
    pub token: bool,
    /// All the lines, unfiltered, from top to bottom: to look for the original name wherever it is
    /// (`originals`) and the set in the footer.
    pub lines: Vec<OcrLine>,
}

/// Reads the whole card, at the original resolution of the image, and distributes the lines: the
/// top ones are the title; the bottom ones, the footer; the rest (rules text, type line…) goes in
/// `rest`, in case the name is somewhere else. Synchronous and heavy: call it from a separate
/// thread.
pub fn read_card(data: &Path, img: &RgbaImage) -> AppResult<OcrReading> {
    let engine = engine(data)?;
    Ok(distribute(read_lines(engine, img.clone())?))
}

/// Distributes the lines that were read (separate so it can be tested without OCR).
pub fn distribute(lines: Vec<OcrLine>) -> OcrReading {
    let mut l = OcrReading {
        kind: find_type_line(&lines),
        ..OcrReading::default()
    };
    // "Ficha" in the rules text ("que no sea ficha", nontoken) says nothing: only in the footer, in
    // the type line or at the start of a line.
    l.token = l.kind.as_deref().is_some_and(mentions_token)
        || lines.iter().any(|x| {
            let footer = x.y > FOOTER_BAND || looks_like_footer(&x.text);
            (footer && mentions_token(&x.text)) || starts_with_token(&x.text)
        });
    for OcrLine { text, y, .. } in lines.iter().cloned() {
        if y < TITLE_BAND {
            let t = clean_text(&text);
            if looks_like_name(&t) {
                l.title.push(t);
            }
        } else if y > FOOTER_BAND || looks_like_footer(&text) {
            l.footer.extend(footer_name(&text));
        } else {
            let t = clean_text(&text);
            if looks_like_name(&t) {
                l.rest.push(t);
            }
        }
    }
    l.lines = lines;
    l
}

/// The words of type lines, in Spanish and in English (without accents).
const TYPE_WORDS: &[&str] = &[
    "criatura",
    "creature",
    "artefacto",
    "artifact",
    "encantamiento",
    "enchantment",
    "tierra",
    "land",
    "instantaneo",
    "instant",
    "conjuro",
    "sorcery",
    "planeswalker",
    "batalla",
    "battle",
    "ficha",
    "token",
    "legendaria",
    "legendario",
    "legendary",
    "basica",
    "basico",
    "basic",
    "tribal",
    "nieve",
    "snow",
    "mundo",
    "world",
    "aura",
    "equipo",
    "equipment",
    "vehiculo",
    "vehicle",
    "saga",
    "clase",
    "class",
    "caso",
    "case",
];

fn normalized_words(text: &str) -> Vec<String> {
    crate::commands::identify::normalize(text)
        .split(' ')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

/// Is it a type line? "Criatura legendaria — Dragón", "Token Creature - Goblin", or only type words
/// ("Artefacto").
pub fn is_type_line(text: &str) -> bool {
    let is_type_word = |p: &String| TYPE_WORDS.contains(&p.as_str());
    if let Some(i) = text.find(['—', '–', '-']) {
        let left = normalized_words(&text[..i]);
        return !left.is_empty() && left.len() <= 4 && left.iter().all(is_type_word);
    }
    let p = normalized_words(text);
    !p.is_empty() && p.len() <= 4 && p.iter().all(is_type_word)
}

/// The type line between the title and the footer: if there are several candidates, the one closest
/// to the middle of the card (where it almost always goes).
pub fn find_type_line(lines: &[OcrLine]) -> Option<String> {
    lines
        .iter()
        .filter(|l| l.y >= TITLE_BAND && l.y <= FOOTER_BAND && is_type_line(&l.text))
        .min_by(|a, b| (a.y - 0.55).abs().total_cmp(&(b.y - 0.55).abs()))
        .map(|l| l.text.clone())
}

/// Does it start with "Ficha" or "Token"? ("Ficha de criatura — Guerrero").
fn starts_with_token(line: &str) -> bool {
    normalized_words(line)
        .first()
        .is_some_and(|p| p == "ficha" || p == "token")
}

/// The text lines of an image, from top to bottom, with their position.
fn read_lines(engine: &OcrEngine, img: RgbaImage) -> AppResult<Vec<OcrLine>> {
    let height = img.height().max(1) as f32;
    let width = img.width().max(1) as f32;
    let rgb = image::DynamicImage::ImageRgba8(img).into_rgb8();
    let source = ImageSource::from_bytes(rgb.as_raw(), rgb.dimensions()).map_err(failure)?;
    let input = engine.prepare_input(source).map_err(failure)?;
    let words = engine.detect_words(&input).map_err(failure)?;
    let lines = engine.find_text_lines(&input, &words);
    let texts = engine.recognize_text(&input, &lines).map_err(failure)?;
    Ok(lines
        .iter()
        .zip(texts)
        .filter_map(|(rects, text)| {
            let text = text?.to_string();
            let n = rects.len().max(1) as f32;
            let y = rects.iter().map(|r| r.center().y).sum::<f32>() / n;
            let font = rects.iter().map(|r| r.height()).sum::<f32>() / n;
            let x = rects.iter().map(|r| r.center().x).fold(width, f32::min);
            Some(OcrLine {
                text,
                x: x / width,
                y: y / height,
                height: font / height,
            })
        })
        .collect())
}

/// Does it start like the footer line? Collector number (or `T002` on tokens) and the rarity
/// letter: "0057 S Menmarch". There are cards with the footer higher than normal, so the height is
/// not enough.
pub fn looks_like_footer(line: &str) -> bool {
    let mut p = line.split_whitespace();
    let number = p.next().is_some_and(|n| {
        let digit_count = n.chars().filter(char::is_ascii_digit).count();
        digit_count >= 2 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '/')
    });
    let rarity = p
        .next()
        .is_some_and(|r| r.chars().count() == 1 && r.chars().all(|c| c.is_ascii_uppercase()));
    number && rarity
}

/// Does it say it is a token? ("T Token", "Ficha de criatura — Guerrero").
pub fn mentions_token(line: &str) -> bool {
    line.split(|c: char| !c.is_alphanumeric())
        .any(|w| w.eq_ignore_ascii_case("token") || w.eq_ignore_ascii_case("ficha"))
}

/// The name there may be in a footer line: the collector number and the rarity letter at the start
/// are removed ("0001 S Jodah, Archmage Eternal" → "Jodah, Archmage Eternal"). Lines without
/// lowercase are the set code and the language ("RTS ES"), and the copyright ones, noise.
pub fn footer_name(line: &str) -> Option<String> {
    let cleaned = clean_text(line);
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let start = words
        .iter()
        .position(|p| {
            !(p.chars().any(|c| c.is_ascii_digit())
                || p.chars().count() <= 1
                || p.eq_ignore_ascii_case("illus"))
        })
        .unwrap_or(words.len());
    let name = words[start..].join(" ");
    let has_lowercase = name.chars().any(char::is_lowercase);
    let copyright = name.to_lowercase().contains("wizards");
    // On tokens, the name's place says "Token".
    let token = mentions_token(&name) && name.split_whitespace().count() == 1;
    (has_lowercase && !copyright && !token && looks_like_name(&name)).then_some(name)
}

/// Discards the typical noise of the title band: mana and set symbols are read as short uppercase
/// strings ("CER", "BOOO").
pub fn looks_like_name(l: &str) -> bool {
    let fonts: Vec<char> = l.chars().filter(|c| c.is_alphabetic()).collect();
    if fonts.len() < 3 {
        return false;
    }
    let all_caps = fonts.iter().all(|c| c.is_uppercase());
    let has_vowel = fonts
        .iter()
        .any(|c| "aeiouáéíóúàèìòùâêîôûäëïöüAEIOUÁÉÍÓÚ".contains(*c));
    // A single short word with inner capitals ("OOofC") does not count either.
    let single_word = !l.contains(' ');
    let inner_caps = fonts.iter().skip(1).any(|c| c.is_uppercase());
    has_vowel && !(all_caps && fonts.len() < 6) && !(single_word && inner_caps && fonts.len() < 8)
}

/// Removes what cannot be part of a name (mana symbols read as loose letters, quotes, digits at the
/// end…).
pub fn clean_text(s: &str) -> String {
    let only: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " ,'-".contains(c) {
                c
            } else {
                ' '
            }
        })
        .collect();
    let words: Vec<&str> = only
        .split_whitespace()
        // A loose letter at the end is usually a mana symbol.
        .collect();
    let mut end = words.len();
    while end > 0 && words[end - 1].chars().count() <= 1 {
        end -= 1;
    }
    words[..end]
        .join(" ")
        .trim_matches(|c| c == ',' || c == '-')
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_rten_or_onnx_models_work_but_never_a_partial_set() {
        let dir = tempfile::tempdir().expect("tmp");
        let models = models_dir(dir.path());
        std::fs::create_dir_all(&models).expect("folder");
        let put = |n: &str| std::fs::write(models.join(n), b"x").expect("write");
        assert!(!models_ready(dir.path()));
        // Only one of each set is not enough.
        put("text-detection.onnx");
        put("text-recognition.rten");
        assert!(!models_ready(dir.path()));
        put("text-recognition.onnx");
        let [d, r] = files(dir.path()).expect("onnx");
        assert!(d.ends_with("text-detection.onnx") && r.ends_with("text-recognition.onnx"));
        // With the two old `.rten` files, those are used (nothing is downloaded).
        put("text-detection.rten");
        let [d, _] = files(dir.path()).expect("rten");
        assert!(d.ends_with("text-detection.rten"));
    }

    #[test]
    fn fingerprint_is_hex_sha256() {
        assert_eq!(
            fingerprint(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn noise_does_not_look_like_a_name() {
        for noise in ["CER", "BOOO", "OOofC", "xx", "123"] {
            assert!(!looks_like_name(&clean_text(noise)), "{noise}");
        }
        for name in [
            "Swords to Plowshares",
            "Atraxa, Praetors' Voice",
            "Orca",
            "City of Brass",
        ] {
            assert!(looks_like_name(name), "{name}");
        }
    }

    #[test]
    fn finds_the_name_in_the_footer() {
        assert_eq!(
            footer_name("0001   S  Jodah, Archmage Eternal").as_deref(),
            Some("Jodah, Archmage Eternal")
        );
        assert_eq!(
            footer_name("0123/0280 R Illus. John Avon").as_deref(),
            Some("John Avon")
        );
        assert_eq!(footer_name("RTS★ES  S.J."), None);
        assert_eq!(footer_name("0001 S"), None);
        assert_eq!(footer_name("T002 T Token"), None);
        assert!(looks_like_footer("0057 S Menmarch"));
        assert!(looks_like_footer("T002 T Token"));
        assert!(!looks_like_footer("Criatura artefacto legendaria"));
        assert!(!looks_like_footer("200 Fl permanente objetivo se"));
        assert!(mentions_token("Ficha de artefacto -Tesoro"));
        assert!(!mentions_token("Fichaje"));
        assert_eq!(footer_name("TM & © 2024 Wizards of the Coast"), None);
    }

    fn line(text: &str, y: f32) -> OcrLine {
        OcrLine {
            text: text.into(),
            x: 0.1,
            y,
            height: 0.02,
        }
    }

    #[test]
    fn token_only_from_type_line_or_footer() {
        // "que no sea ficha" (nontoken) in the rules does not make it a token (Mirror Box).
        let l = distribute(vec![
            line("Espejos de Izis", 0.05),
            line("Artefacto", 0.585),
            line("Cada criatura que nO sea ficha que controlas", 0.8),
        ]);
        assert!(!l.token);
        assert_eq!(l.kind.as_deref(), Some("Artefacto"));
        assert_eq!(l.lines.len(), 3);
        // In the type line, it does.
        let l = distribute(vec![
            line("Hombre-Lagarto (Kelp)", 0.05),
            line("Criatura ficha — Planta Muro", 0.45),
            line("Defensor.", 0.55),
        ]);
        assert!(l.token);
        assert_eq!(l.kind.as_deref(), Some("Criatura ficha — Planta Muro"));
        assert!(!distribute(vec![line("T 0008 Ooze", 0.96)]).token);
        assert!(distribute(vec![line("T0008 T Token", 0.96)]).token);
    }

    #[test]
    fn recognizes_type_lines() {
        for yes_case in [
            "Criatura legendaria — Dragón",
            "Token Creature - Goblin",
            "Artefacto",
            "Legendary Artifact Creature — Golem",
            "Encantamiento — Aura",
        ] {
            assert!(is_type_line(yes_case), "{yes_case}");
        }
        for excluded in [
            "Cada criatura legendaria que controlas",
            "Will-o'-the-Wisp",
            "La criatura equipada obtiene +2/+2.",
        ] {
            assert!(!is_type_line(excluded), "{excluded}");
        }
    }

    #[test]
    fn cleaning_removes_noise() {
        assert_eq!(
            clean_text("Castillo Real de Herbaria  ®"),
            "Castillo Real de Herbaria"
        );
        assert_eq!(
            clean_text("Orca, Colmillo del Cielo Azul 1 U"),
            "Orca, Colmillo del Cielo Azul"
        );
        assert_eq!(clean_text("“City of Brass”"), "City of Brass");
    }
}

/// Live test: `TAPETE_OCR_DATOS=<folder with modelos/> TAPETE_OCR_IMG=<image> cargo test --lib
/// ocr::live_tests -- --ignored --nocapture`.
#[cfg(test)]
mod live_tests {
    #[test]
    #[ignore]
    fn reads_an_image_title() {
        let data = std::path::PathBuf::from(std::env::var("TAPETE_OCR_DATOS").unwrap());
        let bytes = std::fs::read(std::env::var("TAPETE_OCR_IMG").unwrap()).unwrap();
        let img = tapete_core::imaging::decode::decode(&bytes).unwrap();
        let t = std::time::Instant::now();
        let l = super::read_card(&data, &img).unwrap();
        println!("{l:?} en {:?}", t.elapsed());
        assert!(!l.title.is_empty() || !l.footer.is_empty());
    }
}
