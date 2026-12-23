//! **Exporting the PDF**: a long job, in parallel, with progress,
//! cancellable and that never leaves a half-written file with the good name.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use krilla::image::Image;
use krilla::Data;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tapete_core::design::model::DesignLang;
use tapete_core::imaging::pipeline::{RenderSpec, Rendered};
use tapete_core::layout::{plan, Page, PagePlan};
use tapete_core::model::{CardEdits, Deck, PrintSettings};
use tapete_core::pdf::calibration::{calibration, CalibrationTexts};
use tapete_core::pdf::estimate::bytes_per_image;
use tapete_core::pdf::{compose, PdfError, PdfMeta, SheetCell, SlotSeal};
use tapete_core::seal::Placement;
use tauri::{AppHandle, Emitter, Manager, State};
use ts_rs::TS;

use crate::design::paint::{paint, DeckDesigns};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::render::{render_for_pdf, slot_spec};
use crate::state::AppState;
use crate::store::blobs::write_atomic;
use tapete_core::design::effective::EffectiveDesign;
use tapete_core::design::render::RenderTarget;
use tapete_core::imaging::frame::{trim_px, Target};
use tapete_core::imaging::pipeline::{render_from_image, DesignRef};
use tapete_core::model::DeckCard;

impl From<PdfError> for AppError {
    fn from(e: PdfError) -> Self {
        match e {
            PdfError::Cancelled => AppError::new(ErrorCode::Cancelled),
            other => AppError::new(ErrorCode::Pdf).with("detail", other),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ExportPhase {
    Prepare,
    Compose,
    Write,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExportProgressEvent {
    pub job_id: u32,
    pub phase: ExportPhase,
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExportResult {
    pub paths: Vec<String>,
    pub pages: u32,
    pub sheets: u32,
    #[ts(type = "number")]
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExportDoneEvent {
    pub job_id: u32,
    pub result: Option<ExportResult>,
    pub error: Option<AppError>,
}

/// Which image goes in each slot (page, slot index) → render key.
struct RenderOrder {
    specs: HashMap<String, RenderSpec>,
    by_slot: HashMap<(usize, usize), String>,
    /// Fingerprint → effective design, for the slots of designed cards.
    designs: HashMap<String, EffectiveDesign>,
    /// In which languages each image's seal goes (the same image can be on cards of
    /// different languages, and the width of the text changes where it fits).
    languages: HashMap<String, BTreeSet<DesignLang>>,
}

fn render_order(
    deck: &Deck,
    p: &PagePlan,
    designs: Option<(&AppState, &DeckDesigns)>,
) -> AppResult<RenderOrder> {
    let cards: HashMap<&str, &DeckCard> = deck.cards.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut specs = HashMap::new();
    let mut by_slot = HashMap::new();
    let mut effective_designs = HashMap::new();
    let mut languages: HashMap<String, BTreeSet<DesignLang>> = HashMap::new();
    let no_edits = CardEdits::default();
    for (i, page) in p.pages.iter().enumerate() {
        for (j, slot) in page.slots.iter().enumerate() {
            let Some(img) = &slot.image else { continue };
            let card = cards.get(slot.card_id.as_str()).copied();
            let ed = card.map_or(&no_edits, |c| &c.edits);
            let mut spec = slot_spec(slot, img, ed, &deck.settings);
            if let (Some((state, d)), Some(c)) = (designs, card) {
                if let Some(r) = d.reference(state, c, slot)? {
                    // The designed card comes out of the engine: no touch-ups or darkening.
                    spec.edits = CardEdits::default();
                    spec.edge = None;
                    if let Some(e) = d.effective.get(&c.id) {
                        effective_designs.insert(r.fingerprint.clone(), e.clone());
                    }
                    spec.design = Some(r);
                }
            }
            let k = spec.key();
            specs.entry(k.clone()).or_insert(spec);
            languages.entry(k.clone()).or_default().insert(slot.seal);
            by_slot.insert((i, j), k);
        }
    }
    Ok(RenderOrder {
        specs,
        by_slot,
        designs: effective_designs,
        languages,
    })
}

fn document_fingerprint(p: &PagePlan, keys: &HashMap<(usize, usize), String>) -> String {
    let mut h = Sha256::new();
    h.update(serde_json::to_vec(p).unwrap_or_default());
    let mut cs: Vec<_> = keys.iter().collect();
    cs.sort();
    for (k, v) in cs {
        h.update(format!("{k:?}{v}").as_bytes());
    }
    h.finalize()
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Splits the pages into files of `n` sheets.
fn split_into_files(p: &PagePlan, n: Option<u32>) -> Vec<Vec<usize>> {
    let sheet_of = |pg: &Page| pg.sheet;
    match n.filter(|n| *n > 0) {
        None => vec![(0..p.pages.len()).collect()],
        Some(n) => {
            let mut out: Vec<Vec<usize>> = Vec::new();
            for (i, pg) in p.pages.iter().enumerate() {
                let t = (sheet_of(pg) / n) as usize;
                if out.len() <= t {
                    out.resize(t + 1, Vec::new());
                }
                out[t].push(i);
            }
            out
        }
    }
}

fn chunk_path(base: &Path, i: usize, total: usize) -> PathBuf {
    if total <= 1 {
        return base.to_path_buf();
    }
    let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("deck");
    base.with_file_name(format!("{stem} ({}).pdf", i + 1))
}

/// A designed card slot: the engine paints it at the exact cut size
/// and at the export PPI; then bleed and encoding.
fn render_design_for_pdf(
    state: &AppState,
    e: &EffectiveDesign,
    d: &DesignRef,
    spec: &RenderSpec,
) -> AppResult<Rendered> {
    let (tw, _) = trim_px(spec.card, spec.target.into());
    let r = paint(state, e, d.face, d.lang, spec.card, tw, RenderTarget::Print)?;
    Ok(render_from_image(&r.image, spec)?)
}

/// The whole job (synchronous: launched on a separate thread). `lang_app` is the language of the
/// margin line of each sheet ("Made with Tapete · Not for sale").
pub fn run_export(
    state: &AppState,
    deck: &Deck,
    destination: &Path,
    lang_app: DesignLang,
    cancelled: &AtomicBool,
    progress: &(dyn Fn(ExportPhase, u32, u32) + Sync),
) -> AppResult<ExportResult> {
    let p = plan(deck)?;
    let designs = DeckDesigns::load(state, deck)?;
    let order = render_order(deck, &p, Some((state, &designs)))?;
    let total = order.specs.len() as u32;
    let made = AtomicU32::new(0);
    progress(ExportPhase::Prepare, 0, total);

    // 1. Prepare each distinct image, in parallel (at most 8 threads).
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(8);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    let list: Vec<(&String, &RenderSpec)> = order.specs.iter().collect();
    type PreparedImage = (String, Rendered, Vec<(DesignLang, Placement)>);
    let prepared: Vec<AppResult<PreparedImage>> = pool.install(|| {
        list.par_iter()
            .map(|(k, spec)| {
                if cancelled.load(Ordering::SeqCst) {
                    return Err(AppError::new(ErrorCode::Cancelled));
                }
                let r = match &spec.design {
                    Some(d) => {
                        let e = order.designs.get(&d.fingerprint).ok_or_else(|| {
                            AppError::new(ErrorCode::Internal).with("detail", "design lost")
                        })?;
                        render_design_for_pdf(state, e, d, spec)?
                    }
                    None => render_for_pdf(state, spec)?,
                };
                // Where the seal goes: looking at the already prepared card (without its bleed).
                let langs: Vec<DesignLang> = order
                    .languages
                    .get(*k)
                    .map(|l| l.iter().copied().collect())
                    .unwrap_or_default();
                let placements = tapete_core::seal::placements(
                    r.bytes(),
                    spec.card.width_mm,
                    spec.bleed_mm,
                    &langs,
                    // A designed card has a known footer; a custom image does not.
                    if spec.design.is_some() {
                        tapete_core::seal::Origin::Design
                    } else {
                        tapete_core::seal::Origin::Custom
                    },
                    deck.settings.seal,
                )?;
                let n = made.fetch_add(1, Ordering::SeqCst) + 1;
                progress(ExportPhase::Prepare, n, total);
                Ok(((*k).clone(), r, placements))
            })
            .collect()
    });
    let mut images: HashMap<String, Image> = HashMap::new();
    let mut seals: HashMap<(String, DesignLang), Placement> = HashMap::new();
    for r in prepared {
        let (k, rendered, placements) = r?;
        for (lang, c) in placements {
            seals.insert((k.clone(), lang), c);
        }
        let data = Data::from(rendered.bytes().to_vec());
        let img = if rendered.is_jpeg() {
            Image::from_jpeg(data, true)
        } else {
            Image::from_png(data, true)
        }
        .map_err(|e| AppError::new(ErrorCode::Pdf).with("detail", e))?;
        images.insert(k, img);
    }

    // 2. Compose and write each file.
    let chunks = split_into_files(&p, deck.settings.split_every);
    let id = document_fingerprint(&p, &order.by_slot);
    let total_pages = p.pages.len() as u32;
    let mut pages_done = 0u32;
    let mut file_paths = Vec::new();
    let mut bytes = 0u64;
    for (t, indices) in chunks.iter().enumerate() {
        let sub = PagePlan {
            pages: indices.iter().map(|&i| p.pages[i].clone()).collect(),
            ..p.clone()
        };
        let pdf = compose(
            &sub,
            &deck.settings.cut_guides,
            &PdfMeta {
                title: deck.name.clone(),
                document_id: format!("{id}-{t}"),
                sheet: Some(lang_app),
            },
            |page, slot| {
                let i = indices[sub
                    .pages
                    .iter()
                    .position(|x| std::ptr::eq(x, page))
                    .unwrap_or(0)];
                let j = p.pages[i]
                    .slots
                    .iter()
                    .position(|s| s == slot)
                    .unwrap_or(usize::MAX);
                let Some(k) = order.by_slot.get(&(i, j)) else {
                    return Ok(None);
                };
                Ok(images.get(k).map(|img| SheetCell {
                    image: img.clone(),
                    // 🛑 The seal cannot be turned off: every printed card carries it.
                    seal: Some(SlotSeal {
                        lang: slot.seal,
                        placement: seals.get(&(k.clone(), slot.seal)).copied().unwrap_or(
                            Placement {
                                spot: tapete_core::seal::SPOTS[0],
                                background: tapete_core::seal::Backdrop::Pill,
                                weight: deck.settings.seal.weight,
                            },
                        ),
                    }),
                }))
            },
            |_| {
                pages_done += 1;
                progress(ExportPhase::Compose, pages_done, total_pages);
                !cancelled.load(Ordering::SeqCst)
            },
        )?;
        if cancelled.load(Ordering::SeqCst) {
            return Err(AppError::new(ErrorCode::Cancelled));
        }
        progress(ExportPhase::Write, t as u32, chunks.len() as u32);
        let path = chunk_path(destination, t, chunks.len());
        write_atomic(&path, &pdf)?;
        bytes += pdf.len() as u64;
        file_paths.push(path.to_string_lossy().to_string());
    }
    Ok(ExportResult {
        paths: file_paths,
        pages: total_pages,
        sheets: p.sheets,
        bytes,
    })
}

/// Exports to `destination`: a path (as always) or an Android `content://`.
/// In that case the PDF is written to the cache and copied to the destination. If the deck
/// is split into several files (`split_every`), they cannot be written next to
/// a URI and the pieces go inside a ZIP (the screen asks for a `.zip`);
/// `as_zip` forces the ZIP even if there is only one or the destination is a path (the
/// cache route when sharing).
#[allow(clippy::too_many_arguments)]
fn export_into(
    app: &AppHandle,
    state: &AppState,
    deck: &Deck,
    destination: &str,
    as_zip: bool,
    lang_app: DesignLang,
    cancelled: &AtomicBool,
    progress: &(dyn Fn(ExportPhase, u32, u32) + Sync),
) -> AppResult<ExportResult> {
    if !as_zip && !crate::file_access::is_uri(destination) {
        return run_export(
            state,
            deck,
            Path::new(destination),
            lang_app,
            cancelled,
            progress,
        );
    }
    let temp_file = crate::file_access::temporary(app, &format!("{}.pdf", pdf_name(&deck.name)))?;
    let r = run_export(state, deck, temp_file.path(), lang_app, cancelled, progress)?;
    let to_copy = if as_zip || r.paths.len() > 1 {
        let zip = temp_file.path().with_file_name("pdf.zip");
        zip_chunks(&r.paths, &zip)?;
        zip
    } else {
        PathBuf::from(r.paths.first().ok_or_else(|| {
            AppError::new(ErrorCode::Internal).with("detail", "export without files")
        })?)
    };
    crate::file_access::copy_to(app, destination, &to_copy)?;
    Ok(ExportResult {
        paths: vec![destination.to_string()],
        ..r
    })
}

/// The base name of a deck's PDFs.
fn pdf_name(deck: &str) -> String {
    crate::file_access::safe_name(deck)
}

/// The pieces of a split PDF, in a ZIP (with the name of each one).
fn zip_chunks(file_paths: &[String], zip: &Path) -> AppResult<()> {
    let list: Vec<(String, PathBuf)> = file_paths
        .iter()
        .map(|r| {
            let p = PathBuf::from(r);
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "deck.pdf".into());
            (name, p)
        })
        .collect();
    crate::file_access::zip_list(&list, zip)?;
    Ok(())
}

/// Exports the deck (the snapshot the screen has, not the database one:
/// autosave can be 800 ms behind). Progress through `export://progress`
/// and end through `export://done`.
#[tauri::command]
pub fn export_pdf(
    app: AppHandle,
    state: State<'_, AppState>,
    deck: Deck,
    path: String,
    zip: Option<bool>,
    lang: Option<String>,
) -> u32 {
    let as_zip = zip.unwrap_or(false);
    // The app language, for the margin line of each sheet (anything other than one of the 15,
    // in English).
    let lang_app = tapete_core::seal::language(lang.as_deref());
    let (job_id, cancelled) = state.jobs.register();
    tauri::async_runtime::spawn_blocking(move || {
        let app_state = app.state::<AppState>();
        let _running = app_state.start_job();
        let emitter = app.clone();
        let progress = move |phase: ExportPhase, done: u32, total: u32| {
            let _ = emitter.emit(
                "export://progress",
                ExportProgressEvent {
                    job_id,
                    phase,
                    done,
                    total,
                },
            );
        };
        // A panic cannot leave the screen waiting for an end that never arrives.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            export_into(
                &app, &app_state, &deck, &path, as_zip, lang_app, &cancelled, &progress,
            )
        }))
        .unwrap_or_else(|_| Err(AppError::new(ErrorCode::Internal).with("detail", "panic")));
        app_state.jobs.unregister(job_id);
        let (result, error) = match r {
            Ok(x) => (Some(x), None),
            Err(e) => (None, Some(e)),
        };
        let _ = app.emit(
            "export://done",
            ExportDoneEvent {
                job_id,
                result,
                error,
            },
        );
    });
    job_id
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExportEstimate {
    #[ts(type = "number")]
    pub bytes: u64,
    pub images: u32,
    pub pages: u32,
    /// How many PDFs will come out (more than one if the deck is split every N sheets). On
    /// Android, with more than one the screen asks for a ZIP.
    pub files: u32,
    /// Roughly the memory that will be needed while composing.
    #[ts(type = "number")]
    pub memory: u64,
    /// The device's free memory cannot comfortably handle it: warn beforehand
    /// (on a phone with little memory, the system closes the app).
    pub low_memory: bool,
}

/// How many threads prepare images at once (those of `run_export`).
fn export_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(8)
}

/// The memory needed to compose: all the images already encoded
/// (the PDF keeps them whole until written) plus, per thread, the decoded
/// card and its working copies (RGBA, about three).
fn required_memory(bytes: u64, width_px: u64, height_px: u64, threads: usize) -> u64 {
    bytes + threads as u64 * width_px * height_px * 4 * 3
}

/// Does it fit comfortably in free memory? What is needed must not exceed
/// 60 % of the free one: the system, the table and the other apps use it too.
fn fits_in_memory(needed: u64, free: u64) -> bool {
    free == 0 || needed.saturating_mul(10) <= free.saturating_mul(6)
}

/// The device's free memory, or 0 if unknown.
fn free_memory() -> u64 {
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    match system.available_memory() {
        0 => system.free_memory(),
        n => n,
    }
}

/// How much the PDF will weigh, roughly, and whether the device can cope.
#[tauri::command]
pub fn export_estimate(deck: Deck) -> AppResult<ExportEstimate> {
    let p = plan(&deck)?;
    let order = render_order(&deck, &p, None)?;
    let s: &PrintSettings = &deck.settings;
    let per_image = bytes_per_image(
        s.card_size,
        s.quality.dpi(),
        s.bleed_mm,
        s.encoding.format,
        s.encoding.jpeg_quality,
    );
    let bytes = per_image * order.specs.len() as u64;
    let (w, h) = trim_px(s.card_size, Target::Dpi(s.quality.dpi()));
    let b = (s.bleed_mm / 25.4 * s.quality.dpi()).round() as u64 * 2;
    let memory = required_memory(bytes, u64::from(w) + b, u64::from(h) + b, export_threads());
    Ok(ExportEstimate {
        bytes,
        images: order.specs.len() as u32,
        pages: p.pages.len() as u32,
        files: split_into_files(&p, s.split_every).len() as u32,
        memory,
        low_memory: !fits_in_memory(memory, free_memory()),
    })
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CalibrationTextsInput {
    pub title: String,
    pub instructions: Vec<String>,
}

/// The PDF of the duplex calibration sheet.
fn calibration_sheet(settings: &PrintSettings, texts: CalibrationTextsInput) -> AppResult<Vec<u8>> {
    Ok(calibration(
        settings,
        &CalibrationTexts {
            title: texts.title,
            instructions: texts.instructions,
        },
    )?)
}

/// Writes the duplex calibration sheet with the current settings (to `path`,
/// a path or an Android `content://`).
#[tauri::command]
pub fn export_calibration(
    app: AppHandle,
    settings: PrintSettings,
    path: String,
    texts: CalibrationTextsInput,
) -> AppResult<String> {
    let pdf = calibration_sheet(&settings, texts)?;
    crate::file_access::write_bytes(&app, &path, &pdf)?;
    Ok(path)
}

/// Only files the app exports (PDF and packages) and that exist are opened.
fn exported_file(path: &str) -> AppResult<PathBuf> {
    let p = PathBuf::from(path);
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if !matches!(ext.as_deref(), Some("pdf" | "tapdeck" | "pbdeck")) || !p.is_file() {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    Ok(p)
}

/// Opens an exported PDF with the system viewer. On Android what is exported is
/// a `content://` with no extension to check, and `ACTION_VIEW` with a path does not
/// work (`FileUriExposedException`): it is opened by sharing it, which lets
/// the person choose the viewer.
#[tauri::command]
pub async fn export_open(app: AppHandle, path: String) -> AppResult<()> {
    if crate::file_access::is_uri(&path) || cfg!(target_os = "android") {
        return tauri::async_runtime::spawn_blocking(move || {
            let (file_path, kind) = crate::file_access::for_sharing(&app, &path)?;
            crate::android::share(&app, &file_path, kind)
        })
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    }
    use tauri_plugin_opener::OpenerExt;
    let p = exported_file(&path)?;
    app.opener()
        .open_path(p.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::new(ErrorCode::Io).with("detail", e))
}

/// Shows an exported file in its folder (does not exist on Android).
#[tauri::command]
pub fn export_reveal(app: AppHandle, path: String) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    if crate::file_access::is_uri(&path) {
        return Err(AppError::new(ErrorCode::Unsupported).with("detail", "content"));
    }
    let p = exported_file(&path)?;
    app.opener()
        .reveal_item_in_dir(p)
        .map_err(|e| AppError::new(ErrorCode::Io).with("detail", e))
}

#[tauri::command]
pub fn export_cancel(state: State<'_, AppState>, job_id: u32) -> bool {
    state.jobs.cancel(job_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{AppState, Paths};
    use crate::store::blobs::tests::png;
    use tapete_core::model::*;

    #[test]
    fn required_memory_adds_images_and_per_thread_work() {
        // 100 MB encoded and 8 threads with a 1500 × 2100 px card.
        let m = required_memory(100_000_000, 1500, 2100, 8);
        assert_eq!(m, 100_000_000 + 8 * 1500 * 2100 * 12);
        // Comfortably fits; right at 60 % of free memory, too; beyond that, no.
        assert!(fits_in_memory(600, 1000));
        assert!(!fits_in_memory(601, 1000));
        // Without knowing the free memory there is no warning for this.
        assert!(fits_in_memory(u64::MAX, 0));
    }

    #[test]
    fn a_100_card_png_deck_at_600_ppi_exceeds_2gb_but_not_at_300() {
        let free = 2u64 * 1024 * 1024 * 1024 * 6 / 10 / 2; // ~2 GB, already with the system on top
        let a600 = bytes_per_image(CardSize::MTG, 600.0, 0.0, ImageFormat::Png, 95) * 100;
        let (w, h) = trim_px(CardSize::MTG, Target::Dpi(600.0));
        assert!(!fits_in_memory(
            required_memory(a600, w.into(), h.into(), 8),
            free
        ));
        let a300 = bytes_per_image(CardSize::MTG, 300.0, 0.0, ImageFormat::Jpeg, 90) * 100;
        let (w, h) = trim_px(CardSize::MTG, Target::Dpi(300.0));
        assert!(fits_in_memory(
            required_memory(a300, w.into(), h.into(), 8),
            free
        ));
    }

    #[test]
    fn split_pdf_parts_go_into_a_zip() {
        let dir = tempfile::tempdir().unwrap();
        let mut file_paths = Vec::new();
        for i in 1..=3 {
            let p = dir.path().join(format!("deck ({i}).pdf"));
            std::fs::write(&p, format!("pdf{i}")).unwrap();
            file_paths.push(p.to_string_lossy().into_owned());
        }
        let zip = dir.path().join("pdf.zip");
        zip_chunks(&file_paths, &zip).unwrap();
        let mut a = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
        let names: Vec<_> = (0..a.len())
            .map(|i| a.by_index(i).unwrap().name().unwrap().to_string())
            .collect();
        assert_eq!(names, ["deck (1).pdf", "deck (2).pdf", "deck (3).pdf"]);
    }

    fn current_state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        (dir, s)
    }

    fn deck(s: &AppState, n: usize, print_settings: PrintSettings) -> Deck {
        let img: FaceImage = s
            .blobs
            .put_bytes(&s.db, &png(63, 88, 9), ImageOrigin::Upload)
            .unwrap();
        let back_image = s.blobs.generic_back(&s.db).unwrap();
        Deck {
            id: "d".into(),
            name: "Prueba".into(),
            decklist_text: String::new(),
            cards: (0..n)
                .map(|i| DeckCard {
                    id: format!("c{i}"),
                    source: CardSource::Custom {
                        scryfall_id: None,
                        external: None,
                    },
                    front: Some(img.clone()),
                    back: BackSpec::DeckDefault,
                    edits: CardEdits::default(),
                    locked: false,
                    meta: CardMeta::default(),
                    design: None,
                    mark: None,
                    own_data: None,
                })
                .collect(),
            settings: print_settings,
            default_back: Some(back_image),
            schema_version: DECK_SCHEMA_VERSION,
        }
    }

    #[test]
    fn export_twenty_cards_in_duplex() {
        let (dir, s) = current_state();
        let d = deck(
            &s,
            20,
            PrintSettings {
                duplex: Duplex::LongEdge,
                quality: Quality::Dpi300,
                ..Default::default()
            },
        );
        let destination = dir.path().join("salida.pdf");
        let steps = std::sync::Mutex::new(Vec::new());
        let r = run_export(
            &s,
            &d,
            &destination,
            DesignLang::Es,
            &AtomicBool::new(false),
            &|f, a, b| steps.lock().unwrap().push((f, a, b)),
        )
        .unwrap();
        assert_eq!(r.pages, 6);
        assert_eq!(r.sheets, 3);
        assert!(destination.exists());
        let doc = lopdf::Document::load(&destination).unwrap();
        assert_eq!(doc.get_pages().len(), 6);
        // 🛑 The seal cannot be turned off: each card, front and back, carries its own (text on
        // top) and each sheet its margin line.
        let p = plan(&d).unwrap();
        for ((_, id), page) in doc.get_pages().into_iter().zip(&p.pages) {
            let texts = lopdf::content::Content::decode(&doc.get_page_content(id))
                .unwrap()
                .operations
                .iter()
                .filter(|o| o.operator == "BT")
                .count();
            assert_eq!(texts, page.slots.len() + 1);
        }
        assert!(doc.extract_text(&[1]).unwrap().contains("Tapete"));
        let steps = steps.into_inner().unwrap();
        let prep: Vec<_> = steps
            .iter()
            .filter(|p| p.0 == ExportPhase::Prepare)
            .collect();
        assert_eq!(
            prep.last().map(|p| (p.1, p.2)),
            Some((2, 2)),
            "front and back: two different images"
        );
        // The same thing twice, same bytes.
        let other = dir.path().join("otra.pdf");
        run_export(
            &s,
            &d,
            &other,
            DesignLang::Es,
            &AtomicBool::new(false),
            &|_, _, _| {},
        )
        .unwrap();
        assert_eq!(
            std::fs::read(&destination).unwrap(),
            std::fs::read(&other).unwrap()
        );
    }

    /// Three designed cards: the PDF paints them from the design, at the exact
    /// cut size and at the requested PPI, and always the same.
    #[test]
    fn export_designed_cards() {
        use tapete_core::design::model::{ByLang, CardData, FaceData};
        let (dir, s) = current_state();
        for (ppi, quality, width) in [
            (600, Quality::Dpi600, 1488i64),
            (900, Quality::Dpi900, 2232),
        ] {
            let mut d = deck(
                &s,
                3,
                PrintSettings {
                    quality,
                    ..Default::default()
                },
            );
            for (i, c) in d.cards.iter_mut().enumerate() {
                let data = CardData {
                    scryfall_id: format!("x{i}"),
                    layout: "normal".into(),
                    rarity: "rare".into(),
                    set: "tst".into(),
                    collector_number: "1".into(),
                    faces: vec![FaceData {
                        name: format!("Carta {i}"),
                        mana_cost: "{2}".into(),
                        type_line: ByLang {
                            es: "Artefacto".into(),
                            en: "Artifact".into(),
                            others: Default::default(),
                        },
                        rules: ByLang {
                            es: format!("Carta {i} hace cosas."),
                            en: String::new(),
                            others: Default::default(),
                        },
                        ..FaceData::default()
                    }],
                    ..CardData::default()
                };
                c.design = Some(crate::design::draft::assemble_draft(c, data, None, &[]).design);
            }
            let destination = dir.path().join(format!("disenadas-{ppi}.pdf"));
            let n = std::sync::Mutex::new(0);
            run_export(
                &s,
                &d,
                &destination,
                DesignLang::Es,
                &AtomicBool::new(false),
                &|f, _, b| {
                    if f == ExportPhase::Prepare {
                        *n.lock().unwrap() = b;
                    }
                },
            )
            .unwrap();
            assert_eq!(*n.lock().unwrap(), 3, "one image per design");
            let doc = lopdf::Document::load(&destination).unwrap();
            let widths: Vec<i64> = doc
                .objects
                .values()
                .filter_map(|o| o.as_stream().ok())
                .filter(|st| {
                    st.dict.get(b"Subtype").and_then(|v| v.as_name()).ok() == Some(&b"Image"[..])
                })
                .filter_map(|st| st.dict.get(b"Width").and_then(|v| v.as_i64()).ok())
                .collect();
            assert!(widths.contains(&width), "{ppi} PPI: {widths:?}");
            let other = dir.path().join(format!("otra-{ppi}.pdf"));
            run_export(
                &s,
                &d,
                &other,
                DesignLang::Es,
                &AtomicBool::new(false),
                &|_, _, _| {},
            )
            .unwrap();
            assert_eq!(
                std::fs::read(&destination).unwrap(),
                std::fs::read(&other).unwrap()
            );
        }
    }

    /// A designed transforming card in duplex: the front slot paints face
    /// 0 and the back one (on the back sheet) face 1.
    #[test]
    fn a_designed_dfc_puts_each_face_in_place() {
        use tapete_core::design::model::{CardData, DesignLang};
        use tapete_core::layout::SlotFace;
        let (dir, s) = current_state();
        let mut d = deck(
            &s,
            1,
            PrintSettings {
                duplex: Duplex::LongEdge,
                quality: Quality::Dpi300,
                ..Default::default()
            },
        );
        let data: CardData = serde_json::from_str(include_str!(
            "../../crates/tapete-core/tests/goldens/layouts/data/transform.json"
        ))
        .unwrap();
        let c = d.cards[0].clone();
        let design = crate::design::draft::assemble_draft(&c, data, None, &[]).design;
        d.cards[0] = crate::design::preview::apply(&s, &c, &design, DesignLang::Es).unwrap();
        assert!(matches!(d.cards[0].back, BackSpec::Dfc { .. }));
        let p = plan(&d).unwrap();
        let designs = DeckDesigns::load(&s, &d).unwrap();
        let order = render_order(&d, &p, Some((&s, &designs))).unwrap();
        let mut faces = Vec::new();
        for (i, page) in p.pages.iter().enumerate() {
            for (j, slot) in page.slots.iter().enumerate() {
                let Some(k) = order.by_slot.get(&(i, j)) else {
                    continue;
                };
                let face = order.specs[k].design.as_ref().map(|r| r.face);
                faces.push((slot.face, face));
            }
        }
        assert!(faces.contains(&(SlotFace::Front, Some(0))), "{faces:?}");
        assert!(
            faces
                .iter()
                .any(|(f, c)| *f != SlotFace::Front && *c == Some(1)),
            "{faces:?}"
        );
        let destination = dir.path().join("dfc.pdf");
        let r = run_export(
            &s,
            &d,
            &destination,
            DesignLang::Es,
            &AtomicBool::new(false),
            &|_, _, _| {},
        )
        .unwrap();
        assert_eq!(r.pages, 2);
    }

    /// A designed plane goes on its sheet at the end and comes out at 88.9 × 127 mm:
    /// at 300 PPI, a 1050 × 1500 image.
    #[test]
    fn a_designed_plane_prints_large_on_its_sheet() {
        use tapete_core::design::model::{CardData, DesignLang};
        let (dir, s) = current_state();
        let mut d = deck(
            &s,
            2,
            PrintSettings {
                quality: Quality::Dpi300,
                ..Default::default()
            },
        );
        let data: CardData = serde_json::from_str(include_str!(
            "../../crates/tapete-core/tests/goldens/layouts/data/plane.json"
        ))
        .unwrap();
        let c = d.cards[0].clone();
        let design = crate::design::draft::assemble_draft(&c, data, None, &[]).design;
        d.cards[0] = crate::design::preview::apply(&s, &c, &design, DesignLang::Es).unwrap();
        let p = plan(&d).unwrap();
        assert_eq!(p.pages.len(), 2, "one normal sheet and one of planes");
        assert!(p.pages[1].big && p.pages[1].slots[0].card_id == d.cards[0].id);
        let destination = dir.path().join("plano.pdf");
        run_export(
            &s,
            &d,
            &destination,
            DesignLang::Es,
            &AtomicBool::new(false),
            &|_, _, _| {},
        )
        .unwrap();
        let doc = lopdf::Document::load(&destination).unwrap();
        let measures: Vec<(i64, i64)> = doc
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .filter(|st| {
                st.dict.get(b"Subtype").and_then(|v| v.as_name()).ok() == Some(&b"Image"[..])
            })
            .filter_map(|st| {
                Some((
                    st.dict.get(b"Width").and_then(|v| v.as_i64()).ok()?,
                    st.dict.get(b"Height").and_then(|v| v.as_i64()).ok()?,
                ))
            })
            .collect();
        assert!(measures.contains(&(1050, 1500)), "{measures:?}");
    }

    #[test]
    fn cancelling_leaves_destination_untouched() {
        let (dir, s) = current_state();
        let d = deck(
            &s,
            4,
            PrintSettings {
                quality: Quality::Dpi300,
                ..Default::default()
            },
        );
        let destination = dir.path().join("salida.pdf");
        std::fs::write(&destination, b"anterior").unwrap();
        let e = run_export(
            &s,
            &d,
            &destination,
            DesignLang::Es,
            &AtomicBool::new(true),
            &|_, _, _| {},
        )
        .unwrap_err();
        assert_eq!(e.code, ErrorCode::Cancelled);
        assert_eq!(std::fs::read(&destination).unwrap(), b"anterior");
    }

    #[test]
    fn split_every_two_sheets() {
        let (dir, s) = current_state();
        let d = deck(
            &s,
            30,
            PrintSettings {
                split_every: Some(2),
                quality: Quality::Dpi300,
                ..Default::default()
            },
        );
        let r = run_export(
            &s,
            &d,
            &dir.path().join("mazo.pdf"),
            DesignLang::Es,
            &AtomicBool::new(false),
            &|_, _, _| {},
        )
        .unwrap();
        assert_eq!(r.paths.len(), 2);
        assert!(r.paths[0].ends_with("mazo (1).pdf"));
        assert_eq!(
            lopdf::Document::load(&r.paths[1])
                .unwrap()
                .get_pages()
                .len(),
            2
        );
    }

    #[test]
    fn estimate_counts_distinct_images() {
        let (_dir, s) = current_state();
        let d = deck(&s, 9, PrintSettings::default());
        let e = export_estimate(d).unwrap();
        assert_eq!(e.images, 1);
        assert!(e.bytes > 500_000);
    }

    #[test]
    fn calibration_sheet_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cal.pdf");
        let pdf = calibration_sheet(
            &PrintSettings::default(),
            CalibrationTextsInput {
                title: "c".into(),
                instructions: vec!["x".into()],
            },
        )
        .unwrap();
        write_atomic(&path, &pdf).unwrap();
        assert_eq!(lopdf::Document::load(&path).unwrap().get_pages().len(), 2);
    }

    /// End to end with real Scryfall: resolve a list and export it.
    /// `cargo test --release -- --ignored end_to_end --nocapture`
    /// (leaves the PDF in `$TAPETE_PDF_DE_PRUEBA` or in the system temp folder).
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn end_to_end() {
        use crate::scryfall::resolve::{resolve, ImagePolicy, ResolveOptions, ResolveStore};
        struct G<'a>(&'a AppState);
        impl ResolveStore for G<'_> {
            fn save(&self, b: &[u8], o: ImageOrigin) -> AppResult<FaceImage> {
                self.0.blobs.put_bytes(&self.0.db, b, o)
            }
        }
        let (_dir, s) = current_state();
        let list = tapete_core::decklist::parse(
            "1 Sol Ring (CMM) 410\n2 Serra Ascendant\n1 The One Ring\n1 Delver of Secrets\n1 Lightning Bolt\n1 Counterspell\n1 Llanowar Elves\n1 Swords to Plowshares\n1 Dark Ritual\n1 Giant Growth",
        );
        let r = resolve(
            s.scryfall.as_ref(),
            &G(&s),
            &list,
            &ResolveOptions {
                lang: "en".into(),
                image_policy: ImagePolicy::WithImage,
                add_tokens: false,
            },
            &AtomicBool::new(false),
            |_| {},
        )
        .await
        .unwrap();
        let back_image = s.blobs.generic_back(&s.db).unwrap();
        let mut print_settings = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        print_settings.cut_guides.enabled = true;
        let d = Deck {
            id: "e2e".into(),
            name: "De punta a punta".into(),
            decklist_text: String::new(),
            cards: r.cards,
            settings: print_settings,
            default_back: Some(back_image),
            schema_version: DECK_SCHEMA_VERSION,
        };
        let destination = std::env::var("TAPETE_PDF_DE_PRUEBA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir().join("tapete-e2e.pdf"));
        let t = std::time::Instant::now();
        let res = run_export(
            &s,
            &d,
            &destination,
            DesignLang::Es,
            &AtomicBool::new(false),
            &|_, _, _| {},
        )
        .unwrap();
        println!("{res:?} en {:?}", t.elapsed());
    }
}
