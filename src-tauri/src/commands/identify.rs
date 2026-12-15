//! **Linking a custom card with the real Scryfall one**: identifying it (by
//! its file name and, if asked, by OCR of the whole card: title,
//! footer and the rest, against the Scryfall name catalog) and fetching the
//! data of the chosen one for the card info and the statistics.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use tapete_core::model::CardMeta;
use tauri::{AppHandle, Emitter, Manager, State};
use ts_rs::TS;

use super::cards::{summarize, CardSummary};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::ocr;
use crate::originals::{self, FooterReading};
use crate::scryfall::cache;
use crate::scryfall::client::CardApi;
use crate::scryfall::models::ScryCard;
use crate::scryfall::price_basis::{self, Currency};
use crate::scryfall::resolve::meta_of;
use crate::scryfall::{names, tokens};
use crate::state::AppState;

/// How many texts are tried at most (hint + footer + title from the OCR).
const MAX_TEXTS: usize = 6;
/// How many cards are proposed.
const MAX_CANDIDATES: usize = 12;
/// How many the search for what was typed in the dialog brings at most («waste» →
/// all those with it in the name): four Scryfall pages.
const MAX_TYPED: usize = 700;
/// What is added to each search: tokens (Scryfall does not give them without
/// `include:extras`), but not the art cards (art series) or the
/// Jumpstart pack covers.
const EXTRAS: &str = "include:extras -layout:art_series -layout:front_card";

/// How sure the proposed card is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Confidence {
    /// The name (or the printed name) is exactly one of the texts.
    Exact,
    /// It is very similar (a letter misread by the OCR, an accent…).
    Probable,
    /// There are candidates, but none is similar enough.
    None,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardIdentify {
    /// What has been read: the footer names and then the title (empty without OCR).
    pub lines: Vec<String>,
    /// Proposed cards, the most likely first.
    pub candidates: Vec<CardSummary>,
    /// The proposal (Scryfall id), if any is similar enough.
    pub best: Option<String>,
    pub confidence: Confidence,
    /// The set, number and language read in the footer (with OCR). The
    /// language is the image's: it is saved on linking.
    pub footer: Option<FooterReading>,
    /// The printing the footer names, when linking: the card is linked on its cheapest printing
    /// (what it costs to play it), and this one is kept apart as the printing of the image
    /// (`CardMeta.imagePrinting`), whose price is only shown, as its look's.
    pub image_printing: Option<ImagePrinting>,
}

/// The printing an image shows, read in its footer.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImagePrinting {
    /// Scryfall id of that printing.
    pub id: String,
    /// Its card's name (it is kept only if the card linked is that one).
    pub name: String,
}

/// To compare names: lowercase, without accents or signs.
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

/// Similarity between 0 and 1 (1 − relative edit distance). Two swapped
/// letters count as a single error («Menmarch» for «Memnarch»):
/// it is the typical mistake of someone writing the name by hand on the card.
pub fn similarity(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let (n, m) = (a.len(), b.len());
    // Damerau distance (optimal alignment) with three rows.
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

/// From what similarity a proposal is "likely".
const PROBABLE_THRESHOLD: f64 = 0.85;

/// Chooses the best candidate for these texts and says how sure it is.
pub fn score(candidates: &[CardSummary], texts: &[String]) -> (Option<String>, Confidence) {
    let texts: Vec<String> = texts
        .iter()
        .map(|t| normalize(t))
        .filter(|t| t.len() >= 3)
        .collect();
    // At equal similarity, the card whose whole name is that wins over the one that
    // only has a face with that name: «Lightning Bolt» is Lightning Bolt,
    // not «Emeritus of Conflict // Lightning Bolt».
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

/// Are the OCR models downloaded? (To warn the first time.)
#[tauri::command]
pub fn ocr_ready(state: State<'_, AppState>) -> bool {
    ocr::models_ready(&state.paths.data)
}

/// Searches a text as an English name and, if not, as a printed name in
/// any language. With `cheapest_in`, the exact name comes on its cheapest printing in that
/// currency (what is proposed for linking): otherwise Scryfall gives its default printing, which
/// may be a promo or a foil-only one, and the deck would be priced on it.
async fn search(
    state: &AppState,
    text: &str,
    cheapest_in: Option<Currency>,
) -> AppResult<Vec<ScryCard>> {
    let clean = text.replace('"', "");
    // Cheapest among the printings that can be played (not memorabilia).
    let prefer = cheapest_in.map_or(String::new(), |c| {
        format!("{} {}", c.prefer_cheapest(), price_basis::PLAYABLE)
    });
    let exact_one = state
        .scryfall
        .search(&format!("!\"{clean}\" {prefer} {EXTRAS}"), false, 4)
        .await
        .unwrap_or_default();
    if !exact_one.is_empty() {
        return Ok(exact_one);
    }
    Ok(search_in_name(state, &clean, 6).await)
}

/// The cards that have the text in the name, in English or printed in
/// any language: one per card (with printings, those of the first in
/// alphabetical order filled the list: «waste» gave six Adarkar Wastes).
async fn search_in_name(state: &AppState, text: &str, max: usize) -> Vec<ScryCard> {
    let clean = text.replace('"', "");
    state
        .scryfall
        .search_multilingual(&format!("lang:any \"{clean}\" {EXTRAS}"), max)
        .await
        .unwrap_or_default()
}

/// What looks most like what was typed, first: the equal name, then the one that
/// starts like that, then the one that has a word starting like that and the rest
/// (within each group, Scryfall's alphabetical order). At equal similarity, the
/// card whose whole name is that before the one that only has a face like that:
/// «Treasure» before «Dinosaur // Treasure».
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

/// `currency`: the proposals come on their cheapest printing in it (euros if not given).
#[tauri::command]
pub async fn card_identify(
    state: State<'_, AppState>,
    blob: String,
    hint: Option<String>,
    ocr: bool,
    currency: Option<Currency>,
) -> AppResult<CardIdentify> {
    let currency = currency.unwrap_or_default();
    identify(&state, &blob, hint.as_deref(), ocr, true, currency).await
}

/// `typed`: the hint was typed by the person searching (the dialog), so in addition
/// all the cards that have it in the name are searched, not just the exact one.
async fn identify(
    state: &AppState,
    blob: &str,
    hint: Option<&str>,
    ocr: bool,
    typed: bool,
    currency: Currency,
) -> AppResult<CardIdentify> {
    let hint_texts: Vec<String> = hint
        .map(ocr::clean_text)
        .filter(|h| h.len() >= 3)
        .into_iter()
        .collect();
    let ocr_reading = if ocr {
        let (bytes, _) = state.read_blob(blob)?;
        let img = tapete_core::imaging::decode::decode(&bytes)?;
        read_image(state, img).await?
    } else {
        ocr::OcrReading::default()
    };
    propose(state, ocr_reading, &hint_texts, typed, Some(currency)).await
}

/// Reads a whole card with the OCR (downloads the models the first time). Heavy:
/// it runs on a separate thread.
pub async fn read_image(state: &AppState, img: image::RgbaImage) -> AppResult<ocr::OcrReading> {
    let data = state.paths.data.clone();
    if !ocr::models_ready(&data) {
        ocr::download_models(&data).await?;
    }
    tauri::async_runtime::spawn_blocking(move || ocr::read_card(&data, &img))
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?
}

/// Proposes the real card for what was read (`ocr_reading`) and the hint (the file
/// name or what was typed, already clean). `typed`: the hint was typed by the person
/// searching, so in addition all the cards that have it in the name are searched.
/// `cheapest_in`: the cards found by name come on their cheapest printing in that currency (for
/// linking a custom image, whose printing does not matter); the one the footer names stays as is.
pub async fn propose(
    state: &AppState,
    ocr_reading: ocr::OcrReading,
    hint_texts: &[String],
    typed: bool,
    cheapest_in: Option<Currency>,
) -> AppResult<CardIdentify> {
    let hint_texts: Vec<String> = hint_texts.to_vec();
    // The footer first: when it has the original name, it is the exact English one (the
    // title of a custom card is usually made up).
    let main_texts: Vec<String> = hint_texts
        .iter()
        .chain(&ocr_reading.footer)
        .chain(&ocr_reading.title)
        .cloned()
        .collect();

    // The real names that appear on the card, searched locally in the
    // Scryfall catalog: the hint (the file name or what was typed) and,
    // in what was read, the original name wherever it is (`originals`). If
    // nothing, the closest thing to the hint (a misspelled letter).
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
        Err(e) => tracing::warn!(code = ?e.code, "no name catalog"),
    }

    // The set and number from the footer give the exact card.
    let footer = if ocr_reading.lines.is_empty() {
        None
    } else {
        match names::set_codes(&state.scryfall, &state.paths.cache).await {
            Ok(sets) => originals::read_footer(&ocr_reading.lines, &sets),
            Err(e) => {
                tracing::warn!(code = ?e.code, "no set list");
                None
            }
        }
    };

    let mut seen = HashSet::new();
    let mut tried = HashSet::new();
    let mut cards = Vec::new();

    let mut from_footer: Option<String> = None;
    let mut image_printing: Option<ImagePrinting> = None;
    if let Some(p) = &footer {
        if let Ok(Some(c)) = state.scryfall.card_lang(&p.set, &p.number, "en").await {
            // Linking: the footer only says which card it is; it is proposed on its cheapest
            // playable printing, and the footer's is kept as the image's.
            let cheapest = match cheapest_in {
                Some(_) if tried.insert(normalize(&c.name)) => search(state, &c.name, cheapest_in)
                    .await?
                    .into_iter()
                    .find(|x| x.oracle_id.is_some() && x.oracle_id == c.oracle_id),
                _ => None,
            };
            if cheapest.is_some() {
                image_printing = Some(ImagePrinting {
                    id: c.id.clone(),
                    name: c.name.clone(),
                });
            }
            let c = cheapest.unwrap_or(c);
            from_footer = Some(c.id.clone());
            seen.insert(c.id.clone());
            cards.push(c);
        }
    }

    // Tokens: Scryfall does not return them without `include:extras` and has almost none
    // in other languages, so they are searched by their type in English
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
        // First those called like that, not the two-faced ones («Dinosaur // Treasure»).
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
        for c in search(state, t, cheapest_in).await? {
            if seen.insert(c.id.clone()) {
                cards.push(c);
            }
        }
        if cards.len() >= MAX_CANDIDATES {
            break;
        }
    }
    cards.truncate(MAX_CANDIDATES);
    // Nothing in Scryfall: it may be the name printed in another language of a
    // card Scryfall does not have in that language (old ones in Spanish):
    // its English name from other sources, and that one to Scryfall.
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
                for c in search(state, &english, cheapest_in).await? {
                    if seen.insert(c.id.clone()) {
                        cards.push(c);
                    }
                }
                certain.push(english);
            }
        }
        cards.truncate(MAX_CANDIDATES);
    }
    // What was typed, anywhere in the name: «waste» brings Wastes, Snow-Covered
    // Wastes, Lay Waste…, the most similar first.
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
    // The tokens Scryfall does not have (Cockatrice): those called like
    // something read or typed; with what was typed, also those that contain it.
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
    // Approximate ones do not score: the proposal is measured against what was read, so
    // a misread letter comes out as "likely" to be reviewed.
    let texts: Vec<String> = certain.iter().chain(&main_texts).cloned().collect();
    let (mut best, mut confidence) = score(&candidates, &texts);
    // A token found by its translated type does not look like what was read
    // («Guerrero» is not «Warrior»), but it is the proposal; there are several versions
    // of each token, so it is left as likely, to be reviewed.
    // The footer one, if what was read gives no other: it may be a footer copied from another
    // card (templates carry it), so only likely.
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
    // The proposal, the first in the list.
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
        image_printing,
    })
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IdentifyRequest {
    pub blob: String,
    /// The name the card already has (the file's).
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
    /// `None` if that card failed (the image could not be read…): continue with the others.
    pub result: Option<CardIdentify>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IdentifyDoneEvent {
    pub job_id: u32,
    pub error: Option<AppError>,
}

/// Identifies many custom cards at once (batch review). Each
/// result arrives through `identify://progress`; the end, through `identify://done`.
/// Cancelled with `job_cancel`.
#[tauri::command]
pub fn identify_batch(
    app: AppHandle,
    state: State<'_, AppState>,
    items: Vec<IdentifyRequest>,
    ocr: bool,
    currency: Option<Currency>,
) -> u32 {
    let currency = currency.unwrap_or_default();
    let (job_id, cancelled) = state.jobs.register();
    tauri::async_runtime::spawn(async move {
        let app_state = app.state::<AppState>();
        let _running = app_state.start_job();
        let r = run_batch(&app, &app_state, job_id, &items, ocr, currency, &cancelled).await;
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
    currency: Currency,
    cancelled: &AtomicBool,
) -> AppResult<()> {
    // The models, before starting (and only once).
    if ocr && !ocr::models_ready(&app_state.paths.data) {
        ocr::download_models(&app_state.paths.data).await?;
    }
    let total = items.len() as u32;
    for (i, it) in items.iter().enumerate() {
        if cancelled.load(Ordering::SeqCst) {
            return Err(AppError::new(ErrorCode::Cancelled));
        }
        let result = identify(
            app_state,
            &it.blob,
            it.hint.as_deref(),
            ocr,
            false,
            currency,
        )
        .await;
        if let Err(e) = &result {
            // Without a network there is no point continuing card by card.
            if e.code == ErrorCode::Network {
                return Err(e.clone());
            }
            tracing::warn!(blob = %it.blob, code = ?e.code, "could not identify");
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

/// What a custom card linked to one from another source knows about itself.
#[tauri::command]
pub async fn card_link_external(
    state: State<'_, AppState>,
    source: tapete_core::model::CardSourceKind,
    id: String,
) -> AppResult<CardMeta> {
    match source {
        tapete_core::model::CardSourceKind::Cockatrice => {
            let c =
                crate::sources::cockatrice::catalog(&state.external, &state.paths.cache).await?;
            let f = c
                .by_id(&id)
                .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("token", &id))?;
            Ok(crate::sources::cockatrice_meta(f))
        }
    }
}

/// The data of the chosen card (from the cache if there; otherwise from Scryfall,
/// and it is saved so that statistics work without a network).
#[tauri::command]
pub async fn card_link(state: State<'_, AppState>, scryfall_id: String) -> AppResult<CardMeta> {
    if let Some((c, _)) = cache::read(&state.db, &scryfall_id)? {
        return Ok(meta_of(&c, false));
    }
    let c = state
        .scryfall
        .card(&scryfall_id)
        .await?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("card", &scryfall_id))?;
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
        // Two swapped letters: one error.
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
        // The double-faced one arrives first (that is how Scryfall returned it).
        let cs = vec![
            sample_card("dfc", "Emeritus of Conflict // Lightning Bolt", None),
            sample_card("bolt", "Lightning Bolt", None),
        ];
        assert_eq!(score(&cs, &t), (Some("bolt".into()), Confidence::Exact));
        // And in the other order, the same.
        let cs: Vec<_> = cs.into_iter().rev().collect();
        assert_eq!(score(&cs, &t).0.as_deref(), Some("bolt"));
        // By its printed name it also counts as whole.
        let cs = vec![
            sample_card("dfc", "Emeritus of Conflict // Lightning Bolt", None),
            sample_card("es", "Lightning Bolt", Some("Relámpago")),
        ];
        let t = vec!["Relámpago".to_string()];
        assert_eq!(score(&cs, &t).0.as_deref(), Some("es"));
    }
}

/// Live test (network and OCR models): identifies the images of a
/// folder. `TAPETE_OCR_DATOS=<folder with modelos/> TAPETE_ID_DIR=<folder with
/// images> cargo test --release --lib identify::live_tests -- --ignored --nocapture`.
#[cfg(test)]
mod live_tests {
    use super::*;
    use crate::state::Paths;

    #[tokio::test]
    #[ignore]
    async fn identifies_a_folder() {
        let tmp = std::env::temp_dir().join("tapete-identify");
        let _ = std::fs::remove_dir_all(&tmp);
        let data = tmp.join("datos");
        std::fs::create_dir_all(&data).unwrap();
        let origin_value = std::path::PathBuf::from(std::env::var("TAPETE_OCR_DATOS").unwrap());
        std::os::unix::fs::symlink(origin_value.join("models"), data.join("models")).unwrap();
        let state = AppState::open(Paths {
            data,
            cache: tmp.join("cache"),
        })
        .unwrap();
        let mut file_paths: Vec<_> = std::fs::read_dir(std::env::var("TAPETE_ID_DIR").unwrap())
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "png"))
            .collect();
        file_paths.sort();
        for (path, img) in file_paths
            .iter()
            .zip(state.blobs.import_files(&state.db, &file_paths).unwrap())
        {
            let r = identify(&state, &img.blob, None, true, false, Currency::Eur)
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
