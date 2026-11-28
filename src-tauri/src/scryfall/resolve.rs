//! **De una lista de texto a cartas con imagen guardada.**
//!
//! 1. Las líneas se piden a `/cards/collection` en lotes de 75, y los
//!    resultados se emparejan por set/número o por nombre — **nunca por
//!    posición**: los `not_found` descolocan el orden.
//! 2. Idioma: si se pidió otro, `/cards/{set}/{nº}/{idioma}`; si no existe,
//!    la impresión en ese idioma (mejor del mismo set); si tampoco, inglés con
//!    `lang_fallback` («↩ EN»).
//! 3. Política de imagen: «con imagen» descarta `missing`/`placeholder`;
//!    «solo alta resolución» exige `highres_image`.
//! 4. Tokens (opcional): los `all_parts` con `component == "token"`.
//! 5. Imágenes: el PNG de cada cara al almacén de blobs, 6 a la vez.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use futures::future::join_all;
use proxy_core::decklist::{LineKind, ParsedDecklist, ParsedLine, Section};
use proxy_core::model::{
    BackSpec, CardEdits, CardMarker, CardMeta, CardSource, DeckCard, FaceImage, ImageOrigin,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::auto_tokens::tokens_of;
use super::client::CardApi;
use super::models::{Identifier, ScryCard};
use crate::error::{AppError, AppResult, ErrorCode};

const BATCH: usize = 75;
/// Cuántas líneas no encontradas se intentan traducir como mucho.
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
    /// Código de Scryfall (`en`, `es`…) o `any` para «mejor disponible».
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

/// Dónde se guardan las imágenes descargadas (el almacén de blobs, en la app).
pub trait Guardar: Sync {
    fn save(&self, bytes: &[u8], origin_value: ImageOrigin) -> AppResult<FaceImage>;
    /// Apunta los datos de una carta en la caché local (para estadísticas y
    /// para no volver a pedirlos).
    fn record(&self, _card: &ScryCard) -> AppResult<()> {
        Ok(())
    }
    /// El nombre en inglés de una carta escrita en otro idioma (`idioma`,
    /// código de Scryfall), por otras fuentes: para las líneas que Scryfall
    /// no encuentra («Muro de algas» → Wall of Kelp).
    fn english_name(
        &self,
        _name: &str,
        _language: &str,
    ) -> impl std::future::Future<Output = Option<String>> + Send {
        async { None }
    }
    /// Una carta de otra fuente que se llama así (una ficha que Scryfall no
    /// tiene: «Kelp»), como carta del deck con su imagen. Para las líneas que
    /// Scryfall no encuentra.
    fn external_by_name(
        &self,
        _name: &str,
    ) -> impl std::future::Future<Output = AppResult<Option<DeckCard>>> + Send {
        async { Ok(None) }
    }
    /// Las fichas de otras fuentes que crean estas cartas (por su nombre en
    /// inglés), como cartas del deck: «Wall of Kelp» → Kelp.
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

/// Lo que se pide por cada línea distinta.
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

    /// El nombre que se manda a Scryfall: de una carta de dos caras
    /// (`Delver of Secrets // Insectile Aberration`) solo la primera, que es
    /// lo que entiende `/cards/collection` (con el nombre entero no la
    /// encuentra). La respuesta se reconoce igual por `responde_a`.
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

/// Busca la impresión de `c` en `lang`, o `None` si no existe.
async fn in_language<A: CardApi>(api: &A, c: &ScryCard, lang: &str) -> AppResult<Option<ScryCard>> {
    if let Some(x) = api.card_lang(&c.set, &c.collector_number, lang).await? {
        if x.lang == lang {
            return Ok(Some(x));
        }
    }
    let q = format!("!\"{}\" lang:{}", c.name.replace('"', ""), lang);
    let printings = api.search(&q, true, 60).await?;
    Ok(printings
        .iter()
        .find(|x| x.lang == lang && x.set == c.set)
        .or_else(|| printings.iter().find(|x| x.lang == lang))
        .cloned())
}

/// Si la carta no cumple la política de imagen, otra impresión que sí.
async fn by_policy<A: CardApi>(
    api: &A,
    c: ScryCard,
    policy: ImagePolicy,
) -> AppResult<Option<ScryCard>> {
    let meets = |x: &ScryCard| match policy {
        ImagePolicy::BestAvailable => x.face_uris(0).is_some(),
        ImagePolicy::WithImage => x.has_good_image(),
        ImagePolicy::HighresOnly => x.has_good_image() && x.highres_image,
    };
    if meets(&c) {
        return Ok(Some(c));
    }
    let q = format!("!\"{}\"", c.name.replace('"', ""));
    let printings = api.search(&q, true, 100).await?;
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
    }
}

/// Imágenes de una carta (frente y, si es DFC, la cara trasera).
#[derive(Clone)]
struct ImagePair {
    front: Option<FaceImage>,
    back: Option<FaceImage>,
}

/// Resuelve una lista entera.
pub async fn resolve<A: CardApi, G: Guardar>(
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

    // 1. Buscar cada petición distinta.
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

    // 1b. Lo que no se encontró puede estar escrito en otro idioma (el del
    // deck; si no se pidió ninguno, español): su nombre en inglés por otras
    // fuentes, y ese a Scryfall.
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
        // A la vez (la fuente en línea es lenta) y como mucho 20.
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

    // 2 y 3. Idioma y política de imagen, por carta distinta.
    let wants_language = options.lang != "any" && !options.lang.is_empty();
    let mut final_cards: HashMap<CardRequest, (ScryCard, bool)> = HashMap::new();
    let mut without_image: HashSet<CardRequest> = HashSet::new();
    // Las inglesas del paso 1: sus `all_parts` dicen qué fichas crean (las
    // traducidas no lo traen completo).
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
        match by_policy(api, c, options.image_policy).await? {
            Some(x) => {
                // «↩ EN» si al final no está en el idioma pedido (no había
                // impresión, o la que había no cumplía la política de imagen).
                let fallback = wants_language && x.lang != options.lang;
                final_cards.insert(p, (x, fallback));
            }
            None => {
                without_image.insert(p);
            }
        }
        progress(ResolvePhase::Language.step(i as u32 + 1, total));
    }

    // 4. Tokens: los de la impresión inglesa de cada carta (la del paso 1 si
    // lo era; si no, se pide).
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

    // 5. Imágenes: una descarga por carta distinta (frente y dorso DFC).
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
        let results = join_all(group.iter().map(|c| async move {
            let fetch_face = |face: usize| async move {
                match c.print_url(face) {
                    None => Ok::<_, AppError>(None),
                    Some((url, is_png)) => {
                        let bytes = api.download(&url).await?;
                        let origin_value = if is_png {
                            ImageOrigin::ScryfallPng
                        } else {
                            ImageOrigin::ScryfallLarge
                        };
                        store.save(&bytes, origin_value).map(Some)
                    }
                }
            };
            let front = fetch_face(0).await?;
            let back = if c.is_dfc() {
                fetch_face(1).await?
            } else {
                None
            };
            Ok::<_, AppError>((c.id.clone(), ImagePair { front, back }))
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

    // 6. Las copias, en el orden de la lista.
    let make_card = |c: &ScryCard, source: CardSource, fallback: bool| -> DeckCard {
        let cs = faces.get(&c.id).cloned().unwrap_or(ImagePair {
            front: None,
            back: None,
        });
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
            meta: meta_of(c, fallback),
            design: None,
            mark: None,
        }
    };
    let mut cards = Vec::new();
    let mut unresolved = Vec::new();
    for l in &text_lines {
        let p = CardRequest::of(l);
        // La sección de la lista, como marca de la carta.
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
                // Lo que Scryfall no tiene, en otras fuentes (una ficha).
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
    // Las fichas de otras fuentes que crean las cartas (las que Scryfall no
    // relaciona porque no las tiene).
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
    fn step(self, done: u32, total: u32) -> ResolveProgress {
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
    use proxy_core::decklist::parse;
    use serde_json::json;
    use std::sync::Mutex;

    /// Un Scryfall de mentira con un puñado de cartas.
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

    /// Guarda «imágenes» falsas: la huella es el texto de la URL.
    pub struct FakeStore;
    impl Guardar for FakeStore {
        fn save(&self, bytes: &[u8], origin: ImageOrigin) -> AppResult<FaceImage> {
            Ok(FaceImage {
                blob: String::from_utf8_lossy(bytes).to_string(),
                width: 745,
                height: 1040,
                origin,
            })
        }
    }

    /// Con una «otra fuente» de mentira: tiene la ficha Kelp, que crea Wall of
    /// Kelp (aquí, Dragon Fodder, que está en el Scryfall de mentira).
    struct WithExternals;
    fn kelp() -> DeckCard {
        DeckCard {
            id: uuid::Uuid::new_v4().to_string(),
            source: CardSource::Custom {
                scryfall_id: None,
                external: Some(proxy_core::model::ExternalRef {
                    source: proxy_core::model::CardSourceKind::Cockatrice,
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
        }
    }
    impl Guardar for WithExternals {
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
        // Sin «Añadir tokens», no.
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
        // Serra se descarga una vez aunque haya dos copias.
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
        // Dragon Fodder en español, sin `all_parts` (Scryfall no los da en
        // las traducidas): la ficha sale de la inglesa del paso 1, sin pedir
        // nada más.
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
        // Una petición para la lista y otra para la ficha.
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

    /// En vivo contra Scryfall con el almacén de verdad:
    /// `cargo test -- --ignored resolver_en_vivo --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn resolve_live() {
        use crate::store::{blobs::BlobStore, db::Db};
        struct Real(Db, BlobStore);
        impl Guardar for Real {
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
            "{} cartas en {:?}; sin resolver: {:?}",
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
