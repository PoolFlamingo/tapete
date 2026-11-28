//! **Editor de cartas** (la 2.0): borradores desde Scryfall y colecciones.
//! El motor de render y la vista previa llegan en las fases siguientes.

use proxy_core::design::model::{
    ArtRef, CardDesign, Collection, DesignDraft, DesignLang, DesignWarning,
};
use proxy_core::model::DeckCard;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::design::draft;
use crate::design::free_fonts::{self, FreeFont};
use crate::design::original::{self, OriginalInfo, OriginalProgressEvent};
use crate::design::resources::{FontInfo, PackInfo, SymbolsInfo};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::collections;

/// El borrador de una carta del deck: la instantánea mecánica (inglés,
/// español y el idioma de diseño del deck, `lang`), los nombres originales
/// como punto de partida y el siguiente número libre del pie (`usados`: los
/// números que ya hay en el deck).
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
        // Una ficha que Scryfall no tiene: los datos, de su fuente.
        match r.source {
            proxy_core::model::CardSourceKind::Cockatrice => {
                let c = crate::sources::cockatrice::catalog(&state.external, &state.paths.cache)
                    .await?;
                let f = c
                    .by_id(&r.id)
                    .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("ficha", &r.id))?;
                draft::cockatrice_data(f, lang, crate::store::now_ms())
            }
        }
    } else {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "sin_vincular"));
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

// ── Letras, packs y símbolos ───────────────────────────────────────────────

#[tauri::command]
pub fn fonts_list(state: State<'_, AppState>) -> AppResult<Vec<FontInfo>> {
    state.design.fonts()
}

/// Importa una letra `.ttf`/`.otf`. En Android `path` es un `content://`: se
/// copia a la caché con el nombre que le da el sistema (la extensión, o, si no
/// la lleva, se reconoce por el contenido).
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

/// Importa un pack de marcos desde una carpeta o un `.zip` (en Android, solo
/// el ZIP: no hay selector de carpetas).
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

/// Las letras libres que se pueden descargar y si ya están.
#[tauri::command]
pub fn fonts_free_list(state: State<'_, AppState>) -> AppResult<Vec<FreeFont>> {
    free_fonts::list(&state)
}

/// Descarga e importa una letra libre del catálogo.
#[tauri::command]
pub async fn font_free_download(state: State<'_, AppState>, id: String) -> AppResult<FreeFont> {
    free_fonts::download(&state, &id).await
}

/// Cómo están los marcos «Original» (descargados o no).
#[tauri::command]
pub fn original_info(state: State<'_, AppState>) -> AppResult<OriginalInfo> {
    original::info(&state)
}

/// Descarga los marcos «Original» que falten; avisa por `original://progress`.
#[tauri::command]
pub async fn original_download(app: AppHandle, state: State<'_, AppState>) -> AppResult<PackInfo> {
    original::download(&state, &|done, total| {
        let _ = app.emit("original://progress", OriginalProgressEvent { done, total });
    })
    .await
}

/// Los packs de marcos descargables (Balatro…) y cómo están.
#[tauri::command]
pub fn packs_downloadable_list(
    state: State<'_, AppState>,
) -> AppResult<Vec<crate::design::downloadable_packs::DownloadablePackInfo>> {
    crate::design::downloadable_packs::list(&state)
}

/// Los marcos que pide el deck guardado (con las colecciones de ahora), no están y se
/// saben bajar: la pantalla avisa con un botón para descargarlos.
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

/// Descarga un pack de marcos del repositorio de packs; avisa por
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

/// Un extra de un pack descargable (reverso, ficha, carta hecha) al almacén
/// de imágenes.
#[tauri::command]
pub fn pack_extra_use(
    state: State<'_, AppState>,
    id: String,
    path: String,
) -> AppResult<proxy_core::model::FaceImage> {
    crate::design::downloadable_packs::use_extra(&state, &id, &path)
}

/// Cómo están los símbolos; si faltan o son viejos, los descarga antes.
#[tauri::command]
pub async fn symbols_status(state: State<'_, AppState>, refresh: bool) -> AppResult<SymbolsInfo> {
    state
        .design
        .ensure_symbols(state.scryfall.as_ref(), refresh)
        .await?;
    state.design.symbols_info()
}

// ── Vista previa, guardar y quitar ─────────────────────────────────────────

/// Corre `f` en un hilo aparte con el estado de la app (los renders pesan).
async fn on_thread<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppState) -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(move || f(&app.state::<AppState>()))
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?
}

/// Registra el diseño que se edita para la vista previa (`/d/<huella>/<ancho>`).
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

/// La carta sin la ilustración y dónde va, para moverla en directo
/// (`pbimg://…/c/<huella>/<ancho>`). En las compuestas y las grandes, la
/// carta entera con el hueco de esa parte. `None` si la parte no lleva
/// ilustración propia.
#[tauri::command]
pub async fn design_overlay(
    app: AppHandle,
    design: CardDesign,
    face: u32,
    lang: DesignLang,
    width: u32,
) -> AppResult<Option<crate::design::preview::LayerInfo>> {
    if !crate::protocol::WIDTHS.contains(&width) {
        return Err(AppError::new(ErrorCode::InvalidInput).with("ancho", width));
    }
    on_thread(app, move |s| {
        crate::design::preview::layer(s, &design, face, lang, width)
    })
    .await
}

/// Los avisos de un diseño: texto que no cabe, reglas a mano, símbolos o
/// letras que faltan…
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

/// «Diseñar el deck»: borradores de las cartas sin diseño, en orden. Cada
/// carta hecha llega por `design://progress`; el final, por
/// `design://done`. Se cancela con `job_cancel`.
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

/// Completa el idioma de diseño `lang` en las cartas diseñadas del deck: baja
/// sus letras si es japonés, coreano o chino, y la impresión de cada carta a
/// la que le falte. Cada carta hecha llega por `designlang://progress`; el
/// final, por `designlang://done`. Se cancela con `job_cancel`.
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

/// Exporta las cartas diseñadas como PNG a una carpeta, cada idioma en la
/// suya (`es/`, `en/`, `fr/`…). El
/// avance llega por `designpng://progress`; el final, por `designpng://done`.
#[tauri::command]
pub fn design_export_png(
    app: AppHandle,
    state: State<'_, AppState>,
    cards: Vec<DeckCard>,
    folder: String,
    card_size: proxy_core::model::CardSize,
    dpi: u32,
    langs: Vec<DesignLang>,
) -> AppResult<u32> {
    if !matches!(dpi, 300 | 600 | 900) || langs.is_empty() {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "png"));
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
            // Android: no hay selector de carpetas. `folder` es el `content://`
            // de un ZIP con las mismas carpetas por idioma.
            png_to_zip(
                &app,
                &st,
                &cards,
                &folder,
                card_size,
                dpi,
                &langs,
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

/// Los PNG de las cartas en una carpeta temporal, empaquetados en el ZIP que
/// la persona eligió (`destino`: un `content://` de Android).
#[allow(clippy::too_many_arguments)]
fn png_to_zip(
    app: &AppHandle,
    st: &AppState,
    cards: &[DeckCard],
    destination: &str,
    card: proxy_core::model::CardSize,
    dpi: u32,
    langs: &[DesignLang],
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
        cancelled,
        on_progress,
    )?;
    crate::file_access::zip_folder(&folder, temp_zip.path())?;
    crate::file_access::copy_to(app, destination, temp_zip.path())?;
    Ok(n)
}

/// Traducción sugerida (experimental) de una cara sin texto en `lang` (un
/// idioma con cartas impresas): frases oficiales idénticas de otras cartas y
/// su línea de tipo. Nunca se aplica sola: la pantalla la enseña y el
/// usuario decide.
#[tauri::command]
pub async fn design_suggest_translation(
    state: State<'_, AppState>,
    design: CardDesign,
    face: u32,
    lang: DesignLang,
) -> AppResult<crate::design::translation::Suggestion> {
    if lang == DesignLang::En || !lang.has_printed_cards() {
        return Err(AppError::new(ErrorCode::InvalidInput).with("motivo", "idioma"));
    }
    let f = design
        .card
        .faces
        .get(face as usize)
        .ok_or_else(|| AppError::new(ErrorCode::InvalidInput).with("motivo", "cara"))?;
    crate::design::translation::suggest(
        state.scryfall.as_ref(),
        &f.name,
        &f.type_line.en,
        &f.rules.en,
        lang.code(),
    )
    .await
}

/// Cómo se maqueta una cara (layout y texto partido), para el editor.
#[tauri::command]
pub fn design_structure(
    design: CardDesign,
    face: u32,
    lang: DesignLang,
) -> proxy_core::design::layout_engine::LayoutSummary {
    proxy_core::design::layout_engine::layout_summary(&design, face as usize, lang)
}

/// Aplica el diseño a la carta (miniatura en el almacén) y la devuelve; la
/// pantalla la pone en el deck.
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

/// Deja la carta como estaba antes del diseño.
#[tauri::command]
pub fn design_remove(card: DeckCard) -> DeckCard {
    crate::design::preview::remove(&card)
}

/// Vuelve a numerar los diseños por el orden del deck; devuelve las cartas
/// que cambian, ya con su miniatura.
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

/// Rehace las miniaturas desfasadas del deck abierto; devuelve las cartas
/// que cambian (la pantalla las aplica de una vez).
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

// ── Ilustración ────────────────────────────────────────────────────────────

/// La imagen del portapapeles del sistema; `None` si no hay ninguna.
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

/// Un fichero ya importado al almacén (`blob_import_files`).
#[tauri::command]
pub fn art_from_blob(state: State<'_, AppState>, blob: String) -> AppResult<ArtRef> {
    crate::design::art::from_blob(&state, &blob)
}

/// El `art_crop` de Scryfall.
#[tauri::command]
pub async fn art_from_scryfall(
    state: State<'_, AppState>,
    scryfall_id: String,
    face: Option<u32>,
) -> AppResult<ArtRef> {
    crate::design::art::from_scryfall(&state, &scryfall_id, face.unwrap_or(0) as usize).await
}

/// Recorta la ilustración de una carta ya hecha (fracciones de 0 a 1).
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
