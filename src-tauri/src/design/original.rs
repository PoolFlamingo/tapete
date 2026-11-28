//! **"Original" frames**: the Card Conjurer image frames (regular M15, extended and borderless,
//! masks, crowns and P/T boxes by color). They do not go in the app or the repository: they are
//! downloaded the first time they are asked for, from a fixed version of the public repository, and
//! the hash of each file is checked. They stay in `app_data_dir/frames/original/` as one more pack;
//! if a new version of the app asks for images that are not there yet, they are downloaded by
//! themselves at startup (`complete`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use proxy_core::design::pack::{Pack, PackError, ORIGINAL, ORIGINAL_IMAGES, ORIGINAL_OLD_FILES};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use super::resources::PackInfo;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::blobs::write_atomic;

/// The pack id.
pub const ID: &str = "original";
const REPO: &str = "https://raw.githubusercontent.com/Investigamer/cardconjurer";

#[derive(Debug, Deserialize)]
pub(crate) struct ImageList {
    commit: String,
    base: String,
    #[serde(alias = "imagenes")]
    images: BTreeMap<String, String>,
}

pub(crate) fn list() -> AppResult<ImageList> {
    serde_json::from_str(ORIGINAL_IMAGES)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))
}

/// The state of the original frames.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OriginalInfo {
    /// They are all there and the pack has loaded.
    pub ready: bool,
    pub missing: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OriginalProgressEvent {
    pub done: u32,
    pub total: u32,
}

fn folder(data: &Path) -> PathBuf {
    crate::data_folders::folder(data, crate::data_folders::FRAMES).join(ID)
}

/// Is the file there and is it the one it has to be?
fn matches_hash(path: &Path, sha: &str) -> bool {
    std::fs::read(path).is_ok_and(|b| fingerprint(&b) == sha)
}

fn fingerprint(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// The images that are not right on disk yet.
fn pending(data: &Path) -> AppResult<Vec<(String, String)>> {
    let dir = folder(data);
    Ok(list()?
        .images
        .into_iter()
        .filter(|(path, sha)| !matches_hash(&dir.join(path), sha))
        .collect())
}

pub fn info(state: &AppState) -> AppResult<OriginalInfo> {
    let total = list()?.images.len() as u32;
    let missing = pending(state.design.dir())?.len() as u32;
    let loaded = state.design.packs()?.iter().any(|p| p.id == ID);
    Ok(OriginalInfo {
        ready: missing == 0 && loaded,
        missing,
        total,
    })
}

/// Rewrites the pack definition (`pack.json` and its SVGs) in `dir` if the one on disk is not that
/// of this version of the app, and removes the files an older definition had under other names
/// (they would be read as part of the pack). The images are not touched.
pub fn refresh_definition(dir: &Path) {
    for (rel, text) in ORIGINAL {
        let path = dir.join(rel);
        if std::fs::read(&path).ok().as_deref() != Some(text.as_bytes()) {
            let _ = write_atomic(&path, text.as_bytes());
        }
    }
    remove_old_definition(dir);
}

fn remove_old_definition(dir: &Path) {
    for rel in ORIGINAL_OLD_FILES {
        let _ = std::fs::remove_file(dir.join(rel));
    }
}

/// Loads the pack with whatever is on disk. If images are missing (those a new version of the app
/// asks for and which have not been downloaded yet), without the styles that ask for them: those
/// fall back to the house ones while `complete` downloads them. Without any complete style, the
/// error of the whole pack.
pub fn load(
    texts: BTreeMap<String, String>,
    images: BTreeMap<String, Arc<Vec<u8>>>,
) -> Result<Pack, PackError> {
    let whole = Pack::load_with_images(texts.clone(), images.clone());
    if whole.is_ok() {
        return whole;
    }
    let Some(def) = texts
        .get("pack.json")
        .and_then(|j| serde_json::from_str::<Value>(j).ok())
    else {
        return whole;
    };
    // `estilos` in a definition written by 4.1 (version 3).
    let key = if def.get("styles").is_some() {
        "styles"
    } else {
        "estilos"
    };
    let Some(styles) = def.get(key).and_then(Value::as_object) else {
        return whole;
    };
    let with_given = |remaining: Map<String, Value>| {
        let mut d = def.clone();
        d[key] = Value::Object(remaining);
        let mut t = texts.clone();
        t.insert("pack.json".into(), d.to_string());
        Pack::load_with_images(t, images.clone())
    };
    let complete_styles: Map<String, Value> = styles
        .iter()
        .filter(|(k, v)| with_given(Map::from_iter([((*k).clone(), (*v).clone())])).is_ok())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if complete_styles.is_empty() {
        return whole;
    }
    with_given(complete_styles)
}

/// At startup: if the frames were already downloaded (with this version of the app or with another
/// one that asked for fewer images) and some is missing, it is downloaded by itself. Without
/// network it stays as it is; it is tried again at the next startup or when picking them.
pub async fn complete(state: &AppState) {
    let dir = folder(state.design.dir());
    // It is enough to see whether any is missing (without reading them): the download already
    // checks the hashes.
    let Ok(l) = list() else {
        return;
    };
    if !dir.join("pack.json").exists() || l.images.keys().all(|r| dir.join(r).exists()) {
        return;
    }
    if let Err(e) = download(state, &|_, _| {}).await {
        tracing::warn!(code = ?e.code, "original frames not completed");
    }
}

/// Writes the pack definition and downloads whatever is missing. `on_progress(done, total)` after
/// each image. When it finishes, the pack is loaded.
pub async fn download(
    state: &AppState,
    on_progress: &(dyn Fn(u32, u32) + Sync),
) -> AppResult<PackInfo> {
    let data = state.design.dir().to_path_buf();
    let dir = folder(&data);
    // The definition: always that of this version of the app.
    for (rel, text) in ORIGINAL {
        write_atomic(&dir.join(rel), text.as_bytes())?;
    }
    remove_old_definition(&dir);
    let l = list()?;
    let total = l.images.len() as u32;
    let missing = pending(&data)?;
    let mut completed = total - missing.len() as u32;
    on_progress(completed, total);
    let http = crate::tls::reqwest(reqwest::Client::builder())
        .user_agent(crate::tls::USER_AGENT)
        .build()
        .map_err(crate::error::network_error)?;
    for (path, sha) in missing {
        let url = format!("{REPO}/{}/{}{path}", l.commit, l.base);
        let r = http
            .get(&url)
            .send()
            .await
            .map_err(crate::error::network_error)?;
        tracing::info!(
            host = "raw.githubusercontent.com",
            file = path.as_str(),
            status = r.status().as_u16(),
            "network"
        );
        if !r.status().is_success() {
            return Err(crate::error::http_status_error(r.status()));
        }
        let b = r.bytes().await.map_err(crate::error::network_error)?;
        // What arrives has to be exactly what is expected.
        if fingerprint(&b) != sha {
            return Err(AppError::new(ErrorCode::Network).with("file", path));
        }
        write_atomic(&dir.join(&path), &b)?;
        completed += 1;
        on_progress(completed, total);
    }
    state.design.reload_pack(ID)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_is_well_formed() {
        let l = list().unwrap();
        assert_eq!(l.commit.len(), 40);
        assert!(l.base.ends_with('/'));
        assert!(l.images.len() > 40);
        for (path, sha) in &l.images {
            assert!(path.ends_with(".png") && !path.contains(".."), "{path}");
            assert_eq!(sha.len(), 64, "{path}");
        }
    }

    #[test]
    fn file_with_another_hash_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.png");
        std::fs::write(&f, b"hola").unwrap();
        assert!(matches_hash(&f, &fingerprint(b"hola")));
        assert!(!matches_hash(&f, &fingerprint(b"adios")));
        assert!(!matches_hash(
            &dir.path().join("no.png"),
            &fingerprint(b"hola")
        ));
    }

    #[test]
    fn old_definition_is_updated() {
        let dir = tempfile::tempdir().unwrap();
        let (rel, text) = ORIGINAL[0];
        std::fs::write(dir.path().join(rel), b"{\"viejo\": true}").unwrap();
        // A file of a 4.1 definition and a downloaded image.
        std::fs::write(dir.path().join("cinta.svg"), b"<svg/>").unwrap();
        std::fs::create_dir_all(dir.path().join("m15")).unwrap();
        std::fs::write(dir.path().join("m15/image.png"), b"png").unwrap();
        refresh_definition(dir.path());
        assert!(!dir.path().join("cinta.svg").exists());
        assert!(dir.path().join("m15/image.png").exists());
        assert_eq!(std::fs::read_to_string(dir.path().join(rel)).unwrap(), text);
        for (rel, text) in ORIGINAL {
            assert_eq!(
                std::fs::read_to_string(dir.path().join(rel)).unwrap(),
                *text
            );
        }
    }

    /// A valid 1×1 PNG.
    fn png() -> Arc<Vec<u8>> {
        let mut b = Vec::new();
        image::RgbaImage::new(1, 1)
            .write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Png)
            .unwrap();
        Arc::new(b)
    }

    #[test]
    fn without_new_images_loads_without_that_style() {
        let texts: BTreeMap<String, String> = ORIGINAL
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        let all: BTreeMap<String, Arc<Vec<u8>>> = list()
            .unwrap()
            .images
            .into_keys()
            .map(|r| (r, png()))
            .collect();
        let p = load(texts.clone(), all.clone()).unwrap();
        assert!(p.style("extended").is_ok());
        // Those of an earlier version: without the extended one or its mask.
        let old_ones = all
            .into_iter()
            .filter(|(r, _)| !r.starts_with("m15/new/extended/") && !r.ends_with("MaskType.png"))
            .collect();
        let p = load(texts.clone(), old_ones).unwrap();
        assert!(p.style("extended").is_err());
        assert!(p.style("classic").is_ok());
        // Without any, the usual error.
        assert!(load(texts, BTreeMap::new()).is_err());
    }

    #[test]
    fn before_download_all_are_missing() {
        let dir = tempfile::tempdir().unwrap();
        let n = list().unwrap().images.len();
        assert_eq!(pending(dir.path()).unwrap().len(), n);
    }

    /// Really downloads and loads the pack: `cargo test --lib original::tests::downloads_live --
    /// --ignored`.
    #[tokio::test]
    #[ignore]
    async fn downloads_live() {
        use crate::state::Paths;
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        let info = download(&s, &|h, t| println!("{h}/{t}")).await.unwrap();
        assert_eq!(info.id, ID);
        assert!(super::info(&s).unwrap().ready);
    }
}
