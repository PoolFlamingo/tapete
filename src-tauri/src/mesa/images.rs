//! **Las imágenes de la mesa**: la imagen final de cada cara (la misma que
//! iría al PDF), preparada una vez a `ANCHO_MESA` y guardada en
//! `app_cache_dir/mesa/` (caché: si se borra, se vuelve a preparar).
//!
//! - `Propia { sha256 }` → `mesa/<2 hex>/<sha256>.jpg`, por la huella de los
//!   bytes del JPEG (lo que viaja a los demás en la Fase E).
//! - `Scryfall { id, cara }` → `mesa/s/<id>-<cara>.jpg`: sin retoques; los
//!   demás la bajan de `cards.scryfall.io` (la `url`).
//!
//! La pantalla las pide por `pbimg://…/m/<sha256>/<ancho>` y
//! `/m/s/<id>/<cara>/<ancho>`, reducidas a los `ANCHOS` de siempre.

use std::path::{Path, PathBuf};

use image::RgbaImage;
use mesa::model::ImageRef;
use sha2::{Digest, Sha256};

use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::blobs::{es_huella, escribir_atomico};

/// El ancho al que se prepara cada cara (como el PNG de Scryfall).
pub const TABLE_WIDTH: u32 = 745;
const QUALITY: u8 = 85;

pub fn folder(state: &AppState) -> PathBuf {
    state.paths.cache.join("mesa")
}

pub fn custom_path(state: &AppState, sha: &str) -> PathBuf {
    custom_path_in(&folder(state), sha)
}

/// Donde se guarda la copia de una imagen de una partida del historial (no es
/// caché: la repetición la necesita y las de los demás no se pueden rehacer).
fn history_path(state: &AppState, sha: &str) -> PathBuf {
    custom_path_in(&state.paths.data.join("partidas").join("imagenes"), sha)
}

/// Copia (si no están ya) las imágenes de una partida que pasa al historial.
/// Lo que no esté en la caché se salta: no se puede hacer nada mejor.
pub fn save_for_history(state: &AppState, shas: &[String]) {
    for sha in shas.iter().filter(|s| es_huella(s)) {
        let destination = history_path(state, sha);
        if destination.exists() {
            continue;
        }
        if let Ok(b) = std::fs::read(custom_path(state, sha)) {
            if let Err(e) = escribir_atomico(&destination, &b) {
                tracing::warn!(codigo = ?e.code, "no se pudo guardar una imagen de la partida");
            }
        }
    }
}

/// Si una imagen propia se puede enseñar sin red: está en la caché o en la
/// copia del historial.
pub fn available(state: &AppState, sha: &str) -> bool {
    es_huella(sha) && (custom_path(state, sha).exists() || history_path(state, sha).exists())
}

/// Las impresiones de Scryfall (`OrigenCarta.scryfall_id`) de las cartas de
/// estas partidas que tienen alguna cara propia que no se puede enseñar: la
/// repetición las pinta con su original en vez de con un reverso. Las cartas
/// sin vínculo no tienen nada mejor que enseñar.
pub fn missing_images_of(state: &AppState, games: &[&mesa::model::Game]) -> Vec<String> {
    missing_images_with(games, |sha| available(state, sha))
}

/// `sin_imagen` con la pregunta de si una imagen está (para probarla sin disco).
fn missing_images_with(
    games: &[&mesa::model::Game],
    is_present: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut ids: Vec<String> = games
        .iter()
        .flat_map(|p| p.cards.values())
        .filter_map(|c| {
            let id = c.origin.scryfall_id.as_ref()?;
            let is_missing = c.origin.faces.iter().any(|r| match r {
                ImageRef::Custom { sha256, .. } => !is_present(sha256),
                _ => false,
            });
            (is_missing && is_scryfall_id(id)).then(|| id.clone())
        })
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Borra la copia de una imagen que ya no usa ninguna partida del historial.
pub fn forget_from_history(state: &AppState, sha: &str) {
    if es_huella(sha) {
        let _ = std::fs::remove_file(history_path(state, sha));
    }
}

pub fn scryfall_path(state: &AppState, id: &str, face: u8) -> PathBuf {
    scryfall_path_in(&folder(state), id, face)
}

/// `ruta_propia` dentro de la carpeta de la mesa `carpeta`.
pub fn custom_path_in(folder: &Path, sha: &str) -> PathBuf {
    let two = sha.get(..2).unwrap_or("00");
    folder.join(two).join(format!("{sha}.jpg"))
}

pub fn scryfall_path_in(folder: &Path, id: &str, face: u8) -> PathBuf {
    folder.join("s").join(format!("{id}-{face}.jpg"))
}

/// Un id de Scryfall (un uuid): solo hexadecimal y guiones.
pub fn is_scryfall_id(s: &str) -> bool {
    s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// Guarda una imagen ya pintada y devuelve su referencia.
pub fn save_custom(state: &AppState, img: &RgbaImage) -> AppResult<ImageRef> {
    let jpg = proxy_core::imaging::encode::jpeg(img, QUALITY)?;
    let sha: String = Sha256::digest(&jpg)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let path = custom_path(state, &sha);
    if !path.exists() {
        escribir_atomico(&path, &jpg)?;
    }
    Ok(ImageRef::Custom {
        sha256: sha,
        width: img.width(),
        height: img.height(),
    })
}

/// Guarda la imagen de una carta de Scryfall sin retoques.
pub fn save_scryfall(state: &AppState, id: &str, face: u8, img: &RgbaImage) -> AppResult<()> {
    save_scryfall_in(&folder(state), id, face, img)
}

/// Lo mismo, dentro de la carpeta de la mesa `carpeta`.
pub fn save_scryfall_in(folder: &Path, id: &str, face: u8, img: &RgbaImage) -> AppResult<()> {
    let jpg = proxy_core::imaging::encode::jpeg(img, QUALITY)?;
    escribir_atomico(&scryfall_path_in(folder, id, face), &jpg)
}

/// Lo ya preparado de una cara, por su clave (lo que la hace única: la
/// huella del diseño o la del render).
fn index_path(state: &AppState, key: &str) -> PathBuf {
    folder(state).join("i").join(format!("{key}.json"))
}

pub fn from_index(state: &AppState, key: &str) -> Option<ImageRef> {
    let txt = std::fs::read_to_string(index_path(state, key)).ok()?;
    let r: ImageRef = serde_json::from_str(&txt).ok()?;
    let exists = match &r {
        ImageRef::Custom { sha256, .. } => custom_path(state, sha256).exists(),
        ImageRef::Scryfall { id, face, .. } => scryfall_path(state, id, *face).exists(),
        ImageRef::Generic => true,
    };
    exists.then_some(r)
}

pub fn add_to_index(state: &AppState, key: &str, r: &ImageRef) {
    if let Ok(j) = serde_json::to_vec(r) {
        let _ = escribir_atomico(&index_path(state, key), &j);
    }
}

/// Los anchos que pide el tablero (miniaturas, mano y zonas, la vista grande):
/// se hacen al preparar el deck para que nada aparezca carta a carta.
pub const PREPARED_WIDTHS: [u32; 3] = [146, 244, 488];

/// Deja hechas las reducidas de una cara (si ya estaban, no hace nada). Un
/// fallo no para nada: la pantalla la pedirá y se hará entonces.
pub fn shrink_in_advance(state: &AppState, r: &ImageRef) {
    let img = match r {
        ImageRef::Custom { sha256, .. } => TableImage::Custom(sha256.clone()),
        ImageRef::Scryfall { id, face, .. } => TableImage::Scryfall(id.clone(), *face),
        ImageRef::Generic => return,
    };
    for width in PREPARED_WIDTHS {
        let _ = serve(state, &img, width);
    }
}

/// Qué imagen pide la pantalla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableImage {
    Custom(String),
    Scryfall(String, u8),
}

/// La imagen pedida a ese ancho (de la caché de renders si ya se hizo).
pub fn serve(state: &AppState, img: &TableImage, width: u32) -> AppResult<Vec<u8>> {
    let (origin, name) = match img {
        TableImage::Custom(sha) if es_huella(sha) => {
            let path = custom_path(state, sha);
            // Borrada la caché, la de una partida del historial vuelve de su copia.
            if !path.exists() {
                if let Ok(b) = std::fs::read(history_path(state, sha)) {
                    let _ = escribir_atomico(&path, &b);
                }
            }
            (path, sha.clone())
        }
        TableImage::Scryfall(id, face) if is_scryfall_id(id) => {
            (scryfall_path(state, id, *face), format!("s-{id}-{face}"))
        }
        _ => return Err(AppError::new(ErrorCode::InvalidInput)),
    };
    if width >= TABLE_WIDTH {
        return std::fs::read(&origin)
            .map_err(|_| AppError::new(ErrorCode::NotFound).with("imagen", name));
    }
    let shrunk = state
        .renders_dir()
        .join("m")
        .join(format!("{name}-{width}.jpg"));
    if let Ok(b) = std::fs::read(&shrunk) {
        return Ok(b);
    }
    let bytes = std::fs::read(&origin)
        .map_err(|_| AppError::new(ErrorCode::NotFound).with("imagen", name))?;
    let img = proxy_core::imaging::decode::decode(&bytes)?;
    let height =
        ((u64::from(img.height()) * u64::from(width)) / u64::from(img.width().max(1))) as u32;
    let r = image::imageops::resize(
        &img,
        width,
        height.max(1),
        image::imageops::FilterType::Triangle,
    );
    let out = proxy_core::imaging::encode::jpeg(&r, QUALITY)?;
    let _ = escribir_atomico(&shrunk, &out);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesa::session::tests::{config, test_deck};
    use crate::mesa::session::Session;

    const SCRY: &str = "0000579f-7b35-4ed3-b44c-db2a538066fe";

    #[test]
    fn missing_images_lists_linked_cards_without_custom_image() {
        let mut m = test_deck();
        let own = |sha: &str| ImageRef::Custom {
            sha256: sha.into(),
            width: 745,
            height: 1040,
        };
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        // Vinculada y sin su imagen: sale.
        m.cards[0].origin.faces = vec![own(&a)];
        m.cards[0].origin.scryfall_id = Some(SCRY.into());
        // Vinculada con su imagen: no.
        m.cards[1].origin.faces = vec![own(&b)];
        m.cards[1].origin.scryfall_id = Some("1111579f-7b35-4ed3-b44c-db2a538066fe".into());
        // Sin vínculo: nada mejor que enseñar.
        m.cards[2].origin.faces = vec![own(&a)];
        let s = Session::create(config(), vec![m]).unwrap();
        let ids = missing_images_with(&[s.game(), s.game()], |sha| sha == b);
        assert_eq!(ids, vec![SCRY.to_string()]);
    }
}
