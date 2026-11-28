//! **Recursos del editor de cartas** en la app: los símbolos de Scryfall
//! (descargados y guardados), las letras y los packs importados por el
//! usuario, el motor de cada hilo y las imágenes del almacén para el render.
//!
//! Todo en `app_data_dir`: `simbolos/` (con `indice.json`), `fuentes/`
//! (`<sha256>.<ext>`) y `marcos/<id>/`.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use image::RgbaImage;
use proxy_core::design::fonts::Fonts;
use proxy_core::design::model::{DesignLang, WritingSystem};
use proxy_core::design::pack::{Pack, PackError};
use proxy_core::design::render::{Engine, ImageSource};
use proxy_core::design::symbols::Symbols;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::client::{CardApi, Scryfall};
use crate::store::blobs::{escribir_atomico, BlobStore};
use crate::store::db::Db;

/// Los símbolos se renuevan si el índice tiene más de 30 días.
const SYMBOLS_EXPIRY: Duration = Duration::from_secs(30 * 24 * 60 * 60);

fn fingerprint(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Una letra importada.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FontInfo {
    /// SHA-256 del fichero.
    pub id: String,
    #[serde(rename = "familias")]
    pub families: Vec<String>,
    pub bytes: u64,
}

/// Un pack de marcos disponible.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PackInfo {
    pub id: String,
    #[serde(rename = "nombre")]
    pub name: String,
    /// `false` para el de la casa (no se puede quitar).
    #[serde(rename = "importado")]
    pub imported: bool,
    #[serde(rename = "estilos")]
    pub styles: Vec<String>,
    /// Los estilos propios del pack (los que no son de serie), para elegirlos.
    #[serde(rename = "estilosPropios")]
    pub pack_styles: Vec<PackStyle>,
    /// Estilo de serie que el pack no trae → el propio con el que se pinta
    /// (`Pack::propio_para`), para que el selector enseñe el de verdad.
    #[serde(rename = "sustitutos")]
    pub substitutes: BTreeMap<String, String>,
    /// De dónde salen sus imágenes, si lo dice.
    #[serde(rename = "origen")]
    pub origin: Option<String>,
}

/// Un estilo propio de un pack de marcos.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PackStyle {
    pub id: String,
    /// El nombre por código de idioma, tal como lo trae el pack (la pantalla
    /// elige el de la interfaz o, si no está, el inglés; si no, el id).
    #[serde(rename = "nombres")]
    pub names: BTreeMap<String, String>,
    /// El de serie del que hereda (y al que se cae sin el pack).
    pub base: proxy_core::design::model::DesignStyle,
    /// Las variantes que se pueden elegir.
    #[serde(rename = "variantes")]
    pub variants: Vec<PackVariant>,
}

/// Una variante de un estilo de pack.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PackVariant {
    pub id: String,
    /// Como `EstiloPropio::nombres`.
    #[serde(rename = "nombres")]
    pub names: BTreeMap<String, String>,
}

/// Cómo están los símbolos.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SymbolsInfo {
    #[serde(rename = "cargados")]
    pub loaded: u32,
    /// Cuándo se descargaron (ms), si se descargaron.
    #[ts(type = "number | null")]
    #[serde(rename = "fecha")]
    pub date: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SymbolIndex {
    #[serde(rename = "fecha")]
    date: i64,
    /// código → fichero
    #[serde(rename = "simbolos")]
    symbols: BTreeMap<String, String>,
}

struct ResourceState {
    symbols: Arc<Symbols>,
    symbols_fingerprint: String,
    symbols_date: Option<i64>,
    packs: BTreeMap<String, Arc<Pack>>,
    fonts: Vec<(FontInfo, Arc<Vec<u8>>)>,
    /// Las letras de japonés, coreano y chino (`letras_cjk`): idioma, su
    /// huella y el fichero.
    cjk: Vec<(DesignLang, String, Arc<Vec<u8>>)>,
}

/// Los recursos compartidos por todos los renders.
pub struct DesignResources {
    dir: PathBuf,
    state: RwLock<ResourceState>,
    /// Sube cada vez que cambian las letras: los motores de cada hilo se
    /// rehacen.
    generation: AtomicU64,
}

/// Lo que necesita un render, ya resuelto.
pub struct ResourceSnapshot {
    pub symbols: Arc<Symbols>,
    pub pack: Arc<Pack>,
    /// Huella de letras + pack + símbolos (entra en la huella del render).
    pub fingerprint: String,
    pub generation: u64,
    /// La huella de cada letra de Asia oriental cargada.
    pub cjk_fingerprints: Vec<(DesignLang, String)>,
}

impl ResourceSnapshot {
    /// La huella de los recursos para un render en `lang`: en japonés,
    /// coreano y chino, también la de su letra (al bajarla, esas cartas se
    /// vuelven a pintar; las demás, no).
    pub fn fingerprint_for(&self, lang: DesignLang) -> String {
        match self.cjk_fingerprints.iter().find(|(l, _)| *l == lang) {
            Some((_, h)) => format!("{}|cjk:{h}", self.fingerprint),
            None => self.fingerprint.clone(),
        }
    }
}

/// Las letras de Asia oriental ya bajadas (`letras-cjk/<código>.ttf`).
fn read_cjk(dir: &Path) -> Vec<(DesignLang, String, Arc<Vec<u8>>)> {
    let mut v = Vec::new();
    for lang in DesignLang::TODOS {
        if matches!(
            lang.writing_system(),
            WritingSystem::Latin | WritingSystem::Cyrillic
        ) {
            continue;
        }
        if let Ok(data) = std::fs::read(dir.join("letras-cjk").join(format!("{}.ttf", lang.code())))
        {
            v.push((lang, fingerprint(&data), Arc::new(data)));
        }
    }
    v
}

fn read_fonts(dir: &Path) -> Vec<(FontInfo, Arc<Vec<u8>>)> {
    let mut v = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir.join("fuentes")) else {
        return v;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        let Ok(data) = std::fs::read(&p) else {
            continue;
        };
        let mut l = Fonts::empty();
        if let Ok(families) = l.load(data.clone()) {
            v.push((
                FontInfo {
                    id: fingerprint(&data),
                    families,
                    bytes: data.len() as u64,
                },
                Arc::new(data),
            ));
        }
    }
    v
}

/// Los ficheros de un pack: los de texto (`pack.json`, SVG) y los PNG.
#[derive(Default)]
struct PackFiles {
    texts: BTreeMap<String, String>,
    images: BTreeMap<String, Arc<Vec<u8>>>,
}

/// Lo que se lee de un pack (y su tope por fichero).
fn file_kind(name: &str) -> Option<(bool, u64)> {
    let ext = name.rsplit('.').next()?.to_ascii_lowercase();
    match ext.as_str() {
        "json" | "svg" => Some((true, 8 << 20)),
        "png" => Some((false, 32 << 20)),
        _ => None,
    }
}

/// Lee los ficheros de una carpeta de pack (ruta relativa → contenido).
fn read_folder(base: &Path) -> AppResult<PackFiles> {
    let mut out = PackFiles::default();
    let mut stack = vec![base.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)?.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let rel = p
                .strip_prefix(base)
                .map_err(|_| AppError::new(ErrorCode::Io))?
                .to_string_lossy()
                .replace('\\', "/");
            match file_kind(&rel) {
                Some((true, _)) => {
                    out.texts.insert(rel, std::fs::read_to_string(&p)?);
                }
                Some((false, _)) => {
                    out.images.insert(rel, Arc::new(std::fs::read(&p)?));
                }
                None => {}
            }
        }
    }
    Ok(out)
}

fn load_pack(f: PackFiles) -> Result<Pack, PackError> {
    Pack::load_with_images(f.texts, f.images)
}

/// Como `cargar_pack`, para el pack de la carpeta `id`: el de los marcos
/// «Original» carga aunque le falten imágenes de una versión nueva.
fn load_pack_for(id: &std::ffi::OsStr, f: PackFiles) -> Result<Pack, PackError> {
    if id == super::original::ID {
        super::original::load(f.texts, f.images)
    } else {
        load_pack(f)
    }
}

fn read_packs(dir: &Path) -> BTreeMap<String, Arc<Pack>> {
    let mut m = BTreeMap::new();
    if let Ok(p) = Pack::factory_default() {
        m.insert("builtin".to_string(), Arc::new(p));
    }
    if let Ok(entries) = std::fs::read_dir(dir.join("marcos")) {
        for e in entries.flatten() {
            // Los marcos «Original» llevan la definición de esta versión de
            // la app (posiciones, capas), aunque se bajaran con otra.
            if e.file_name() == super::original::ID {
                super::original::refresh_definition(&e.path());
            }
            if let Ok(f) = read_folder(&e.path()) {
                if let Ok(p) = load_pack_for(&e.file_name(), f) {
                    m.insert(p.def.id.clone(), Arc::new(p));
                }
            }
        }
    }
    m
}

fn read_symbols(dir: &Path) -> (Symbols, String, Option<i64>) {
    let mut s = Symbols::empty();
    let base = dir.join("simbolos");
    let index: Option<SymbolIndex> = std::fs::read(base.join("indice.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    let Some(index) = index else {
        return (s, "sin-simbolos".into(), None);
    };
    let mut h = Sha256::new();
    for (code, file) in &index.symbols {
        if let Ok(svg) = std::fs::read(base.join(file)) {
            if s.load(code, &svg).is_ok() {
                h.update(code.as_bytes());
                h.update(&svg);
            }
        }
    }
    let digest = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    (s, digest, Some(index.date))
}

fn symbol_file_name(code: &str) -> String {
    let clean: String = code
        .trim_matches(|c| c == '{' || c == '}')
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("{clean}-{}.svg", &fingerprint(code.as_bytes())[..8])
}

fn pack_info(p: &Pack) -> PackInfo {
    PackInfo {
        id: p.def.id.clone(),
        name: p.def.name.clone(),
        imported: p.def.id != "builtin",
        styles: p.def.styles.keys().cloned().collect(),
        pack_styles: p
            .def
            .styles
            .iter()
            .filter(|(id, _)| !proxy_core::design::pack::STOCK_STYLES.contains(&id.as_str()))
            .map(|(id, e)| PackStyle {
                id: id.clone(),
                names: e.name.clone(),
                base: serde_json::from_value(serde_json::Value::String(
                    e.base.clone().unwrap_or_else(|| "classic".into()),
                ))
                .unwrap_or(proxy_core::design::model::DesignStyle::Classic),
                variants: e
                    .variants
                    .iter()
                    .map(|(vid, n)| PackVariant {
                        id: vid.clone(),
                        names: n.clone(),
                    })
                    .collect(),
            })
            .collect(),
        substitutes: proxy_core::design::pack::STOCK_STYLES
            .iter()
            .filter_map(|builtin_style| {
                Some((
                    builtin_style.to_string(),
                    p.substitute_for(builtin_style)?.to_string(),
                ))
            })
            .collect(),
        origin: p.def.origin.clone(),
    }
}

fn pack_error(e: PackError) -> AppError {
    let a = AppError::new(ErrorCode::InvalidInput).with("motivo", "pack_invalido");
    match e {
        PackError::MissingFile(f) => a.with("falta", f),
        PackError::MissingSlot { style, slot } => a.with("estilo", style).with("hueco", slot),
        PackError::MissingStyle(s) => a.with("estilo", s),
        PackError::Color(c) => a.with("color", c),
        PackError::Version(v) => a.with("version", v),
        PackError::Json(j) => a.with("detalle", j),
        PackError::Expression(x) => a.with("expresion", x),
    }
}

impl DesignResources {
    /// Lee lo que haya en disco (sin red).
    pub fn open(data: &Path) -> DesignResources {
        let (symbols, symbols_fingerprint, date) = read_symbols(data);
        DesignResources {
            dir: data.to_path_buf(),
            state: RwLock::new(ResourceState {
                symbols: Arc::new(symbols),
                symbols_fingerprint,
                symbols_date: date,
                packs: read_packs(data),
                fonts: read_fonts(data),
                cjk: read_cjk(data),
            }),
            generation: AtomicU64::new(1),
        }
    }

    fn read(&self) -> AppResult<std::sync::RwLockReadGuard<'_, ResourceState>> {
        self.state
            .read()
            .map_err(|_| AppError::new(ErrorCode::Internal).with("detalle", "recursos"))
    }

    fn write(&self) -> AppResult<std::sync::RwLockWriteGuard<'_, ResourceState>> {
        self.state
            .write()
            .map_err(|_| AppError::new(ErrorCode::Internal).with("detalle", "recursos"))
    }

    /// Lo que necesita un render con el pack pedido (si no existe, el de la
    /// casa; quien llama avisa).
    pub fn snapshot(&self, pack: &str) -> AppResult<ResourceSnapshot> {
        let e = self.read()?;
        let p = e
            .packs
            .get(pack)
            .or_else(|| e.packs.get("builtin"))
            .cloned()
            .ok_or_else(|| AppError::new(ErrorCode::Internal).with("detalle", "sin pack"))?;
        let fonts: Vec<&str> = e.fonts.iter().map(|(i, _)| i.id.as_str()).collect();
        // Los símbolos del pack (si trae) por encima de los de Scryfall.
        let symbols = match &p.symbols {
            Some(custom_symbols) => Arc::new(e.symbols.with_custom(custom_symbols.clone())),
            None => e.symbols.clone(),
        };
        Ok(ResourceSnapshot {
            symbols,
            fingerprint: format!(
                "{}|{}|{}",
                p.fingerprint,
                e.symbols_fingerprint,
                fonts.join(",")
            ),
            pack: p,
            generation: self.generation.load(Ordering::SeqCst),
            cjk_fingerprints: e.cjk.iter().map(|(l, h, _)| (*l, h.clone())).collect(),
        })
    }

    // ── Símbolos ───────────────────────────────────────────────────────────

    pub fn symbols_info(&self) -> AppResult<SymbolsInfo> {
        let e = self.read()?;
        Ok(SymbolsInfo {
            loaded: e.symbols.scryfall_count() as u32,
            date: e.symbols_date,
        })
    }

    /// Descarga los símbolos si faltan o tienen más de 30 días. Sin red, se
    /// queda con lo que haya (no es un error).
    pub async fn ensure_symbols(&self, api: &Scryfall, force: bool) -> AppResult<()> {
        let up_to_date = {
            let e = self.read()?;
            e.symbols_date.is_some_and(|f| {
                let age = crate::store::ahora_ms() - f;
                age >= 0 && (age as u128) < SYMBOLS_EXPIRY.as_millis()
            }) && e.symbols.scryfall_count() > 0
        };
        if up_to_date && !force {
            return Ok(());
        }
        let list = match api.symbology().await {
            Ok(l) if !l.is_empty() => l,
            Ok(_) => return Ok(()),
            Err(e) => {
                tracing::warn!(?e, "símbolos: sin red, se usan los que haya");
                return Ok(());
            }
        };
        let base = self.dir.join("simbolos");
        let mut index = SymbolIndex {
            date: crate::store::ahora_ms(),
            symbols: BTreeMap::new(),
        };
        for s in list {
            let Some(url) = s.svg_uri else { continue };
            let file = symbol_file_name(&s.symbol);
            let path = base.join(&file);
            if !path.exists() || force {
                match api.download(&url).await {
                    Ok(b) => escribir_atomico(&path, &b)?,
                    Err(e) => {
                        tracing::warn!(?e, simbolo = s.symbol, "símbolo sin descargar");
                        continue;
                    }
                }
            }
            index.symbols.insert(s.symbol, file);
        }
        let json = serde_json::to_vec(&index)
            .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
        escribir_atomico(&base.join("indice.json"), &json)?;
        let (s, h, f) = read_symbols(&self.dir);
        let mut e = self.write()?;
        e.symbols = Arc::new(s);
        e.symbols_fingerprint = h;
        e.symbols_date = f;
        Ok(())
    }

    // ── Letras ─────────────────────────────────────────────────────────────

    pub fn fonts(&self) -> AppResult<Vec<FontInfo>> {
        Ok(self.read()?.fonts.iter().map(|(i, _)| i.clone()).collect())
    }

    pub fn import_font(&self, path: &Path) -> AppResult<FontInfo> {
        let data = std::fs::read(path)?;
        // La extensión manda; si no la hay (un `content://` de Android sin
        // nombre), se reconoce por el contenido.
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
            .filter(|e| matches!(e.as_str(), "ttf" | "otf"))
            .or_else(|| {
                if path.extension().is_some() {
                    return None;
                }
                font_extension(&data).map(str::to_string)
            })
            .ok_or_else(|| AppError::new(ErrorCode::Unsupported))?;
        self.import_font_data(data, &ext)
    }

    /// Importa una letra ya leída (`ext`: `ttf` u `otf`).
    pub fn import_font_data(&self, data: Vec<u8>, ext: &str) -> AppResult<FontInfo> {
        let mut l = Fonts::empty();
        let families = l
            .load(data.clone())
            .map_err(|_| AppError::new(ErrorCode::Unsupported))?;
        let id = fingerprint(&data);
        escribir_atomico(&self.dir.join("fuentes").join(format!("{id}.{ext}")), &data)?;
        let info = FontInfo {
            id: id.clone(),
            families,
            bytes: data.len() as u64,
        };
        let mut e = self.write()?;
        if !e.fonts.iter().any(|(i, _)| i.id == id) {
            e.fonts.push((info.clone(), Arc::new(data)));
        }
        self.generation.fetch_add(1, Ordering::SeqCst);
        Ok(info)
    }

    /// Si ya está la letra de Asia oriental de `lang`.
    pub fn has_cjk(&self, lang: DesignLang) -> AppResult<bool> {
        Ok(self.read()?.cjk.iter().any(|(l, _, _)| *l == lang))
    }

    /// Guarda la letra de Asia oriental de `lang` (ya comprobada) y la carga
    /// en los motores.
    pub fn save_cjk(&self, lang: DesignLang, data: Vec<u8>) -> AppResult<()> {
        escribir_atomico(
            &self
                .dir
                .join("letras-cjk")
                .join(format!("{}.ttf", lang.code())),
            &data,
        )?;
        let mut e = self.write()?;
        e.cjk.retain(|(l, _, _)| *l != lang);
        e.cjk.push((lang, fingerprint(&data), Arc::new(data)));
        self.generation.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    pub fn remove_font(&self, id: &str) -> AppResult<()> {
        if let Ok(entries) = std::fs::read_dir(self.dir.join("fuentes")) {
            for e in entries.flatten() {
                if e.file_name().to_string_lossy().starts_with(id) {
                    std::fs::remove_file(e.path())?;
                }
            }
        }
        self.write()?.fonts.retain(|(i, _)| i.id != id);
        self.generation.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    // ── Packs ──────────────────────────────────────────────────────────────

    pub fn packs(&self) -> AppResult<Vec<PackInfo>> {
        Ok(self.read()?.packs.values().map(|p| pack_info(p)).collect())
    }

    /// Importa un pack desde una carpeta o un `.zip`.
    pub fn import_pack(&self, path: &Path) -> AppResult<PackInfo> {
        let files = if path.is_dir() {
            read_folder(path)?
        } else {
            read_zip(path)?
        };
        let p = Pack::load_with_images(files.texts.clone(), files.images.clone())
            .map_err(pack_error)?;
        let id: String = p
            .def
            .id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if id.is_empty() || id == "builtin" {
            return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "pack_id"));
        }
        let destination = self.dir.join("marcos").join(&id);
        if destination.exists() {
            std::fs::remove_dir_all(&destination)?;
        }
        let bytes = files
            .texts
            .iter()
            .map(|(k, v)| (k, v.as_bytes()))
            .chain(files.images.iter().map(|(k, v)| (k, v.as_slice())));
        for (rel, b) in bytes {
            if rel.contains("..") {
                continue;
            }
            escribir_atomico(&destination.join(rel), b)?;
        }
        let info = pack_info(&p);
        self.write()?.packs.insert(id, Arc::new(p));
        Ok(info)
    }

    /// Vuelve a leer de disco el pack `marcos/<id>/` (tras descargarlo).
    pub fn reload_pack(&self, id: &str) -> AppResult<PackInfo> {
        let f = read_folder(&self.dir.join("marcos").join(id))?;
        let p = load_pack_for(id.as_ref(), f).map_err(pack_error)?;
        let info = pack_info(&p);
        self.write()?.packs.insert(id.to_string(), Arc::new(p));
        Ok(info)
    }

    /// La carpeta de datos de los recursos.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn remove_pack(&self, id: &str) -> AppResult<()> {
        if id == "builtin" || id.contains(['/', '\\', '.']) {
            return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "pack_id"));
        }
        let d = self.dir.join("marcos").join(id);
        if d.exists() {
            std::fs::remove_dir_all(d)?;
        }
        self.write()?.packs.remove(id);
        Ok(())
    }

    /// Ejecuta `f` con el motor de este hilo, rehecho si cambiaron las letras.
    pub fn with_engine<R>(&self, f: impl FnOnce(&mut Engine) -> R) -> AppResult<R> {
        let generation = self.generation.load(Ordering::SeqCst);
        let (fonts, cjk) = {
            let e = self.read()?;
            let fonts: Vec<Arc<Vec<u8>>> = e.fonts.iter().map(|(_, d)| d.clone()).collect();
            let cjk: Vec<(DesignLang, Arc<Vec<u8>>)> =
                e.cjk.iter().map(|(l, _, d)| (*l, d.clone())).collect();
            (fonts, cjk)
        };
        // El motor sale de la celda mientras pinta: el reescalado va en
        // paralelo (rayon) y, mientras espera, el hilo puede coger otra carta
        // del mismo trabajo y volver aquí. Con la celda prestada eso era un
        // pánico que dejaba la exportación colgada; así, el de dentro usa
        // otro motor (que se guarda para la próxima vez).
        let cached = MOTORES.with(|cell| {
            let mut v = cell.borrow_mut();
            v.retain(|(g, _)| *g == generation);
            v.pop()
        });
        let mut m = match cached {
            Some((_, m)) => m,
            None => {
                let mut m = Engine::factory_default()
                    .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
                for d in &fonts {
                    let _ = m.fonts.load(d.as_ref().clone());
                }
                for (l, d) in &cjk {
                    let _ = m.fonts.load_cjk(d.as_ref().clone(), l.writing_system());
                }
                m
            }
        };
        let r = f(&mut m);
        MOTORES.with(|cell| cell.borrow_mut().push((generation, m)));
        Ok(r)
    }
}

// Ya es `const`: en Android clippy lo pide igualmente (falso positivo del
// `thread_local!` de ese destino).
thread_local! {
    #[allow(clippy::missing_const_for_thread_local)]
    static MOTORES: RefCell<Vec<(u64, Engine)>> = const { RefCell::new(Vec::new()) };
}

/// `ttf` u `otf` según la cabecera del fichero (`OTTO` = CFF; `0x00010000` y
/// `true`, TrueType).
fn font_extension(data: &[u8]) -> Option<&'static str> {
    match data.get(..4)? {
        b"OTTO" => Some("otf"),
        [0, 1, 0, 0] | b"true" => Some("ttf"),
        _ => None,
    }
}

fn read_zip(path: &Path) -> AppResult<PackFiles> {
    use std::io::Read;
    let f = std::fs::File::open(path)?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| AppError::new(ErrorCode::Unsupported))?;
    let mut contents: Vec<(String, Vec<u8>, bool)> = Vec::new();
    for i in 0..z.len() {
        let mut e = z
            .by_index(i)
            .map_err(|_| AppError::new(ErrorCode::Unsupported))?;
        if e.is_dir() {
            continue;
        }
        let n = e
            .name()
            .map_err(|_| AppError::new(ErrorCode::Unsupported))?
            .replace('\\', "/");
        let Some((text, cap)) = file_kind(&n) else {
            continue;
        };
        if n.contains("..") {
            continue;
        }
        if e.size() > cap {
            return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "pack_grande"));
        }
        let mut b = Vec::new();
        e.read_to_end(&mut b)
            .map_err(|_| AppError::new(ErrorCode::Unsupported))?;
        contents.push((n, b, text));
    }
    // Si todo va dentro de una carpeta, se quita ese prefijo.
    let prefix = contents
        .iter()
        .map(|(n, _, _)| n)
        .find(|n| n.ends_with("pack.json"))
        .map(|n| n.trim_end_matches("pack.json").to_string())
        .unwrap_or_default();
    let mut out = PackFiles::default();
    for (n, b, text) in contents {
        let Some(k) = n.strip_prefix(&prefix) else {
            continue;
        };
        if text {
            let s = String::from_utf8(b).map_err(|_| AppError::new(ErrorCode::Unsupported))?;
            out.texts.insert(k.to_string(), s);
        } else {
            out.images.insert(k.to_string(), Arc::new(b));
        }
    }
    Ok(out)
}

/// Las imágenes del almacén para el render, con una caché pequeña (las
/// ilustraciones pesan: se guardan las últimas 12).
pub struct StoreImages<'a> {
    pub db: &'a Db,
    pub blobs: &'a BlobStore,
    pub cache: &'a ImageCache,
}

type DecodedImages = HashMap<String, Arc<RgbaImage>>;

#[derive(Default)]
pub struct ImageCache {
    m: Mutex<(DecodedImages, VecDeque<String>)>,
}

const MAX_CACHE: usize = 12;

impl ImageSource for StoreImages<'_> {
    fn image(&self, blob: &str) -> Option<Arc<RgbaImage>> {
        if let Ok(g) = self.cache.m.lock() {
            if let Some(i) = g.0.get(blob) {
                return Some(i.clone());
            }
        }
        let (path, _) = self.blobs.locate(self.db, blob).ok()??;
        let bytes = std::fs::read(path).ok()?;
        let img = Arc::new(proxy_core::imaging::decode::decode(&bytes).ok()?);
        if let Ok(mut g) = self.cache.m.lock() {
            g.0.insert(blob.to_string(), img.clone());
            g.1.push_back(blob.to_string());
            while g.1.len() > MAX_CACHE {
                if let Some(v) = g.1.pop_front() {
                    g.0.remove(&v);
                }
            }
        }
        Some(img)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imported_fonts_and_packs() {
        let dir = tempfile::tempdir().unwrap();
        let r = DesignResources::open(dir.path());
        assert_eq!(r.packs().unwrap().len(), 1);
        assert_eq!(r.symbols_info().unwrap().loaded, 0);

        // Una letra OFL de la casa como si fuera importada.
        let ttf = dir.path().join("prueba.ttf");
        std::fs::write(
            &ttf,
            include_bytes!("../../crates/proxy-core/assets/fuentes/Caladea-Regular.ttf"),
        )
        .unwrap();
        let g0 = r.snapshot("builtin").unwrap().generation;
        let info = r.import_font(&ttf).unwrap();
        assert_eq!(info.families, vec!["Caladea".to_string()]);
        assert!(r.snapshot("builtin").unwrap().generation > g0);
        assert!(r.with_engine(|m| m.fonts.has("Caladea")).unwrap());
        // Dentro de otro render en el mismo hilo (rayon, mientras reescala,
        // le da al hilo otra carta del trabajo): otro motor, sin pánico.
        assert!(r
            .with_engine(|_| r.with_engine(|m| m.fonts.has("Caladea")).unwrap())
            .unwrap());
        // Un texto con extensión de letra no vale.
        let fake = dir.path().join("falsa.ttf");
        std::fs::write(&fake, b"hola").unwrap();
        assert_eq!(
            r.import_font(&fake).unwrap_err().code,
            ErrorCode::Unsupported
        );
        // Sin extensión (la copia de un `content://` sin nombre), se reconoce
        // por la cabecera: una letra vale; un texto, no.
        let no_extension = dir.path().join("archivo");
        std::fs::copy(&ttf, &no_extension).unwrap();
        assert!(r.import_font(&no_extension).is_ok());
        std::fs::write(&no_extension, b"hola").unwrap();
        assert_eq!(
            r.import_font(&no_extension).unwrap_err().code,
            ErrorCode::Unsupported
        );
        assert_eq!(font_extension(b"OTTO\0\0"), Some("otf"));
        assert_eq!(font_extension(&[0, 1, 0, 0, 9]), Some("ttf"));
        assert_eq!(font_extension(b"OT"), None);
        // Sobrevive a reabrir.
        let r2 = DesignResources::open(dir.path());
        assert_eq!(r2.fonts().unwrap().len(), 1);
        r2.remove_font(&info.id).unwrap();
        assert!(DesignResources::open(dir.path())
            .fonts()
            .unwrap()
            .is_empty());

        // Un pack: el de la casa con otro id, desde una carpeta.
        let folder = dir.path().join("mipack");
        let builtin_pack = Pack::factory_default().unwrap();
        for (k, v) in &builtin_pack.files {
            let v = if k == "pack.json" {
                v.replacen("\"id\": \"builtin\"", "\"id\": \"mio\"", 1)
            } else {
                v.clone()
            };
            let p = folder.join(k);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, v).unwrap();
        }
        let p = r.import_pack(&folder).unwrap();
        assert_eq!(p.id, "mio");
        assert_eq!(DesignResources::open(dir.path()).packs().unwrap().len(), 2);
        assert!(
            r.snapshot("mio").unwrap().fingerprint != r.snapshot("builtin").unwrap().fingerprint
        );
        r.remove_pack("mio").unwrap();
        assert_eq!(
            r.remove_pack("builtin").unwrap_err().code,
            ErrorCode::InvalidInput
        );
        assert_eq!(DesignResources::open(dir.path()).packs().unwrap().len(), 1);
    }
}
