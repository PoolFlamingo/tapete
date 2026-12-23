//! **Card editor** (2.0): drafts from Scryfall and collections.
//! The render engine and the preview arrive in later phases.

use tapete_core::design::model::{
    ArtRef, CardDesign, Collection, DesignDraft, DesignLang, DesignWarning,
};
use tapete_core::model::DeckCard;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::design::draft;
use crate::design::free_fonts::{self, FreeFont};
use crate::design::original::{self, OriginalInfo, OriginalProgressEvent};
use crate::design::resources::{FontInfo, PackInfo, SymbolsInfo};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::collections;

/// The draft of a deck card: the mechanical snapshot (English,
/// Spanish and the deck's design language, `lang`), the original names
/// as a starting point and the next free footer number (`used`: the
/// numbers already in the deck).
#[tauri::command]
pub async fn design_draft(
    state: State<'_, AppState>,
    card: DeckCard,
    used: Vec<String>,
    collection: Option<String>,
    lang: Option<DesignLang>,
) -> AppResult<DesignDraft> {
    let lang = lang.unwrap_or_default();
    let data = if let Some(id) = draft::linked_scryfall_id(&card) {
        let api = state.scryfall.clone();
        let en = draft::full_card(&state.db, api.as_ref(), id).await?;
        draft::full_data(&state.db, api.as_ref(), &en, lang).await?
    } else if let Some(r) = draft::external_ref(&card) {
        // A token Scryfall does not have: the data, from its source.
        match r.source {
            tapete_core::model::CardSourceKind::Cockatrice => {
                let c = crate::sources::cockatrice::catalog(&state.external, &state.paths.cache)
                    .await?;
                let f = c
                    .by_id(&r.id)
                    .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("token", &r.id))?;
                draft::cockatrice_data(f, lang, crate::store::now_ms())
            }
        }
    } else if let Some(own) = card.own() {
        let mut data = own.clone();
        tapete_core::design::own_card::add_language(&mut data, lang);
        data
    } else {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "unlinked"));
    };
    let collection_data = match &collection {
        Some(c) => collections::get(&state.db, c)?,
        None => None,
    };
    let mut b = draft::assemble_draft(&card, data, collection_data.as_ref(), &used);
    draft::fill_texts(&mut b.design, lang);
    Ok(b)
}

#[tauri::command]
pub fn collection_list(state: State<'_, AppState>) -> AppResult<Vec<Collection>> {
    collections::list(&state.db)
}

#[tauri::command]
pub fn collection_save(
    state: State<'_, AppState>,
    collection: Collection,
) -> AppResult<Collection> {
    collections::save(&state.db, &collection)
}

#[tauri::command]
pub fn collection_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    collections::delete(&state.db, &id)
}

// ── Fonts, packs and symbols ───────────────────────────────────────────────

#[tauri::command]
pub fn fonts_list(state: State<'_, AppState>) -> AppResult<Vec<FontInfo>> {
    state.design.fonts()
}

/// Imports a `.ttf`/`.otf` font. On Android `path` is a `content://`: it is
/// copied to the cache with the name the system gives it (the extension, or, if it
/// has none, it is recognized by the content).
#[tauri::command]
pub fn font_import(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<FontInfo> {
    let copy = crate::file_access::read(&app, &path, None)?;
    state.design.import_font(&copy)
}

#[tauri::command]
pub fn font_remove(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.design.remove_font(&id)
}

#[tauri::command]
pub fn packs_list(state: State<'_, AppState>) -> AppResult<Vec<PackInfo>> {
    state.design.packs()
}

/// Imports a frame pack from a folder or a `.zip` (on Android, only
/// the ZIP: there is no folder picker).
#[tauri::command]
pub fn pack_import(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<PackInfo> {
    let copy = crate::file_access::read(&app, &path, None)?;
    state.design.import_pack(&copy)
}

#[tauri::command]
pub fn pack_remove(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.design.remove_pack(&id)
}

/// The free fonts that can be downloaded and whether they are already there.
#[tauri::command]
pub fn fonts_free_list(state: State<'_, AppState>) -> AppResult<Vec<FreeFont>> {
    free_fonts::list(&state)
}

/// Downloads and imports a free font from the catalog.
#[tauri::command]
pub async fn font_free_download(state: State<'_, AppState>, id: String) -> AppResult<FreeFont> {
    free_fonts::download(&state, &id).await
}

/// The state of the "Original" frames (downloaded or not).
#[tauri::command]
pub fn original_info(state: State<'_, AppState>) -> AppResult<OriginalInfo> {
    original::info(&state)
}

/// Downloads the missing "Original" frames; reports through `original://progress`.
#[tauri::command]
pub async fn original_download(app: AppHandle, state: State<'_, AppState>) -> AppResult<PackInfo> {
    original::download(&state, &|done, total| {
        let _ = app.emit("original://progress", OriginalProgressEvent { done, total });
    })
    .await
}

/// The downloadable frame packs (Balatro…) and their state.
#[tauri::command]
pub fn packs_downloadable_list(
    state: State<'_, AppState>,
) -> AppResult<Vec<crate::design::downloadable_packs::DownloadablePackInfo>> {
    crate::design::downloadable_packs::list(&state)
}

/// The frames the saved deck asks for (with the current collections), are missing and can be
/// downloaded: the screen shows a notice with a button to download them.
#[tauri::command]
pub fn packs_missing(
    state: State<'_, AppState>,
    deck_id: String,
) -> AppResult<Vec<crate::design::downloadable_packs::MissingPack>> {
    use crate::design::downloadable_packs as d;
    let deck = crate::store::decks::open(&state.db, &deck_id)?;
    let cols = crate::design::paint::collections_by_id(&state)?;
    d::missing(&state, d::deck_packs(&deck, &cols))
}

/// Downloads a frame pack from the packs repository; reports through
/// `packs://progress`.
#[tauri::command]
pub async fn pack_downloadable_download(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> AppResult<PackInfo> {
    let id2 = id.clone();
    crate::design::downloadable_packs::download(&state, &id, &move |done, total| {
        let _ = app.emit(
            "packs://progress",
            crate::design::downloadable_packs::PackDownloadProgressEvent {
                id: id2.clone(),
                done,
                total,
            },
        );
    })
    .await
}

/// An extra of a downloadable pack (back, token, finished card) into the image
/// store.
#[tauri::command]
pub fn pack_extra_use(
    state: State<'_, AppState>,
    id: String,
    path: String,
) -> AppResult<tapete_core::model::FaceImage> {
    crate::design::downloadable_packs::use_extra(&state, &id, &path)
}

/// The state of the symbols; if missing or old, downloads them first.
#[tauri::command]
pub async fn symbols_status(state: State<'_, AppState>, refresh: bool) -> AppResult<SymbolsInfo> {
    state
        .design
        .ensure_symbols(state.scryfall.as_ref(), refresh)
        .await?;
    state.design.symbols_info()
}

// ── Preview, save and remove ───────────────────────────────────────────────

/// Runs `f` on a separate thread with the app state (renders are heavy).
async fn on_thread<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppState) -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(move || f(&app.state::<AppState>()))
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?
}

/// Registers the design being edited for the preview (`/d/<fingerprint>/<width>`).
#[tauri::command]
pub async fn design_register(
    app: AppHandle,
    design: CardDesign,
    face: u32,
    lang: DesignLang,
) -> AppResult<String> {
    on_thread(app, move |s| {
        crate::design::preview::register(s, &design, face, lang)
    })
    .await
}

/// The card without the art and where it goes, to move it live
/// (`tapimg://…/c/<fingerprint>/<width>`). In composed and large cards, the
/// whole card with that part's hole. `None` if the part has no
/// art of its own.
#[tauri::command]
pub async fn design_overlay(
    app: AppHandle,
    design: CardDesign,
    face: u32,
    lang: DesignLang,
    width: u32,
) -> AppResult<Option<crate::design::preview::LayerInfo>> {
    if !crate::protocol::WIDTHS.contains(&width) {
        return Err(AppError::new(ErrorCode::InvalidInput).with("width", width));
    }
    on_thread(app, move |s| {
        crate::design::preview::layer(s, &design, face, lang, width)
    })
    .await
}

/// The issues of a design: text that does not fit, handwritten rules, missing symbols or
/// fonts…
#[tauri::command]
pub async fn design_fit_report(
    app: AppHandle,
    design: CardDesign,
    lang: DesignLang,
) -> AppResult<Vec<DesignWarning>> {
    on_thread(app, move |s| {
        crate::design::preview::notices(s, &design, lang)
    })
    .await
}

/// "Design the deck": drafts of the cards without a design, in order. Each
/// finished card arrives through `design://progress`; the end, through
/// `design://done`. Cancelled with `job_cancel`.
#[tauri::command]
pub fn design_drafts_for_deck(
    app: AppHandle,
    state: State<'_, AppState>,
    cards: Vec<DeckCard>,
    used: Vec<String>,
    collection: Option<String>,
    lang: DesignLang,
) -> AppResult<u32> {
    let collection_data = match &collection {
        Some(c) => collections::get(&state.db, c)?,
        None => None,
    };
    let (job_id, cancelled) = state.jobs.register();
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        let _job_guard = st.start_job();
        let r = crate::design::batch::make_drafts(
            &app,
            job_id,
            cards,
            used,
            collection_data,
            lang,
            &cancelled,
        )
        .await;
        st.jobs.unregister(job_id);
        let _ = tauri::Emitter::emit(
            &app,
            "design://done",
            crate::design::batch::DesignDoneEvent {
                job_id,
                error: r.err(),
            },
        );
    });
    Ok(job_id)
}

/// Completes the design language `lang` in the designed cards of the deck: downloads
/// its fonts if it is Japanese, Korean or Chinese, and the printing of each card
/// that lacks it. Each finished card arrives through `designlang://progress`; the
/// end, through `designlang://done`. Cancelled with `job_cancel`.
#[tauri::command]
pub fn design_complete_lang(
    app: AppHandle,
    state: State<'_, AppState>,
    cards: Vec<DeckCard>,
    lang: DesignLang,
) -> AppResult<u32> {
    let (job_id, cancelled) = state.jobs.register();
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        let _job_guard = st.start_job();
        let r = crate::design::language::complete_deck(&app, job_id, cards, lang, &cancelled).await;
        st.jobs.unregister(job_id);
        let _ = tauri::Emitter::emit(
            &app,
            "designlang://done",
            crate::design::batch::DesignDoneEvent {
                job_id,
                error: r.err(),
            },
        );
    });
    Ok(job_id)
}

/// Exports the designed cards as PNG to a folder, each language in its
/// own (`es/`, `en/`, `fr/`…).
/// Progress arrives through `designpng://progress`; the end, through `designpng://done`.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn design_export_png(
    app: AppHandle,
    state: State<'_, AppState>,
    cards: Vec<DeckCard>,
    folder: String,
    card_size: tapete_core::model::CardSize,
    dpi: u32,
    langs: Vec<DesignLang>,
    seal: Option<tapete_core::seal::SealStyle>,
) -> AppResult<u32> {
    // How the seal looks: that of the deck's print settings (without it, the factory one).
    let seal = seal.unwrap_or_default();
    if !matches!(dpi, 300 | 600 | 900) || langs.is_empty() {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "png"));
    }
    let (job_id, cancelled) = state.jobs.register();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<AppState>();
        let _job_guard = st.start_job();
        let on_progress = |done, total| {
            let _ = tauri::Emitter::emit(
                &app,
                "designpng://progress",
                crate::design::png::DesignPngProgressEvent {
                    job_id,
                    done,
                    total,
                },
            );
        };
        let r = if crate::file_access::is_uri(&folder) {
            // Android: there is no folder picker. `folder` is the `content://`
            // of a ZIP with the same per-language folders.
            png_to_zip(
                &app,
                &st,
                &cards,
                &folder,
                card_size,
                dpi,
                &langs,
                seal,
                &cancelled,
                &on_progress,
            )
        } else {
            crate::design::png::export_png(
                &st,
                &cards,
                std::path::Path::new(&folder),
                card_size,
                dpi,
                &langs,
                seal,
                &cancelled,
                &on_progress,
            )
        };
        st.jobs.unregister(job_id);
        let (files, error) = match r {
            Ok(n) => (n, None),
            Err(e) => (0, Some(e)),
        };
        let _ = tauri::Emitter::emit(
            &app,
            "designpng://done",
            crate::design::png::DesignPngDoneEvent {
                job_id,
                files,
                error,
            },
        );
    });
    Ok(job_id)
}

/// The card PNGs in a temporary folder, packed into the ZIP the
/// person chose (`destination`: an Android `content://`).
#[allow(clippy::too_many_arguments)]
fn png_to_zip(
    app: &AppHandle,
    st: &AppState,
    cards: &[DeckCard],
    destination: &str,
    card: tapete_core::model::CardSize,
    dpi: u32,
    langs: &[DesignLang],
    seal: tapete_core::seal::SealStyle,
    cancelled: &std::sync::atomic::AtomicBool,
    on_progress: &dyn Fn(u32, u32),
) -> AppResult<u32> {
    let temp_zip = crate::file_access::temporary(app, "png.zip")?;
    let folder = temp_zip.path().with_file_name("png");
    let n = crate::design::png::export_png(
        st,
        cards,
        &folder,
        card,
        dpi,
        langs,
        seal,
        cancelled,
        on_progress,
    )?;
    crate::file_access::zip_folder(&folder, temp_zip.path())?;
    crate::file_access::copy_to(app, destination, temp_zip.path())?;
    Ok(n)
}

/// Suggested (experimental) translation of a face without text in `lang` (a
/// language with printed cards): identical official sentences from other cards and
/// its type line. It is never applied on its own: the screen shows it and the
/// user decides.
#[tauri::command]
pub async fn design_suggest_translation(
    state: State<'_, AppState>,
    design: CardDesign,
    face: u32,
    lang: DesignLang,
) -> AppResult<crate::design::translation::Suggestion> {
    if lang == DesignLang::En || !lang.has_printed_cards() {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "language"));
    }
    let f = design
        .card
        .faces
        .get(face as usize)
        .ok_or_else(|| AppError::new(ErrorCode::InvalidInput).with("reason", "face"))?;
    crate::design::translation::suggest(
        state.scryfall.as_ref(),
        &f.name,
        &f.type_line.en,
        &f.rules.en,
        lang.code(),
    )
    .await
}

/// How a face is laid out (layout and wrapped text), for the editor.
#[tauri::command]
pub fn design_structure(
    design: CardDesign,
    face: u32,
    lang: DesignLang,
) -> tapete_core::design::layout_engine::LayoutSummary {
    tapete_core::design::layout_engine::layout_summary(&design, face as usize, lang)
}

/// Applies the design to the card (thumbnail in the store) and returns it; the
/// screen puts it in the deck.
#[tauri::command]
pub async fn design_save(
    app: AppHandle,
    card: DeckCard,
    design: CardDesign,
    lang: DesignLang,
) -> AppResult<DeckCard> {
    on_thread(app, move |s| {
        crate::design::preview::apply(s, &card, &design, lang)
    })
    .await
}

/// Leaves the card as it was before the design.
#[tauri::command]
pub fn design_remove(card: DeckCard) -> DeckCard {
    crate::design::preview::remove(&card)
}

/// Renumbers the designs in deck order; returns the cards
/// that change, already with their thumbnail.
#[tauri::command]
pub async fn design_renumber(
    app: AppHandle,
    cards: Vec<DeckCard>,
    lang: DesignLang,
) -> AppResult<Vec<DeckCard>> {
    on_thread(app, move |s| {
        crate::design::preview::renumber(s, &cards, lang)
    })
    .await
}

/// Redoes the outdated thumbnails of the open deck; returns the cards
/// that change (the screen applies them all at once).
#[tauri::command]
pub async fn design_rerender(
    app: AppHandle,
    cards: Vec<DeckCard>,
    lang: DesignLang,
) -> AppResult<Vec<DeckCard>> {
    on_thread(app, move |s| {
        crate::design::preview::rerender(s, &cards, lang)
    })
    .await
}

// ── Art ────────────────────────────────────────────────────────────────────

/// The image on the system clipboard; `None` if there is none.
#[tauri::command]
pub async fn art_from_clipboard(app: AppHandle) -> AppResult<Option<ArtRef>> {
    let Some(img) = crate::design::clipboard::image(&app).await? else {
        return Ok(None);
    };
    on_thread(app, move |s| {
        crate::design::art::from_image(s, &img).map(Some)
    })
    .await
}

/// A file already imported into the store (`blob_import_files`).
#[tauri::command]
pub fn art_from_blob(state: State<'_, AppState>, blob: String) -> AppResult<ArtRef> {
    crate::design::art::from_blob(&state, &blob)
}

/// Scryfall's `art_crop`.
#[tauri::command]
pub async fn art_from_scryfall(
    state: State<'_, AppState>,
    scryfall_id: String,
    face: Option<u32>,
) -> AppResult<ArtRef> {
    crate::design::art::from_scryfall(&state, &scryfall_id, face.unwrap_or(0) as usize).await
}

/// Crops the art of a finished card (fractions from 0 to 1).
#[tauri::command]
pub async fn art_from_card(
    app: AppHandle,
    blob: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> AppResult<ArtRef> {
    on_thread(app, move |s| {
        crate::design::art::from_card(s, &blob, x, y, w, h)
    })
    .await
}
