//! **Japanese, Korean and Chinese fonts** for the cards designed in those languages: Noto Sans JP,
//! KR, SC and TC (OFL) from Google Fonts, from a fixed version of their repository and with the
//! SHA-256 of each file (`assets/cjk-fonts.json`). They weigh 10 to 18 MB each: they do not go in
//! the installer; they are downloaded the first time a deck picks one of those design languages (or
//! from the "fonts missing" notice) and are saved in `<app data>/cjk-fonts/<code>.ttf`. Only the
//! Sans: with the Serif it would be twice as much.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use tapete_core::design::model::DesignLang;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::blobs::write_atomic;

const CATALOG: &str = include_str!("../../assets/cjk-fonts.json");
const REPO: &str = "https://raw.githubusercontent.com/google/fonts";
/// Cap on what is read from a response (the largest weighs 17.8 MB).
const CAP: usize = 32 << 20;

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct CjkFont {
    lang: DesignLang,
    // `family` and `bytes` in the catalog are for whoever reads it: the family is given by the
    // font and the size is checked against the cap when downloading it.
    #[serde(alias = "ruta")]
    path: String,
    sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct License {
    #[serde(alias = "ruta")]
    path: String,
    sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Catalog {
    commit: String,
    base: String,
    #[serde(alias = "letras")]
    fonts: Vec<CjkFont>,
    #[serde(alias = "licencia")]
    license: License,
}

pub(crate) fn catalog() -> AppResult<Catalog> {
    serde_json::from_str(CATALOG).map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))
}

fn fingerprint(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// Whether `lang` needs a font that is downloaded separately.
pub fn needs(lang: DesignLang) -> bool {
    catalog().is_ok_and(|c| c.fonts.iter().any(|l| l.lang == lang))
}

async fn fetch(http: &reqwest::Client, url: &str, sha: &str) -> AppResult<Vec<u8>> {
    let mut r = http
        .get(url)
        .send()
        .await
        .map_err(crate::error::network_error)?;
    tracing::info!(
        host = "raw.githubusercontent.com",
        status = r.status().as_u16(),
        "network"
    );
    if !r.status().is_success() {
        return Err(crate::error::http_status_error(r.status()));
    }
    let mut b = Vec::new();
    while let Some(chunk) = r.chunk().await.map_err(crate::error::network_error)? {
        b.extend_from_slice(&chunk);
        if b.len() > CAP {
            return Err(AppError::new(ErrorCode::Network).with("reason", "size"));
        }
    }
    // What arrives has to be exactly what is expected.
    if fingerprint(&b) != sha {
        return Err(AppError::new(ErrorCode::Network).with("reason", "fingerprint"));
    }
    Ok(b)
}

/// Downloads (if missing) the font for `lang` and loads it into the engines. A language that does
/// not need it does nothing.
pub async fn download(state: &AppState, lang: DesignLang) -> AppResult<()> {
    let c = catalog()?;
    let Some(l) = c.fonts.iter().find(|l| l.lang == lang) else {
        return Ok(());
    };
    if state.design.has_cjk(lang)? {
        return Ok(());
    }
    let http = crate::tls::reqwest(reqwest::Client::builder())
        .user_agent(crate::tls::USER_AGENT)
        .build()
        .map_err(crate::error::network_error)?;
    let url = |path: &str| {
        // The brackets of `[wght]` go escaped in the URL.
        let path = path.replace('[', "%5B").replace(']', "%5D");
        format!("{REPO}/{}/{}{path}", c.commit, c.base)
    };
    let data = fetch(&http, &url(&l.path), &l.sha256).await?;
    let license = fetch(&http, &url(&c.license.path), &c.license.sha256).await?;
    write_atomic(
        &crate::data_folders::folder(state.design.dir(), crate::data_folders::CJK_FONTS)
            .join("Noto-CJK-OFL.txt"),
        &license,
    )?;
    state.design.save_cjk(lang, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_the_four_asian_languages() {
        let c = catalog().unwrap();
        assert_eq!(c.commit.len(), 40);
        let langs: Vec<DesignLang> = c.fonts.iter().map(|l| l.lang).collect();
        assert_eq!(
            langs,
            [
                DesignLang::Ja,
                DesignLang::Ko,
                DesignLang::Zhs,
                DesignLang::Zht
            ]
        );
        for l in &c.fonts {
            assert_eq!(l.sha256.len(), 64);
            assert!(l.path.ends_with(".ttf") && !l.path.contains(".."));
        }
        assert!(needs(DesignLang::Ja) && !needs(DesignLang::Ru));
    }

    /// Really downloads the Japanese font: `load_cjk` accepts it and it has the kana. `cargo test
    /// --lib cjk_fonts -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn downloads_japanese_font() {
        let c = catalog().unwrap();
        let l = &c.fonts[0];
        let http = crate::tls::reqwest(reqwest::Client::builder())
            .user_agent("Tapete-test")
            .build()
            .unwrap();
        let url = format!(
            "{REPO}/{}/{}{}",
            c.commit,
            c.base,
            l.path.replace('[', "%5B").replace(']', "%5D")
        );
        let b = fetch(&http, &url, &l.sha256).await.unwrap();
        let mut fonts = tapete_core::design::fonts::Fonts::empty();
        fonts
            .load_cjk(b, tapete_core::design::model::WritingSystem::Japanese)
            .unwrap();
        assert!(fonts.has_writing_system(tapete_core::design::model::WritingSystem::Japanese));
    }
}
