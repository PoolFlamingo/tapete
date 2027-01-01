//! **From a text list to cards with a saved image.**
//!
//! 1. The lines are requested from `/cards/collection` in batches of 75, and the results are
//!    matched by set/number or by name (**never by position**: the `not_found` ones throw off the
//!    order).
//! 2. Language: if another one was requested, `/cards/{set}/{no.}/{language}`; if it does not
//!    exist, the printing in that language (better from the same set); if not either, English with
//!    `lang_fallback` ("↩ EN").
//! 3. Image policy: "with image" discards `missing`/`placeholder`; "high resolution only" requires
//!    `highres_image` or an image that is sharp all the same (`image`).
//! 4. Tokens (optional): those the cards create and the helper cards they use (`auto_tokens`).
//! 5. Images: the best one of each face (`image`) to the blob store, 6 at a time.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use futures::future::join_all;
use serde::{Deserialize, Serialize};
use tapete_core::decklist::{LineKind, ParsedDecklist, ParsedLine, Section};
use tapete_core::model::{
    BackSpec, CardEdits, CardMarker, CardMeta, CardSource, DeckCard, FaceImage, ImageOrigin,
};
use ts_rs::TS;

use super::auto_tokens::tokens_of;
use super::client::CardApi;
use super::image::{self, CardImage, Quality};
use super::models::{Identifier, ScryCard};
use super::query;
use crate::error::{AppError, AppResult, ErrorCode};

const BATCH: usize = 75;
/// How many lines not found are tried to be translated at most.
const MAX_TRANSLATED: usize = 20;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ImagePolicy {
    #[default]
    BestAvailable,
    WithImage,
    HighresOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResolveOptions {
    /// Scryfall code (`en`, `es`…) or `any` for "best available".
    pub lang: String,
    pub image_policy: ImagePolicy,
    pub add_tokens: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UnresolvedReason {
    NotFound,
    NoImage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Unresolved {
    pub line_no: u32,
    pub name: String,
    pub reason: UnresolvedReason,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResolveResult {
    pub cards: Vec<DeckCard>,
    pub unresolved: Vec<Unresolved>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ResolvePhase {
    Lookup,
    Language,
    Tokens,
    Images,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResolveProgress {
    pub phase: ResolvePhase,
    pub done: u32,
    pub total: u32,
}

/// Where the downloaded images are saved (the blob store, in the app).
pub trait ResolveStore: Sync {
    fn save(&self, bytes: &[u8], origin_value: ImageOrigin) -> AppResult<FaceImage>;
    /// Records the data of a card in the local cache (for statistics and so as not to request it
    /// again).
    fn record(&self, _card: &ScryCard) -> AppResult<()> {
        Ok(())
    }
    /// The English name of a card written in another language (`language`, Scryfall code), through
    /// other sources: for the lines Scryfall does not find ("Muro de algas" → Wall of Kelp).
    fn english_name(
        &self,
        _name: &str,
        _language: &str,
    ) -> impl std::future::Future<Output = Option<String>> + Send {
        async { None }
    }
    /// A card from another source with that name (a token Scryfall does not have: "Kelp"), as a
    /// deck card with its image. For the lines Scryfall does not find.
    fn external_by_name(
        &self,
        _name: &str,
    ) -> impl std::future::Future<Output = AppResult<Option<DeckCard>>> + Send {
        async { Ok(None) }
    }
    /// The tokens from other sources these cards create (by their English name), as deck cards:
    /// "Wall of Kelp" → Kelp.
    fn externals_created_by(
        &self,
        _cards: &[String],
    ) -> impl std::future::Future<Output = AppResult<Vec<DeckCard>>> + Send {
        async { Ok(Vec::new()) }
    }
}

fn check(cancelled: &AtomicBool) -> AppResult<()> {
    if cancelled.load(Ordering::SeqCst) {
        Err(AppError::new(ErrorCode::Cancelled))
    } else {
        Ok(())
    }
}

/// What is requested for each distinct line.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CardRequest {
    name: String,
    set: Option<String>,
    collector: Option<String>,
}

impl CardRequest {
    fn of(l: &ParsedLine) -> CardRequest {
        CardRequest {
            name: l.name.clone(),
            set: l.set.clone(),
            collector: l.collector.clone(),
        }
    }

    /// The name sent to Scryfall: for a double-faced card (`Delver of Secrets // Insectile
    /// Aberration`) only the first one, which is what `/cards/collection` understands (with the
    /// whole name it does not find it). The response is recognized all the same by `answers_to`.
    fn search_name(&self) -> String {
        self.name
            .split(" // ")
            .next()
            .unwrap_or(&self.name)
            .trim()
            .to_string()
    }

    fn identifier(&self) -> Identifier {
        match (&self.set, &self.collector) {
            (Some(s), Some(n)) => Identifier::SetNumber {
                set: s.clone(),
                collector_number: n.clone(),
            },
            (Some(s), None) => Identifier::NameSet {
                name: self.search_name(),
                set: s.clone(),
            },
            _ => Identifier::Name {
                name: self.search_name(),
            },
        }
    }

    fn matches(&self, c: &ScryCard) -> bool {
        match (&self.set, &self.collector) {
            (Some(s), Some(n)) => {
                c.set.eq_ignore_ascii_case(s) && c.collector_number.eq_ignore_ascii_case(n)
            }
            (Some(s), None) => c.set.eq_ignore_ascii_case(s) && c.answers_to(&self.name),
            _ => c.answers_to(&self.name),
        }
    }
}

/// Looks for the printing of `c` in `lang`, or `None` if it does not exist.
async fn in_language<A: CardApi>(api: &A, c: &ScryCard, lang: &str) -> AppResult<Option<ScryCard>> {
    if let Some(x) = api.card_lang(&c.set, &c.collector_number, lang).await? {
        if x.lang == lang {
            return Ok(Some(x));
        }
    }
    let q = format!("{} lang:{lang}", query::printings_of(c));
    let printings = api.search(&q, true, 60).await?;
    Ok(printings
        .iter()
        .find(|x| x.lang == lang && x.set == c.set)
        .or_else(|| printings.iter().find(|x| x.lang == lang))
        .cloned())
}

/// If the card does not meet the image policy, another printing that does. In high resolution, one
/// Scryfall only has a small scan of counts if its image is sharp: `ready` keeps it.
async fn by_policy<A: CardApi>(
    api: &A,
    c: ScryCard,
    policy: ImagePolicy,
    ready: &mut HashMap<String, CardImage>,
) -> AppResult<Option<ScryCard>> {
    let meets = |x: &ScryCard| match policy {
        ImagePolicy::BestAvailable => x.face_uris(0).is_some(),
        ImagePolicy::WithImage => x.has_good_image(),
        ImagePolicy::HighresOnly => x.has_good_image() && x.highres_image,
    };
    if meets(&c) {
        return Ok(Some(c));
    }
    if policy == ImagePolicy::HighresOnly && image::is_lowres(&c) {
        if let Some(img) = image::of(api, &c, 0).await?.filter(|i| i.quality.is_good()) {
            ready.insert(c.id.clone(), img);
            return Ok(Some(c));
        }
    }
    let printings = api.search(&query::printings_of(&c), true, 100).await?;
    let same_language = |x: &&ScryCard| x.lang == c.lang;
    Ok(printings
        .iter()
        .filter(|x| meets(x))
        .find(|x| same_language(x) && x.set == c.set)
        .or_else(|| printings.iter().filter(|x| meets(x)).find(same_language))
        .or_else(|| printings.iter().find(|x| meets(x)))
        .cloned())
}

pub(crate) fn meta_of(c: &ScryCard, fallback: bool) -> CardMeta {
    CardMeta {
        name: c.name.clone(),
        set: Some(c.set.clone()),
        collector_number: Some(c.collector_number.clone()),
        lang: Some(c.lang.clone()),
        lang_fallback: fallback,
        layout: Some(c.layout.clone()),
        is_dfc: c.is_dfc(),
        image_status: c.image_status.clone(),
        highres: c.highres_image,
        type_line: c.type_line.clone(),
        image_lang: None,
        image_printing: None,
    }
}

/// Images of a card (front and, if it is a DFC, the back face).
#[derive(Clone)]
struct ImagePair {
    front: Option<FaceImage>,
    back: Option<FaceImage>,
    /// That of the front.
    quality: Quality,
}

/// Resolves a whole list.
pub async fn resolve<A: CardApi, G: ResolveStore>(
    api: &A,
    store: &G,
    list: &ParsedDecklist,
    options: &ResolveOptions,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(ResolveProgress) + Send,
) -> AppResult<ResolveResult> {
    let text_lines: Vec<&ParsedLine> = list
        .lines
        .iter()
        .filter(|l| l.kind == LineKind::Card && l.included)
        .collect();

    // 1. Look up each distinct request.
    let mut unique_requests: Vec<CardRequest> = Vec::new();
    let mut seen = HashSet::new();
    for l in &text_lines {
        let p = CardRequest::of(l);
        if seen.insert(p.clone()) {
            unique_requests.push(p);
        }
    }
    let total = unique_requests.len() as u32;
    let mut found: HashMap<CardRequest, ScryCard> = HashMap::new();
    let mut made = 0u32;
    for batch in unique_requests.chunks(BATCH) {
        check(cancelled)?;
        let ids: Vec<Identifier> = batch.iter().map(CardRequest::identifier).collect();
        let r = api.collection(&ids).await?;
        for p in batch {
            if let Some(c) = r.data.iter().find(|c| p.matches(c)) {
                found.insert(p.clone(), c.clone());
            }
        }
        made += batch.len() as u32;
        progress(ResolveProgress {
            phase: ResolvePhase::Lookup,
            done: made,
            total,
        });
    }

    // 1b. What was not found may be written in another language (that of the deck; if none was
    // requested, Spanish): its English name through other sources, and that one to Scryfall.
    let missing: Vec<CardRequest> = unique_requests
        .iter()
        .filter(|p| !found.contains_key(*p) && p.set.is_none())
        .cloned()
        .collect();
    if !missing.is_empty() {
        let language = if options.lang.is_empty() || options.lang == "any" || options.lang == "en" {
            "es"
        } else {
            options.lang.as_str()
        };
        // At the same time (the online source is slow) and at most 20.
        check(cancelled)?;
        let responses = join_all(
            missing
                .iter()
                .take(MAX_TRANSLATED)
                .map(|p| store.english_name(&p.name, language)),
        )
        .await;
        let translated: Vec<(CardRequest, String)> = missing
            .iter()
            .zip(responses)
            .filter_map(|(p, english)| english.map(|english| (p.clone(), english)))
            .collect();
        for batch in translated.chunks(BATCH) {
            check(cancelled)?;
            let ids: Vec<Identifier> = batch
                .iter()
                .map(|(_, english)| Identifier::Name {
                    name: english.clone(),
                })
                .collect();
            let r = api.collection(&ids).await?;
            for (p, english) in batch {
                if let Some(c) = r.data.iter().find(|c| c.answers_to(english)) {
                    found.insert(p.clone(), c.clone());
                }
            }
        }
    }

    // 2 and 3. Language and image policy, per distinct card.
    let wants_language = options.lang != "any" && !options.lang.is_empty();
    let mut final_cards: HashMap<CardRequest, (ScryCard, bool)> = HashMap::new();
    let mut without_image: HashSet<CardRequest> = HashSet::new();
    let mut ready: HashMap<String, CardImage> = HashMap::new();
    // The English ones of step 1: their `all_parts` say which tokens they create (the translated
    // ones do not bring it complete).
    let mut english_cards: HashMap<CardRequest, ScryCard> = HashMap::new();
    let total = found.len() as u32;
    for (i, (p, c)) in found.into_iter().enumerate() {
        check(cancelled)?;
        if options.add_tokens && c.lang == "en" {
            english_cards.insert(p.clone(), c.clone());
        }
        let mut c = c;
        if wants_language && c.lang != options.lang {
            if let Some(x) = in_language(api, &c, &options.lang).await? {
                c = x;
            }
        }
        match by_policy(api, c, options.image_policy, &mut ready).await? {
            Some(x) => {
                // "↩ EN" if in the end it is not in the requested language (there was no printing,
                // or the one there was did not meet the image policy).
                let fallback = wants_language && x.lang != options.lang;
                final_cards.insert(p, (x, fallback));
            }
            None => {
                without_image.insert(p);
            }
        }
        progress(ResolvePhase::Language.step(i as u32 + 1, total));
    }

    // 4. Tokens: those of the English printing of each card (that of step 1 if it was; otherwise,
    //    it is requested).
    let mut tokens: Vec<ScryCard> = Vec::new();
    if options.add_tokens {
        let mut sources: Vec<ScryCard> = Vec::new();
        let mut seen = HashSet::new();
        for l in &text_lines {
            let p = CardRequest::of(l);
            if let Some((c, _)) = final_cards.get(&p) {
                let source = if c.lang == "en" {
                    c
                } else {
                    english_cards.get(&p).unwrap_or(c)
                };
                if seen.insert(source.id.clone()) {
                    sources.push(source.clone());
                }
            }
        }
        tokens = tokens_of(api, &sources, cancelled, |made, total| {
            progress(ResolvePhase::Tokens.step(made, total))
        })
        .await?
        .into_iter()
        .map(|f| f.token)
        .collect();
    }

    // 5. Images: one download per distinct card (front and DFC back).
    let mut by_id: HashMap<String, ScryCard> = HashMap::new();
    for (c, _) in final_cards.values() {
        by_id.insert(c.id.clone(), c.clone());
    }
    for t in &tokens {
        by_id.insert(t.id.clone(), t.clone());
    }
    for c in by_id.values() {
        store.record(c)?;
    }
    let total = by_id.len() as u32;
    let mut faces: HashMap<String, ImagePair> = HashMap::new();
    let mut made = 0u32;
    let all: Vec<ScryCard> = by_id.into_values().collect();
    for group in all.chunks(12) {
        check(cancelled)?;
        let results = join_all(group.iter().map(|c| {
            let ready = ready.remove(&c.id);
            async move {
                let front = match ready {
                    Some(img) => Some(img),
                    None => image::of(api, c, 0).await?,
                };
                let quality = front
                    .as_ref()
                    .map_or(Quality::AsScryfallSays, |i| i.quality);
                let save = |img: Option<CardImage>| {
                    img.map(|i| store.save(&i.bytes, i.origin)).transpose()
                };
                let front = save(front)?;
                let back = if c.is_dfc() {
                    save(image::of(api, c, 1).await?)?
                } else {
                    None
                };
                let pair = ImagePair {
                    front,
                    back,
                    quality,
                };
                Ok::<_, AppError>((c.id.clone(), pair))
            }
        }))
        .await;
        for r in results {
            let (id, cs) = r?;
            faces.insert(id, cs);
        }
        made += group.len() as u32;
        progress(ResolvePhase::Images.step(made, total));
    }
    check(cancelled)?;

    // 6. The copies, in the order of the list.
    let make_card = |c: &ScryCard, source: CardSource, fallback: bool| -> DeckCard {
        let cs = faces.get(&c.id).cloned().unwrap_or(ImagePair {
            front: None,
            back: None,
            quality: Quality::AsScryfallSays,
        });
        let mut meta = meta_of(c, fallback);
        cs.quality.note(&mut meta);
        DeckCard {
            id: uuid::Uuid::new_v4().to_string(),
            source,
            front: cs.front,
            back: match cs.back {
                Some(image) => BackSpec::Dfc { image },
                None => BackSpec::DeckDefault,
            },
            edits: CardEdits::default(),
            locked: false,
            meta,
            design: None,
            mark: None,
            own_data: None,
        }
    };
    let mut cards = Vec::new();
    let mut unresolved = Vec::new();
    for l in &text_lines {
        let p = CardRequest::of(l);
        // The list section, as the card mark.
        let mark = match l.section {
            Section::Sideboard => Some(CardMarker::Sideboard),
            Section::Maybeboard => Some(CardMarker::Optional),
            _ => None,
        };
        match final_cards.get(&p) {
            Some((c, fallback)) => {
                for _ in 0..l.qty {
                    let mut copy = make_card(
                        c,
                        CardSource::Scryfall {
                            scryfall_id: c.id.clone(),
                        },
                        *fallback,
                    );
                    copy.mark = mark;
                    cards.push(copy);
                }
            }
            None if !without_image.contains(&p) => {
                // What Scryfall does not have, from other sources (a token).
                check(cancelled)?;
                match store.external_by_name(&l.name).await {
                    Ok(Some(c)) => {
                        for i in 0..l.qty {
                            let mut copy = c.clone();
                            if i > 0 {
                                copy.id = uuid::Uuid::new_v4().to_string();
                            }
                            copy.mark = mark;
                            cards.push(copy);
                        }
                    }
                    _ => unresolved.push(Unresolved {
                        line_no: l.line_no,
                        name: l.name.clone(),
                        reason: UnresolvedReason::NotFound,
                    }),
                }
            }
            None => unresolved.push(Unresolved {
                line_no: l.line_no,
                name: l.name.clone(),
                reason: UnresolvedReason::NoImage,
            }),
        }
    }
    for t in &tokens {
        cards.push(make_card(
            t,
            CardSource::Token {
                scryfall_id: t.id.clone(),
            },
            false,
        ));
    }
    // The tokens from other sources the cards create (those Scryfall does not relate because it
    // does not have them).
    if options.add_tokens {
        let names: Vec<String> = final_cards.values().map(|(c, _)| c.name.clone()).collect();
        let existing: HashSet<String> = tokens.iter().map(|t| t.name.to_lowercase()).collect();
        if let Ok(externals) = store.externals_created_by(&names).await {
            cards.extend(
                externals
                    .into_iter()
                    .filter(|c| !existing.contains(&c.meta.name.to_lowercase())),
            );
        }
    }
    Ok(ResolveResult { cards, unresolved })
}

impl ResolvePhase {
    pub(crate) fn step(self, done: u32, total: u32) -> ResolveProgress {
        ResolveProgress {
            phase: self,
            done,
            total,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::scryfall::models::Collection;
    use serde_json::json;
    use std::sync::Mutex;
    use tapete_core::decklist::parse;

    /// A fake Scryfall with a handful of cards.
    pub struct Fake {
        pub cards: Vec<ScryCard>,
        pub downloads: Mutex<Vec<String>>,
        pub collections: Mutex<u32>,
    }

    pub fn sample_card(v: serde_json::Value) -> ScryCard {
        serde_json::from_value(v).unwrap()
    }

    pub fn fake() -> Fake {
        let img = |id: &str| json!({"png": format!("https://img/{id}.png"), "large": format!("https://img/{id}.jpg")});
        Fake {
            cards: vec![
                sample_card(
                    json!({"id":"sol-cmm","name":"Sol Ring","lang":"en","set":"cmm","collector_number":"410","layout":"normal","image_uris":img("sol-cmm"),"image_status":"highres_scan","highres_image":true}),
                ),
                sample_card(
                    json!({"id":"sol-cmm-es","name":"Sol Ring","printed_name":"Anillo solar","lang":"es","set":"cmm","collector_number":"410","layout":"normal","image_uris":img("sol-cmm-es"),"image_status":"highres_scan","highres_image":true}),
                ),
                sample_card(
                    json!({"id":"serra","name":"Serra Ascendant","lang":"en","set":"m11","collector_number":"28","layout":"normal","image_uris":img("serra"),"image_status":"lowres","highres_image":false}),
                ),
                sample_card(
                    json!({"id":"serra-hr","name":"Serra Ascendant","lang":"en","set":"2x2","collector_number":"25","layout":"normal","image_uris":img("serra-hr"),"image_status":"highres_scan","highres_image":true}),
                ),
                sample_card(
                    json!({"id":"delver","name":"Delver of Secrets // Insectile Aberration","lang":"en","set":"isd","collector_number":"51","layout":"transform","image_status":"highres_scan","highres_image":true,
                    "card_faces":[{"name":"Delver of Secrets","image_uris":img("delver-0")},{"name":"Insectile Aberration","image_uris":img("delver-1")}]}),
                ),
                sample_card(
                    json!({"id":"fodder","name":"Dragon Fodder","lang":"en","set":"fdn","collector_number":"535","layout":"normal","image_uris":img("fodder"),"image_status":"highres_scan","highres_image":true,
                    "all_parts":[{"id":"goblin","component":"token","name":"Goblin"},{"id":"fodder","component":"combo_piece","name":"Dragon Fodder"}]}),
                ),
                sample_card(
                    json!({"id":"goblin","name":"Goblin","lang":"en","set":"tfdn","collector_number":"1","layout":"token","image_uris":img("goblin"),"image_status":"highres_scan","highres_image":true}),
                ),
            ],
            downloads: Mutex::new(Vec::new()),
            collections: Mutex::new(0),
        }
    }

    impl CardApi for Fake {
        async fn collection(&self, ids: &[Identifier]) -> AppResult<Collection> {
            *self.collections.lock().unwrap() += 1;
            let mut data = Vec::new();
            for id in ids {
                let c = self
                    .cards
                    .iter()
                    .filter(|c| c.lang == "en")
                    .find(|c| match id {
                        Identifier::Id { id } => &c.id == id,
                        Identifier::SetNumber {
                            set,
                            collector_number,
                        } => &c.set == set && &c.collector_number == collector_number,
                        Identifier::NameSet { name, set } => &c.set == set && c.answers_to(name),
                        Identifier::Name { name } => c.answers_to(name),
                    });
                if let Some(c) = c {
                    data.push(c.clone());
                }
            }
            Ok(Collection {
                data,
                not_found: vec![],
            })
        }
        async fn card(&self, id: &str) -> AppResult<Option<ScryCard>> {
            Ok(self.cards.iter().find(|c| c.id == id).cloned())
        }
        async fn card_lang(&self, set: &str, n: &str, lang: &str) -> AppResult<Option<ScryCard>> {
            Ok(self
                .cards
                .iter()
                .find(|c| c.set == set && c.collector_number == n && c.lang == lang)
                .cloned())
        }
        async fn search(&self, q: &str, _prints: bool, _l: usize) -> AppResult<Vec<ScryCard>> {
            let name = q.split('"').nth(1).unwrap_or("");
            let lang = q.split("lang:").nth(1);
            Ok(self
                .cards
                .iter()
                .filter(|c| c.name == name && lang.is_none_or(|l| c.lang == l))
                .cloned()
                .collect())
        }
        async fn download(&self, url: &str) -> AppResult<Vec<u8>> {
            self.downloads.lock().unwrap().push(url.to_string());
            Ok(url.as_bytes().to_vec())
        }
    }

    /// Saves fake "images": the hash is the text of the URL.
    pub struct FakeStore;
    impl ResolveStore for FakeStore {
        fn save(&self, bytes: &[u8], origin: ImageOrigin) -> AppResult<FaceImage> {
            Ok(FaceImage {
                blob: String::from_utf8_lossy(bytes).to_string(),
                width: 745,
                height: 1040,
                origin,
            })
        }
    }

    /// With a fake "other source": it has the Kelp token, created by Wall of Kelp (here, Dragon
    /// Fodder, which is in the fake Scryfall).
    struct WithExternals;
    fn kelp() -> DeckCard {
        DeckCard {
            id: uuid::Uuid::new_v4().to_string(),
            source: CardSource::Custom {
                scryfall_id: None,
                external: Some(tapete_core::model::ExternalRef {
                    source: tapete_core::model::CardSourceKind::Cockatrice,
                    id: "kelp".into(),
                }),
            },
            front: None,
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta {
                name: "Kelp".into(),
                type_line: Some("Token Creature — Plant Wall".into()),
                ..CardMeta::default()
            },
            design: None,
            mark: None,
            own_data: None,
        }
    }
    impl ResolveStore for WithExternals {
        fn save(&self, bytes: &[u8], origin: ImageOrigin) -> AppResult<FaceImage> {
            FakeStore.save(bytes, origin)
        }
        async fn english_name(&self, name: &str, language: &str) -> Option<String> {
            (name == "Carne de dragón" && language == "es").then(|| "Dragon Fodder".into())
        }
        async fn external_by_name(&self, name: &str) -> AppResult<Option<DeckCard>> {
            Ok((name == "Kelp").then(kelp))
        }
        async fn externals_created_by(&self, cards: &[String]) -> AppResult<Vec<DeckCard>> {
            Ok(if cards.iter().any(|c| c == "Dragon Fodder") {
                vec![kelp()]
            } else {
                vec![]
            })
        }
    }

    #[tokio::test]
    async fn what_scryfall_lacks_is_searched_elsewhere() {
        let api = fake();
        let r = resolve(
            &api,
            &WithExternals,
            &parse("2 Kelp\n1 Sol Ring\n1 Carta Inventada"),
            &options("en"),
            &AtomicBool::new(false),
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(r.cards.len(), 3);
        assert_eq!(r.cards[0].meta.name, "Kelp");
        assert_ne!(r.cards[0].id, r.cards[1].id);
        assert_eq!(r.cards[2].meta.name, "Sol Ring");
        assert_eq!(r.unresolved.len(), 1);
        assert_eq!(r.unresolved[0].name, "Carta Inventada");
    }

    #[tokio::test]
    async fn a_spanish_name_is_translated_by_other_sources() {
        let api = fake();
        let r = resolve(
            &api,
            &WithExternals,
            &parse("1 Carne de dragón"),
            &options("any"),
            &AtomicBool::new(false),
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(r.cards.len(), 1);
        assert_eq!(r.cards[0].meta.name, "Dragon Fodder");
        assert!(r.unresolved.is_empty());
    }

    #[tokio::test]
    async fn tokens_from_other_sources_are_added() {
        let api = fake();
        let o = ResolveOptions {
            add_tokens: true,
            ..options("en")
        };
        let r = resolve(
            &api,
            &WithExternals,
            &parse("1 Dragon Fodder"),
            &o,
            &AtomicBool::new(false),
            |_| {},
        )
        .await
        .unwrap();
        let names: Vec<&str> = r.cards.iter().map(|c| c.meta.name.as_str()).collect();
        assert_eq!(names, vec!["Dragon Fodder", "Goblin", "Kelp"]);
        // Without "Add tokens", no.
        let r = resolve(
            &api,
            &WithExternals,
            &parse("1 Dragon Fodder"),
            &options("en"),
            &AtomicBool::new(false),
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(r.cards.len(), 1);
    }

    fn options(lang: &str) -> ResolveOptions {
        ResolveOptions {
            lang: lang.into(),
            image_policy: ImagePolicy::BestAvailable,
            add_tokens: false,
        }
    }

    async fn resolve_text(text: &str, o: ResolveOptions) -> (ResolveResult, Fake) {
        let api = fake();
        let r = resolve(
            &api,
            &FakeStore,
            &parse(text),
            &o,
            &AtomicBool::new(false),
            |_| {},
        )
        .await
        .unwrap();
        (r, api)
    }

    #[test]
    fn a_dfc_is_requested_by_first_face() {
        let l = parse("1 Delver of Secrets // Insectile Aberration");
        let p = CardRequest::of(&l.lines[0]);
        assert_eq!(
            p.identifier(),
            Identifier::Name {
                name: "Delver of Secrets".into()
            }
        );
    }

    #[tokio::test]
    async fn screenshot_list_gives_four_cards() {
        let (r, api) = resolve_text(
            "1 Sol Ring (CMM) 410\n2 Serra Ascendant\n1 Nonexistent Card",
            options("en"),
        )
        .await;
        assert_eq!(r.cards.len(), 3);
        assert_eq!(r.cards[0].meta.set.as_deref(), Some("cmm"));
        assert_eq!(r.cards[0].meta.collector_number.as_deref(), Some("410"));
        assert_eq!(
            r.cards[0].front.as_ref().unwrap().blob,
            "https://img/sol-cmm.png"
        );
        assert_eq!(
            r.cards[0].front.as_ref().unwrap().origin,
            ImageOrigin::ScryfallPng
        );
        assert_ne!(r.cards[1].id, r.cards[2].id);
        assert_eq!(
            r.unresolved,
            vec![Unresolved {
                line_no: 3,
                name: "Nonexistent Card".into(),
                reason: UnresolvedReason::NotFound
            }]
        );
        // Serra is downloaded once even if there are two copies.
        let d = api.downloads.lock().unwrap();
        assert_eq!(d.iter().filter(|u| u.contains("serra")).count(), 1);
    }

    #[tokio::test]
    async fn sideboard_cards_come_marked() {
        let (r, _) = resolve_text(
            "1 Sol Ring (CMM) 410\n\nSideboard\n2 Serra Ascendant",
            options("en"),
        )
        .await;
        let marks: Vec<_> = r.cards.iter().map(|c| c.mark).collect();
        assert_eq!(
            marks,
            [
                None,
                Some(CardMarker::Sideboard),
                Some(CardMarker::Sideboard)
            ]
        );
    }

    #[tokio::test]
    async fn a_dfc_brings_front_and_back() {
        let (r, _) = resolve_text("1 Delver of Secrets", options("en")).await;
        assert!(r.cards[0].meta.is_dfc);
        assert!(
            matches!(&r.cards[0].back, BackSpec::Dfc { image } if image.blob.contains("delver-1"))
        );
    }

    #[tokio::test]
    async fn language_is_searched_with_english_fallback() {
        let (r, _) = resolve_text("1 Sol Ring (CMM) 410\n1 Serra Ascendant", options("es")).await;
        assert_eq!(r.cards[0].meta.lang.as_deref(), Some("es"));
        assert!(!r.cards[0].meta.lang_fallback);
        assert_eq!(r.cards[1].meta.lang.as_deref(), Some("en"));
        assert!(r.cards[1].meta.lang_fallback);
    }

    #[tokio::test]
    async fn highres_only_changes_printing() {
        let o = ResolveOptions {
            image_policy: ImagePolicy::HighresOnly,
            ..options("en")
        };
        let (r, _) = resolve_text("1 Serra Ascendant (M11) 28", o).await;
        assert_eq!(r.cards[0].meta.set.as_deref(), Some("2x2"));
        assert!(r.cards[0].meta.highres);
    }

    #[tokio::test]
    async fn tokens_come_from_english_in_translated_deck() {
        // Dragon Fodder in Spanish, without `all_parts` (Scryfall does not give them on translated
        // ones): the token comes from the English one of step 1, without requesting anything else.
        let mut api = fake();
        api.cards.push(sample_card(json!({
            "id": "fodder-es", "name": "Dragon Fodder", "printed_name": "Carne de dragón",
            "lang": "es", "set": "fdn", "collector_number": "535", "layout": "normal",
            "image_uris": {"png": "https://img/fodder-es.png", "large": "https://img/fodder-es.jpg"},
            "image_status": "highres_scan", "highres_image": true
        })));
        let o = ResolveOptions {
            add_tokens: true,
            ..options("es")
        };
        let r = resolve(
            &api,
            &FakeStore,
            &parse("1 Dragon Fodder"),
            &o,
            &AtomicBool::new(false),
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(r.cards.len(), 2);
        assert_eq!(r.cards[0].meta.lang.as_deref(), Some("es"));
        assert!(
            matches!(&r.cards[1].source, CardSource::Token { scryfall_id } if scryfall_id == "goblin")
        );
        // One request for the list and another for the token.
        assert_eq!(*api.collections.lock().unwrap(), 2);
    }

    #[tokio::test]
    async fn tokens_are_appended_once() {
        let o = ResolveOptions {
            add_tokens: true,
            ..options("en")
        };
        let (r, _) = resolve_text("2 Dragon Fodder", o).await;
        assert_eq!(r.cards.len(), 3);
        assert!(
            matches!(&r.cards[2].source, CardSource::Token { scryfall_id } if scryfall_id == "goblin")
        );
    }

    #[tokio::test]
    async fn cancelling_returns_no_cards() {
        let api = fake();
        let cancelled = AtomicBool::new(true);
        let e = resolve(
            &api,
            &FakeStore,
            &parse("1 Sol Ring"),
            &options("en"),
            &cancelled,
            |_| {},
        )
        .await
        .unwrap_err();
        assert_eq!(e.code, ErrorCode::Cancelled);
    }

    #[tokio::test]
    async fn over_75_cards_are_split_into_batches() {
        let text: String = (0..80).map(|i| format!("1 Carta {i}\n")).collect();
        let (r, api) = resolve_text(&text, options("en")).await;
        assert_eq!(*api.collections.lock().unwrap(), 2);
        assert_eq!(r.unresolved.len(), 80);
    }

    #[tokio::test]
    async fn progress_advances_and_completes() {
        let api = fake();
        let mut steps = Vec::new();
        resolve(
            &api,
            &FakeStore,
            &parse("1 Sol Ring\n1 Serra Ascendant"),
            &options("en"),
            &AtomicBool::new(false),
            |p| steps.push(p),
        )
        .await
        .unwrap();
        let images: Vec<_> = steps
            .iter()
            .filter(|p| p.phase == ResolvePhase::Images)
            .collect();
        assert_eq!(images.last().map(|p| (p.done, p.total)), Some((2, 2)));
    }

    /// Live against Scryfall with the real store: `cargo test -- --ignored resolve_live
    /// --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn resolve_live() {
        use crate::store::{blobs::BlobStore, db::Db};
        struct Real(Db, BlobStore);
        impl ResolveStore for Real {
            fn save(&self, b: &[u8], o: ImageOrigin) -> AppResult<FaceImage> {
                self.1.put_bytes(&self.0, b, o)
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let actual = Real(
            Db::in_memory().unwrap(),
            BlobStore::new(dir.path().join("b")),
        );
        let api = crate::scryfall::client::Scryfall::new().unwrap();
        let t = std::time::Instant::now();
        let r = resolve(
            &api,
            &actual,
            &parse("1 Sol Ring (CMM) 410\n2 Serra Ascendant\n1 The One Ring\n1 Delver of Secrets"),
            &ResolveOptions {
                lang: "es".into(),
                image_policy: ImagePolicy::WithImage,
                add_tokens: true,
            },
            &AtomicBool::new(false),
            |p| println!("{p:?}"),
        )
        .await
        .unwrap();
        println!(
            "{} cards in {:?}; unresolved: {:?}",
            r.cards.len(),
            t.elapsed(),
            r.unresolved
        );
        for c in &r.cards {
            println!(
                "  {} {:?} {:?} {:?}",
                c.meta.name,
                c.meta.lang,
                c.front.as_ref().map(|f| (f.width, f.height)),
                c.meta.lang_fallback
            );
        }
        assert!(r.cards.len() >= 5);
        assert!(r.cards.iter().all(|c| c.front.is_some()));
    }
}
