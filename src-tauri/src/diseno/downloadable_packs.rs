//! **Packs de marcos descargables** con la definición en el repositorio de
//! packs (`PoolFlamingo/proxy-builder-packs`): el de Balatro. Como los marcos
//! Original (`original.rs`), no van en la app ni en los instaladores: se bajan
//! de un commit fijo y se comprueba el SHA-256 de cada fichero. A diferencia de
//! Original, todo el pack (también `pack.json`) viene del repositorio, junto
//! con sus letras (que se importan como letras propias, con su licencia) y su
//! contenido extra (reversos, fichas, cartas hechas), que va aparte en
//! `app_data_dir/packs-extras/<id>/` para no cargarlo con el pack.
//!
//! El manifiesto (`assets/packs-descargables.json`) lo genera
//! `fuente/manifiesto.py` del repositorio de packs.
//!
//! En desarrollo, `PB_PACKS_LOCAL=<carpeta del repositorio>` lee los ficheros
//! de esa carpeta en vez de la red (comprobando igual cada huella).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use super::resources::PackInfo;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::blobs::escribir_atomico;

const MANIFEST: &str = include_str!("../../assets/packs-descargables.json");

#[derive(Debug, Clone, Deserialize)]
struct Manifest {
    repo: String,
    packs: Vec<DownloadablePack>,
}

#[derive(Debug, Clone, Deserialize)]
struct DownloadablePack {
    id: String,
    #[serde(rename = "nombre")]
    name: String,
    commit: String,
    /// La carpeta del pack dentro del repositorio (`balatro/`).
    #[serde(rename = "carpeta")]
    folder: String,
    /// Los ficheros del pack (ruta dentro de la carpeta → SHA-256).
    #[serde(rename = "ficheros")]
    files: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    #[serde(rename = "letras")]
    fonts: Vec<DownloadableFont>,
    #[serde(default)]
    extras: Vec<Extra>,
}

#[derive(Debug, Clone, Deserialize)]
struct DownloadableFont {
    #[serde(rename = "ruta")]
    path: String,
    sha256: String,
    #[serde(rename = "licencia")]
    license: String,
    #[serde(rename = "licencia_sha256")]
    license_sha256: String,
}

/// Una imagen extra de un pack (reverso, ficha, tierra, carta hecha).
#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Extra {
    #[serde(rename = "ruta")]
    pub path: String,
    #[serde(skip_serializing)]
    #[ts(skip)]
    pub sha256: String,
    #[serde(rename = "tipo")]
    pub kind: ExtraKind,
    #[serde(rename = "nombre")]
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ExtraKind {
    #[serde(rename = "reverso")]
    Back,
    #[serde(rename = "ficha")]
    Token,
    #[serde(rename = "tierra")]
    Land,
    #[serde(rename = "carta")]
    Card,
}

/// Cómo está un pack descargable.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DownloadablePackInfo {
    pub id: String,
    #[serde(rename = "nombre")]
    pub name: String,
    /// Bajado entero y cargado.
    #[serde(rename = "listo")]
    pub ready: bool,
    #[serde(rename = "faltan")]
    pub missing: u32,
    pub total: u32,
    /// Lo que pesa todo (bytes, aproximado).
    #[ts(type = "number")]
    pub bytes: u64,
    /// Lo extra que trae (reversos, fichas…), si está bajado.
    pub extras: Vec<Extra>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PackDownloadProgressEvent {
    pub id: String,
    pub done: u32,
    pub total: u32,
}

fn manifest() -> AppResult<Manifest> {
    serde_json::from_str(MANIFEST)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))
}

fn find_pack(id: &str) -> AppResult<(Manifest, DownloadablePack)> {
    let m = manifest()?;
    let d = m
        .packs
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("pack", id))?;
    Ok((m, d))
}

fn fingerprint(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

fn matches_hash(path: &Path, sha: &str) -> bool {
    std::fs::read(path).is_ok_and(|b| fingerprint(&b) == sha)
}

fn pack_dir(data: &Path, id: &str) -> PathBuf {
    data.join("marcos").join(id)
}

fn extras_dir(data: &Path, id: &str) -> PathBuf {
    data.join("packs-extras").join(id)
}

/// Lo que hay que bajar: (ruta en el repositorio, destino, huella).
fn tasks(data: &Path, d: &DownloadablePack) -> Vec<(String, PathBuf, String)> {
    let mut v: Vec<(String, PathBuf, String)> = d
        .files
        .iter()
        .map(|(r, sha)| (r.clone(), pack_dir(data, &d.id).join(r), sha.clone()))
        .collect();
    v.extend(d.extras.iter().map(|e| {
        (
            e.path.clone(),
            extras_dir(data, &d.id).join(&e.path),
            e.sha256.clone(),
        )
    }));
    v
}

/// Quita de las carpetas del pack lo que su manifiesto ya no tiene (lo de
/// una versión anterior con otras rutas, un `.part` que quedó a medias).
/// Esas carpetas solo las escribe la descarga.
fn remove_leftovers(data: &Path, d: &DownloadablePack) {
    let kept: std::collections::HashSet<PathBuf> = tasks(data, d)
        .into_iter()
        .map(|(_, path, _)| path)
        .collect();
    for root in [pack_dir(data, &d.id), extras_dir(data, &d.id)] {
        prune_dir(&root, &kept);
    }
}

/// Borra lo que no esté en `queda` bajo `dir` (y las carpetas que se queden
/// vacías). Devuelve si `dir` se ha quedado vacía.
fn prune_dir(dir: &Path, kept: &std::collections::HashSet<PathBuf>) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    let mut is_empty = true;
    for e in entries.flatten() {
        let p = e.path();
        let is_folder = e.file_type().is_ok_and(|t| t.is_dir());
        if is_folder {
            if prune_dir(&p, kept) {
                let _ = std::fs::remove_dir(&p);
            } else {
                is_empty = false;
            }
        } else if kept.contains(&p) || std::fs::remove_file(&p).is_err() {
            // Lo que sigue en el manifiesto (o no se ha podido borrar) se queda.
            is_empty = false;
        }
    }
    is_empty
}

fn missing_fonts(state: &AppState, d: &DownloadablePack) -> AppResult<Vec<DownloadableFont>> {
    let owned: std::collections::HashSet<String> =
        state.diseno.fonts()?.into_iter().map(|l| l.id).collect();
    Ok(d.fonts
        .iter()
        .filter(|l| !owned.contains(&l.sha256))
        .cloned()
        .collect())
}

/// ¿Tiene un commit de verdad? Uno pendiente (el repositorio aún no está
/// publicado) solo vale en desarrollo, con `PB_PACKS_LOCAL`.
fn is_published(d: &DownloadablePack) -> bool {
    d.commit.len() == 40 && d.commit.chars().all(|c| c.is_ascii_hexdigit())
}

fn is_available(d: &DownloadablePack) -> bool {
    is_published(d) || (cfg!(debug_assertions) && std::env::var_os("PB_PACKS_LOCAL").is_some())
}

/// Los packs descargables y cómo están.
pub fn list(state: &AppState) -> AppResult<Vec<DownloadablePackInfo>> {
    let mut m = manifest()?;
    m.packs.retain(is_available);
    let data = state.diseno.dir().to_path_buf();
    let loaded: Vec<String> = state.diseno.packs()?.into_iter().map(|p| p.id).collect();
    m.packs
        .iter()
        .map(|d| {
            let t = tasks(&data, d);
            let missing = t
                .iter()
                .filter(|(_, path, sha)| !matches_hash(path, sha))
                .count()
                + missing_fonts(state, d)?.len();
            let total = t.len() + d.fonts.len();
            let ready = missing == 0 && loaded.contains(&d.id);
            let bytes = t
                .iter()
                .filter_map(|(_, path, _)| std::fs::metadata(path).ok())
                .map(|m| m.len())
                .sum();
            Ok(DownloadablePackInfo {
                id: d.id.clone(),
                name: d.name.clone(),
                ready,
                missing: missing as u32,
                total: total as u32,
                bytes,
                extras: if ready { d.extras.clone() } else { Vec::new() },
            })
        })
        .collect()
}

/// Un fichero del repositorio de packs: de la red (lista cerrada) o, en
/// desarrollo con `PB_PACKS_LOCAL`, de esa carpeta.
async fn fetch_remote(
    state: &AppState,
    m: &Manifest,
    d: &DownloadablePack,
    path: &str,
    sha: &str,
) -> AppResult<Vec<u8>> {
    #[cfg(debug_assertions)]
    if let Ok(local) = std::env::var("PB_PACKS_LOCAL") {
        let b = std::fs::read(Path::new(&local).join(&d.folder).join(path))?;
        return check(b, path, sha);
    }
    let url = format!("{}/{}/{}{}", m.repo, d.commit, d.folder, path);
    let b = state
        .externo
        .bajar(&url, crate::fuentes::MAX_IMAGEN)
        .await?;
    check(b, path, sha)
}

fn check(b: Vec<u8>, path: &str, sha: &str) -> AppResult<Vec<u8>> {
    // Lo que llega tiene que ser justo lo esperado.
    if fingerprint(&b) != sha {
        return Err(AppError::new(ErrorCode::Network).with("fichero", path));
    }
    Ok(b)
}

/// Baja lo que falte del pack `id`, importa sus letras y lo carga.
/// `progreso(hechas, total)` tras cada fichero.
pub async fn download(
    state: &AppState,
    id: &str,
    on_progress: &(dyn Fn(u32, u32) + Sync),
) -> AppResult<PackInfo> {
    let (m, d) = find_pack(id)?;
    if !is_available(&d) {
        return Err(AppError::new(ErrorCode::NotFound).with("pack", id));
    }
    let data = state.diseno.dir().to_path_buf();
    let pending: Vec<_> = tasks(&data, &d)
        .into_iter()
        .filter(|(_, path, sha)| !matches_hash(path, sha))
        .collect();
    let fonts = missing_fonts(state, &d)?;
    let total = (pending.len() + fonts.len()) as u32;
    let mut completed = 0;
    on_progress(completed, total);
    for (path, destination, sha) in pending {
        let b = fetch_remote(state, &m, &d, &path, &sha).await?;
        escribir_atomico(&destination, &b)?;
        completed += 1;
        on_progress(completed, total);
    }
    for l in fonts {
        let b = fetch_remote(state, &m, &d, &l.path, &l.sha256).await?;
        let ext = if l.path.ends_with(".otf") {
            "otf"
        } else {
            "ttf"
        };
        state.diseno.import_font_data(b, ext)?;
        let license = fetch_remote(state, &m, &d, &l.license, &l.license_sha256).await?;
        let name = Path::new(&l.path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| id.to_string());
        escribir_atomico(
            &data
                .join("fuentes")
                .join("licencias")
                .join(format!("{name}-LICENCIA.txt")),
            &license,
        )?;
        completed += 1;
        on_progress(completed, total);
    }
    remove_leftovers(&data, &d);
    state.diseno.reload_pack(id)
}

/// Los packs con los que se pintan las cartas de un deck (el de cada carta y
/// el de cada cara con marco propio, tras la colección).
pub fn deck_packs(
    deck: &proxy_core::model::Deck,
    collections: &std::collections::HashMap<String, proxy_core::design::model::Collection>,
) -> std::collections::BTreeSet<String> {
    let mut v = std::collections::BTreeSet::new();
    for d in deck.cards.iter().filter_map(|c| c.design.as_ref()) {
        let e = super::paint::effective_of(d, collections);
        v.insert(e.frame.pack.clone());
        v.extend(e.faces.iter().flatten().map(|c| c.frame.pack.clone()));
    }
    v
}

/// Un pack que piden las cartas, no está y se sabe bajar.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MissingPack {
    pub id: String,
    #[serde(rename = "nombre")]
    pub name: String,
    /// Los marcos «Original» (se bajan con `original_download`); si no, uno
    /// del repositorio de packs (`pack_downloadable_download`).
    pub original: bool,
}

/// De `packs`, los que no están cargados y se saben bajar (los marcos
/// «Original» y los del manifiesto). Sin ellos, las cartas se pintan con los
/// de la casa: la pantalla lo avisa con un botón para bajarlos. Uno importado
/// a mano en otro equipo no sale (no se sabe de dónde bajarlo).
pub fn missing(
    state: &AppState,
    packs: impl IntoIterator<Item = String>,
) -> AppResult<Vec<MissingPack>> {
    let loaded: Vec<String> = state.diseno.packs()?.into_iter().map(|p| p.id).collect();
    let m = manifest()?;
    let mut v: Vec<MissingPack> = Vec::new();
    for id in packs {
        if id == "builtin" || loaded.contains(&id) || v.iter().any(|f| f.id == id) {
            continue;
        }
        if id == super::original::ID {
            v.push(MissingPack {
                name: "Original".into(),
                id,
                original: true,
            });
        } else if let Some(d) = m.packs.iter().find(|d| d.id == id && is_available(d)) {
            v.push(MissingPack {
                id,
                name: d.name.clone(),
                original: false,
            });
        }
    }
    Ok(v)
}

/// Al arrancar: un pack ya bajado cuya versión del manifiesto (la de esta
/// app) trae ficheros nuevos o cambiados se pone al día solo, como los marcos
/// «Original». Uno que nunca se bajó no se toca (si una carta lo pide, la
/// pantalla lo avisa con un botón: [`faltan`]).
pub async fn complete(state: &AppState) {
    let Ok(m) = manifest() else {
        return;
    };
    let data = state.diseno.dir().to_path_buf();
    for d in m.packs.iter().filter(|d| is_available(d)) {
        let dir = pack_dir(&data, &d.id);
        if !dir.join("pack.json").exists() {
            continue;
        }
        // Los del pack, por su huella (pocos y pequeños); los extras, que
        // pesan, basta con que estén (la descarga comprueba la huella).
        let extras = extras_dir(&data, &d.id);
        let up_to_date = d
            .files
            .iter()
            .all(|(r, sha)| matches_hash(&dir.join(r), sha))
            && d.extras.iter().all(|e| extras.join(&e.path).exists());
        if up_to_date {
            continue;
        }
        match download(state, &d.id, &|_, _| {}).await {
            Ok(_) => tracing::info!(pack = d.id, "pack descargable puesto al día"),
            Err(e) => {
                tracing::warn!(pack = d.id, codigo = ?e.code, "pack descargable sin poner al día")
            }
        }
    }
}

/// Los bytes del extra número `indice` del pack (para enseñarlo), si está
/// bajado y su huella cuadra.
pub fn extra_by_index(state: &AppState, id: &str, index: usize) -> AppResult<Vec<u8>> {
    let (_, d) = find_pack(id)?;
    let e = d
        .extras
        .get(index)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("extra", index))?;
    let b = std::fs::read(extras_dir(state.diseno.dir(), id).join(&e.path))?;
    if fingerprint(&b) != e.sha256 {
        return Err(AppError::new(ErrorCode::NotFound).with("extra", index));
    }
    Ok(b)
}

/// Un extra bajado, al almacén de imágenes (para ponerlo de reverso o
/// añadirlo como carta propia).
pub fn use_extra(
    state: &AppState,
    id: &str,
    path: &str,
) -> AppResult<proxy_core::model::FaceImage> {
    let p = extra_path(state, id, path)?;
    let b = std::fs::read(p)?;
    state
        .blobs
        .put_bytes(&state.db, &b, proxy_core::model::ImageOrigin::Upload)
}

/// La ruta en disco de un extra bajado (para usarlo en el deck).
pub fn extra_path(state: &AppState, id: &str, path: &str) -> AppResult<PathBuf> {
    let (_, d) = find_pack(id)?;
    let e = d
        .extras
        .iter()
        .find(|e| e.path == path)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("extra", path))?;
    let p = extras_dir(state.diseno.dir(), id).join(&e.path);
    if !matches_hash(&p, &e.sha256) {
        return Err(AppError::new(ErrorCode::NotFound).with("extra", path));
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses() {
        let m = manifest().unwrap();
        assert!(m.repo.starts_with("https://raw.githubusercontent.com/"));
        for d in &m.packs {
            assert!(d.files.contains_key("pack.json"), "{}", d.id);
            for sha in d.files.values() {
                assert_eq!(sha.len(), 64);
            }
            // La URL de cada fichero pasa la lista cerrada.
            let url = format!("{}/{}/{}pack.json", m.repo, d.commit, d.folder);
            assert!(crate::fuentes::url_permitida(&url).is_ok(), "{url}");
        }
    }

    #[test]
    fn only_known_absent_packs_are_missing() {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(crate::state::Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        let f = missing(
            &s,
            [
                "builtin",
                "original",
                "balatro",
                "balatro",
                "importado-a-mano",
            ]
            .map(String::from),
        )
        .unwrap();
        let ids: Vec<_> = f.iter().map(|p| (p.id.as_str(), p.original)).collect();
        assert_eq!(ids, [("original", true), ("balatro", false)]);
        assert_eq!(f[1].name, "Balatro");
    }

    #[test]
    fn mismatched_hash_is_rejected() {
        let e = check(b"hola".to_vec(), "x.png", &"0".repeat(64)).unwrap_err();
        assert_eq!(e.code, ErrorCode::Network);
        assert!(check(b"hola".to_vec(), "x.png", &fingerprint(b"hola")).is_ok());
    }

    #[test]
    fn previous_version_leftovers_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        let (_, mut d) = find_pack("balatro").unwrap();
        d.files = [("pack.json".to_string(), "x".to_string())].into();
        d.extras.truncate(1);
        let pack = pack_dir(data, "balatro");
        let extras = extras_dir(data, "balatro");
        let extra = extras.join(&d.extras[0].path);
        for f in [
            pack.join("pack.json"),
            pack.join("capas/viejo.png"),
            pack.join("layers/joker/a.png.part"),
            extra.clone(),
            extras.join("extras/reversos/viejo.png"),
        ] {
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, b"x").unwrap();
        }
        remove_leftovers(data, &d);
        assert!(pack.join("pack.json").exists());
        assert!(extra.exists());
        assert!(!pack.join("capas").exists());
        assert!(!pack.join("layers").exists());
        assert!(!extras.join("extras/reversos").exists());
    }

    /// Baja de verdad el Balatro del repositorio de packs, con sus letras y
    /// extras, y comprueba que carga con sus estilos propios:
    /// `cargo test --lib descargables::tests::balatro_en_vivo -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn balatro_live() {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(crate::state::Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        let info = download(&s, "balatro", &|completed, total| {
            if completed % 50 == 0 || completed == total {
                println!("{completed}/{total}");
            }
        })
        .await
        .unwrap();
        assert_eq!(info.pack_styles.len(), 7, "{:?}", info.pack_styles);
        // Una carta con un estilo de serie se pinta con un marco del pack,
        // nunca con el de la casa.
        assert_eq!(info.substitutes["classic"], "joker");
        assert_eq!(info.substitutes["borderless"], "joker");
        assert_eq!(info.substitutes["fullArt"], "tierra");
        let (_, d) = find_pack("balatro").unwrap();
        for e in &d.extras {
            assert!(extra_path(&s, "balatro", &e.path).is_ok(), "{}", e.path);
        }
        assert!(s
            .diseno
            .fonts()
            .unwrap()
            .iter()
            .any(|l| l.families.iter().any(|f| f.contains("m6x11"))));
        // Una segunda vez no baja nada.
        let total = std::sync::atomic::AtomicU32::new(u32::MAX);
        download(&s, "balatro", &|_, t| {
            total.store(t, std::sync::atomic::Ordering::Relaxed)
        })
        .await
        .unwrap();
        assert_eq!(total.into_inner(), 0);
    }
}
