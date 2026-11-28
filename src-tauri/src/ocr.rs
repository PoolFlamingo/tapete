//! **OCR del nombre de una carta propia** (opcional): lee la franja de arriba
//! de la imagen, donde va el nombre, y la línea pequeña de abajo, donde muchas
//! cartas propias ponen el nombre original («0001 S Jodah, Archmage Eternal»
//! en el hueco del ilustrador), para proponer la carta real de Scryfall.
//!
//! Motor: `ocrs` (Rust puro, sin librerías del sistema). Sus dos modelos
//! (~12 MB) no van dentro de la app: se descargan la primera vez que se usa
//! el OCR a `app_data_dir/modelos/` (en ONNX, con su SHA-256; los `.rten`
//! que se bajaban antes siguen valiendo) y se quedan ahí. Sin OCR la app no
//! los necesita para nada.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use image::RgbaImage;
use ocrs::{ImageSource, OcrEngine, OcrEngineParams};
use rten::Model;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::store::blobs::write_atomic;

/// Un modelo del OCR: el fichero, de dónde se baja y su SHA-256.
struct ModelFile {
    name: &'static str,
    url: &'static str,
    sha256: &'static str,
}

/// Los modelos que se bajan. 🛑 El proyecto `ocrs` dejó de publicar los
/// `.rten` (desde noviembre de 2026 dan 403) y ahora publica los mismos en
/// ONNX, que `rten` lee con la feature `onnx` de `ocrs`. Con su SHA-256: si
/// el fichero cambia, no se usa.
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

/// Los `.rten` que bajaba la app antes: si ya están, siguen valiendo (son
/// los mismos modelos) y no se baja nada.
const RTEN_MODELS: [&str; 2] = ["text-detection.rten", "text-recognition.rten"];

/// Lo más que puede pesar un modelo (los dos andan por 2,5 y 9,7 MB).
const MAX_MODEL_BYTES: usize = 32 * 1024 * 1024;

/// Proporción de la altura que se lee: el nombre y, en muchas cartas propias,
/// el nombre original en pequeño justo debajo.
pub const TITLE_BAND: f32 = 0.16;

/// Desde qué altura (del centro de la línea) empieza el pie: número, rareza
/// y, en las propias, el nombre original.
pub const FOOTER_BAND: f32 = 0.94;

static ENGINE: OnceLock<OcrEngine> = OnceLock::new();

fn failure(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::Internal).with("ocr", e.to_string())
}

pub fn models_dir(data: &Path) -> PathBuf {
    data.join("modelos")
}

fn is_complete(dir: &Path, names: &[&str]) -> bool {
    names.iter().all(|n| {
        std::fs::metadata(dir.join(n))
            .map(|m| m.len() > 0)
            .unwrap_or(false)
    })
}

/// Los dos ficheros que se cargan: los `.rten` de antes si están; si no, los
/// `.onnx`. `None` si no hay un juego entero.
fn files(data: &Path) -> Option<[PathBuf; 2]> {
    let dir = models_dir(data);
    let onnx = MODELS.map(|m| m.name);
    [RTEN_MODELS, onnx]
        .into_iter()
        .find(|names| is_complete(&dir, names))
        .map(|names| names.map(|n| dir.join(n)))
}

/// ¿Están ya los modelos en disco?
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

/// Descarga los modelos que falten (comprobando su SHA-256).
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
            modelo = m.name,
            estado = r.status().as_u16(),
            "red"
        );
        if !r.status().is_success() {
            return Err(crate::error::http_status_error(r.status()));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = r.chunk().await.map_err(crate::error::network_error)? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() > MAX_MODEL_BYTES {
                return Err(AppError::new(ErrorCode::Network).with("motivo", "tamano"));
            }
        }
        // Justo el modelo esperado: otro (o uno a medias) no se guarda.
        if fingerprint(&bytes) != m.sha256 {
            return Err(AppError::new(ErrorCode::Network).with("motivo", "huella"));
        }
        write_atomic(&destination, &bytes)?;
    }
    Ok(())
}

fn engine(data: &Path) -> AppResult<&'static OcrEngine> {
    if let Some(m) = ENGINE.get() {
        return Ok(m);
    }
    let [detection, recognition] = files(data).ok_or_else(|| failure("sin modelos"))?;
    let detection = Model::load_file(detection).map_err(failure)?;
    let recognition = Model::load_file(recognition).map_err(failure)?;
    let m = OcrEngine::new(OcrEngineParams {
        detection_model: Some(detection),
        recognition_model: Some(recognition),
        ..Default::default()
    })
    .map_err(failure)?;
    // Si dos hilos llegan a la vez, se queda el primero; el otro se tira.
    let _ = ENGINE.set(m);
    ENGINE.get().ok_or_else(|| failure("motor"))
}

/// Una línea leída, con dónde está: `y` es la altura de su centro y `alto` la
/// de sus letras, las dos en proporción a la altura de la carta (0 = arriba).
#[derive(Debug, Clone, PartialEq)]
pub struct OcrLine {
    pub text: String,
    pub y: f32,
    pub height: f32,
}

/// Lo que se ha leído en una imagen: las líneas del título y los nombres de
/// la línea de abajo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OcrReading {
    pub title: Vec<String>,
    pub footer: Vec<String>,
    pub rest: Vec<String>,
    /// La línea de tipo, si se reconoce (`linea_de_tipo`).
    pub kind: Option<String>,
    /// Pone «Token» o «Ficha» en el pie o en la línea de tipo.
    pub token: bool,
    /// Todas las líneas, sin filtrar, de arriba abajo: para buscar el nombre
    /// original esté donde esté (`originales`) y la colección del pie.
    pub lines: Vec<OcrLine>,
}

/// Lee la carta entera, a la resolución original de la imagen, y reparte las
/// líneas: las de arriba son el título; las de abajo, el pie; el resto (el
/// texto de reglas, la línea de tipo…) va en `resto`, por si el nombre está en
/// otro sitio. Síncrono y pesado: se llama desde un hilo aparte.
pub fn read_card(data: &Path, img: &RgbaImage) -> AppResult<OcrReading> {
    let engine = engine(data)?;
    Ok(distribute(read_lines(engine, img.clone())?))
}

/// Reparte las líneas leídas (aparte para poder probarlo sin el OCR).
pub fn distribute(lines: Vec<OcrLine>) -> OcrReading {
    let mut l = OcrReading {
        kind: find_type_line(&lines),
        ..OcrReading::default()
    };
    // «Ficha» en el texto de reglas («que no sea ficha») no dice nada: solo
    // en el pie, en la línea de tipo o al principio de una línea.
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

/// Las palabras de las líneas de tipo, en español y en inglés (sin tildes).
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

/// ¿Es una línea de tipo? «Criatura legendaria — Dragón», «Token Creature -
/// Goblin», o solo palabras de tipo («Artefacto»).
pub fn is_type_line(text: &str) -> bool {
    let is_type_word = |p: &String| TYPE_WORDS.contains(&p.as_str());
    if let Some(i) = text.find(['—', '–', '-']) {
        let left = normalized_words(&text[..i]);
        return !left.is_empty() && left.len() <= 4 && left.iter().all(is_type_word);
    }
    let p = normalized_words(text);
    !p.is_empty() && p.len() <= 4 && p.iter().all(is_type_word)
}

/// La línea de tipo entre el título y el pie: si hay varias candidatas, la
/// más cercana a la mitad de la carta (donde va casi siempre).
pub fn find_type_line(lines: &[OcrLine]) -> Option<String> {
    lines
        .iter()
        .filter(|l| l.y >= TITLE_BAND && l.y <= FOOTER_BAND && is_type_line(&l.text))
        .min_by(|a, b| (a.y - 0.55).abs().total_cmp(&(b.y - 0.55).abs()))
        .map(|l| l.text.clone())
}

/// ¿Empieza por «Ficha» o «Token»? («Ficha de criatura — Guerrero»).
fn starts_with_token(line: &str) -> bool {
    normalized_words(line)
        .first()
        .is_some_and(|p| p == "ficha" || p == "token")
}

/// Las líneas de texto de una imagen, de arriba abajo, con su posición.
fn read_lines(engine: &OcrEngine, img: RgbaImage) -> AppResult<Vec<OcrLine>> {
    let height = img.height().max(1) as f32;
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
            Some(OcrLine {
                text,
                y: y / height,
                height: font / height,
            })
        })
        .collect())
}

/// ¿Empieza como la línea del pie? Número de colección (o `T002` en las
/// fichas) y la letra de rareza: «0057 S Menmarch». Hay cartas con el pie más
/// arriba de lo normal, así que no basta con la altura.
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

/// ¿Dice que es una ficha? («T Token», «Ficha de criatura — Guerrero»).
pub fn mentions_token(line: &str) -> bool {
    line.split(|c: char| !c.is_alphanumeric())
        .any(|w| w.eq_ignore_ascii_case("token") || w.eq_ignore_ascii_case("ficha"))
}

/// El nombre que pueda haber en una línea del pie: se quitan el número de
/// colección y la letra de rareza del principio («0001 S Jodah, Archmage
/// Eternal» → «Jodah, Archmage Eternal»). Las líneas sin minúsculas son el
/// código del set y el idioma («RTS ES»), y las del copyright, ruido.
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
    // En las fichas, en el hueco del nombre pone «Token».
    let token = mentions_token(&name) && name.split_whitespace().count() == 1;
    (has_lowercase && !copyright && !token && looks_like_name(&name)).then_some(name)
}

/// Descarta el ruido típico de la franja del título: los símbolos de maná y
/// del set se leen como ristras cortas en mayúsculas («CER», «BOOO»).
pub fn looks_like_name(l: &str) -> bool {
    let fonts: Vec<char> = l.chars().filter(|c| c.is_alphabetic()).collect();
    if fonts.len() < 3 {
        return false;
    }
    let all_caps = fonts.iter().all(|c| c.is_uppercase());
    let has_vowel = fonts
        .iter()
        .any(|c| "aeiouáéíóúàèìòùâêîôûäëïöüAEIOUÁÉÍÓÚ".contains(*c));
    // Una sola palabra corta con mayúsculas por dentro («OOofC») tampoco.
    let single_word = !l.contains(' ');
    let inner_caps = fonts.iter().skip(1).any(|c| c.is_uppercase());
    has_vowel && !(all_caps && fonts.len() < 6) && !(single_word && inner_caps && fonts.len() < 8)
}

/// Quita lo que no puede ser parte de un nombre (símbolos de maná leídos
/// como letras sueltas, comillas, cifras al final…).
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
        // Una letra suelta al final suele ser un símbolo de maná.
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
        std::fs::create_dir_all(&models).expect("carpeta");
        let put = |n: &str| std::fs::write(models.join(n), b"x").expect("escribir");
        assert!(!models_ready(dir.path()));
        // Uno solo de cada juego no basta.
        put("text-detection.onnx");
        put("text-recognition.rten");
        assert!(!models_ready(dir.path()));
        put("text-recognition.onnx");
        let [d, r] = files(dir.path()).expect("onnx");
        assert!(d.ends_with("text-detection.onnx") && r.ends_with("text-recognition.onnx"));
        // Con los dos `.rten` de antes, se usan esos (no se baja nada).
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
            y,
            height: 0.02,
        }
    }

    #[test]
    fn token_only_from_type_line_or_footer() {
        // «que no sea ficha» en las reglas no la hace ficha (Mirror Box).
        let l = distribute(vec![
            line("Espejos de Izis", 0.05),
            line("Artefacto", 0.585),
            line("Cada criatura que nO sea ficha que controlas", 0.8),
        ]);
        assert!(!l.token);
        assert_eq!(l.kind.as_deref(), Some("Artefacto"));
        assert_eq!(l.lines.len(), 3);
        // En la línea de tipo, sí.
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

/// Prueba en vivo: `PB_OCR_DATOS=<carpeta con modelos/> PB_OCR_IMG=<imagen>
/// cargo test --lib ocr::en_vivo -- --ignored --nocapture`.
#[cfg(test)]
mod live_tests {
    #[test]
    #[ignore]
    fn reads_an_image_title() {
        let data = std::path::PathBuf::from(std::env::var("PB_OCR_DATOS").unwrap());
        let bytes = std::fs::read(std::env::var("PB_OCR_IMG").unwrap()).unwrap();
        let img = proxy_core::imaging::decode::decode(&bytes).unwrap();
        let t = std::time::Instant::now();
        let l = super::read_card(&data, &img).unwrap();
        println!("{l:?} en {:?}", t.elapsed());
        assert!(!l.title.is_empty() || !l.footer.is_empty());
    }
}
