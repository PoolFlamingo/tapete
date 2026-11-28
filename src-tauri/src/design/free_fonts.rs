//! **Free fonts to download**: a catalog of OFL fonts from Google Fonts (from a fixed version of
//! their repository, with the SHA-256 of each file) that are downloaded from the app with a button.
//! They do not go in the repository or the installers. When downloaded, they are imported like any
//! custom font (`fuentes/<hash>.ttf`) and their license is saved alongside, in
//! `fuentes/licencias/`.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::blobs::write_atomic;

const CATALOG: &str = include_str!("../../assets/letras-libres.json");
const REPO: &str = "https://raw.githubusercontent.com/google/fonts";

/// What a font is best suited for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FontUse {
    #[serde(rename = "titulo")]
    Title,
    #[serde(rename = "reglas")]
    Rules,
    #[serde(rename = "ambos")]
    Both,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct CatalogFile {
    #[serde(rename = "ruta")]
    path: String,
    sha256: String,
    bytes: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct FontFamily {
    id: String,
    #[serde(rename = "familia")]
    family: String,
    #[serde(rename = "uso")]
    usage: FontUse,
    #[serde(rename = "cursiva")]
    italic: bool,
    #[serde(rename = "ficheros")]
    files: Vec<CatalogFile>,
    #[serde(rename = "licencia")]
    license: LicenseFile,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct LicenseFile {
    #[serde(rename = "ruta")]
    path: String,
    sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Catalog {
    commit: String,
    base: String,
    #[serde(rename = "familias")]
    families: Vec<FontFamily>,
}

pub(crate) fn catalog() -> AppResult<Catalog> {
    serde_json::from_str(CATALOG).map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))
}

/// A font of the catalog and whether it is already there.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FreeFont {
    pub id: String,
    /// The family name it is picked by in collections and packs.
    #[serde(rename = "familia")]
    pub family: String,
    #[serde(rename = "uso")]
    pub usage: FontUse,
    /// It brings an italic (for reminder text and flavor text).
    #[serde(rename = "cursiva")]
    pub italic: bool,
    #[serde(rename = "descargada")]
    pub downloaded: bool,
    #[ts(type = "number")]
    pub bytes: u64,
}

fn fingerprint(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

pub fn list(state: &AppState) -> AppResult<Vec<FreeFont>> {
    let owned: HashSet<String> = state.design.fonts()?.into_iter().map(|l| l.id).collect();
    Ok(catalog()?
        .families
        .into_iter()
        .map(|f| FreeFont {
            downloaded: f.files.iter().all(|x| owned.contains(&x.sha256)),
            bytes: f.files.iter().map(|x| x.bytes).sum(),
            id: f.id,
            family: f.family,
            usage: f.usage,
            italic: f.italic,
        })
        .collect())
}

/// Downloads (if missing) and imports every file of family `id`.
pub async fn download(state: &AppState, id: &str) -> AppResult<FreeFont> {
    let c = catalog()?;
    let f = c
        .families
        .iter()
        .find(|f| f.id == id)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("letra", id))?;
    let owned: HashSet<String> = state.design.fonts()?.into_iter().map(|l| l.id).collect();
    let http = crate::tls::reqwest(reqwest::Client::builder())
        .user_agent(crate::tls::USER_AGENT)
        .build()
        .map_err(crate::error::network_error)?;
    let fetch = |path: String, sha: String| {
        let http = http.clone();
        let url = format!("{REPO}/{}/{}{path}", c.commit, c.base);
        async move {
            let r = http
                .get(&url)
                .send()
                .await
                .map_err(crate::error::network_error)?;
            tracing::info!(
                host = "raw.githubusercontent.com",
                fichero = path.as_str(),
                estado = r.status().as_u16(),
                "red"
            );
            if !r.status().is_success() {
                return Err(crate::error::http_status_error(r.status()));
            }
            let b = r.bytes().await.map_err(crate::error::network_error)?;
            // What arrives has to be exactly what is expected.
            if fingerprint(&b) != sha {
                return Err(AppError::new(ErrorCode::Network).with("fichero", path));
            }
            Ok::<Vec<u8>, AppError>(b.to_vec())
        }
    };
    for x in &f.files {
        if owned.contains(&x.sha256) {
            continue;
        }
        let data = fetch(x.path.clone(), x.sha256.clone()).await?;
        state.design.import_font_data(data, "ttf")?;
    }
    let license = fetch(f.license.path.clone(), f.license.sha256.clone()).await?;
    write_atomic(
        &state
            .design
            .dir()
            .join("fuentes")
            .join("licencias")
            .join(format!("{}-OFL.txt", f.id)),
        &license,
    )?;
    list(state)?
        .into_iter()
        .find(|l| l.id == id)
        .ok_or_else(|| AppError::new(ErrorCode::Internal))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proxy_core::design::fonts::Fonts;

    #[test]
    fn catalog_is_well_formed() {
        let c = catalog().unwrap();
        assert_eq!(c.commit.len(), 40);
        assert!(c.families.len() >= 10);
        let mut ids = HashSet::new();
        for f in &c.families {
            assert!(ids.insert(f.id.clone()), "{} repeated", f.id);
            assert!(!f.files.is_empty());
            for x in &f.files {
                assert!(x.path.starts_with(&format!("{}/", f.id)), "{}", x.path);
                assert!(x.path.ends_with(".ttf") && !x.path.contains(".."));
                assert_eq!(x.sha256.len(), 64);
            }
            assert!(f.license.path.ends_with("OFL.txt"));
        }
    }

    #[test]
    fn before_download_none_is_present() {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(crate::state::Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        let l = list(&s).unwrap();
        assert!(!l.is_empty());
        assert!(l.iter().all(|x| !x.downloaded && x.bytes > 0));
    }

    /// That every file (from a local copy of the Google Fonts repository, `PB_GF=<…/ofl>`) has the
    /// recorded hash and is named as the catalog says: `cargo test --lib free_fonts -- --ignored`.
    #[test]
    #[ignore]
    fn files_match_the_catalog() {
        let base = std::path::PathBuf::from(std::env::var("PB_GF").unwrap());
        for f in catalog().unwrap().families {
            for x in &f.files {
                let b = std::fs::read(base.join(&x.path)).unwrap();
                assert_eq!(fingerprint(&b), x.sha256, "{}", x.path);
                let families = Fonts::empty().load(b).unwrap();
                assert!(families.contains(&f.family), "{}: {families:?}", x.path);
            }
        }
    }

    /// Really downloads a family and leaves it imported.
    #[tokio::test]
    #[ignore]
    async fn downloads_live() {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(crate::state::Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        let l = download(&s, "domine").await.unwrap();
        assert!(l.downloaded);
        assert!(s
            .design
            .fonts()
            .unwrap()
            .iter()
            .any(|x| x.families.contains(&"Domine".to_string())));
        assert!(dir
            .path()
            .join("data/fuentes/licencias/domine-OFL.txt")
            .exists());
    }
}
