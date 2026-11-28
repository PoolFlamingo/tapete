//! **El aspecto de los dados y la moneda** de quien juega: color propio (o el
//! del jugador), color de los números, acabado, una imagen propia y el metal
//! de la moneda. Es solo pintura: el resultado de cada tirada lo sigue
//! decidiendo el motor. Va en `app_settings` (`mesa.dados`); la imagen se
//! prepara al importarla (un cuadrado de `LADO_IMAGEN` px, recortado del
//! centro) y se guarda en el almacén de blobs, protegida del borrado en
//! `blob_refs` (`owner_kind = 'mesa'`, `owner_id = 'dados'`, como el tapete).
//! A la pantalla llega como `data:` URL: así el lienzo de WebGL puede usarla
//! de textura sin que el esquema `pbimg:` lo «manche» (otro origen).

use base64::Engine;
use proxy_core::model::ImageOrigin;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::settings;

const KEY: &str = "mesa.dados";
const OWNER: &str = "dados";

/// El lado de la imagen preparada: sobra para una cara de dado.
pub const IMAGE_SIDE: u32 = 256;
/// Como el almacén de blobs: una imagen más grande ni se abre.
const MAX_SIDE: u32 = 12_000;

/// El acabado del dado (se pinta en pantalla; el translúcido solo en 3D).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DiceFinish {
    #[default]
    #[serde(rename = "liso")]
    Smooth,
    #[serde(rename = "nacarado")]
    Pearl,
    #[serde(rename = "marmol")]
    Marble,
    #[serde(rename = "purpurina")]
    Glitter,
    #[serde(rename = "translucido")]
    Translucent,
}

/// El metal de la moneda.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Metal {
    #[default]
    #[serde(rename = "oro")]
    Gold,
    #[serde(rename = "plata")]
    Silver,
    #[serde(rename = "cobre")]
    Copper,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DiceLook {
    /// `#rrggbb`; sin él, el color del jugador.
    pub color: Option<String>,
    /// `#rrggbb` de los números y símbolos.
    #[serde(rename = "numeros")]
    pub numbers: String,
    #[serde(rename = "acabado")]
    pub finish: DiceFinish,
    /// La huella de la imagen propia ya preparada; tapa el color y el acabado.
    #[serde(rename = "imagen")]
    pub image: Option<String>,
    #[serde(rename = "moneda")]
    pub coin: Metal,
}

impl Default for DiceLook {
    fn default() -> Self {
        Self {
            color: None,
            numbers: "#ffffff".into(),
            finish: DiceFinish::Smooth,
            image: None,
            coin: Metal::Gold,
        }
    }
}

/// El aspecto y su imagen lista para pintar.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiceLookView {
    #[serde(rename = "aspecto")]
    pub look: DiceLook,
    /// `data:image/jpeg;base64,…`, si hay imagen propia y sigue en el almacén.
    #[serde(rename = "imagen")]
    pub image: Option<String>,
}

fn is_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}

fn bad_color() -> AppError {
    AppError::new(ErrorCode::InvalidInput).with("motivo", "color")
}

/// El aspecto guardado (o el de fábrica).
pub fn read(state: &AppState) -> AppResult<DiceLook> {
    Ok(settings::get(&state.db, KEY)?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default())
}

/// El aspecto con su imagen para la pantalla. Si la imagen ya no está en el
/// almacén, sale sin ella (el aspecto guardado no cambia).
pub fn view(state: &AppState) -> AppResult<DiceLookView> {
    let look = read(state)?;
    let image = look
        .image
        .as_deref()
        .and_then(|h| state.read_blob(h).ok())
        .map(|(bytes, _)| {
            format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            )
        });
    Ok(DiceLookView { look, image })
}

/// Guarda el aspecto (comprobando los colores y que la imagen exista) y
/// protege su imagen del borrado.
pub fn save(state: &AppState, a: &DiceLook) -> AppResult<()> {
    let a = DiceLook {
        color: a.color.as_ref().map(|c| c.to_ascii_lowercase()),
        numbers: a.numbers.to_ascii_lowercase(),
        ..a.clone()
    };
    if !is_color(&a.numbers) || a.color.as_deref().is_some_and(|c| !is_color(c)) {
        return Err(bad_color());
    }
    if let Some(h) = &a.image {
        state.read_blob(h)?;
    }
    {
        // La conexión se suelta antes de `settings::set`, que la vuelve a pedir.
        let c = state.db.conn()?;
        c.execute(
            "DELETE FROM blob_refs WHERE owner_kind = 'mesa' AND owner_id = ?1",
            [OWNER],
        )?;
        if let Some(h) = &a.image {
            c.execute(
                "INSERT OR IGNORE INTO blob_refs (owner_kind, owner_id, blob) VALUES ('mesa', ?1, ?2)",
                (OWNER, h),
            )?;
        }
    }
    let j = serde_json::to_string(&a)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    settings::set(&state.db, KEY, &j)
}

/// Prepara una imagen del equipo para los dados (el cuadrado del centro a
/// `LADO_IMAGEN` px, en JPEG) y la mete en el almacén. Devuelve su huella.
pub fn import_image(state: &AppState, path: &std::path::Path) -> AppResult<String> {
    import_image_bytes(state, &std::fs::read(path)?)
}

/// Lo más que se lee de la imagen de los dados (el selector de Android da una
/// URI, no una ruta que medir antes).
pub const IMAGE_CAP: u64 = 128 * 1024 * 1024;

/// Como [`importar_imagen`], con la imagen ya leída (de una ruta o de un
/// `content://`).
pub fn import_image_bytes(state: &AppState, bytes: &[u8]) -> AppResult<String> {
    let info = proxy_core::imaging::probe::probe(bytes)?;
    if info.width > MAX_SIDE || info.height > MAX_SIDE {
        return Err(AppError::new(ErrorCode::Image).with("motivo", "too_large"));
    }
    let img = proxy_core::imaging::decode::decode(bytes)?;
    let side = img.width().min(img.height()).max(1);
    let square = image::imageops::crop_imm(
        &img,
        (img.width() - side) / 2,
        (img.height() - side) / 2,
        side,
        side,
    )
    .to_image();
    let list = image::imageops::resize(
        &square,
        IMAGE_SIDE,
        IMAGE_SIDE,
        image::imageops::FilterType::Triangle,
    );
    let jpg = proxy_core::imaging::encode::jpeg(&list, 90)?;
    Ok(state
        .blobs
        .put_bytes(&state.db, &jpg, ImageOrigin::Upload)?
        .blob)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Paths;

    fn state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        (dir, s)
    }

    fn refs(s: &AppState) -> Vec<String> {
        let c = s.db.conn().unwrap();
        let mut q = c
            .prepare("SELECT blob FROM blob_refs WHERE owner_kind = 'mesa' AND owner_id = 'dados'")
            .unwrap();
        let v = q
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        v
    }

    #[test]
    fn nothing_saved_gives_factory_look() {
        let (_d, s) = state();
        assert_eq!(read(&s).unwrap(), DiceLook::default());
        assert_eq!(view(&s).unwrap().image, None);
    }

    #[test]
    fn colors_are_checked() {
        let (_d, s) = state();
        let bad = DiceLook {
            color: Some("rojo".into()),
            ..DiceLook::default()
        };
        assert_eq!(save(&s, &bad).unwrap_err().code, ErrorCode::InvalidInput);
        let good = DiceLook {
            color: Some("#AA00ff".into()),
            numbers: "#000000".into(),
            finish: DiceFinish::Marble,
            coin: Metal::Copper,
            image: None,
        };
        save(&s, &good).unwrap();
        let read_back = read(&s).unwrap();
        assert_eq!(read_back.color.as_deref(), Some("#aa00ff"));
        assert_eq!(read_back.finish, DiceFinish::Marble);
    }

    #[test]
    fn image_is_squared_and_protected() {
        let (dir, s) = state();
        let path = dir.path().join("foto.png");
        image::RgbaImage::from_pixel(600, 300, image::Rgba([200, 30, 30, 255]))
            .save(&path)
            .unwrap();
        let h = import_image(&s, &path).unwrap();
        let (bytes, _) = s.read_blob(&h).unwrap();
        let img = proxy_core::imaging::decode::decode(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (IMAGE_SIDE, IMAGE_SIDE));

        let a = DiceLook {
            image: Some(h.clone()),
            ..DiceLook::default()
        };
        save(&s, &a).unwrap();
        assert_eq!(refs(&s), vec![h]);
        let v = view(&s).unwrap();
        assert!(v.image.unwrap().starts_with("data:image/jpeg;base64,"));

        // Sin imagen, deja de protegerla.
        save(&s, &DiceLook::default()).unwrap();
        assert!(refs(&s).is_empty());
    }

    #[test]
    fn a_missing_image_is_not_saved() {
        let (_d, s) = state();
        let a = DiceLook {
            image: Some("0".repeat(64)),
            ..DiceLook::default()
        };
        assert!(save(&s, &a).is_err());
    }
}
