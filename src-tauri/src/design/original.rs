//! **Marcos «Original»**: los marcos de imagen de Card Conjurer (M15 normal,
//! extendido y despejado, máscaras, coronas y cajas de F/R por color). No van
//! en la app ni en el repositorio: se descargan la primera vez que se piden,
//! de una versión fija del repositorio público, y se comprueba la huella de
//! cada fichero. Quedan en `app_data_dir/marcos/original/` como un pack más;
//! si una versión nueva de la app pide imágenes que aún no están, se bajan
//! solas al arrancar (`completar`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use proxy_core::design::pack::{Pack, PackError, ORIGINAL, ORIGINAL_IMAGES};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use super::resources::PackInfo;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::blobs::write_atomic;

/// El id del pack.
pub const ID: &str = "original";
const REPO: &str = "https://raw.githubusercontent.com/Investigamer/cardconjurer";

#[derive(Debug, Deserialize)]
struct ImageList {
    commit: String,
    base: String,
    #[serde(rename = "imagenes")]
    images: BTreeMap<String, String>,
}

fn list() -> AppResult<ImageList> {
    serde_json::from_str(ORIGINAL_IMAGES)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))
}

/// Cómo están los marcos originales.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OriginalInfo {
    /// Están todos y el pack se ha cargado.
    #[serde(rename = "listo")]
    pub ready: bool,
    #[serde(rename = "faltan")]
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
    data.join("marcos").join(ID)
}

/// ¿El fichero está y es el que tiene que ser?
fn matches_hash(path: &Path, sha: &str) -> bool {
    std::fs::read(path).is_ok_and(|b| fingerprint(&b) == sha)
}

fn fingerprint(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// Las imágenes que aún no están bien en disco.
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

/// Reescribe la definición del pack (`pack.json` y sus SVG) en `dir` si la
/// de disco no es la de esta versión de la app. Las imágenes no se tocan.
pub fn refresh_definition(dir: &Path) {
    for (rel, text) in ORIGINAL {
        let path = dir.join(rel);
        if std::fs::read(&path).ok().as_deref() != Some(text.as_bytes()) {
            let _ = write_atomic(&path, text.as_bytes());
        }
    }
}

/// Carga el pack con lo que haya en disco. Si faltan imágenes (las que pide
/// una versión nueva de la app y aún no se han bajado), sin los estilos que
/// las piden: esos caen a los de la casa mientras `completar` las baja. Sin
/// ningún estilo completo, el error del pack entero.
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
    let Some(styles) = def.get("estilos").and_then(Value::as_object) else {
        return whole;
    };
    let with_given = |remaining: Map<String, Value>| {
        let mut d = def.clone();
        d["estilos"] = Value::Object(remaining);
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

/// Al arrancar: si los marcos ya se bajaron (con esta versión de la app o con
/// otra que pedía menos imágenes) y falta alguna, se baja sola. Sin red se
/// queda como está; se vuelve a intentar en el siguiente arranque o al
/// elegirlos.
pub async fn complete(state: &AppState) {
    let dir = folder(state.design.dir());
    // Basta con ver si falta alguna (sin leerlas): la descarga ya comprueba
    // las huellas.
    let Ok(l) = list() else {
        return;
    };
    if !dir.join("pack.json").exists() || l.images.keys().all(|r| dir.join(r).exists()) {
        return;
    }
    if let Err(e) = download(state, &|_, _| {}).await {
        tracing::warn!(codigo = ?e.code, "marcos originales sin completar");
    }
}

/// Escribe la definición del pack y descarga lo que falte. `progreso(hechas,
/// total)` tras cada imagen. Al terminar, el pack queda cargado.
pub async fn download(
    state: &AppState,
    on_progress: &(dyn Fn(u32, u32) + Sync),
) -> AppResult<PackInfo> {
    let data = state.design.dir().to_path_buf();
    let dir = folder(&data);
    // La definición: siempre la de esta versión de la app.
    for (rel, text) in ORIGINAL {
        write_atomic(&dir.join(rel), text.as_bytes())?;
    }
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
            fichero = path.as_str(),
            estado = r.status().as_u16(),
            "red"
        );
        if !r.status().is_success() {
            return Err(crate::error::http_status_error(r.status()));
        }
        let b = r.bytes().await.map_err(crate::error::network_error)?;
        // Lo que llega tiene que ser justo lo esperado.
        if fingerprint(&b) != sha {
            return Err(AppError::new(ErrorCode::Network).with("fichero", path));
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
        refresh_definition(dir.path());
        assert_eq!(std::fs::read_to_string(dir.path().join(rel)).unwrap(), text);
        for (rel, text) in ORIGINAL {
            assert_eq!(
                std::fs::read_to_string(dir.path().join(rel)).unwrap(),
                *text
            );
        }
    }

    /// Un PNG de 1×1 válido.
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
        // Las de una versión anterior: sin el extendido ni su máscara.
        let old_ones = all
            .into_iter()
            .filter(|(r, _)| !r.starts_with("m15/new/extended/") && !r.ends_with("MaskType.png"))
            .collect();
        let p = load(texts.clone(), old_ones).unwrap();
        assert!(p.style("extended").is_err());
        assert!(p.style("classic").is_ok());
        // Sin ninguna, el error de siempre.
        assert!(load(texts, BTreeMap::new()).is_err());
    }

    #[test]
    fn before_download_all_are_missing() {
        let dir = tempfile::tempdir().unwrap();
        let n = list().unwrap().images.len();
        assert_eq!(pending(dir.path()).unwrap().len(), n);
    }

    /// Descarga de verdad y carga el pack: `cargo test --lib original::en_vivo
    /// -- --ignored`.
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
