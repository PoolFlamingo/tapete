//! **El deck de mesa**: de un `Deck` de la biblioteca al `DeckDeMesa` que
//! recibe el motor, con la imagen final de cada cara preparada
//! (`imagenes.rs`) y lo que el motor necesita saber de cada carta
//! (`InfoCarta`, de la caché de Scryfall; lo que falte se pide como en las
//! estadísticas).
//!
//! Las caras ya preparadas se reconocen por su clave (la huella del diseño o
//! la del render): la segunda partida con el mismo deck no pinta nada.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::LazyLock;

use mesa::list::{commander_by_text, unlimited_by_text, GameList, ListCard};
use mesa::model::{CardInfo, CardOrigin, ImageRef};
use mesa::setup::{list_candidates, table_sections, TableCard, TableDeck};
use proxy_core::design::model::CardData;
use proxy_core::design::render::RenderTarget;
use proxy_core::imaging::pipeline::{edge_for, render_rgba, RenderSpec, SpecTarget};
use proxy_core::model::{
    BackSpec, CardEdits, CardMarker, CardSource, Deck, DeckCard, FaceImage, ImageFormat,
    ImageOrigin,
};
use rayon::prelude::*;
use regex::Regex;

use super::images::{self, TABLE_WIDTH};
use crate::diseno::paint::{collections_by_id, effective_of, fingerprint_of, paint};
use crate::error::AppResult;
use crate::scryfall::cache;
use crate::scryfall::client::CardApi;
use crate::scryfall::models::{Identifier, ScryCard};
use crate::state::AppState;

/// Cuántas caras se han pintado de verdad (para los tests: la segunda vez,
/// ninguna).
pub static PAINTED: AtomicU32 = AtomicU32::new(0);

/// El id de Scryfall que da los datos de juego de una carta.
fn card_scryfall_id(c: &DeckCard) -> Option<&str> {
    let id = match &c.source {
        CardSource::Scryfall { scryfall_id } | CardSource::Token { scryfall_id } => {
            Some(scryfall_id.as_str())
        }
        CardSource::Custom { scryfall_id, .. } => scryfall_id.as_deref(),
        CardSource::Blank => None,
    };
    id.or_else(|| {
        c.design
            .as_ref()
            .map(|d| d.card.scryfall_id.as_str())
            .filter(|s| !s.is_empty())
    })
}

/// Las cartas de Scryfall de un deck: de la caché y, lo que falte, de la red
/// (sin red, se juega con lo que haya).
pub async fn data_for<A: CardApi>(
    state: &AppState,
    api: &A,
    cards: &[&DeckCard],
) -> AppResult<HashMap<String, ScryCard>> {
    let mut data = HashMap::new();
    let mut to_fetch: Vec<String> = Vec::new();
    for c in cards {
        let Some(id) = card_scryfall_id(c) else {
            continue;
        };
        if data.contains_key(id) || to_fetch.iter().any(|p| p == id) {
            continue;
        }
        match cache::leer(&state.db, id)? {
            Some((s, _)) if s.keywords.is_some() => {
                data.insert(id.to_string(), s);
            }
            Some((s, _)) => {
                data.insert(id.to_string(), s);
                to_fetch.push(id.to_string());
            }
            None => to_fetch.push(id.to_string()),
        }
    }
    for batch in to_fetch.chunks(75) {
        let ids: Vec<Identifier> = batch
            .iter()
            .map(|id| Identifier::Id { id: id.clone() })
            .collect();
        match api.collection(&ids).await {
            Ok(r) => {
                for s in r.data {
                    cache::guardar(&state.db, &s)?;
                    data.insert(s.id.clone(), s);
                }
            }
            Err(e) => {
                tracing::warn!(codigo = ?e.code, "mesa sin datos de Scryfall");
                break;
            }
        }
    }
    Ok(data)
}

static BONUS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)(?:equipped|enchanted) creature gets \+(\d+)/\+(\d+)").ok());

/// El «+N/+N» fijo de un aura o un equipo (nunca «por cada»).
fn flat_bonus(text: &str) -> Option<(i32, i32)> {
    let re = BONUS.as_ref()?;
    let m = re.captures(text)?;
    let rest = &text[m.get(0)?.end()..];
    let sentence = rest.split(['.', '\n']).next().unwrap_or("");
    if sentence.to_lowercase().contains("for each") {
        return None;
    }
    Some((
        m.get(1)?.as_str().parse().ok()?,
        m.get(2)?.as_str().parse().ok()?,
    ))
}

/// Lo que el motor sabe de una carta.
pub fn info_of(c: &DeckCard, s: Option<&ScryCard>) -> CardInfo {
    let kind = s
        .and_then(|s| s.type_line.clone())
        .or_else(|| c.meta.type_line.clone());
    let t = kind.clone().unwrap_or_default().to_lowercase();
    let front = t.split(" // ").next().unwrap_or(&t).to_string();
    let Some(s) = s else {
        // Sin Scryfall en la caché, una carta diseñada trae sus datos.
        if let Some(d) = &c.design {
            return design_info(&d.card);
        }
        return CardInfo {
            is_land: front.contains("land"),
            is_creature: front.contains("creature"),
            is_legendary: front.contains("legendary"),
            kind,
            ..CardInfo::default()
        };
    };
    let face = s.card_faces.first();
    let oracle = s.texto_completo();
    let keywords = s.keywords.clone().unwrap_or_default();
    let is_land = front.contains("land");
    let roles = proxy_core::stats::roles::roles(&proxy_core::stats::roles::Text {
        oracle: &oracle,
        keywords: &keywords,
        produced_mana: &s.produced_mana,
        is_land,
    })
    .into_iter()
    .map(str::to_string)
    .collect();
    let colors = if s.colors.is_empty() {
        face.map(|f| f.colors.clone()).unwrap_or_default()
    } else {
        s.colors.clone()
    };
    CardInfo {
        kind,
        cmc_tenths: s.cmc.map(|x| (x * 10.0).round().clamp(0.0, 9_999.0) as u16),
        cost: s.coste(),
        colors: colors.iter().filter_map(|x| x.chars().next()).collect(),
        is_land,
        is_creature: front.contains("creature"),
        is_legendary: front.contains("legendary"),
        power: s
            .power
            .clone()
            .or_else(|| face.and_then(|f| f.power.clone())),
        toughness: s
            .toughness
            .clone()
            .or_else(|| face.and_then(|f| f.toughness.clone())),
        loyalty: s.loyalty.clone(),
        keywords,
        roles,
        flat_bonus: flat_bonus(&oracle),
        is_commander: false,
    }
}

/// Lo que hace falta de cada copia elegible de un deck para hacer una lista
/// para jugar: de Scryfall (la caché o la red) o, si no, de su diseño.
pub async fn list_cards<A: CardApi>(
    state: &AppState,
    api: &A,
    deck: &Deck,
) -> AppResult<Vec<ListCard>> {
    let cards = list_candidates(deck);
    let data = data_for(state, api, &cards).await?;
    Ok(cards
        .iter()
        .map(|c| list_card(c, card_scryfall_id(c).and_then(|id| data.get(id))))
        .collect())
}

fn list_card(c: &DeckCard, s: Option<&ScryCard>) -> ListCard {
    let (name, kind, oracle, keywords, identity) = match (s, &c.design) {
        (Some(s), _) => (
            s.name.clone(),
            s.type_line.clone(),
            s.texto_completo(),
            s.keywords.clone().unwrap_or_default(),
            s.color_identity.clone(),
        ),
        (None, Some(d)) => {
            let faces = &d.card.faces;
            let join_faces = |f: &dyn Fn(&proxy_core::design::model::FaceData) -> String,
                              sep: &str| {
                faces.iter().map(f).collect::<Vec<_>>().join(sep)
            };
            (
                if c.meta.name.is_empty() {
                    join_faces(&|f| f.name.clone(), " // ")
                } else {
                    c.meta.name.clone()
                },
                (!faces.is_empty()).then(|| join_faces(&|f| f.type_line.en.clone(), " // ")),
                join_faces(&|f| f.rules.en.clone(), "\n"),
                d.card.keywords.clone(),
                d.card.color_identity.clone(),
            )
        }
        (None, None) => (
            c.meta.name.clone(),
            c.meta.type_line.clone(),
            String::new(),
            Vec::new(),
            Vec::new(),
        ),
    };
    let type_lower = kind.clone().unwrap_or_default();
    let (can, partner) = commander_by_text(&type_lower, &oracle, &keywords);
    let basic = type_lower
        .split(" // ")
        .next()
        .is_some_and(|t| t.to_lowercase().contains("basic"));
    ListCard {
        id: c.id.clone(),
        name,
        kind,
        color_identity: identity.iter().filter_map(|x| x.chars().next()).collect(),
        can_be_commander: can,
        with_partner: partner,
        unlimited: basic || unlimited_by_text(&oracle),
        image: c.front.as_ref().map(|f| f.blob.clone()),
        mark: c.mark.map(|m| {
            match m {
                CardMarker::Variant => "variante",
                CardMarker::Optional => "opcional",
                CardMarker::Sideboard => "banquillo",
                CardMarker::Copies => "copia",
            }
            .to_string()
        }),
    }
}

/// La información de juego de los datos de un diseño (los mismos de Scryfall
/// guardados en la carta), para cuando la caché no los tiene.
fn design_info(d: &CardData) -> CardInfo {
    let face = d.faces.first();
    let kind = (!d.faces.is_empty()).then(|| {
        d.faces
            .iter()
            .map(|f| f.type_line.en.clone())
            .collect::<Vec<_>>()
            .join(" // ")
    });
    let front = face
        .map(|f| f.type_line.en.to_lowercase())
        .unwrap_or_default();
    let oracle = d
        .faces
        .iter()
        .map(|f| f.rules.en.clone())
        .collect::<Vec<_>>()
        .join("\n");
    let is_land = front.contains("land");
    let roles = proxy_core::stats::roles::roles(&proxy_core::stats::roles::Text {
        oracle: &oracle,
        keywords: &d.keywords,
        produced_mana: &[],
        is_land,
    })
    .into_iter()
    .map(str::to_string)
    .collect();
    let cost = face.map(|f| f.mana_cost.clone()).filter(|m| !m.is_empty());
    CardInfo {
        kind,
        cmc_tenths: Some((d.cmc * 10.0).round().clamp(0.0, 9_999.0) as u16),
        cost,
        colors: d.colors.iter().filter_map(|x| x.chars().next()).collect(),
        is_land,
        is_creature: front.contains("creature"),
        is_legendary: front.contains("legendary"),
        power: face.and_then(|f| f.power.clone()),
        toughness: face.and_then(|f| f.toughness.clone()),
        loyalty: face.and_then(|f| f.loyalty.clone()),
        keywords: d.keywords.clone(),
        roles,
        flat_bonus: flat_bonus(&oracle),
        is_commander: false,
    }
}

/// Lo que hace falta para pintar las caras de un deck.
struct Context<'a> {
    state: &'a AppState,
    deck: &'a Deck,
    data: &'a HashMap<String, ScryCard>,
    collections: HashMap<String, proxy_core::design::model::Collection>,
}

fn spec(img: &FaceImage, edits: CardEdits, deck: &Deck, back: bool) -> RenderSpec {
    let s = &deck.settings;
    RenderSpec {
        blob: img.blob.clone(),
        origin: img.origin,
        edits,
        edge: edge_for(&s.edge_darkening, img.origin, back),
        card: s.card_size,
        bleed_mm: 0.0,
        bleed_mode: s.bleed_mode,
        fill_corners: s.fill_corners,
        target: SpecTarget::Width(TABLE_WIDTH),
        format: ImageFormat::Jpeg,
        jpeg_quality: 85,
        design: None,
        seal: None,
    }
}

impl Context<'_> {
    /// Una imagen del almacén, con sus retoques, como en la vista previa
    /// (sin sangrado).
    fn blob_ref(&self, img: &FaceImage, edits: CardEdits, back: bool) -> AppResult<ImageRef> {
        let sp = spec(img, edits, self.deck, back);
        let key = format!("r-{}", sp.key());
        if let Some(r) = images::from_index(self.state, &key) {
            return Ok(r);
        }
        let (bytes, _) = self.state.read_blob(&img.blob)?;
        let rgba = render_rgba(&bytes, &sp)?;
        PAINTED.fetch_add(1, Ordering::Relaxed);
        let r = images::save_custom(self.state, &rgba)?;
        images::add_to_index(self.state, &key, &r);
        Ok(r)
    }

    /// Una cara de una carta diseñada, pintada por el motor.
    fn design_ref(&self, c: &DeckCard, face: u32) -> AppResult<Option<ImageRef>> {
        let Some(d) = &c.design else { return Ok(None) };
        let s = &self.deck.settings;
        let e = effective_of(d, &self.collections);
        let key = format!("d-{}", fingerprint_of(self.state, &e, face, s.design_lang)?);
        if let Some(r) = images::from_index(self.state, &key) {
            return Ok(Some(r));
        }
        let painted = paint(
            self.state,
            &e,
            face,
            s.design_lang,
            s.card_size,
            TABLE_WIDTH,
            RenderTarget::Print,
        )?;
        PAINTED.fetch_add(1, Ordering::Relaxed);
        let r = images::save_custom(self.state, &painted.image)?;
        images::add_to_index(self.state, &key, &r);
        Ok(Some(r))
    }

    /// Una cara de Scryfall sin retoques: la referencia para que los demás
    /// la bajen, y la copia local.
    fn scryfall_ref(&self, c: &DeckCard, img: &FaceImage, face: u8) -> AppResult<Option<ImageRef>> {
        let CardSource::Scryfall { scryfall_id } = &c.source else {
            return Ok(None);
        };
        if c.design.is_some()
            || !c.edits.is_identity()
            || !matches!(
                img.origin,
                ImageOrigin::ScryfallPng | ImageOrigin::ScryfallLarge
            )
            || !images::is_scryfall_id(scryfall_id)
        {
            return Ok(None);
        }
        let Some(url) = self
            .data
            .get(scryfall_id)
            .and_then(|s| s.print_url(usize::from(face)))
            .map(|(u, _)| u)
            .filter(|u| u.starts_with("https://cards.scryfall.io/"))
        else {
            return Ok(None);
        };
        if !images::scryfall_path(self.state, scryfall_id, face).exists() {
            let sp = spec(img, CardEdits::default(), self.deck, false);
            let (bytes, _) = self.state.read_blob(&img.blob)?;
            let rgba = render_rgba(&bytes, &sp)?;
            PAINTED.fetch_add(1, Ordering::Relaxed);
            images::save_scryfall(self.state, scryfall_id, face, &rgba)?;
        }
        Ok(Some(ImageRef::Scryfall {
            id: scryfall_id.clone(),
            face,
            url,
        }))
    }

    fn face(&self, c: &DeckCard, img: Option<&FaceImage>, face: u8) -> AppResult<ImageRef> {
        if let Some(r) = self.design_ref(c, u32::from(face))? {
            return Ok(r);
        }
        let Some(img) = img else {
            return Ok(ImageRef::Generic);
        };
        if let Some(r) = self.scryfall_ref(c, img, face)? {
            return Ok(r);
        }
        // Los retoques son del frente (como en la hoja).
        let edits = if face == 0 {
            c.edits
        } else {
            CardEdits::default()
        };
        self.blob_ref(img, edits, false)
    }

    fn origin(&self, c: &DeckCard, deck_back: &ImageRef) -> AppResult<CardOrigin> {
        let mut faces = vec![self.face(c, c.front.as_ref(), 0)?];
        let back = match &c.back {
            BackSpec::Dfc { image } => {
                faces.push(self.face(c, Some(image), 1)?);
                deck_back.clone()
            }
            BackSpec::Custom { image } => self.blob_ref(image, CardEdits::default(), true)?,
            BackSpec::DeckDefault => deck_back.clone(),
        };
        let s = card_scryfall_id(c).and_then(|id| self.data.get(id));
        let name = if c.meta.name.trim().is_empty() {
            s.map(|s| s.name.clone()).unwrap_or_default()
        } else {
            c.meta.name.clone()
        };
        Ok(CardOrigin {
            deck_card: c.id.clone(),
            name,
            faces,
            back,
            scryfall_id: card_scryfall_id(c).map(str::to_string),
            info: info_of(c, s),
        })
    }
}

/// El deck de mesa de un deck de la biblioteca. `progreso(hechas, total)`
/// se llama por cada carta preparada.
pub async fn table_deck<A: CardApi>(
    state: &AppState,
    api: &A,
    deck: &Deck,
    list: Option<&GameList>,
    progress: &(dyn Fn(u32, u32) + Sync),
) -> AppResult<TableDeck> {
    let sections = table_sections(deck, list);
    let cards: Vec<&DeckCard> = sections.iter().map(|(c, _)| *c).collect();
    let data = data_for(state, api, &cards).await?;
    let ctx = Context {
        state,
        deck,
        data: &data,
        collections: collections_by_id(state)?,
    };
    // Sin reverso propio, el de la app (el mismo que sale en las hojas), no
    // uno dibujado por la pantalla.
    let back = match &deck.default_back {
        Some(img) => ctx.blob_ref(img, CardEdits::default(), true)?,
        None => match state.blobs.generic_back(&state.db) {
            Ok(img) => ctx.blob_ref(&img, CardEdits::default(), true)?,
            Err(e) => {
                tracing::warn!(codigo = ?e.code, "sin el reverso de la app para la mesa");
                ImageRef::Generic
            }
        },
    };
    images::shrink_in_advance(state, &back);
    let total = sections.len() as u32;
    let done_count = AtomicU32::new(0);
    let cards: Vec<AppResult<TableCard>> = sections
        .par_iter()
        .map(|(c, section)| {
            let origin = ctx.origin(c, &back)?;
            for face in &origin.faces {
                images::shrink_in_advance(state, face);
            }
            progress(done_count.fetch_add(1, Ordering::Relaxed) + 1, total);
            Ok(TableCard {
                deck_card: c.id.clone(),
                section: *section,
                origin,
            })
        })
        .collect();
    Ok(TableDeck {
        name: deck.name.clone(),
        cards: cards.into_iter().collect::<AppResult<_>>()?,
        playmat: None,
        back,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::scryfall::models::Collection;
    use crate::state::Paths;
    use crate::store::blobs::tests::png;
    use proxy_core::design::model::{ByLang, CardData, FaceData};
    use proxy_core::model::{CardMeta, PrintSettings, DECK_SCHEMA_VERSION};

    /// Un Scryfall sin red: todo sale de la caché.
    pub struct Offline;

    fn offline<T>() -> AppResult<T> {
        Err(crate::error::AppError::new(
            crate::error::ErrorCode::Network,
        ))
    }

    impl CardApi for Offline {
        async fn collection(&self, _: &[Identifier]) -> AppResult<Collection> {
            offline()
        }
        async fn card(&self, _: &str) -> AppResult<Option<ScryCard>> {
            offline()
        }
        async fn card_lang(&self, _: &str, _: &str, _: &str) -> AppResult<Option<ScryCard>> {
            offline()
        }
        async fn search(&self, _: &str, _: bool, _: usize) -> AppResult<Vec<ScryCard>> {
            offline()
        }
        async fn download(&self, _: &str) -> AppResult<Vec<u8>> {
            offline()
        }
    }

    const ID: &str = "0000579f-7b35-4ed3-b44c-db2a538066fe";

    fn card(id: &str, front: FaceImage) -> DeckCard {
        DeckCard {
            id: id.into(),
            source: CardSource::Custom {
                scryfall_id: None,
                external: None,
            },
            front: Some(front),
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta {
                name: id.into(),
                ..CardMeta::default()
            },
            design: None,
            mark: None,
        }
    }

    #[tokio::test]
    async fn three_cards_three_images_then_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        // De Scryfall sin retoques, con su carta en la caché.
        let sf: ScryCard = serde_json::from_value(serde_json::json!({
            "id": ID, "name": "Grizzly Bears", "lang": "en", "set": "lea",
            "collector_number": "1", "layout": "normal", "cmc": 2.0,
            "type_line": "Creature — Bear", "mana_cost": "{1}{G}",
            "oracle_text": "", "keywords": [], "power": "2", "toughness": "2",
            "colors": ["G"],
            "image_uris": { "png": "https://cards.scryfall.io/png/front/x.png" }
        }))
        .unwrap();
        crate::scryfall::cache::guardar(&s.db, &sf).unwrap();
        let mut bear = card(
            "oso",
            s.blobs
                .put_bytes(&s.db, &png(745, 1040, 1), ImageOrigin::ScryfallPng)
                .unwrap(),
        );
        bear.source = CardSource::Scryfall {
            scryfall_id: ID.into(),
        };
        // Subida y recortada.
        let mut own = card(
            "propia",
            s.blobs
                .put_bytes(&s.db, &png(630, 880, 2), ImageOrigin::Upload)
                .unwrap(),
        );
        own.edits.crop.zoom = 1.3;
        // Diseñada.
        let mut designed = card(
            "disenada",
            s.blobs
                .put_bytes(&s.db, &png(63, 88, 3), ImageOrigin::Upload)
                .unwrap(),
        );
        let data = CardData {
            scryfall_id: "x".into(),
            layout: "normal".into(),
            rarity: "common".into(),
            set: "tst".into(),
            collector_number: "1".into(),
            faces: vec![FaceData {
                name: "Sola".into(),
                mana_cost: "{1}".into(),
                type_line: ByLang {
                    es: "Artefacto".into(),
                    en: "Artifact".into(),
                    others: Default::default(),
                },
                ..FaceData::default()
            }],
            ..CardData::default()
        };
        designed.design =
            Some(crate::diseno::draft::assemble_draft(&designed, data, None, &[]).design);
        let deck = Deck {
            id: "d".into(),
            name: "Prueba".into(),
            decklist_text: String::new(),
            cards: vec![bear, own, designed],
            settings: PrintSettings::default(),
            default_back: None,
            schema_version: DECK_SCHEMA_VERSION,
        };
        let before = PAINTED.load(Ordering::SeqCst);
        let m = table_deck(&s, &Offline, &deck, None, &|_, _| {})
            .await
            .unwrap();
        // Las tres caras y el reverso de la app (el deck no tiene uno propio).
        assert_eq!(PAINTED.load(Ordering::SeqCst) - before, 4);
        assert!(matches!(m.back, ImageRef::Custom { .. }), "{:?}", m.back);
        let faces: Vec<&ImageRef> = m.cards.iter().map(|c| &c.origin.faces[0]).collect();
        assert!(
            matches!(faces[0], ImageRef::Scryfall { id, face: 0, url } if id == ID && url.starts_with("https://cards.scryfall.io/"))
        );
        for r in &faces[1..] {
            let ImageRef::Custom { sha256, width, .. } = r else {
                panic!("{r:?}")
            };
            assert_eq!(*width, TABLE_WIDTH);
            assert!(images::custom_path(&s, sha256).exists());
        }
        assert!(images::scryfall_path(&s, ID, 0).exists());
        assert_eq!(m.cards[0].origin.info.cmc_tenths, Some(20));
        assert!(m.cards[0].origin.info.is_creature);
        // La segunda vez, nada que pintar y las mismas referencias.
        let before = PAINTED.load(Ordering::SeqCst);
        let m2 = table_deck(&s, &Offline, &deck, None, &|_, _| {})
            .await
            .unwrap();
        assert_eq!(PAINTED.load(Ordering::SeqCst), before);
        assert_eq!(m, m2);
        // Y se sirven reducidas.
        let ImageRef::Custom { sha256, .. } = faces[1] else {
            unreachable!()
        };
        let b = images::serve(&s, &images::TableImage::Custom(sha256.clone()), 244).unwrap();
        assert_eq!(
            proxy_core::imaging::decode::decode(&b).unwrap().width(),
            244
        );
    }

    #[test]
    fn designed_card_without_scryfall_has_power_and_type() {
        let mut c = card(
            "oso",
            FaceImage {
                blob: "0".repeat(64),
                origin: ImageOrigin::Upload,
                width: 63,
                height: 88,
            },
        );
        let data = CardData {
            cmc: 2.0,
            colors: vec!["G".into()],
            keywords: vec!["Trample".into()],
            faces: vec![FaceData {
                name: "Oso".into(),
                mana_cost: "{1}{G}".into(),
                type_line: ByLang {
                    es: "Criatura — Oso".into(),
                    en: "Creature — Bear".into(),
                    others: Default::default(),
                },
                power: Some("2".into()),
                toughness: Some("2".into()),
                ..FaceData::default()
            }],
            ..CardData::default()
        };
        c.design = Some(crate::diseno::draft::assemble_draft(&c, data, None, &[]).design);
        let i = info_of(&c, None);
        assert_eq!(i.power.as_deref(), Some("2"));
        assert_eq!(i.toughness.as_deref(), Some("2"));
        assert!(i.is_creature && !i.is_land);
        assert_eq!(i.kind.as_deref(), Some("Creature — Bear"));
        assert_eq!(i.cost.as_deref(), Some("{1}{G}"));
        assert_eq!(i.cmc_tenths, Some(20));
        assert_eq!(i.colors, vec!['G']);
        assert_eq!(i.keywords, vec!["Trample".to_string()]);
    }

    #[test]
    fn designed_card_knows_if_it_can_be_commander() {
        let mut c = card(
            "kruphix",
            FaceImage {
                blob: "1".repeat(64),
                origin: ImageOrigin::Upload,
                width: 63,
                height: 88,
            },
        );
        c.mark = Some(CardMarker::Variant);
        let data = CardData {
            color_identity: vec!["G".into(), "U".into()],
            faces: vec![FaceData {
                name: "Kruphix, God of Horizons".into(),
                type_line: ByLang {
                    es: "Criatura legendaria — Dios".into(),
                    en: "Legendary Creature — God".into(),
                    others: Default::default(),
                },
                ..FaceData::default()
            }],
            ..CardData::default()
        };
        c.design = Some(crate::diseno::draft::assemble_draft(&c, data, None, &[]).design);
        let l = list_card(&c, None);
        assert!(l.can_be_commander && !l.with_partner && !l.unlimited);
        assert_eq!(l.color_identity, vec!['G', 'U']);
        assert_eq!(l.image.as_deref(), Some("1".repeat(64).as_str()));
        assert_eq!(l.mark.as_deref(), Some("variante"));
    }

    #[test]
    fn flat_bonus_of_auras_and_equipment() {
        assert_eq!(
            flat_bonus("Equipped creature gets +2/+2.\nEquip {2}"),
            Some((2, 2))
        );
        assert_eq!(
            flat_bonus("Enchant creature\nEnchanted creature gets +1/+0 and has flying."),
            Some((1, 0))
        );
        assert_eq!(
            flat_bonus("Equipped creature gets +1/+1 for each Equipment you control."),
            None
        );
        assert_eq!(flat_bonus("Flying"), None);
    }
}
