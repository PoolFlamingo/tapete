//! La biblioteca: decks guardados, imágenes subidas y ajustes sueltos.

use std::path::PathBuf;

use proxy_core::model::{Deck, FaceImage};
use serde::Serialize;
use tauri::{Emitter, Manager, State};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::file_access;
use crate::optimize::{OptimizableDeck, OptimizeDone, OptimizeEstimate, OptimizeProgress};
use crate::state::AppState;
use crate::store::blobs::GcReport;
use crate::store::db::Db;
use crate::store::decks::{self, DeckSummary};
use crate::store::presets::{self, Preset, PresetKind};
use crate::store::settings;
use crate::store::tags::{self, Tag};

#[tauri::command]
pub fn deck_list(state: State<'_, AppState>) -> AppResult<Vec<DeckSummary>> {
    decks::list(&state.db)
}

/// Crea un deck vacío con el reverso genérico de la app.
#[tauri::command]
pub fn deck_create(state: State<'_, AppState>, name: String) -> AppResult<Deck> {
    create_deck(&state, &name)
}

fn create_deck(state: &AppState, name: &str) -> AppResult<Deck> {
    let back_image = state.blobs.generic_back(&state.db)?;
    decks::create(&state.db, name, Some(back_image))
}

#[tauri::command]
pub fn deck_open(state: State<'_, AppState>, id: String) -> AppResult<Deck> {
    let d = decks::open(&state.db, &id)?;
    decks::mark_opened(&state.db, &id)?;
    Ok(d)
}

/// El deck, para mirarlo desde la biblioteca (elegir la portada) sin
/// apuntarlo como abierto.
#[tauri::command]
pub fn deck_peek(state: State<'_, AppState>, id: String) -> AppResult<Deck> {
    decks::open(&state.db, &id)
}

/// Colores, clase, precio, idiomas… de los decks (todos si `ids` va vacío),
/// con la caché de Scryfall y sin red.
#[tauri::command]
pub async fn deck_details(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<Vec<crate::library::DeckDetails>> {
    crate::library::details(&state.db, &state.details, &ids).await
}

#[tauri::command]
pub fn tag_list(state: State<'_, AppState>) -> AppResult<Vec<Tag>> {
    tags::list(&state.db)
}

/// Crea una etiqueta (o devuelve la que ya se llama así).
#[tauri::command]
pub fn tag_create(state: State<'_, AppState>, name: String, color: String) -> AppResult<Tag> {
    tags::create(&state.db, &name, &color)
}

#[tauri::command]
pub fn tag_update(
    state: State<'_, AppState>,
    id: String,
    name: String,
    color: String,
) -> AppResult<Tag> {
    tags::update(&state.db, &id, &name, &color)
}

/// El icono de una etiqueta (`None`: sin icono).
#[tauri::command]
pub fn tag_icon_set(state: State<'_, AppState>, id: String, icon: Option<String>) -> AppResult<()> {
    tags::set_icon(&state.db, &id, icon.as_deref())
}

#[tauri::command]
pub fn tag_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    tags::delete(&state.db, &id)
}

/// Pone y quita etiquetas a varios decks a la vez.
#[tauri::command]
pub fn deck_tags_set(
    state: State<'_, AppState>,
    decks: Vec<String>,
    add: Vec<String>,
    remove: Vec<String>,
) -> AppResult<()> {
    tags::tag_decks(&state.db, &decks, &add, &remove)
}

#[tauri::command]
pub fn deck_pin(state: State<'_, AppState>, decks: Vec<String>, pinned: bool) -> AppResult<()> {
    tags::set_pinned(&state.db, &decks, pinned)
}

#[tauri::command]
pub fn deck_notes_set(state: State<'_, AppState>, id: String, notes: String) -> AppResult<()> {
    tags::set_notes(&state.db, &id, &notes)
}

/// El idioma de varios decks elegido a mano (`None`: el que se calcula).
#[tauri::command]
pub fn deck_lang_set(
    state: State<'_, AppState>,
    decks: Vec<String>,
    lang: Option<String>,
) -> AppResult<()> {
    tags::set_language(&state.db, &decks, lang.as_deref())
}

/// El formato de varios decks elegido a mano (`None`: el que se deduce de las cartas).
#[tauri::command]
pub fn deck_kind_set(
    state: State<'_, AppState>,
    decks: Vec<String>,
    kind: Option<proxy_core::stats::DeckKind>,
) -> AppResult<()> {
    tags::set_kind(&state.db, &decks, kind)
}

/// El formato elegido a mano de un deck (`None`: automático).
#[tauri::command]
pub fn deck_kind_get(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<Option<proxy_core::stats::DeckKind>> {
    crate::store::decks::kind_of(&state.db, &id)
}

#[tauri::command]
pub fn deck_cover_set(
    state: State<'_, AppState>,
    id: String,
    card: Option<String>,
) -> AppResult<()> {
    tags::set_cover(&state.db, &id, card.as_deref())
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SaveResult {
    #[ts(type = "number")]
    pub updated_at: i64,
}

#[tauri::command]
pub fn deck_save(state: State<'_, AppState>, deck: Deck) -> AppResult<SaveResult> {
    Ok(SaveResult {
        updated_at: decks::save(&state.db, &deck)?,
    })
}

#[tauri::command]
pub fn deck_rename(state: State<'_, AppState>, id: String, name: String) -> AppResult<()> {
    decks::rename(&state.db, &id, &name)
}

#[tauri::command]
pub fn deck_duplicate(state: State<'_, AppState>, id: String, name: String) -> AppResult<Deck> {
    decks::duplicate(&state.db, &id, &name)
}

#[tauri::command]
pub fn deck_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    decks::delete(&state.db, &id)
}

/// Lo más que se lee de una imagen elegida en el selector del sistema.
const IMAGE_CAP: u64 = 256 * 1024 * 1024;

/// Copia al almacén las imágenes que el usuario ha elegido en el diálogo. En
/// Android son `content://`: se leen por el sistema, sin pasar por rutas.
#[tauri::command]
pub async fn blob_import_files(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> AppResult<Vec<FaceImage>> {
    if !paths.iter().any(|p| file_access::is_uri(p)) {
        let file_paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        return state.blobs.import_files(&state.db, &file_paths);
    }
    paths
        .iter()
        .map(|p| {
            let bytes = file_access::read_bytes(&app, p, IMAGE_CAP)?;
            state
                .blobs
                .put_bytes(&state.db, &bytes, proxy_core::model::ImageOrigin::Upload)
        })
        .collect()
}

/// El reverso genérico de la app (para devolverlo a un deck).
#[tauri::command]
pub fn blob_generic_back(state: State<'_, AppState>) -> AppResult<FaceImage> {
    state.blobs.generic_back(&state.db)
}

/// Borra las imágenes que ya no usa ningún deck.
#[tauri::command]
pub fn blob_gc(state: State<'_, AppState>) -> AppResult<GcReport> {
    state.blobs.gc(&state.db, state.is_busy())
}

/// Los decks con imágenes que se pueden optimizar («Liberar espacio»).
#[tauri::command]
pub fn optimize_decks(state: State<'_, AppState>) -> AppResult<Vec<OptimizableDeck>> {
    crate::optimize::optimizable_decks(&state)
}

/// Lo que liberaría optimizar estos decks.
#[tauri::command]
pub fn optimize_estimate(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<OptimizeEstimate> {
    crate::optimize::estimate(&state, &ids)
}

/// Optimiza estos decks, en segundo plano: el avance llega por
/// `optimizar://progress` y el final por `optimizar://done`. Se cancela con
/// `job_cancel` (mientras se hacen los JPEG). No con una partida o un trabajo
/// en marcha: usan estas imágenes.
#[tauri::command]
pub fn optimize_start(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<u32> {
    if state.is_busy() {
        return Err(AppError::new(ErrorCode::Busy));
    }
    let (job_id, cancelled) = state.jobs.register();
    tauri::async_runtime::spawn_blocking(move || {
        let app_state = app.state::<AppState>();
        let _running = app_state.start_job();
        let emitter = app.clone();
        let r = crate::optimize::optimize(&app_state, &ids, &cancelled, |made, total| {
            let _ = emitter.emit(
                "optimizar://progress",
                OptimizeProgress {
                    job_id,
                    done: made,
                    total,
                },
            );
        });
        app_state.jobs.unregister(job_id);
        let end = match r {
            Ok(h) => OptimizeDone {
                job_id,
                images: h.images,
                freed: h.freed,
                cancelled: h.cancelled,
                error: None,
            },
            Err(e) => {
                tracing::warn!(codigo = ?e.code, "no se pudieron optimizar las imágenes");
                OptimizeDone {
                    job_id,
                    images: 0,
                    freed: 0,
                    cancelled: false,
                    error: Some(e),
                }
            }
        };
        let _ = app.emit("optimizar://done", end);
    });
    Ok(job_id)
}

#[tauri::command]
pub fn app_setting_get(state: State<'_, AppState>, key: String) -> AppResult<Option<String>> {
    settings::get(&state.db, &key)
}

#[tauri::command]
pub fn app_setting_set(state: State<'_, AppState>, key: String, value: String) -> AppResult<()> {
    settings::set(&state.db, &key, &value)
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CacheStats {
    pub files: u32,
    #[ts(type = "number")]
    pub bytes: u64,
}

fn walk(dir: &std::path::Path, out: &mut CacheStats) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if let Ok(m) = e.metadata() {
            out.files += 1;
            out.bytes += m.len();
        }
    }
}

fn measure(dir: &std::path::Path) -> CacheStats {
    let mut s = CacheStats { files: 0, bytes: 0 };
    walk(dir, &mut s);
    s
}

/// Borra la carpeta y devuelve lo que ocupaba.
fn empty_folder(dir: &std::path::Path) -> AppResult<CacheStats> {
    let before = measure(dir);
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    Ok(before)
}

/// Lo que ocupa la caché de miniaturas (se puede borrar sin perder nada).
#[tauri::command]
pub fn cache_stats(state: State<'_, AppState>) -> CacheStats {
    measure(&state.renders_dir())
}

/// Borra la caché de miniaturas. 🛑 Nunca toca el almacén de imágenes de los decks.
#[tauri::command]
pub fn cache_clear(state: State<'_, AppState>) -> AppResult<CacheStats> {
    empty_folder(&state.renders_dir())
}

/// Guarda el deck con todas sus imágenes en un `.pbdeck`. En Android `path` es
/// un `content://`: se escribe en la caché y se copia al destino.
#[tauri::command]
pub async fn deck_export_package(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
    path: String,
) -> AppResult<u64> {
    let deck = decks::open(&state.db, &id)?;
    file_access::write(&app, &path, Some("deck.pbdeck"), |destination| {
        crate::package::export(&deck, destination, &state.blobs, &state.db)
    })
}

/// Mete en la biblioteca un `.pbdeck` (ids nuevos, imágenes comprobadas). Un
/// `content://` de Android se copia antes a la caché: el ZIP necesita `Seek`.
#[tauri::command]
pub async fn deck_import_package(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<Deck> {
    let copy = file_access::read(&app, &path, Some("deck.pbdeck"))?;
    let f = std::fs::File::open(&copy)?;
    crate::package::import(std::io::BufReader::new(f), &state.blobs, &state.db)
}

#[tauri::command]
pub fn preset_list(state: State<'_, AppState>, kind: PresetKind) -> AppResult<Vec<Preset>> {
    presets::list(&state.db, kind)
}

#[tauri::command]
pub fn preset_save(
    state: State<'_, AppState>,
    kind: PresetKind,
    name: String,
    json: String,
) -> AppResult<Preset> {
    save_preset(&state.db, kind, &name, &json)
}

fn save_preset(db: &Db, kind: PresetKind, name: &str, json: &str) -> AppResult<Preset> {
    if name.trim().is_empty() {
        return Err(crate::error::AppError::new(
            crate::error::ErrorCode::InvalidInput,
        ));
    }
    presets::save(db, kind, name, json)
}

#[tauri::command]
pub fn preset_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    presets::delete(&state.db, &id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use crate::state::Paths;
    use crate::store::blobs::tests::png;
    use proxy_core::model::ImageOrigin;

    fn current_state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        (dir, s)
    }

    fn write(path: &std::path::Path, bytes: usize) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, vec![7u8; bytes]).unwrap();
    }

    #[test]
    fn a_new_deck_is_empty_with_generic_back() {
        let (_dir, s) = current_state();
        let d = create_deck(&s, "Mi deck").unwrap();
        assert_eq!(d.name, "Mi deck");
        assert!(d.cards.is_empty());
        let back_image = s.blobs.generic_back(&s.db).unwrap();
        assert_eq!(d.default_back.as_ref(), Some(&back_image));
        assert_eq!(back_image.origin, ImageOrigin::Generated);
        // El segundo deck comparte la misma imagen de reverso.
        let other = create_deck(&s, "Otro").unwrap();
        assert_eq!(other.default_back, d.default_back);
        assert_ne!(other.id, d.id);
        assert_eq!(decks::list(&s.db).unwrap().len(), 2);
    }

    #[test]
    fn measuring_cache_counts_files_and_bytes_in_subfolders() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("a.jpg"), 10);
        write(&dir.path().join("x/b.jpg"), 20);
        write(&dir.path().join("x/y/c.jpg"), 30);
        let m = measure(dir.path());
        assert_eq!((m.files, m.bytes), (3, 60));
        // Una carpeta que no existe ocupa cero, sin error.
        let m = measure(&dir.path().join("no-existe"));
        assert_eq!((m.files, m.bytes), (0, 0));
    }

    #[test]
    fn clearing_cache_keeps_deck_images() {
        let (_dir, s) = current_state();
        let img = s
            .blobs
            .put_bytes(&s.db, &png(4, 4, 1), ImageOrigin::Upload)
            .unwrap();
        let renders = s.renders_dir();
        // La caché vive en la carpeta de caché, lejos del almacén.
        assert!(renders.starts_with(&s.paths.cache));
        assert!(!renders.starts_with(&s.paths.data));
        write(&renders.join("ab.jpg"), 100);
        write(&renders.join("cd.jpg"), 50);

        let before = empty_folder(&renders).unwrap();
        assert_eq!((before.files, before.bytes), (2, 150));
        assert!(!renders.exists());
        // La imagen del almacén sigue ahí y se puede leer.
        let (path, _) = s.blobs.locate(&s.db, &img.blob).unwrap().unwrap();
        assert!(path.exists());
        assert!(s.read_blob(&img.blob).is_ok());
        // Vaciar otra vez no falla y ya no hay nada.
        let another = empty_folder(&renders).unwrap();
        assert_eq!((another.files, another.bytes), (0, 0));
    }

    #[test]
    fn a_nameless_preset_is_not_saved() {
        let (_dir, s) = current_state();
        for name in ["", "   ", "\t"] {
            let e = save_preset(&s.db, PresetKind::Print, name, "{}").unwrap_err();
            assert_eq!(e.code, ErrorCode::InvalidInput);
        }
        assert!(presets::list(&s.db, PresetKind::Print).unwrap().is_empty());
        let p = save_preset(&s.db, PresetKind::Print, "  A4 casa ", "{\"a\":1}").unwrap();
        assert_eq!(p.name, "A4 casa");
        assert_eq!(presets::list(&s.db, PresetKind::Print).unwrap(), vec![p]);
    }
}
