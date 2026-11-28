//! **Names in other languages, without network** (optional download in Settings): from MTGJSON
//! (`AtomicCards.json.zip`, ~52 MB) only the printed name of each card in each language and its
//! English name are saved, in an SQLite table in `app_cache_dir/mtgjson/` (it can be deleted
//! without losing anything). It serves the same purpose as magicthegathering.io (from "Muro de
//! algas" to Wall of Kelp), but instantly. MTGJSON has no tokens that Scryfall does not have: only
//! names.
//!
//! The zip is downloaded in parts to a file, checked against the SHA-256 MTGJSON publishes, read
//! with a size cap and deleted.

use std::collections::BTreeSet;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::ExternalFetcher;
use crate::commands::identify::normalize;
use crate::error::{AppError, AppResult, ErrorCode};

const URL: &str = "https://mtgjson.com/api/v5/AtomicCards.json.zip";
const URL_SHA: &str = "https://mtgjson.com/api/v5/AtomicCards.json.zip.sha256";
/// Cap of the zip (today, 52 MB) and of what it holds (today, about 400 MB).
const MAX_ZIP: u64 = 120 * 1024 * 1024;
const MAX_JSON: u64 = 1024 * 1024 * 1024;
const FOLDER: &str = "mtgjson";
const DATABASE: &str = "nombres.sqlite";

fn folder(cache: &Path) -> PathBuf {
    cache.join(FOLDER)
}

/// The Scryfall language code of an MTGJSON language.
fn language_code(language: &str) -> Option<&'static str> {
    Some(match language {
        "Spanish" => "es",
        "French" => "fr",
        "German" => "de",
        "Italian" => "it",
        "Portuguese (Brazil)" | "Portuguese" => "pt",
        "Japanese" => "ja",
        "Korean" => "ko",
        "Russian" => "ru",
        "Chinese Simplified" => "zhs",
        "Chinese Traditional" => "zht",
        "Phyrexian" => "ph",
        _ => return None,
    })
}

#[derive(Deserialize)]
struct Atomic {
    data: std::collections::HashMap<String, Vec<Face>>,
}

#[derive(Deserialize)]
struct Face {
    #[serde(default, rename = "foreignData")]
    foreign_data: Vec<ForeignName>,
}

#[derive(Deserialize)]
struct ForeignName {
    #[serde(default)]
    language: String,
    #[serde(default)]
    name: String,
}

/// Reads `AtomicCards.json` (without loading more than the names into memory: the rest is skipped
/// while reading) and returns (normalized name, language, English).
fn read_names(json: impl Read) -> AppResult<BTreeSet<(String, String, String)>> {
    let a: Atomic = serde_json::from_reader(BufReader::new(json)).map_err(|e| {
        AppError::new(ErrorCode::InvalidInput)
            .with("motivo", "mtgjson")
            .with("detalle", e)
    })?;
    let mut out = BTreeSet::new();
    for (english_prices, faces) in a.data {
        for face in faces {
            for f in face.foreign_data {
                if let (Some(l), false) = (language_code(&f.language), f.name.trim().is_empty()) {
                    out.insert((normalize(&f.name), l.to_string(), english_prices.clone()));
                }
            }
        }
    }
    Ok(out)
}

fn write_database(path: &Path, names: &BTreeSet<(String, String, String)>) -> AppResult<()> {
    let tmp = path.with_extension("tmp");
    let _ = std::fs::remove_file(&tmp);
    {
        let mut c = Connection::open(&tmp)?;
        c.execute_batch(
            "CREATE TABLE nombres (extranjero TEXT NOT NULL, idioma TEXT NOT NULL, ingles TEXT NOT NULL);",
        )?;
        let tx = c.transaction()?;
        {
            let mut st = tx.prepare("INSERT INTO nombres VALUES (?1, ?2, ?3)")?;
            for (e, l, i) in names {
                st.execute(params![e, l, i])?;
            }
        }
        tx.commit()?;
        c.execute_batch("CREATE INDEX nombres_extranjero ON nombres(extranjero);")?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// The open database of the session (opened the first time it is needed).
static OPEN_DATABASE: Mutex<Option<(PathBuf, Connection)>> = Mutex::new(None);

fn with_database<T>(cache: &Path, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
    let path = folder(cache).join(DATABASE);
    let mut g = OPEN_DATABASE.lock().ok()?;
    if g.as_ref().is_none_or(|(r, _)| *r != path) {
        if !path.exists() {
            return None;
        }
        let c =
            Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
        *g = Some((path, c));
    }
    g.as_ref().and_then(|(_, c)| f(c).ok())
}

fn close_database() {
    if let Ok(mut g) = OPEN_DATABASE.lock() {
        *g = None;
    }
}

/// The English names of a card written in `language` (Scryfall code); if there is none in that
/// language, in any. `None` if the index has not been downloaded.
pub fn english_names(cache: &Path, name: &str, language: &str) -> Option<Vec<String>> {
    let n = normalize(name);
    with_database(cache, |c| {
        let mut st = c.prepare_cached(
            "SELECT DISTINCT ingles FROM nombres WHERE extranjero = ?1 ORDER BY (idioma = ?2) DESC, ingles",
        )?;
        let v = st
            .query_map(params![n, language], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(v)
    })
}

/// The state of the index.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LanguageNamesInfo {
    #[serde(rename = "descargado")]
    pub downloaded: bool,
    /// When it was downloaded (ms since 1970).
    #[ts(type = "number | null")]
    #[serde(rename = "fecha")]
    pub date: Option<i64>,
    #[serde(rename = "nombres")]
    pub names: u32,
    /// What is downloaded (the zip), in approximate bytes.
    #[ts(type = "number")]
    #[serde(rename = "tamano")]
    pub size: u64,
}

pub fn info(cache: &Path) -> LanguageNamesInfo {
    let path = folder(cache).join(DATABASE);
    let date = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64);
    let names = with_database(cache, |c| {
        c.query_row("SELECT COUNT(*) FROM nombres", [], |r| r.get::<_, u32>(0))
            .optional()
            .map(|n| n.unwrap_or(0))
    })
    .unwrap_or(0);
    LanguageNamesInfo {
        downloaded: date.is_some(),
        date,
        names,
        size: 52 * 1024 * 1024,
    }
}

/// What the download is doing.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NamesPhase {
    #[serde(rename = "bajando")]
    Downloading,
    #[serde(rename = "leyendo")]
    Reading,
}

/// Downloads the index: zip in parts → SHA-256 → names → database. `on_progress(phase, done,
/// total)`.
pub async fn download(
    external: &ExternalFetcher,
    cache: &Path,
    progress: impl Fn(NamesPhase, u64, u64) + Send + Sync + 'static,
) -> AppResult<LanguageNamesInfo> {
    let dir = folder(cache);
    std::fs::create_dir_all(&dir)?;
    let expected = String::from_utf8(external.download(URL_SHA, 1024).await?)
        .unwrap_or_default()
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_lowercase();
    let zip = dir.join("AtomicCards.json.zip");
    let fingerprint = external
        .download_to_file(URL, &zip, MAX_ZIP, |done, total| {
            progress(NamesPhase::Downloading, done, total.unwrap_or(0))
        })
        .await?;
    if expected.len() != 64 || fingerprint != expected {
        let _ = std::fs::remove_file(&zip);
        return Err(AppError::new(ErrorCode::Network)
            .with("motivo", "huella")
            .with("fichero", "AtomicCards.json.zip"));
    }
    progress(NamesPhase::Reading, 0, 1);
    let path = dir.join(DATABASE);
    let zip2 = zip.clone();
    tauri::async_runtime::spawn_blocking(move || -> AppResult<()> {
        let f = std::fs::File::open(&zip2)?;
        let mut a = zip::ZipArchive::new(f).map_err(|e| {
            AppError::new(ErrorCode::InvalidInput)
                .with("motivo", "mtgjson")
                .with("detalle", e)
        })?;
        let mut input = a.by_name("AtomicCards.json").map_err(|e| {
            AppError::new(ErrorCode::InvalidInput)
                .with("motivo", "mtgjson")
                .with("detalle", e)
        })?;
        if input.size() > MAX_JSON {
            return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "grande"));
        }
        let names = read_names((&mut input).take(MAX_JSON))?;
        close_database();
        write_database(&path, &names)
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))??;
    let _ = std::fs::remove_file(&zip);
    progress(NamesPhase::Reading, 1, 1);
    Ok(info(cache))
}

/// Removes the index.
pub fn remove(cache: &Path) -> AppResult<()> {
    close_database();
    let dir = folder(cache);
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"{
        "meta": {"version": "5"},
        "data": {
            "Lightning Bolt": [{"name": "Lightning Bolt", "text": "...", "foreignData": [
                {"language": "Spanish", "name": "Rayo", "text": "..."},
                {"language": "French", "name": "Foudre"}
            ]}],
            "Wall of Kelp": [{"foreignData": [{"language": "Spanish", "name": "Muro de algas"}]}],
            "Fire // Ice": [
                {"foreignData": [{"language": "Spanish", "name": "Fuego"}]},
                {"foreignData": [{"language": "Spanish", "name": "Hielo"}]}
            ],
            "Sin traducir": [{"name": "Sin traducir"}]
        }
    }"#;

    #[test]
    fn names_index() {
        let dir = tempfile::tempdir().unwrap();
        let names = read_names(JSON.as_bytes()).unwrap();
        assert_eq!(names.len(), 5);
        std::fs::create_dir_all(folder(dir.path())).unwrap();
        write_database(&folder(dir.path()).join(DATABASE), &names).unwrap();
        let bolt = english_names(dir.path(), "Rayo", "es").unwrap();
        assert_eq!(bolt, vec!["Lightning Bolt"]);
        assert_eq!(
            english_names(dir.path(), "muro de ALGAS", "es").unwrap(),
            vec!["Wall of Kelp"]
        );
        assert_eq!(
            english_names(dir.path(), "Hielo", "es").unwrap(),
            vec!["Fire // Ice"]
        );
        // In another language too, if there is none in the requested one.
        assert_eq!(
            english_names(dir.path(), "Foudre", "es").unwrap(),
            vec!["Lightning Bolt"]
        );
        assert!(english_names(dir.path(), "Nada", "es").unwrap().is_empty());
        let i = info(dir.path());
        assert!(i.downloaded);
        assert_eq!(i.names, 5);
        remove(dir.path()).unwrap();
        assert!(english_names(dir.path(), "Rayo", "es").is_none());
        assert!(!info(dir.path()).downloaded);
    }
}

/// Live test (downloads ~52 MB): `cargo test --release --lib mtgjson::live_tests -- --ignored
/// --nocapture`.
#[cfg(test)]
mod live_tests {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn download_then_search() {
        let dir = tempfile::tempdir().unwrap();
        let e = ExternalFetcher::new().unwrap();
        let t = std::time::Instant::now();
        let i = download(&e, dir.path(), |_, _, _| {}).await.unwrap();
        println!("{i:?} en {:?}", t.elapsed());
        for (n, l) in [
            ("Muro de algas", "es"),
            ("Rayo", "es"),
            ("Anillo solar", "es"),
        ] {
            println!("{n} → {:?}", english_names(dir.path(), n, l));
        }
        let size_bytes = std::fs::metadata(folder(dir.path()).join(DATABASE))
            .unwrap()
            .len();
        println!("database: {} MB", size_bytes / 1024 / 1024);
    }
}
