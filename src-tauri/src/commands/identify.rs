//! **Vincular una carta propia con la real de Scryfall**: identificarla (por
//! su nombre de fichero y, si se pide, por OCR de la carta entera: título,
//! pie y el resto, contra el catálogo de nombres de Scryfall) y traer los
//! datos de la elegida para la info de carta y las estadísticas.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use proxy_core::model::CardMeta;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use ts_rs::TS;

use super::cards::{summarize, CardSummary};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::ocr;
use crate::originals::{self, FooterReading};
use crate::scryfall::cache;
use crate::scryfall::client::CardApi;
use crate::scryfall::models::ScryCard;
use crate::scryfall::resolve::meta_of;
use crate::scryfall::{names, tokens};
use crate::state::AppState;

/// Cuántos textos se prueban como mucho (pista + pie + título del OCR).
const MAX_TEXTS: usize = 6;
/// Cuántas cartas se proponen.
const MAX_CANDIDATES: usize = 12;
/// Cuántas trae como mucho la búsqueda de lo escrito en el diálogo («waste» →
/// todas las que lo llevan en el nombre): cuatro páginas de Scryfall.
const MAX_TYPED: usize = 700;
/// Lo que se añade a cada búsqueda: los tokens (Scryfall no los da sin
/// `include:extras`), pero no las cartas de ilustración (art series) ni las
/// portadas de los sobres de Jumpstart.
const EXTRAS: &str = "include:extras -layout:art_series -layout:front_card";

/// Lo seguro que es la carta propuesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Confidence {
    /// El nombre (o el nombre impreso) es exactamente uno de los textos.
    Exact,
    /// Se parece mucho (una letra mal leída por el OCR, una tilde…).
    Probable,
    /// Hay candidatas, pero ninguna se parece lo bastante.
    None,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardIdentify {
    /// Lo que se ha leído: los nombres del pie y luego el título (vacío sin OCR).
    pub lines: Vec<String>,
    /// Cartas propuestas, la más probable primero.
    pub candidates: Vec<CardSummary>,
    /// La propuesta (id de Scryfall), si alguna se parece lo bastante.
    pub best: Option<String>,
    pub confidence: Confidence,
    /// La colección, el número y el idioma leídos en el pie (con OCR). El
    /// idioma es el de la imagen: se guarda al vincular.
    #[serde(rename = "pie")]
    pub footer: Option<FooterReading>,
}

/// Para comparar nombres: minúsculas, sin tildes ni signos.
pub fn normalize(s: &str) -> String {
    let without_accents: String = s
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    without_accents
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Parecido entre 0 y 1 (1 − distancia de edición relativa). Dos letras
/// cambiadas de sitio cuentan como un solo error («Menmarch» por «Memnarch»):
/// es el fallo típico de quien escribe el nombre a mano en la carta.
pub fn similarity(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let (n, m) = (a.len(), b.len());
    // Distancia de Damerau (alineamiento óptimo) con tres filas.
    let mut row_before_last: Vec<usize> = vec![0; m + 1];
    let mut previous: Vec<usize> = (0..=m).collect();
    let mut row: Vec<usize> = vec![0; m + 1];
    for i in 1..=n {
        row[0] = i;
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut d = (previous[j] + 1)
                .min(row[j - 1] + 1)
                .min(previous[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(row_before_last[j - 2] + 1);
            }
            row[j] = d;
        }
        std::mem::swap(&mut row_before_last, &mut previous);
        std::mem::swap(&mut previous, &mut row);
    }
    1.0 - previous[m] as f64 / n.max(m) as f64
}

/// Desde cuánto parecido una propuesta es «probable».
const PROBABLE_THRESHOLD: f64 = 0.85;

/// Elige la mejor candidata para estos textos y dice lo segura que es.
pub fn score(candidates: &[CardSummary], texts: &[String]) -> (Option<String>, Confidence) {
    let texts: Vec<String> = texts
        .iter()
        .map(|t| normalize(t))
        .filter(|t| t.len() >= 3)
        .collect();
    // A igual parecido gana la carta que se llama así entera frente a la que
    // solo tiene una cara con ese nombre: «Lightning Bolt» es Lightning Bolt,
    // no «Emeritus of Conflict // Lightning Bolt».
    let mut best: Option<(&CardSummary, f64, bool)> = None;
    for c in candidates {
        let mut names: Vec<(String, bool)> = vec![(c.name.clone(), true)];
        names.extend(c.printed_name.clone().map(|n| (n, true)));
        if c.name.contains("//") {
            names.extend(c.name.split("//").map(|s| (s.trim().to_string(), false)));
        }
        for (n, is_whole) in names.iter().map(|(n, e)| (normalize(n), *e)) {
            for t in &texts {
                let p = similarity(&n, t);
                let improves = match best {
                    None => true,
                    Some((_, m, e)) => p > m + 1e-9 || ((p - m).abs() <= 1e-9 && is_whole && !e),
                };
                if improves {
                    best = Some((c, p, is_whole));
                }
            }
        }
    }
    match best {
        Some((c, p, _)) if p >= 0.999 => (Some(c.id.clone()), Confidence::Exact),
        Some((c, p, _)) if p >= PROBABLE_THRESHOLD => (Some(c.id.clone()), Confidence::Probable),
        _ => (None, Confidence::None),
    }
}

/// ¿Están descargados los modelos del OCR? (Para avisar de la primera vez.)
#[tauri::command]
pub fn ocr_ready(state: State<'_, AppState>) -> bool {
    ocr::models_ready(&state.paths.data)
}

/// Busca un texto como nombre en inglés y, si no, como nombre impreso en
/// cualquier idioma.
async fn search(state: &AppState, text: &str) -> AppResult<Vec<ScryCard>> {
    let clean = text.replace('"', "");
    let exact_one = state
        .scryfall
        .search(&format!("!\"{clean}\" {EXTRAS}"), false, 4)
        .await
        .unwrap_or_default();
    if !exact_one.is_empty() {
        return Ok(exact_one);
    }
    Ok(search_in_name(state, &clean, 6).await)
}

/// Las cartas que llevan el texto en el nombre, en inglés o impreso en
/// cualquier idioma: una por carta (con impresiones, las de la primera por
/// orden alfabético llenaban la lista: «waste» daba seis Adarkar Wastes).
async fn search_in_name(state: &AppState, text: &str, max: usize) -> Vec<ScryCard> {
    let clean = text.replace('"', "");
    state
        .scryfall
        .search_multilingual(&format!("lang:any \"{clean}\" {EXTRAS}"), max)
        .await
        .unwrap_or_default()
}

/// Lo que más se parece a lo escrito, primero: el nombre igual, luego el que
/// empieza así, luego el que tiene una palabra que empieza así y el resto
/// (en cada grupo, el orden de Scryfall, alfabético). A igual parecido, la
/// carta que se llama así entera antes que la que solo tiene una cara así:
/// «Treasure» antes que «Dinosaur // Treasure».
fn sort_by_typed(cards: &mut [ScryCard], typed: &str) {
    let e = normalize(typed);
    let rank = |name: &str| {
        let n = normalize(name);
        if n == e {
            0
        } else if n.starts_with(&e) {
            1
        } else if n.split(' ').any(|p| p.starts_with(&e)) {
            2
        } else {
            3
        }
    };
    cards.sort_by_key(|c| {
        let printed = c.printed_name.as_deref().map_or(3, rank);
        let whole_rank = rank(&c.name).min(printed);
        let face = c.name.split("//").map(rank).min().unwrap_or(3);
        (2 * whole_rank).min(2 * face + 1)
    });
}

#[tauri::command]
pub async fn card_identify(
    state: State<'_, AppState>,
    blob: String,
    hint: Option<String>,
    ocr: bool,
) -> AppResult<CardIdentify> {
    identify(&state, &blob, hint.as_deref(), ocr, true).await
}

/// `escrito`: la pista la ha escrito quien busca (el diálogo), así que además
/// se buscan todas las cartas que la llevan en el nombre, no solo la exacta.
async fn identify(
    state: &AppState,
    blob: &str,
    hint: Option<&str>,
    ocr: bool,
    typed: bool,
) -> AppResult<CardIdentify> {
    let hint_texts: Vec<String> = hint
        .map(ocr::clean_text)
        .filter(|h| h.len() >= 3)
        .into_iter()
        .collect();
    let ocr_reading = if ocr {
        let (bytes, _) = state.read_blob(blob)?;
        let img = proxy_core::imaging::decode::decode(&bytes)?;
        read_image(state, img).await?
    } else {
        ocr::OcrReading::default()
    };
    propose(state, ocr_reading, &hint_texts, typed).await
}

/// Lee con el OCR una carta entera (baja los modelos la primera vez). Pesado:
/// va en un hilo aparte.
pub async fn read_image(state: &AppState, img: image::RgbaImage) -> AppResult<ocr::OcrReading> {
    let data = state.paths.data.clone();
    if !ocr::models_ready(&data) {
        ocr::download_models(&data).await?;
    }
    tauri::async_runtime::spawn_blocking(move || ocr::read_card(&data, &img))
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?
}

/// Propone la carta real para lo leído (`leido`) y la pista (el nombre del
/// fichero o lo escrito, ya limpia). `escrito`: la pista la ha escrito quien
/// busca, así que además se buscan todas las cartas que la llevan en el nombre.
pub async fn propose(
    state: &AppState,
    ocr_reading: ocr::OcrReading,
    hint_texts: &[String],
    typed: bool,
) -> AppResult<CardIdentify> {
    let hint_texts: Vec<String> = hint_texts.to_vec();
    // El pie primero: cuando trae el nombre original, es el inglés exacto (el
    // título de una carta propia suele ser inventado).
    let main_texts: Vec<String> = hint_texts
        .iter()
        .chain(&ocr_reading.footer)
        .chain(&ocr_reading.title)
        .cloned()
        .collect();

    // Los nombres reales que aparecen en la carta, buscados en local en el
    // catálogo de Scryfall: la pista (el nombre del fichero o lo escrito) y,
    // en lo leído, el nombre original esté donde esté (`originales`). Si
    // nada, lo más parecido a la pista (una letra mal escrita).
    let mut certain: Vec<String> = Vec::new();
    let mut approximate: Vec<String> = Vec::new();
    match names::name_index(&state.scryfall, &state.paths.cache).await {
        Ok(index) => {
            for t in &hint_texts {
                certain.extend(index.exact_name(t).or_else(|| index.at_start(t)));
            }
            for a in originals::search(&ocr_reading.lines, &index) {
                if a.fuzzy {
                    approximate.push(a.name);
                } else {
                    certain.push(a.name);
                }
            }
            if certain.is_empty() && approximate.is_empty() {
                approximate.extend(
                    hint_texts
                        .iter()
                        .filter_map(|t| index.similarity(t))
                        .map(|h| h.name),
                );
            }
        }
        Err(e) => tracing::warn!(codigo = ?e.code, "sin catálogo de nombres"),
    }

    // La colección y el número del pie dan la carta exacta.
    let footer = if ocr_reading.lines.is_empty() {
        None
    } else {
        match names::set_codes(&state.scryfall, &state.paths.cache).await {
            Ok(sets) => originals::read_footer(&ocr_reading.lines, &sets),
            Err(e) => {
                tracing::warn!(codigo = ?e.code, "sin la lista de sets");
                None
            }
        }
    };

    let mut seen = HashSet::new();
    let mut tried = HashSet::new();
    let mut cards = Vec::new();

    let mut from_footer: Option<String> = None;
    if let Some(p) = &footer {
        if let Ok(Some(c)) = state.scryfall.card_lang(&p.set, &p.number, "en").await {
            from_footer = Some(c.id.clone());
            seen.insert(c.id.clone());
            cards.push(c);
        }
    }

    // Las fichas: Scryfall no las devuelve sin `include:extras` y casi no las
    // tiene en otros idiomas, así que se buscan por su tipo en inglés
    // («Ficha de criatura — Guerrero» → `Warrior`).
    let tokens = if ocr_reading.token {
        tokens::candidates(ocr_reading.title.iter().chain(&ocr_reading.rest))
    } else {
        Vec::new()
    };
    let mut first_token: Option<String> = None;
    for english in &tokens {
        let q = format!("!\"{english}\" t:token include:extras");
        let mut found = state
            .scryfall
            .search(&q, false, 6)
            .await
            .unwrap_or_default();
        // Primero las que se llaman así, no las de dos caras («Dinosaur // Treasure»).
        found.sort_by_key(|c| c.name != *english);
        for c in found {
            first_token.get_or_insert_with(|| c.id.clone());
            if seen.insert(c.id.clone()) {
                cards.push(c);
            }
        }
    }

    let to_search = certain.iter().chain(&approximate).chain(&main_texts);
    for t in to_search {
        if tried.len() >= MAX_TEXTS || !tried.insert(normalize(t)) {
            continue;
        }
        for c in search(state, t).await? {
            if seen.insert(c.id.clone()) {
                cards.push(c);
            }
        }
        if cards.len() >= MAX_CANDIDATES {
            break;
        }
    }
    cards.truncate(MAX_CANDIDATES);
    // Nada en Scryfall: puede ser el nombre impreso en otro idioma de una
    // carta que Scryfall no tiene en ese idioma (las antiguas en español):
    // su nombre inglés por otras fuentes, y ese a Scryfall.
    if cards.is_empty() {
        let language = footer
            .as_ref()
            .and_then(|p| p.language.clone())
            .unwrap_or_else(|| "es".into());
        let texts: Vec<String> = hint_texts
            .iter()
            .chain(&ocr_reading.title)
            .cloned()
            .collect();
        for t in texts.iter().take(2) {
            for english in crate::sources::english_names(state, t, &language).await {
                for c in search(state, &english).await? {
                    if seen.insert(c.id.clone()) {
                        cards.push(c);
                    }
                }
                certain.push(english);
            }
        }
        cards.truncate(MAX_CANDIDATES);
    }
    // Lo escrito, en todo el nombre: «waste» trae Wastes, Snow-Covered
    // Wastes, Lay Waste…, lo más parecido primero.
    if typed {
        for t in &hint_texts {
            let mut found = search_in_name(state, t, MAX_TYPED).await;
            sort_by_typed(&mut found, t);
            for c in found {
                if seen.insert(c.id.clone()) {
                    cards.push(c);
                }
            }
        }
    }
    let mut candidates = summarize(state, cards);
    // Las fichas que Scryfall no tiene (Cockatrice): las que se llaman como
    // algo leído o escrito; con lo escrito, también las que lo llevan.
    let read_texts: Vec<String> = certain
        .iter()
        .chain(&hint_texts)
        .chain(&ocr_reading.title)
        .cloned()
        .collect();
    let mut externals = crate::sources::search_cockatrice(state, &read_texts, true).await;
    if typed {
        externals.extend(crate::sources::search_cockatrice(state, &hint_texts, false).await);
    }
    for e in externals {
        if !candidates.iter().any(|c| c.id == e.id) {
            candidates.push(e);
        }
    }
    // Los aproximados no puntúan: la propuesta se mide contra lo leído, y así
    // una letra mal leída sale como «probable» para que se revise.
    let texts: Vec<String> = certain.iter().chain(&main_texts).cloned().collect();
    let (mut best, mut confidence) = score(&candidates, &texts);
    // Una ficha encontrada por su tipo traducido no se parece a lo leído
    // («Guerrero» no es «Warrior»), pero es la propuesta; hay varias versiones
    // de cada ficha, así que se deja como probable para revisarla.
    // La del pie, si lo leído no da otra: puede ser un pie copiado de otra
    // carta (las plantillas lo traen), así que solo probable.
    if confidence == Confidence::None {
        if let Some(id) = from_footer {
            best = Some(id);
            confidence = Confidence::Probable;
        }
    }
    if confidence == Confidence::None {
        if let Some(id) = first_token {
            best = Some(id);
            confidence = Confidence::Probable;
        }
    }
    // La propuesta, la primera de la lista.
    if let Some(i) = best
        .as_ref()
        .and_then(|b| candidates.iter().position(|c| &c.id == b))
    {
        let c = candidates.remove(i);
        candidates.insert(0, c);
    }
    Ok(CardIdentify {
        lines: ocr_reading
            .footer
            .into_iter()
            .chain(ocr_reading.title)
            .collect(),
        candidates,
        best,
        confidence,
        footer,
    })
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IdentifyRequest {
    pub blob: String,
    /// El nombre que ya tiene la carta (el del fichero).
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IdentifyProgressEvent {
    pub job_id: u32,
    pub done: u32,
    pub total: u32,
    pub blob: String,
    /// `None` si esa carta falló (la imagen no se pudo leer…): se sigue con las demás.
    pub result: Option<CardIdentify>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IdentifyDoneEvent {
    pub job_id: u32,
    pub error: Option<AppError>,
}

/// Identifica muchas cartas propias de una vez (la revisión en bloque). Cada
/// resultado llega por `identify://progress`; el final, por `identify://done`.
/// Se cancela con `job_cancel`.
#[tauri::command]
pub fn identify_batch(
    app: AppHandle,
    state: State<'_, AppState>,
    items: Vec<IdentifyRequest>,
    ocr: bool,
) -> u32 {
    let (job_id, cancelled) = state.jobs.register();
    tauri::async_runtime::spawn(async move {
        let app_state = app.state::<AppState>();
        let _running = app_state.start_job();
        let r = run_batch(&app, &app_state, job_id, &items, ocr, &cancelled).await;
        app_state.jobs.unregister(job_id);
        let _ = app.emit(
            "identify://done",
            IdentifyDoneEvent {
                job_id,
                error: r.err(),
            },
        );
    });
    job_id
}

async fn run_batch(
    app: &AppHandle,
    app_state: &AppState,
    job_id: u32,
    items: &[IdentifyRequest],
    ocr: bool,
    cancelled: &AtomicBool,
) -> AppResult<()> {
    // Los modelos, antes de empezar (y una sola vez).
    if ocr && !ocr::models_ready(&app_state.paths.data) {
        ocr::download_models(&app_state.paths.data).await?;
    }
    let total = items.len() as u32;
    for (i, it) in items.iter().enumerate() {
        if cancelled.load(Ordering::SeqCst) {
            return Err(AppError::new(ErrorCode::Cancelled));
        }
        let result = identify(app_state, &it.blob, it.hint.as_deref(), ocr, false).await;
        if let Err(e) = &result {
            // Sin red no tiene sentido seguir carta a carta.
            if e.code == ErrorCode::Network {
                return Err(e.clone());
            }
            tracing::warn!(blob = %it.blob, codigo = ?e.code, "no se pudo identificar");
        }
        let _ = app.emit(
            "identify://progress",
            IdentifyProgressEvent {
                job_id,
                done: i as u32 + 1,
                total,
                blob: it.blob.clone(),
                result: result.ok(),
            },
        );
    }
    Ok(())
}

/// Lo que sabe de sí una carta propia vinculada a una de otra fuente.
#[tauri::command]
pub async fn card_link_external(
    state: State<'_, AppState>,
    source: proxy_core::model::CardSourceKind,
    id: String,
) -> AppResult<CardMeta> {
    match source {
        proxy_core::model::CardSourceKind::Cockatrice => {
            let c =
                crate::sources::cockatrice::catalog(&state.external, &state.paths.cache).await?;
            let f = c
                .by_id(&id)
                .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("ficha", &id))?;
            Ok(crate::sources::cockatrice_meta(f))
        }
    }
}

/// Los datos de la carta elegida (de la caché si están; si no, de Scryfall,
/// y se guardan para que las estadísticas funcionen sin red).
#[tauri::command]
pub async fn card_link(state: State<'_, AppState>, scryfall_id: String) -> AppResult<CardMeta> {
    if let Some((c, _)) = cache::read(&state.db, &scryfall_id)? {
        return Ok(meta_of(&c, false));
    }
    let c = state
        .scryfall
        .card(&scryfall_id)
        .await?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("carta", &scryfall_id))?;
    cache::save(&state.db, &c)?;
    Ok(meta_of(&c, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_card(id: &str, name: &str, printed: Option<&str>) -> CardSummary {
        CardSummary {
            id: id.into(),
            name: name.into(),
            printed_name: printed.map(Into::into),
            lang: "en".into(),
            set: "x".into(),
            set_name: "X".into(),
            collector_number: "1".into(),
            thumb: None,
            highres: true,
            image_status: None,
            is_dfc: false,
            type_line: None,
            source: None,
        }
    }

    #[test]
    fn typed_text_sorts_by_similarity() {
        let card = |name: &str, printed: Option<&str>| {
            serde_json::from_value::<ScryCard>(serde_json::json!({
                "id": name, "name": name, "printed_name": printed, "lang": "en",
                "set": "x", "set_name": "X", "collector_number": "1", "layout": "normal",
            }))
            .unwrap()
        };
        let mut cs = vec![
            card("Adarkar Wastes", None),
            card("Lay Waste", None),
            card("Wasteland", None),
            card("Biowaste Blob", None),
            card("Wastes", None),
            card("Ball Lightning", Some("Waste")),
            card("Dinosaur // Waste", None),
        ];
        sort_by_typed(&mut cs, "waste");
        let names: Vec<_> = cs.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Ball Lightning",
                "Dinosaur // Waste",
                "Wasteland",
                "Wastes",
                "Adarkar Wastes",
                "Lay Waste",
                "Biowaste Blob"
            ]
        );
    }

    #[test]
    fn normalize_strips_accents_and_signs() {
        assert_eq!(normalize("  Anillo  Solar!"), "anillo solar");
        assert_eq!(normalize("Lim-Dûl's Vault"), "lim dul s vault");
        assert_eq!(normalize("Ñandú, Ágil"), "nandu agil");
    }

    #[test]
    fn the_similarity() {
        assert_eq!(similarity("abc", "abc"), 1.0);
        assert!(similarity("birds of paradise", "birds of paradlse") > 0.9);
        assert!(similarity("sol ring", "city of brass") < 0.5);
        // Dos letras cambiadas de sitio: un error.
        assert_eq!(similarity("menmarch", "memnarch"), 0.875);
        assert_eq!(similarity("", "abc"), 0.0);
    }

    #[test]
    fn exact_probable_or_none() {
        let cs = vec![
            sample_card("a", "City of Brass", None),
            sample_card("b", "Sol Ring", Some("Anillo solar")),
        ];
        let t = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        assert_eq!(
            score(&cs, &t(&["Castillo Real", "City of Brass"])),
            (Some("a".into()), Confidence::Exact)
        );
        assert_eq!(
            score(&cs, &t(&["Anillo Solar"])),
            (Some("b".into()), Confidence::Exact)
        );
        assert_eq!(
            score(&cs, &t(&["Anil1o solar"])),
            (Some("b".into()), Confidence::Probable)
        );
        assert_eq!(score(&cs, &t(&["Dragón rojo"])), (None, Confidence::None));
    }

    #[test]
    fn a_dfc_matches_either_face() {
        let cs = vec![sample_card(
            "d",
            "Delver of Secrets // Insectile Aberration",
            None,
        )];
        let t = vec!["Insectile Aberration".to_string()];
        assert_eq!(score(&cs, &t).1, Confidence::Exact);
    }

    #[test]
    fn same_name_prefers_whole_card_over_a_face() {
        let t = vec!["Lightning Bolt".to_string()];
        // La de doble cara llega primero (así la devolvía Scryfall).
        let cs = vec![
            sample_card("dfc", "Emeritus of Conflict // Lightning Bolt", None),
            sample_card("bolt", "Lightning Bolt", None),
        ];
        assert_eq!(score(&cs, &t), (Some("bolt".into()), Confidence::Exact));
        // Y en el otro orden, igual.
        let cs: Vec<_> = cs.into_iter().rev().collect();
        assert_eq!(score(&cs, &t).0.as_deref(), Some("bolt"));
        // Por su nombre impreso también cuenta como entera.
        let cs = vec![
            sample_card("dfc", "Emeritus of Conflict // Lightning Bolt", None),
            sample_card("es", "Lightning Bolt", Some("Relámpago")),
        ];
        let t = vec!["Relámpago".to_string()];
        assert_eq!(score(&cs, &t).0.as_deref(), Some("es"));
    }
}

/// Prueba en vivo (red y modelos del OCR): identifica las imágenes de una
/// carpeta. `PB_OCR_DATOS=<carpeta con modelos/> PB_ID_DIR=<carpeta con
/// imágenes> cargo test --release --lib identify::en_vivo -- --ignored --nocapture`.
#[cfg(test)]
mod live_tests {
    use super::*;
    use crate::state::Paths;

    #[tokio::test]
    #[ignore]
    async fn identifies_a_folder() {
        let tmp = std::env::temp_dir().join("pb-identify");
        let _ = std::fs::remove_dir_all(&tmp);
        let data = tmp.join("datos");
        std::fs::create_dir_all(&data).unwrap();
        let origin_value = std::path::PathBuf::from(std::env::var("PB_OCR_DATOS").unwrap());
        std::os::unix::fs::symlink(origin_value.join("modelos"), data.join("modelos")).unwrap();
        let state = AppState::open(Paths {
            data,
            cache: tmp.join("cache"),
        })
        .unwrap();
        let mut file_paths: Vec<_> = std::fs::read_dir(std::env::var("PB_ID_DIR").unwrap())
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "png"))
            .collect();
        file_paths.sort();
        for (path, img) in file_paths
            .iter()
            .zip(state.blobs.import_files(&state.db, &file_paths).unwrap())
        {
            let r = identify(&state, &img.blob, None, true, false)
                .await
                .unwrap();
            let chosen = r
                .best
                .as_ref()
                .and_then(|b| r.candidates.iter().find(|c| &c.id == b));
            println!(
                "{:?}: {:?} → {:?} ({:?})",
                path.file_name().unwrap(),
                r.lines,
                chosen.map(|c| (&c.name, &c.set)),
                r.confidence
            );
        }
    }
}
