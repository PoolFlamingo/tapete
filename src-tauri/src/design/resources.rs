//! **Card editor resources** in the app: the Scryfall symbols (downloaded and saved), the fonts and
//! packs imported by the user, the engine of each thread and the images from the store for the
//! render.
//!
//! All in `app_data_dir`: `symbols/` (with `index.json`), `fonts/` (`<sha256>.<ext>`) and
//! `frames/<id>/`.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tapete_core::design::fonts::Fonts;
use tapete_core::design::model::{DesignLang, WritingSystem};
use tapete_core::design::pack::{Pack, PackError};
use tapete_core::design::render::{Engine, ImageSource};
use tapete_core::design::symbols::Symbols;
use ts_rs::TS;

use crate::data_folders;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::client::{CardApi, Scryfall};
use crate::store::blobs::{write_atomic, BlobStore};
use crate::store::db::Db;

/// The symbols are refreshed if the index is more than 30 days old.
const SYMBOLS_EXPIRY: Duration = Duration::from_secs(30 * 24 * 60 * 60);

fn fingerprint(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// An imported font.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FontInfo {
    /// SHA-256 of the file.
    pub id: String,
    pub families: Vec<String>,
    pub bytes: u64,
}

/// An available frame pack.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PackInfo {
    pub id: String,
    pub name: String,
    /// `false` for the house one (it cannot be removed).
    pub imported: bool,
    pub styles: Vec<String>,
    /// The pack's own styles (those that are not built in), for picking them.
    pub pack_styles: Vec<PackStyle>,
    /// Built-in style the pack does not bring → the own one it is painted with
    /// (`Pack::substitute_for`), so that the selector shows the real one.
    pub substitutes: BTreeMap<String, String>,
    /// Where its images come from, if it says so.
    pub origin: Option<String>,
}

/// An own style of a frame pack.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PackStyle {
    pub id: String,
    /// Other ids it answers to: a deck saved with one of them uses this style (the styles
    /// Tapete's own packs renamed).
    pub other_ids: Vec<String>,
    /// The name by language code, as the pack brings it (the frontend picks that of the interface
    /// or, if it is not there, English; otherwise, the id).
    pub names: BTreeMap<String, String>,
    /// The built-in one it inherits from (and the one it falls back to without the pack).
    pub base: tapete_core::design::model::DesignStyle,
    /// The variants that can be picked.
    pub variants: Vec<PackVariant>,
}

/// A variant of a pack style.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PackVariant {
    pub id: String,
    /// Like `PackStyle::names`.
    pub names: BTreeMap<String, String>,
}

/// The state of the symbols.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SymbolsInfo {
    pub loaded: u32,
    /// When they were downloaded (ms), if they were downloaded.
    #[ts(type = "number | null")]
    pub date: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct SymbolIndex {
    #[serde(alias = "fecha")]
    pub(crate) date: i64,
    /// code → file
    #[serde(alias = "simbolos")]
    pub(crate) symbols: BTreeMap<String, String>,
}

struct ResourceState {
    symbols: Arc<Symbols>,
    symbols_fingerprint: String,
    symbols_date: Option<i64>,
    packs: BTreeMap<String, Arc<Pack>>,
    fonts: Vec<(FontInfo, Arc<Vec<u8>>)>,
    /// The Japanese, Korean and Chinese fonts (`cjk_fonts`): language, its hash and the file.
    cjk: Vec<(DesignLang, String, Arc<Vec<u8>>)>,
}

/// The resources shared by all renders.
pub struct DesignResources {
    dir: PathBuf,
    state: RwLock<ResourceState>,
    /// Goes up every time the fonts change: the engines of each thread are rebuilt.
    generation: AtomicU64,
}

/// What a render needs, already resolved.
pub struct ResourceSnapshot {
    pub symbols: Arc<Symbols>,
    pub pack: Arc<Pack>,
    /// Hash of fonts + pack + symbols (it goes into the render fingerprint).
    pub fingerprint: String,
    pub generation: u64,
    /// The hash of every East Asian font loaded.
    pub cjk_fingerprints: Vec<(DesignLang, String)>,
}

impl ResourceSnapshot {
    /// The resource fingerprint for a render in `lang`: in Japanese, Korean and Chinese, also that
    /// of its font (when it is downloaded, those cards are painted again; the others are not).
    pub fn fingerprint_for(&self, lang: DesignLang) -> String {
        match self.cjk_fingerprints.iter().find(|(l, _)| *l == lang) {
            Some((_, h)) => format!("{}|cjk:{h}", self.fingerprint),
            None => self.fingerprint.clone(),
        }
    }
}

/// The East Asian fonts already downloaded (`cjk-fonts/<code>.ttf`).
fn read_cjk(dir: &Path) -> Vec<(DesignLang, String, Arc<Vec<u8>>)> {
    let mut v = Vec::new();
    for lang in DesignLang::ALL {
        if matches!(
            lang.writing_system(),
            WritingSystem::Latin | WritingSystem::Cyrillic
        ) {
            continue;
        }
        if let Ok(data) = std::fs::read(
            data_folders::folder(dir, data_folders::CJK_FONTS).join(format!("{}.ttf", lang.code())),
        ) {
            v.push((lang, fingerprint(&data), Arc::new(data)));
        }
    }
    v
}

fn read_fonts(dir: &Path) -> Vec<(FontInfo, Arc<Vec<u8>>)> {
    let mut v = Vec::new();
    let Ok(entries) = std::fs::read_dir(data_folders::folder(dir, data_folders::FONTS)) else {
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

/// The files of a pack: the text ones (`pack.json`, SVG) and the PNGs.
#[derive(Default)]
struct PackFiles {
    texts: BTreeMap<String, String>,
    images: BTreeMap<String, Arc<Vec<u8>>>,
}

/// What is read from a pack (and its cap per file).
fn file_kind(name: &str) -> Option<(bool, u64)> {
    let ext = name.rsplit('.').next()?.to_ascii_lowercase();
    match ext.as_str() {
        "json" | "svg" => Some((true, 8 << 20)),
        "png" => Some((false, 32 << 20)),
        _ => None,
    }
}

/// Reads the files of a pack folder (relative path → content).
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

/// Like `load_pack`, for the pack in folder `id`: that of the "Original" frames loads even if
/// images of a new version are missing.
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
    if let Ok(entries) = std::fs::read_dir(data_folders::folder(dir, data_folders::FRAMES)) {
        for e in entries.flatten() {
            // The "Original" frames use the definition of this version of the app (positions,
            // layers), even if they were downloaded with another one.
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
    let base = data_folders::folder(dir, data_folders::SYMBOLS);
    let index: Option<SymbolIndex> = std::fs::read(base.join("index.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    let Some(index) = index else {
        return (s, "no-symbols".into(), None);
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
            .filter(|(id, _)| !tapete_core::design::pack::STOCK_STYLES.contains(&id.as_str()))
            .map(|(id, e)| PackStyle {
                id: id.clone(),
                other_ids: p
                    .other_style_id(id)
                    .filter(|other| !p.def.styles.contains_key(*other))
                    .map(str::to_string)
                    .into_iter()
                    .collect(),
                names: e.name.clone(),
                base: serde_json::from_value(serde_json::Value::String(
                    e.base.clone().unwrap_or_else(|| "classic".into()),
                ))
                .unwrap_or(tapete_core::design::model::DesignStyle::Classic),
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
        substitutes: tapete_core::design::pack::STOCK_STYLES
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
    let a = AppError::new(ErrorCode::InvalidInput).with("reason", "invalid_pack");
    match e {
        PackError::MissingFile(f) => a.with("missing", f),
        PackError::MissingSlot { style, slot } => a.with("style", style).with("slot", slot),
        PackError::MissingStyle(s) => a.with("style", s),
        PackError::Color(c) => a.with("color", c),
        PackError::Version(v) => a.with("version", v),
        PackError::Json(j) => a.with("detail", j),
        PackError::Expression(x) => a.with("expression", x),
    }
}

impl DesignResources {
    /// Reads whatever is on disk (without network).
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
            .map_err(|_| AppError::new(ErrorCode::Internal).with("detail", "resources"))
    }

    fn write(&self) -> AppResult<std::sync::RwLockWriteGuard<'_, ResourceState>> {
        self.state
            .write()
            .map_err(|_| AppError::new(ErrorCode::Internal).with("detail", "resources"))
    }

    /// What a render with the requested pack needs (if it does not exist, the house one; the caller
    /// warns).
    pub fn snapshot(&self, pack: &str) -> AppResult<ResourceSnapshot> {
        let e = self.read()?;
        let p = e
            .packs
            .get(pack)
            .or_else(|| e.packs.get("builtin"))
            .cloned()
            .ok_or_else(|| AppError::new(ErrorCode::Internal).with("detail", "no pack"))?;
        let fonts: Vec<&str> = e.fonts.iter().map(|(i, _)| i.id.as_str()).collect();
        // The pack symbols (if it brings any) on top of the Scryfall ones.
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

    // ── Symbols ────────────────────────────────────────────────────────────

    pub fn symbols_info(&self) -> AppResult<SymbolsInfo> {
        let e = self.read()?;
        Ok(SymbolsInfo {
            loaded: e.symbols.scryfall_count() as u32,
            date: e.symbols_date,
        })
    }

    /// Downloads the symbols if they are missing or more than 30 days old. Without network, it
    /// keeps whatever there is (it is not an error).
    pub async fn ensure_symbols(&self, api: &Scryfall, force: bool) -> AppResult<()> {
        let up_to_date = {
            let e = self.read()?;
            e.symbols_date.is_some_and(|f| {
                let age = crate::store::now_ms() - f;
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
                tracing::warn!(?e, "symbols: no network, using the ones available");
                return Ok(());
            }
        };
        let base = data_folders::folder(&self.dir, data_folders::SYMBOLS);
        let mut index = SymbolIndex {
            date: crate::store::now_ms(),
            symbols: BTreeMap::new(),
        };
        for s in list {
            let Some(url) = s.svg_uri else { continue };
            let file = symbol_file_name(&s.symbol);
            let path = base.join(&file);
            if !path.exists() || force {
                match api.download(&url).await {
                    Ok(b) => write_atomic(&path, &b)?,
                    Err(e) => {
                        tracing::warn!(?e, symbol = s.symbol, "symbol not downloaded");
                        continue;
                    }
                }
            }
            index.symbols.insert(s.symbol, file);
        }
        let json = serde_json::to_vec(&index)
            .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
        write_atomic(&base.join("index.json"), &json)?;
        let (s, h, f) = read_symbols(&self.dir);
        let mut e = self.write()?;
        e.symbols = Arc::new(s);
        e.symbols_fingerprint = h;
        e.symbols_date = f;
        Ok(())
    }

    // ── Fonts ──────────────────────────────────────────────────────────────

    pub fn fonts(&self) -> AppResult<Vec<FontInfo>> {
        Ok(self.read()?.fonts.iter().map(|(i, _)| i.clone()).collect())
    }

    pub fn import_font(&self, path: &Path) -> AppResult<FontInfo> {
        let data = std::fs::read(path)?;
        // The extension rules; if there is none (an Android `content://` without a name), it is
        // recognized by the content.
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

    /// Imports an already read font (`ext`: `ttf` or `otf`).
    pub fn import_font_data(&self, data: Vec<u8>, ext: &str) -> AppResult<FontInfo> {
        let mut l = Fonts::empty();
        let families = l
            .load(data.clone())
            .map_err(|_| AppError::new(ErrorCode::Unsupported))?;
        let id = fingerprint(&data);
        write_atomic(
            &data_folders::folder(&self.dir, data_folders::FONTS).join(format!("{id}.{ext}")),
            &data,
        )?;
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

    /// Whether the East Asian font for `lang` is already there.
    pub fn has_cjk(&self, lang: DesignLang) -> AppResult<bool> {
        Ok(self.read()?.cjk.iter().any(|(l, _, _)| *l == lang))
    }

    /// Saves the East Asian font for `lang` (already checked) and loads it into the engines.
    pub fn save_cjk(&self, lang: DesignLang, data: Vec<u8>) -> AppResult<()> {
        write_atomic(
            &data_folders::folder(&self.dir, data_folders::CJK_FONTS)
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
        if let Ok(entries) = std::fs::read_dir(data_folders::folder(&self.dir, data_folders::FONTS))
        {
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

    /// Imports a pack from a folder or a `.zip`.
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
            return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "pack_id"));
        }
        let destination = data_folders::folder(&self.dir, data_folders::FRAMES).join(&id);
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
            write_atomic(&destination.join(rel), b)?;
        }
        let info = pack_info(&p);
        self.write()?.packs.insert(id, Arc::new(p));
        Ok(info)
    }

    /// Reads the pack `frames/<id>/` from disk again (after downloading it).
    pub fn reload_pack(&self, id: &str) -> AppResult<PackInfo> {
        let f = read_folder(&data_folders::folder(&self.dir, data_folders::FRAMES).join(id))?;
        let p = load_pack_for(id.as_ref(), f).map_err(pack_error)?;
        let info = pack_info(&p);
        self.write()?.packs.insert(id.to_string(), Arc::new(p));
        Ok(info)
    }

    /// The data folder of the resources.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn remove_pack(&self, id: &str) -> AppResult<()> {
        if id == "builtin" || id.contains(['/', '\\', '.']) {
            return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "pack_id"));
        }
        let d = data_folders::folder(&self.dir, data_folders::FRAMES).join(id);
        if d.exists() {
            std::fs::remove_dir_all(d)?;
        }
        self.write()?.packs.remove(id);
        Ok(())
    }

    /// Runs `f` with the engine of this thread, rebuilt if the fonts changed.
    pub fn with_engine<R>(&self, f: impl FnOnce(&mut Engine) -> R) -> AppResult<R> {
        let generation = self.generation.load(Ordering::SeqCst);
        let (fonts, cjk) = {
            let e = self.read()?;
            let fonts: Vec<Arc<Vec<u8>>> = e.fonts.iter().map(|(_, d)| d.clone()).collect();
            let cjk: Vec<(DesignLang, Arc<Vec<u8>>)> =
                e.cjk.iter().map(|(l, _, d)| (*l, d.clone())).collect();
            (fonts, cjk)
        };
        // The engine leaves the cell while it paints: the rescaling runs in parallel (rayon) and,
        // while it waits, the thread may pick up another card of the same job and come back here.
        // With the cell borrowed that was a panic that left the export hanging; this way, the inner
        // one uses another engine (which is kept for next time).
        let cached = ENGINES.with(|cell| {
            let mut v = cell.borrow_mut();
            v.retain(|(g, _)| *g == generation);
            v.pop()
        });
        let mut m = match cached {
            Some((_, m)) => m,
            None => {
                let mut m = Engine::factory_default()
                    .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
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
        ENGINES.with(|cell| cell.borrow_mut().push((generation, m)));
        Ok(r)
    }
}

// It is already `const`: on Android clippy asks for it all the same (a false positive of the
// `thread_local!` of that target).
thread_local! {
    #[allow(clippy::missing_const_for_thread_local)]
    static ENGINES: RefCell<Vec<(u64, Engine)>> = const { RefCell::new(Vec::new()) };
}

/// `ttf` or `otf` according to the file header (`OTTO` = CFF; `0x00010000` and `true`, TrueType).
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
            return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "pack_too_big"));
        }
        let mut b = Vec::new();
        e.read_to_end(&mut b)
            .map_err(|_| AppError::new(ErrorCode::Unsupported))?;
        contents.push((n, b, text));
    }
    // If everything is inside a folder, that prefix is removed.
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

/// The images from the store for the render, with a small cache (art is heavy: the last 12 are
/// kept).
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
        let img = Arc::new(tapete_core::imaging::decode::decode(&bytes).ok()?);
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

        // A house OFL font as if it were imported.
        let ttf = dir.path().join("prueba.ttf");
        std::fs::write(
            &ttf,
            include_bytes!("../../crates/tapete-core/assets/fonts/Caladea-Regular.ttf"),
        )
        .unwrap();
        let g0 = r.snapshot("builtin").unwrap().generation;
        let info = r.import_font(&ttf).unwrap();
        assert_eq!(info.families, vec!["Caladea".to_string()]);
        assert!(r.snapshot("builtin").unwrap().generation > g0);
        assert!(r.with_engine(|m| m.fonts.has("Caladea")).unwrap());
        // Inside another render on the same thread (rayon, while rescaling, hands the thread
        // another card of the job): another engine, without a panic.
        assert!(r
            .with_engine(|_| r.with_engine(|m| m.fonts.has("Caladea")).unwrap())
            .unwrap());
        // A text file with a font extension is not valid.
        let fake = dir.path().join("falsa.ttf");
        std::fs::write(&fake, b"hola").unwrap();
        assert_eq!(
            r.import_font(&fake).unwrap_err().code,
            ErrorCode::Unsupported
        );
        // Without an extension (the copy of a `content://` without a name), it is recognized by the
        // header: a font is valid; a text file is not.
        let no_extension = dir.path().join("file");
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
        // Survives reopening.
        let r2 = DesignResources::open(dir.path());
        assert_eq!(r2.fonts().unwrap().len(), 1);
        r2.remove_font(&info.id).unwrap();
        assert!(DesignResources::open(dir.path())
            .fonts()
            .unwrap()
            .is_empty());

        // A pack: the house one with another id, from a folder.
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

    fn fixture(path: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("crates/tapete-core/tests")
            .join(path)
    }

    /// A third party's version 2 pack, written with the Spanish names, from a folder and from a
    /// `.zip`: it imports, keeps its own style ids and survives reopening.
    #[test]
    fn a_version_2_third_party_pack_is_imported() {
        let source = fixture("compat-4.1/packs/third-party-v2");
        let dir = tempfile::tempdir().unwrap();
        let zip = dir.path().join("pack.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
        let files = read_folder(&source).unwrap();
        for (name, bytes) in files
            .texts
            .iter()
            .map(|(k, v)| (k, v.as_bytes()))
            .chain(files.images.iter().map(|(k, v)| (k, v.as_slice())))
        {
            z.start_file(
                format!("third-party/{name}"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            std::io::Write::write_all(&mut z, bytes).unwrap();
        }
        z.finish().unwrap();
        for from in [source, zip] {
            let data = dir.path().join("data");
            let _ = std::fs::remove_dir_all(&data);
            let r = DesignResources::open(&data);
            let info = r.import_pack(&from).unwrap();
            assert_eq!(info.id, "third-party");
            let ids: Vec<&str> = info.pack_styles.iter().map(|s| s.id.as_str()).collect();
            assert_eq!(ids, ["ficha", "tierra"]);
            // Their ids are their own, even if Tapete's packs renamed styles called like that.
            assert!(info.pack_styles.iter().all(|s| s.other_ids.is_empty()));
            let again = DesignResources::open(&data);
            assert!(again.packs().unwrap().iter().any(|p| p.id == "third-party"));
            // The file on disk is as it came.
            let on_disk =
                data_folders::folder(&data, data_folders::FRAMES).join("third-party/pack.json");
            assert!(std::fs::read_to_string(on_disk)
                .unwrap()
                .contains("\"estilos\""));
        }
    }

    /// The screen finds a stored style id under either of its two names.
    #[test]
    fn renamed_styles_are_listed_with_their_other_id() {
        for (folder, id, other) in [
            ("compat-4.1/packs/balatro-v2", "tierra", "land"),
            ("packs-v4/balatro-v4", "land", "tierra"),
            ("compat-4.1/packs/original-v3", "ficha", "token"),
            ("packs-v4/original-v4", "token", "ficha"),
        ] {
            let f = read_folder(&fixture(folder)).unwrap();
            let info = pack_info(&load_pack(f).unwrap());
            let style = info.pack_styles.iter().find(|s| s.id == id).unwrap();
            assert_eq!(style.other_ids, [other], "{folder}");
        }
    }
}
