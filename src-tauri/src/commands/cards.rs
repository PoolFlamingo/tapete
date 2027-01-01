//! Cards: resolving a list against Scryfall, searching, choosing a variant,
//! importing from Archidekt.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tapete_core::decklist::ParsedDecklist;
use tapete_core::model::{
    is_game_piece, BackSpec, CardEdits, CardSource, DeckCard, FaceImage, ImageOrigin,
};
use tauri::{AppHandle, Emitter, Manager, State};
use ts_rs::TS;

use crate::archidekt;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::client::CardApi;
use crate::scryfall::image::{self, CardImage, SharperCard};
use crate::scryfall::models::{ScryCard, SetInfo};
use crate::scryfall::query::{exact_name, sort_exact, typed, EXTRAS};
use crate::scryfall::resolve::{
    self, ResolveOptions, ResolvePhase, ResolveProgress, ResolveResult, ResolveStore,
};
use crate::scryfall::{cache, client::Scryfall};
use crate::state::AppState;
use crate::table::images::is_scryfall_id;

/// Saves in the app store and records it in the Scryfall cache.
struct InApp<'a>(&'a AppState);

impl ResolveStore for InApp<'_> {
    fn save(&self, bytes: &[u8], origin_value: ImageOrigin) -> AppResult<FaceImage> {
        self.0.blobs.put_bytes(&self.0.db, bytes, origin_value)
    }
    fn record(&self, c: &ScryCard) -> AppResult<()> {
        cache::save(&self.0.db, c)
    }
    async fn english_name(&self, name: &str, language: &str) -> Option<String> {
        crate::sources::english_names(self.0, name, language)
            .await
            .into_iter()
            .next()
    }
    async fn external_by_name(&self, name: &str) -> AppResult<Option<DeckCard>> {
        let c = crate::sources::cockatrice::catalog(&self.0.external, &self.0.paths.cache).await?;
        let Some(f) = c
            .exact_matches(name)
            .into_iter()
            .find(|f| !f.images.is_empty())
        else {
            return Ok(None);
        };
        crate::sources::cockatrice_card(self.0, &f.id)
            .await
            .map(Some)
    }
    async fn externals_created_by(&self, cards: &[String]) -> AppResult<Vec<DeckCard>> {
        let c = crate::sources::cockatrice::catalog(&self.0.external, &self.0.paths.cache).await?;
        let mut ids: Vec<String> = Vec::new();
        for n in cards {
            for f in c.created_by(n) {
                if !f.images.is_empty() && !ids.contains(&f.id) {
                    ids.push(f.id.clone());
                }
            }
        }
        let mut out = Vec::new();
        for id in ids {
            match crate::sources::cockatrice_card(self.0, &id).await {
                Ok(card) => out.push(card),
                Err(e) => {
                    tracing::warn!(code = ?e.code, token_id = %id, "Cockatrice token without an image")
                }
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResolveProgressEvent {
    pub job_id: u32,
    pub progress: ResolveProgress,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResolveDoneEvent {
    pub job_id: u32,
    pub result: Option<ResolveResult>,
    pub error: Option<AppError>,
}

/// Starts resolving a list. Returns the job id; progress arrives
/// through `resolve://progress` and the end through `resolve://done`.
#[tauri::command]
pub fn resolve_decklist(
    app: AppHandle,
    state: State<'_, AppState>,
    list: ParsedDecklist,
    options: ResolveOptions,
) -> u32 {
    let (job_id, cancelled) = state.jobs.register();
    tauri::async_runtime::spawn(async move {
        let app_state = app.state::<AppState>();
        let _running = app_state.start_job();
        let api: &Scryfall = &app_state.scryfall;
        let emitter = app.clone();
        let r = resolve::resolve(api, &InApp(&app_state), &list, &options, &cancelled, |p| {
            let _ = emitter.emit(
                "resolve://progress",
                ResolveProgressEvent {
                    job_id,
                    progress: p,
                },
            );
        })
        .await;
        app_state.jobs.unregister(job_id);
        let (result, error) = match r {
            Ok(x) => (Some(x), None),
            Err(e) => (None, Some(e)),
        };
        let _ = app.emit(
            "resolve://done",
            ResolveDoneEvent {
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
pub struct SharpenDoneEvent {
    pub job_id: u32,
    pub cards: Vec<SharperCard>,
    pub error: Option<AppError>,
}

/// Looks for the sharp image of deck cards Scryfall has in low resolution. Returns the job id;
/// progress arrives through `resolve://progress` and the end through `sharpen://done`.
#[tauri::command]
pub fn cards_sharpen(
    app: AppHandle,
    state: State<'_, AppState>,
    mut ids: Vec<String>,
) -> AppResult<u32> {
    ids.sort();
    ids.dedup();
    if ids.len() > MAX_SHARPEN || !ids.iter().all(|id| is_scryfall_id(id)) {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    let (job_id, cancelled) = state.jobs.register();
    tauri::async_runtime::spawn(async move {
        let app_state = app.state::<AppState>();
        let _running = app_state.start_job();
        let api: &Scryfall = &app_state.scryfall;
        let r = image::sharpen(api, &InApp(&app_state), &ids, &cancelled, |done, total| {
            let _ = app.emit(
                "resolve://progress",
                ResolveProgressEvent {
                    job_id,
                    progress: ResolvePhase::Images.step(done, total),
                },
            );
        })
        .await;
        app_state.jobs.unregister(job_id);
        let (cards, error) = match r {
            Ok(x) => (x, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        let _ = app.emit(
            "sharpen://done",
            SharpenDoneEvent {
                job_id,
                cards,
                error,
            },
        );
    });
    Ok(job_id)
}

/// More different cards than any deck has.
const MAX_SHARPEN: usize = 5_000;

#[tauri::command]
pub fn job_cancel(state: State<'_, AppState>, job_id: u32) -> bool {
    state.jobs.cancel(job_id)
}

/// A printing, for the search results and the variant picker.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardSummary {
    pub id: String,
    pub name: String,
    pub printed_name: Option<String>,
    pub lang: String,
    pub set: String,
    pub set_name: String,
    pub collector_number: String,
    /// Fingerprint to request the thumbnail from the protocol (`tapimg://…/t/<fingerprint>`).
    pub thumb: Option<String>,
    pub highres: bool,
    pub image_status: Option<String>,
    pub is_dfc: bool,
    pub type_line: Option<String>,
    /// Which source it comes from, if not Scryfall (`id` is then the one there).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "fuente")]
    pub source: Option<tapete_core::model::CardSourceKind>,
}

/// Records the URL of a thumbnail for the protocol (`/t/<fingerprint>`).
pub(crate) fn register_thumbnail(state: &AppState, url: &str) -> String {
    let h = url_fingerprint(url);
    if let Ok(mut r) = state.thumbnails.lock() {
        if r.len() > 5_000 {
            r.clear();
        }
        r.insert(h.clone(), url.to_string());
    }
    h
}

fn url_fingerprint(url: &str) -> String {
    Sha256::digest(url.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub(crate) fn summarize(state: &AppState, cards: Vec<ScryCard>) -> Vec<CardSummary> {
    let mut registry = state.thumbnails.lock().ok();
    cards
        .into_iter()
        .map(|c| {
            let url = c
                .face_uris(0)
                .and_then(|u| u.normal.clone().or_else(|| u.small.clone()));
            let thumb = url.map(|u| {
                let h = url_fingerprint(&u);
                if let Some(r) = registry.as_mut() {
                    if r.len() > 5_000 {
                        r.clear();
                    }
                    r.insert(h.clone(), u);
                }
                h
            });
            CardSummary {
                id: c.id.clone(),
                printed_name: c.printed_name.clone(),
                lang: c.lang.clone(),
                set: c.set.clone(),
                set_name: c.set_name.clone(),
                collector_number: c.collector_number.clone(),
                thumb,
                highres: c.highres_image,
                image_status: c.image_status.clone(),
                is_dfc: c.is_dfc(),
                type_line: c.type_line.clone(),
                name: c.name,
                source: None,
            }
        })
        .collect()
}

fn language_filter(lang: &Option<String>) -> String {
    match lang.as_deref() {
        Some(l) if !l.is_empty() && l != "any" => format!(" lang:{l}"),
        _ => String::new(),
    }
}

/// The `card_search` query.
fn search_query(q: &str, lang: &Option<String>, highres_only: bool) -> String {
    let mut query = format!("{}{} {EXTRAS}", typed(q), language_filter(lang));
    if highres_only {
        query.push_str(" is:hires");
    }
    query
}

/// How many printings of a card are brought at most: six Scryfall pages (Forest has more than 800
/// only in English).
const MAX_PRINTINGS: usize = 1_050;
/// How many cards of a set: all of them (Secret Lair has more than 2000).
const MAX_SET: usize = 3_500;

/// The `card_prints` query: all printings of an exact name.
pub(crate) fn printings_query(name: &str, lang: &Option<String>, highres_only: bool) -> String {
    let mut q = format!("{}{} {EXTRAS}", exact_name(name), language_filter(lang));
    if highres_only {
        q.push_str(" is:hires");
    }
    q
}

/// The `set_cards` query: the code and the type, with nothing other than
/// letters (and digits in the code), so that no other query slips in.
fn set_query(code: &str, type_filter: Option<String>) -> String {
    let code: String = code.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    // It is cleaned before checking whether it is empty: «-» cannot leave a dangling `t:`.
    let kind = type_filter.map(|t| {
        t.chars()
            .filter(|c| c.is_ascii_alphabetic())
            .collect::<String>()
    });
    match kind.filter(|t| !t.is_empty()) {
        // The tokens of a set are in one of their own (`ltr` → `tltr`), with its emblems and
        // helper cards.
        Some(t) if t == "token" => {
            format!("(e:{code} or e:t{code}) (t:token or t:emblem or t:dungeon or t:card) {EXTRAS}")
        }
        Some(t) => format!("e:{code} t:{t}"),
        None => format!("e:{code}"),
    }
}

#[tauri::command]
pub async fn card_autocomplete(state: State<'_, AppState>, q: String) -> AppResult<Vec<String>> {
    if q.trim().len() < 2 {
        return Ok(Vec::new());
    }
    state.scryfall.autocomplete(q.trim()).await
}

/// Searches cards (max. 50) with Scryfall syntax.
#[tauri::command]
pub async fn card_search(
    state: State<'_, AppState>,
    q: String,
    lang: Option<String>,
    highres_only: bool,
) -> AppResult<Vec<CardSummary>> {
    let query = search_query(&q, &lang, highres_only);
    let mut r = state.scryfall.search(&query, lang.is_some(), 50).await?;
    // An exact name: before those that only have a face called that.
    if let Some(name) = q
        .trim()
        .strip_prefix("!\"")
        .and_then(|n| n.strip_suffix('"'))
    {
        sort_exact(&mut r, name, None);
    }
    let mut v = summarize(&state, r);
    // The tokens Scryfall does not have (English only and without asking for high
    // resolution: the Cockatrice ones are not). Placed after, unless it is called
    // exactly that and Scryfall has none with that name.
    if lang.as_deref().is_none_or(|l| l == "en") && !highres_only {
        let externals =
            crate::sources::search_cockatrice(&state, std::slice::from_ref(&q), false).await;
        merge_externals(&mut v, externals, &q);
    }
    Ok(v)
}

/// Appends those from other sources after, or before if one is called exactly
/// what was searched and none from Scryfall is.
fn merge_externals(v: &mut Vec<CardSummary>, externals: Vec<CardSummary>, q: &str) {
    use crate::commands::identify::normalize;
    let q = normalize(q);
    let exact_in_scryfall = v.iter().any(|c| normalize(&c.name) == q);
    let (in_front, behind): (Vec<_>, Vec<_>) = externals
        .into_iter()
        .partition(|c| !exact_in_scryfall && normalize(&c.name) == q);
    v.splice(0..0, in_front);
    v.extend(behind);
}

/// All printings of a card (variant picker). With `like` (the Scryfall id of one of them), first
/// those of the same card: many different tokens are called the same (Spirit).
#[tauri::command]
pub async fn card_prints(
    state: State<'_, AppState>,
    name: String,
    lang: Option<String>,
    highres_only: bool,
    like: Option<String>,
) -> AppResult<Vec<CardSummary>> {
    let q = printings_query(&name, &lang, highres_only);
    // Without results (a token Scryfall does not have) the list comes empty. A failure is told
    // below: silenced, no network looked like a card without printings.
    let (mut r, failure) = match state.scryfall.search(&q, true, MAX_PRINTINGS).await {
        Ok(r) => (r, None),
        Err(e) => (Vec::new(), Some(e)),
    };
    let same = like
        .and_then(|id| cache::read(&state.db, &id).ok().flatten())
        .and_then(|(c, _)| c.oracle_id);
    sort_exact(&mut r, &name, same.as_deref());
    let mut v = summarize(&state, r);
    if lang.as_deref().is_none_or(|l| l == "en") && !highres_only {
        let externals =
            crate::sources::search_cockatrice(&state, std::slice::from_ref(&name), true).await;
        v.extend(externals);
    }
    match failure {
        Some(e) if v.is_empty() => Err(e),
        _ => Ok(v),
    }
}

/// Brings a card from another source as a deck card (a custom one with its image
/// and the link), to add it or to replace another.
#[tauri::command]
pub async fn card_fetch_external(
    state: State<'_, AppState>,
    source: tapete_core::model::CardSourceKind,
    id: String,
) -> AppResult<DeckCard> {
    let _running = state.start_job();
    match source {
        tapete_core::model::CardSourceKind::Cockatrice => {
            crate::sources::cockatrice_card(&state, &id).await
        }
    }
}

/// A token missing from the deck and the card that creates it.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SuggestedToken {
    pub card: CardSummary,
    pub created_by: String,
}

/// **Detect tokens** in an existing deck: those its cards create (including
/// the linked custom ones) and that it does not have. It only proposes them; the
/// chosen ones are added with `card_fetch`.
#[tauri::command]
pub async fn deck_tokens_detect(
    state: State<'_, AppState>,
    cards: Vec<DeckCard>,
) -> AppResult<Vec<SuggestedToken>> {
    let _running = state.start_job();
    let db = &state.db;
    let found = crate::scryfall::auto_tokens::missing_from_deck(
        state.scryfall.as_ref(),
        &cards,
        |id| cache::read(db, id).ok().flatten().map(|(c, _)| c),
        &std::sync::atomic::AtomicBool::new(false),
    )
    .await?;
    for f in &found {
        cache::save(db, &f.token)?;
    }
    let creators: Vec<String> = found.iter().map(|f| f.created_by.clone()).collect();
    let summary = summarize(&state, found.into_iter().map(|f| f.token).collect());
    let mut out: Vec<SuggestedToken> = summary
        .into_iter()
        .zip(creators)
        .map(|(card, created_by)| SuggestedToken { card, created_by })
        .collect();
    // The tokens Scryfall does not have (Cockatrice) that the deck's cards
    // create, if not already there (by name: also a handmade custom one).
    if let Ok(cat) = crate::sources::cockatrice::catalog(&state.external, &state.paths.cache).await
    {
        let mut existing: std::collections::HashSet<String> = cards
            .iter()
            .map(|c| c.meta.name.to_lowercase())
            .chain(out.iter().map(|p| p.card.name.to_lowercase()))
            .collect();
        for c in &cards {
            for f in cat.created_by(&c.meta.name) {
                if !f.images.is_empty() && existing.insert(f.name.to_lowercase()) {
                    out.push(SuggestedToken {
                        card: crate::sources::cockatrice_summary(&state, f),
                        created_by: c.meta.name.clone(),
                    });
                }
            }
        }
    }
    Ok(out)
}

/// Downloads a specific printing and returns it as a deck card (to
/// add it or to replace the image of another).
#[tauri::command]
pub async fn card_fetch(state: State<'_, AppState>, scryfall_id: String) -> AppResult<DeckCard> {
    let _running = state.start_job();
    fetch_card(state.scryfall.as_ref(), &state, &scryfall_id).await
}

/// What `card_fetch` does, with whatever Scryfall it is given.
pub(crate) async fn fetch_card<A: CardApi>(
    api: &A,
    state: &AppState,
    scryfall_id: &str,
) -> AppResult<DeckCard> {
    let c = api
        .card(scryfall_id)
        .await?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("card", scryfall_id))?;
    cache::save(&state.db, &c)?;
    let save = |img: Option<CardImage>| {
        img.map(|i| state.blobs.put_bytes(&state.db, &i.bytes, i.origin))
            .transpose()
    };
    let front = image::of(api, &c, 0).await?;
    let mut meta = crate::scryfall::resolve::meta_of(&c, false);
    if let Some(i) = &front {
        i.quality.note(&mut meta);
    }
    let front = save(front)?;
    let back = if c.is_dfc() {
        save(image::of(api, &c, 1).await?)?.map(|image| BackSpec::Dfc { image })
    } else {
        None
    };
    Ok(DeckCard {
        id: uuid::Uuid::new_v4().to_string(),
        source: if is_game_piece(Some(&c.layout), c.type_line.as_deref()) {
            CardSource::Token {
                scryfall_id: c.id.clone(),
            }
        } else {
            CardSource::Scryfall {
                scryfall_id: c.id.clone(),
            }
        },
        front,
        back: back.unwrap_or(BackSpec::DeckDefault),
        edits: CardEdits::default(),
        locked: false,
        meta,
        design: None,
        mark: None,
        own_data: None,
    })
}

#[tauri::command]
pub async fn sets_list(state: State<'_, AppState>) -> AppResult<Vec<SetInfo>> {
    state.scryfall.sets().await
}

/// The cards of a set, optionally of one type (Creature, Instant…).
#[tauri::command]
pub async fn set_cards(
    state: State<'_, AppState>,
    code: String,
    type_filter: Option<String>,
) -> AppResult<Vec<CardSummary>> {
    let q = set_query(&code, type_filter);
    let r = state.scryfall.search(&q, false, MAX_SET).await?;
    Ok(summarize(&state, r))
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchidektImport {
    /// The equivalent text, for the list box.
    pub text: String,
    pub list: ParsedDecklist,
}

/// Imports a public Archidekt deck from its URL.
#[tauri::command]
pub async fn import_archidekt(url: String, include_sideboard: bool) -> AppResult<ArchidektImport> {
    let id = archidekt::id_from_url(&url)
        .ok_or_else(|| AppError::new(ErrorCode::InvalidInput).with("reason", "bad_url"))?;
    let api = format!("https://archidekt.com/api/decks/{id}/");
    let r = crate::tls::reqwest(reqwest::Client::builder())
        .user_agent(crate::tls::USER_AGENT)
        .build()
        .map_err(crate::error::network_error)?
        .get(&api)
        .send()
        .await
        .map_err(crate::error::network_error)?;
    tracing::info!(host = "archidekt.com", path = %format!("/api/decks/{id}/"), status = r.status().as_u16(), "network");
    if r.status() == reqwest::StatusCode::NOT_FOUND || r.status() == reqwest::StatusCode::FORBIDDEN
    {
        return Err(AppError::new(ErrorCode::NotFound).with("deck", id));
    }
    if !r.status().is_success() {
        return Err(crate::error::http_status_error(r.status()));
    }
    let text = r.text().await.map_err(crate::error::network_error)?;
    let i = archidekt::from_json(&text, include_sideboard)?;
    Ok(ArchidektImport {
        text: i.text,
        list: i.list,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scryfall::models::Collection;
    use crate::scryfall::resolve::tests::sample_card;
    use crate::state::Paths;
    use crate::store::blobs::tests::png;
    use serde_json::json;
    use std::sync::Mutex;

    fn current_state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        (dir, s)
    }

    /// A fake Scryfall: gives the cards it has and downloads real
    /// PNGs (distinct per URL).
    struct Api {
        cards: Vec<ScryCard>,
        downloads: Mutex<Vec<String>>,
    }

    fn api(cards: Vec<ScryCard>) -> Api {
        Api {
            cards,
            downloads: Mutex::new(Vec::new()),
        }
    }

    impl CardApi for Api {
        async fn collection(
            &self,
            _: &[crate::scryfall::models::Identifier],
        ) -> AppResult<Collection> {
            Ok(Collection::default())
        }
        async fn card(&self, id: &str) -> AppResult<Option<ScryCard>> {
            Ok(self.cards.iter().find(|c| c.id == id).cloned())
        }
        async fn card_lang(&self, _: &str, _: &str, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn search(&self, _: &str, _: bool, _: usize) -> AppResult<Vec<ScryCard>> {
            Ok(Vec::new())
        }
        async fn download(&self, url: &str) -> AppResult<Vec<u8>> {
            self.downloads.lock().unwrap().push(url.to_string());
            let seed = url.bytes().fold(0u8, |a, b| a.wrapping_add(b));
            Ok(png(6, 8, seed))
        }
    }

    // ── Queries ──

    #[test]
    fn url_fingerprint_is_stable_and_distinct() {
        let a = url_fingerprint("https://img/a.jpg");
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(a, url_fingerprint("https://img/a.jpg"));
        assert_ne!(a, url_fingerprint("https://img/b.jpg"));
    }

    #[test]
    fn the_language_filter() {
        assert_eq!(language_filter(&None), "");
        assert_eq!(language_filter(&Some(String::new())), "");
        assert_eq!(language_filter(&Some("any".into())), "");
        assert_eq!(language_filter(&Some("es".into())), " lang:es");
    }

    #[test]
    fn search_trims_and_adds_language_and_hires() {
        assert_eq!(
            search_query("  goblin  ", &None, false),
            format!("goblin {EXTRAS}")
        );
        assert_eq!(
            search_query("t:goblin", &Some("es".into()), true),
            format!("t:goblin lang:es {EXTRAS} is:hires")
        );
        // The language is for both, not only for the last one.
        assert_eq!(
            search_query("goblin or elf", &Some("es".into()), false),
            format!("(goblin or elf) lang:es {EXTRAS}")
        );
    }

    #[test]
    fn printings_ask_exact_name_without_stray_quotes() {
        // With the extras: without them, Scryfall has no printing of a Food.
        assert_eq!(
            printings_query("Food", &Some("en".into()), false),
            format!("!\"Food\" lang:en {EXTRAS}")
        );
        // Quotes in the name would close the query too early.
        assert_eq!(
            printings_query("Kongming, \"Sleeping Dragon\"", &Some("any".into()), true),
            format!("!\"Kongming, Sleeping Dragon\" {EXTRAS} is:hires")
        );
    }

    #[test]
    fn set_and_type_cannot_inject_another_query() {
        assert_eq!(set_query("neo", None), "e:neo");
        assert_eq!(set_query("neo) or (e:dmu", None), "e:neooredmu");
        assert_eq!(
            set_query("neo", Some("creature".into())),
            "e:neo t:creature"
        );
        assert_eq!(
            set_query("neo", Some("creature or t:land".into())),
            "e:neo t:creatureortland"
        );
        assert_eq!(
            set_query("ltr", Some("token".into())),
            format!("(e:ltr or e:tltr) (t:token or t:emblem or t:dungeon or t:card) {EXTRAS}")
        );
        // An empty type, or one left empty after cleaning it, does not filter.
        assert_eq!(set_query("neo", Some(String::new())), "e:neo");
        assert_eq!(set_query("neo", Some("-!".into())), "e:neo");
    }

    // ── Summaries ──

    #[test]
    fn summary_records_thumbnails_for_protocol() {
        let (_dir, s) = current_state();
        let cards = vec![
            sample_card(
                json!({"id":"a","name":"A","lang":"en","set":"m11","collector_number":"1",
                "image_uris":{"normal":"https://img/a-n.jpg","small":"https://img/a-s.jpg"}}),
            ),
            sample_card(
                json!({"id":"b","name":"B","lang":"es","set":"m11","collector_number":"2",
                "image_uris":{"small":"https://img/b-s.jpg"}}),
            ),
            sample_card(
                json!({"id":"c","name":"C // D","lang":"en","set":"isd","collector_number":"3","layout":"transform",
                "card_faces":[{"name":"C","image_uris":{"normal":"https://img/c0.jpg"}},
                              {"name":"D","image_uris":{"normal":"https://img/c1.jpg"}}]}),
            ),
            sample_card(
                json!({"id":"d","name":"D","lang":"en","set":"m11","collector_number":"4"}),
            ),
        ];
        let r = summarize(&s, cards);
        assert_eq!(r.len(), 4);
        assert_eq!(r[0].thumb, Some(url_fingerprint("https://img/a-n.jpg")));
        // Without the normal one, the small one.
        assert_eq!(r[1].thumb, Some(url_fingerprint("https://img/b-s.jpg")));
        // For a DFC, the front one.
        assert_eq!(r[2].thumb, Some(url_fingerprint("https://img/c0.jpg")));
        assert!(r[2].is_dfc && !r[0].is_dfc);
        assert_eq!(r[3].thumb, None);
        assert_eq!(r[1].lang, "es");
        let reg = s.thumbnails.lock().unwrap();
        assert_eq!(reg.len(), 3);
        assert_eq!(
            reg.get(&url_fingerprint("https://img/c0.jpg"))
                .map(String::as_str),
            Some("https://img/c0.jpg")
        );
    }

    #[test]
    fn thumbnail_registry_does_not_grow_forever() {
        let (_dir, s) = current_state();
        {
            let mut reg = s.thumbnails.lock().unwrap();
            for i in 0..5_001 {
                reg.insert(format!("h{i}"), format!("u{i}"));
            }
        }
        let c =
            sample_card(json!({"id":"a","name":"A","image_uris":{"normal":"https://img/a.jpg"}}));
        summarize(&s, vec![c]);
        let reg = s.thumbnails.lock().unwrap();
        assert_eq!(reg.len(), 1, "emptied before recording the new one");
        assert!(reg.contains_key(&url_fingerprint("https://img/a.jpg")));
    }

    // ── Fetching a printing ──

    #[tokio::test]
    async fn a_normal_card_brings_its_png_and_deck_back() {
        let (_dir, s) = current_state();
        let a = api(vec![sample_card(json!({
            "id":"sol","name":"Sol Ring","lang":"en","set":"cmm","collector_number":"410",
            "layout":"normal","type_line":"Artifact","highres_image":true,"image_status":"highres_scan",
            "image_uris":{"png":"https://img/sol.png","large":"https://img/sol.jpg"}
        }))]);
        let c = fetch_card(&a, &s, "sol").await.unwrap();
        assert_eq!(
            c.source,
            CardSource::Scryfall {
                scryfall_id: "sol".into()
            }
        );
        let f = c.front.as_ref().unwrap();
        assert_eq!(f.origin, ImageOrigin::ScryfallPng);
        assert_eq!((f.width, f.height), (6, 8));
        assert!(s.blobs.locate(&s.db, &f.blob).unwrap().is_some());
        assert_eq!(c.back, BackSpec::DeckDefault);
        assert_eq!(*a.downloads.lock().unwrap(), ["https://img/sol.png"]);
        assert_eq!(c.meta.name, "Sol Ring");
        assert_eq!(c.meta.set.as_deref(), Some("cmm"));
        assert_eq!(c.meta.collector_number.as_deref(), Some("410"));
        assert_eq!(c.meta.layout.as_deref(), Some("normal"));
        assert_eq!(c.meta.type_line.as_deref(), Some("Artifact"));
        assert!(c.meta.highres && !c.meta.is_dfc && !c.locked);
        // It stays in the Scryfall cache.
        assert!(cache::read(&s.db, "sol").unwrap().is_some());
        // Each time it is a new copy in the deck.
        let another = fetch_card(&a, &s, "sol").await.unwrap();
        assert_ne!(another.id, c.id);
        assert_eq!(another.front, c.front);
    }

    #[tokio::test]
    async fn without_png_downloads_large() {
        let (_dir, s) = current_state();
        let a = api(vec![sample_card(json!({
            "id":"x","name":"X","layout":"normal","image_uris":{"large":"https://img/x.jpg"}
        }))]);
        let c = fetch_card(&a, &s, "x").await.unwrap();
        assert_eq!(c.front.unwrap().origin, ImageOrigin::ScryfallLarge);
    }

    #[tokio::test]
    async fn a_dfc_brings_both_faces() {
        let (_dir, s) = current_state();
        let a = api(vec![sample_card(json!({
            "id":"delver","name":"Delver // Aberration","layout":"transform",
            "card_faces":[{"name":"Delver","image_uris":{"png":"https://img/d0.png"}},
                          {"name":"Aberration","image_uris":{"png":"https://img/d1.png"}}]
        }))]);
        let c = fetch_card(&a, &s, "delver").await.unwrap();
        let BackSpec::Dfc { image } = &c.back else {
            panic!("expected the DFC back: {:?}", c.back);
        };
        assert_ne!(Some(image), c.front.as_ref());
        assert!(c.meta.is_dfc);
        assert_eq!(a.downloads.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn tokens_come_in_as_tokens() {
        let (_dir, s) = current_state();
        let a = api(vec![
            sample_card(json!({"id":"t1","name":"Goblin","layout":"token",
                "image_uris":{"png":"https://img/t1.png"}})),
            sample_card(
                json!({"id":"t2","name":"Goblin // Elf","layout":"double_faced_token",
                "card_faces":[{"name":"Goblin","image_uris":{"png":"https://img/t2a.png"}},
                              {"name":"Elf","image_uris":{"png":"https://img/t2b.png"}}]}),
            ),
            sample_card(json!({"id":"t3","name":"Ajani Emblem","layout":"emblem",
                "type_line":"Emblem — Ajani","image_uris":{"png":"https://img/t3.png"}})),
            // Dungeons (and some helper cards) have the layout of a normal card.
            sample_card(
                json!({"id":"t4","name":"Tomb of Annihilation","layout":"normal",
                "type_line":"Dungeon","image_uris":{"png":"https://img/t4.png"}}),
            ),
            sample_card(json!({"id":"t5","name":"Experience","layout":"normal",
                "type_line":"Card","image_uris":{"png":"https://img/t5.png"}})),
        ]);
        for id in ["t1", "t2", "t3", "t4", "t5"] {
            let c = fetch_card(&a, &s, id).await.unwrap();
            assert_eq!(
                c.source,
                CardSource::Token {
                    scryfall_id: id.into()
                }
            );
        }
    }

    #[tokio::test]
    async fn a_card_without_image_has_no_front_or_download() {
        let (_dir, s) = current_state();
        let a = api(vec![sample_card(
            json!({"id":"n","name":"Nada","layout":"normal"}),
        )]);
        let c = fetch_card(&a, &s, "n").await.unwrap();
        assert!(c.front.is_none());
        assert!(a.downloads.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_missing_card_is_not_found() {
        let (_dir, s) = current_state();
        let e = fetch_card(&api(Vec::new()), &s, "nadie").await.unwrap_err();
        assert_eq!(e.code, ErrorCode::NotFound);
        assert_eq!(e.params.get("card").map(String::as_str), Some("nadie"));
    }
}
