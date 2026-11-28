//! **Letras de japonés, coreano y chino** para las cartas diseñadas en esos
//! idiomas: Noto Sans JP, KR, SC y TC (OFL) de Google Fonts, de una versión
//! fija de su repositorio y con la huella SHA-256 de cada fichero
//! (`assets/letras-cjk.json`). Pesan de 10 a 18 MB cada una: no van en el
//! instalador; se bajan la primera vez que un deck elige uno de esos idiomas
//! de diseño (o desde el aviso «faltan letras») y se guardan en
//! `<datos de la app>/letras-cjk/<código>.ttf`. Solo la Sans: con la Serif
//! serían el doble.

use proxy_core::design::model::DesignLang;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::blobs::write_atomic;

const CATALOG: &str = include_str!("../../assets/letras-cjk.json");
const REPO: &str = "https://raw.githubusercontent.com/google/fonts";
/// Tope de lo que se lee de una respuesta (la mayor pesa 17,8 MB).
const CAP: usize = 32 << 20;

#[derive(Debug, Clone, Deserialize)]
struct CjkFont {
    lang: DesignLang,
    // `familia` y `bytes` del catálogo son para quien lo lee: la familia la
    // da la letra y el tamaño se comprueba con el tope al bajarla.
    #[serde(rename = "ruta")]
    path: String,
    sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
struct License {
    #[serde(rename = "ruta")]
    path: String,
    sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Catalog {
    commit: String,
    base: String,
    #[serde(rename = "letras")]
    fonts: Vec<CjkFont>,
    #[serde(rename = "licencia")]
    license: License,
}

fn catalog() -> AppResult<Catalog> {
    serde_json::from_str(CATALOG).map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))
}

fn fingerprint(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// Si `lang` necesita una letra que se baja aparte.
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
        estado = r.status().as_u16(),
        "red"
    );
    if !r.status().is_success() {
        return Err(crate::error::http_status_error(r.status()));
    }
    let mut b = Vec::new();
    while let Some(chunk) = r.chunk().await.map_err(crate::error::network_error)? {
        b.extend_from_slice(&chunk);
        if b.len() > CAP {
            return Err(AppError::new(ErrorCode::Network).with("motivo", "tamano"));
        }
    }
    // Lo que llega tiene que ser justo lo esperado.
    if fingerprint(&b) != sha {
        return Err(AppError::new(ErrorCode::Network).with("motivo", "huella"));
    }
    Ok(b)
}

/// Baja (si falta) la letra de `lang` y la carga en los motores. Un idioma
/// que no la necesita no hace nada.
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
        // Los corchetes de `[wght]` van escapados en la URL.
        let path = path.replace('[', "%5B").replace(']', "%5D");
        format!("{REPO}/{}/{}{path}", c.commit, c.base)
    };
    let data = fetch(&http, &url(&l.path), &l.sha256).await?;
    let license = fetch(&http, &url(&c.license.path), &c.license.sha256).await?;
    write_atomic(
        &state
            .design
            .dir()
            .join("letras-cjk")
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

    /// Baja de verdad la letra japonesa: `cargar_cjk` la acepta y tiene los
    /// kana. `cargo test --lib letras_cjk -- --ignored`.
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
        let mut fonts = proxy_core::design::fonts::Fonts::empty();
        fonts
            .load_cjk(b, proxy_core::design::model::WritingSystem::Japanese)
            .unwrap();
        assert!(fonts.has_writing_system(proxy_core::design::model::WritingSystem::Japanese));
    }
}
