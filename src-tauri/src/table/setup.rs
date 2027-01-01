//! **The table deck**: from a library `Deck` to the `TableDeck` the
//! engine receives, with the final image of each face prepared
//! (`images.rs`) and what the engine needs to know about each card
//! (`CardInfo`, from the Scryfall cache; what is missing is requested as in the
//! statistics).
//!
//! Already prepared faces are recognized by their key (the design fingerprint or
//! the render one): the second game with the same deck paints nothing.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::LazyLock;

use rayon::prelude::*;
use regex::Regex;
use table_engine::list::{commander_by_text, unlimited_by_text, GameList, ListCard};
use table_engine::model::{CardInfo, CardOrigin, ImageRef};
use table_engine::setup::{list_candidates, table_sections, TableCard, TableDeck, TableSection};
use tapete_core::design::model::CardData;
use tapete_core::design::named_card::write_large_name;
use tapete_core::design::own_card::produced_mana;
use tapete_core::design::render::RenderTarget;
use tapete_core::imaging::pipeline::{edge_for, render_rgba, RenderSpec, SpecTarget};
use tapete_core::model::{
    BackSpec, CardEdits, CardMarker, CardSource, Deck, DeckCard, FaceImage, ImageFormat,
    ImageOrigin,
};

use super::combat_text::combat_text;
use super::images::{self, TABLE_WIDTH};
use super::linked_text::linked_text;
use super::loyalty_text::loyalty_text;
use super::unidentified::{
    self, is_unidentified, missing_of, only_if_allowed, section_at_table, Unidentified,
};
use crate::design::paint::{collections_by_id, effective_of, fingerprint_of, paint};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::cache;
use crate::scryfall::client::CardApi;
use crate::scryfall::models::{Identifier, ScryCard};
use crate::state::AppState;
use crate::store::missing_cards::is_missing_id;

/// How many faces have really been painted (for tests: the second time,
/// none).
pub static PAINTED: AtomicU32 = AtomicU32::new(0);

/// The Scryfall id that gives a card's game data.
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

/// A deck's Scryfall cards: from the cache and, what is missing, from the network
/// (without a network, one plays with what there is).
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
        match cache::read(&state.db, id)? {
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
                    cache::save(&state.db, &s)?;
                    data.insert(s.id.clone(), s);
                }
            }
            Err(e) => {
                tracing::warn!(code = ?e.code, "table without Scryfall data");
                break;
            }
        }
    }
    Ok(data)
}

static BONUS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)(?:equipped|enchanted) creature gets \+(\d+)/\+(\d+)").ok());

/// The flat «+N/+N» of an aura or an equipment (never «for each»).
pub(super) fn flat_bonus(text: &str) -> Option<(i32, i32)> {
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

/// The data a card carries itself: what was written of it by hand or that of its design.
fn card_data(c: &DeckCard) -> Option<&CardData> {
    c.own().or_else(|| c.design.as_ref().map(|d| &d.card))
}

/// What the engine knows about a card.
pub fn info_of(c: &DeckCard, s: Option<&ScryCard>) -> CardInfo {
    let kind = s
        .and_then(|s| s.type_line.clone())
        .or_else(|| c.meta.type_line.clone());
    let t = kind.clone().unwrap_or_default().to_lowercase();
    let front = t.split(" // ").next().unwrap_or(&t).to_string();
    let Some(s) = s else {
        // Written by hand, or designed and without Scryfall in the cache: it brings its data.
        if let Some(d) = card_data(c) {
            return design_info(d);
        }
        return CardInfo {
            is_land: front.contains("land"),
            is_creature: front.contains("creature"),
            is_legendary: front.contains("legendary"),
            mana: mana_of(&[], &front),
            kind,
            ..CardInfo::default()
        };
    };
    let face = s.card_faces.first();
    let oracle = s.full_text();
    let keywords = s.keywords.clone().unwrap_or_default();
    let faces: Vec<(String, String)> = if s.card_faces.is_empty() {
        vec![(s.name.clone(), s.oracle_text.clone().unwrap_or_default())]
    } else {
        s.card_faces
            .iter()
            .map(|f| (f.name.clone(), f.oracle_text.clone().unwrap_or_default()))
            .collect()
    };
    let combat = combat_text(&faces, &oracle, &keywords, &s.name);
    let linked = linked_text(&faces, kind.as_deref().unwrap_or_default());
    let is_land = front.contains("land");
    let roles = tapete_core::stats::roles::roles(&tapete_core::stats::roles::Text {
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
        cost: s.cost(),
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
        unidentified: false,
        mana: mana_of(&s.produced_mana, &front),
        combat_traits: combat.traits,
        grants: combat.grants,
        combat_effect: combat.effect,
        loyalty_text: loyalty_text(&faces, &linked.offers, &s.all_parts),
        offers: linked.offers,
        table_rules: linked.table_rules,
        pair_text: linked.pair_text,
        experimental: false,
    }
}

/// The colours of mana a card produces, for piling lands by colour: Scryfall's
/// `produced_mana` or, without it (a designed card, no cache), the basic land types of a
/// land's type line (`front`, in lower case). Always in WUBRGC order and without repeats.
fn mana_of(produced: &[String], front: &str) -> Vec<char> {
    const BASICS: [(&str, char); 6] = [
        ("plains", 'W'),
        ("island", 'U'),
        ("swamp", 'B'),
        ("mountain", 'R'),
        ("forest", 'G'),
        ("wastes", 'C'),
    ];
    let from_scryfall: Vec<char> = produced
        .iter()
        .filter_map(|m| m.chars().next())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let found: Vec<char> = if from_scryfall.is_empty() && front.contains("land") {
        BASICS
            .iter()
            .filter(|(t, _)| front.contains(t))
            .map(|(_, c)| *c)
            .collect()
    } else {
        from_scryfall
    };
    "WUBRGC".chars().filter(|c| found.contains(c)).collect()
}

/// What is needed from each eligible copy of a deck to make a game
/// list: from Scryfall (the cache or the network) or, if not, from its design. With
/// `unidentified`, also the ones that were not found, and those only known by their name are
/// said to be so.
pub async fn list_cards<A: CardApi>(
    state: &AppState,
    api: &A,
    deck: &Deck,
    unidentified: bool,
) -> AppResult<Vec<ListCard>> {
    let missing = if unidentified {
        missing_of(state, deck)?
    } else {
        Vec::new()
    };
    let mut cards = list_candidates(deck);
    cards.retain(|c| unidentified || c.own().is_none());
    cards.extend(missing.iter().map(|(c, _)| c));
    let data = data_for(state, api, &cards).await?;
    Ok(cards
        .iter()
        .map(|c| {
            if unidentified && is_unidentified(c) {
                return unidentified_list_card(c);
            }
            list_card(c, card_scryfall_id(c).and_then(|id| data.get(id)))
        })
        .collect())
}

/// Nothing is known of it: it may be a commander, alone or with others, and a basic land (of one
/// that was not found, the copies the list asks for are played).
fn unidentified_list_card(c: &DeckCard) -> ListCard {
    ListCard {
        can_be_commander: true,
        with_partner: true,
        unidentified: true,
        unlimited: is_missing_id(&c.id),
        kind: None,
        color_identity: Vec::new(),
        ..list_card(c, None)
    }
}

fn list_card(c: &DeckCard, s: Option<&ScryCard>) -> ListCard {
    let (name, kind, oracle, keywords, identity) = match (s, card_data(c)) {
        (Some(s), _) => (
            s.name.clone(),
            s.type_line.clone(),
            s.full_text(),
            s.keywords.clone().unwrap_or_default(),
            s.color_identity.clone(),
        ),
        (None, Some(d)) => {
            let faces = &d.faces;
            let join_faces = |f: &dyn Fn(&tapete_core::design::model::FaceData) -> String,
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
                d.keywords.clone(),
                d.color_identity.clone(),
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
        unidentified: false,
        experimental: only_if_allowed(c),
        unlimited: basic || unlimited_by_text(&oracle),
        image: c.front.as_ref().map(|f| f.blob.clone()),
        mark: c.mark.map(|m| {
            match m {
                CardMarker::Variant => "variant",
                CardMarker::Optional => "optional",
                CardMarker::Sideboard => "sideboard",
                CardMarker::Copies => "copies",
            }
            .to_string()
        }),
    }
}

/// The game information from a design's data (the same Scryfall data
/// saved in the card), for when the cache does not have it.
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
    let produced = if d.is_own() {
        produced_mana(d)
    } else {
        Vec::new()
    };
    let faces: Vec<(String, String)> = d
        .faces
        .iter()
        .map(|f| (f.name.clone(), f.rules.en.clone()))
        .collect();
    let english = faces
        .iter()
        .map(|(n, _)| n.as_str())
        .collect::<Vec<_>>()
        .join(" // ");
    let combat = combat_text(&faces, &oracle, &d.keywords, &english);
    let linked = linked_text(&faces, kind.as_deref().unwrap_or_default());
    let roles = tapete_core::stats::roles::roles(&tapete_core::stats::roles::Text {
        oracle: &oracle,
        keywords: &d.keywords,
        produced_mana: &produced,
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
        unidentified: false,
        experimental: d.is_own(),
        mana: mana_of(&produced, &front),
        combat_traits: combat.traits,
        grants: combat.grants,
        combat_effect: combat.effect,
        loyalty_text: loyalty_text(&faces, &linked.offers, &[]),
        offers: linked.offers,
        table_rules: linked.table_rules,
        pair_text: linked.pair_text,
    }
}

/// What is needed to paint a deck's faces.
struct Context<'a> {
    state: &'a AppState,
    deck: &'a Deck,
    data: &'a HashMap<String, ScryCard>,
    /// The game may play unidentified cards: they are marked.
    unidentified: Unidentified,
    collections: HashMap<String, tapete_core::design::model::Collection>,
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
        seal_style: Default::default(),
    }
}

impl Context<'_> {
    /// An image from the store, with its touch-ups, as in the preview
    /// (without bleed).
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

    /// A face of a designed card, painted by the engine.
    fn design_ref(&self, c: &DeckCard, face: u32) -> AppResult<Option<ImageRef>> {
        let Some(d) = &c.design else { return Ok(None) };
        let s = &self.deck.settings;
        let e = effective_of(d, &self.collections);
        // One that was not found only has its name: it also goes large, to tell it from others.
        let only_name = is_missing_id(&c.id);
        let key = format!(
            "{}-{}",
            if only_name { "n" } else { "d" },
            fingerprint_of(self.state, &e, face, s.design_lang)?
        );
        if let Some(r) = images::from_index(self.state, &key) {
            return Ok(Some(r));
        }
        let mut painted = paint(
            self.state,
            &e,
            face,
            s.design_lang,
            s.card_size,
            TABLE_WIDTH,
            RenderTarget::Print,
        )?;
        if only_name {
            self.state
                .design
                .with_engine(|m| write_large_name(m, &mut painted.image, &c.meta.name))?;
        }
        PAINTED.fetch_add(1, Ordering::Relaxed);
        let r = images::save_custom(self.state, &painted.image)?;
        images::add_to_index(self.state, &key, &r);
        Ok(Some(r))
    }

    /// A Scryfall face without touch-ups: the reference for the others to
    /// download it, and the local copy.
    fn scryfall_ref(&self, c: &DeckCard, img: &FaceImage, face: u8) -> AppResult<Option<ImageRef>> {
        let CardSource::Scryfall { scryfall_id } = &c.source else {
            return Ok(None);
        };
        // Scryfall's own is blurry: the others get the sharp one of the deck.
        let sharper = c.meta.image_status.as_deref() == Some(crate::scryfall::image::GATHERER);
        if c.design.is_some()
            || sharper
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
        // The touch-ups belong to the front (as on the sheet).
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
            info: if self.unidentified.included() && is_unidentified(c) {
                CardInfo {
                    experimental: c.own().is_some(),
                    ..unidentified::info()
                }
            } else {
                info_of(c, s)
            },
        })
    }
}

/// The threads that prepare the images, out of `cores`: two are left for the screen, which is
/// showing the roulette meanwhile (with all of them taken, whatever moves stutters).
fn threads_for(cores: usize) -> usize {
    cores.saturating_sub(2).max(1)
}

/// The table deck of a library deck. `progress(done, total)`
/// is called for each prepared card.
pub async fn table_deck<A: CardApi>(
    state: &AppState,
    api: &A,
    deck: &Deck,
    list: Option<&GameList>,
    unidentified: Unidentified,
    progress: &(dyn Fn(u32, u32) + Sync),
) -> AppResult<TableDeck> {
    let missing = if unidentified.included() {
        missing_of(state, deck)?
    } else {
        Vec::new()
    };
    let mut sections = table_sections(deck, list);
    sections.retain(|(c, _)| unidentified.included() || c.own().is_none());
    sections.extend(
        missing
            .iter()
            .filter_map(|(c, written)| Some((c, section_at_table(&c.id, *written, list)?))),
    );
    let cards: Vec<&DeckCard> = sections.iter().map(|(c, _)| *c).collect();
    let data = data_for(state, api, &cards).await?;
    let ctx = Context {
        state,
        deck,
        data: &data,
        unidentified,
        collections: collections_by_id(state)?,
    };
    // Without its own back, the app's (the same one that appears on the sheets), not
    // one drawn by the screen.
    let back = match &deck.default_back {
        Some(img) => ctx.blob_ref(img, CardEdits::default(), true)?,
        None => match state.blobs.generic_back(&state.db) {
            Ok(img) => ctx.blob_ref(&img, CardEdits::default(), true)?,
            Err(e) => {
                tracing::warn!(code = ?e.code, "no app back for the table");
                ImageRef::Generic
            }
        },
    };
    images::shrink_in_advance(state, &back);
    let total = sections.len() as u32;
    let done_count = AtomicU32::new(0);
    let prepare = |(c, section): &(&DeckCard, TableSection)| -> AppResult<TableCard> {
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
    };
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads_for(
            std::thread::available_parallelism().map_or(4, |n| n.get()),
        ))
        .build()
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    let cards: Vec<AppResult<TableCard>> =
        pool.install(|| sections.par_iter().map(prepare).collect());
    Ok(TableDeck {
        name: deck.name.clone(),
        cards: cards.into_iter().collect::<AppResult<_>>()?,
        playmat: None,
        back,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::unidentified::{asks_for_them, in_the_editor};
    use super::*;
    use crate::scryfall::models::Collection;
    use crate::state::Paths;
    use crate::store::blobs::tests::png;
    use tapete_core::design::model::{ByLang, CardData, FaceData};
    use tapete_core::model::{CardMeta, PrintSettings, DECK_SCHEMA_VERSION};

    /// A Scryfall without a network: everything comes from the cache.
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

    /// `PAINTED` is one for the whole process: the tests that paint go one at a time.
    static PAINTING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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
            own_data: None,
        }
    }

    #[tokio::test]
    async fn three_cards_three_images_then_nothing() {
        let _one = PAINTING.lock().await;
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        // From Scryfall without touch-ups, with its card in the cache.
        let sf: ScryCard = serde_json::from_value(serde_json::json!({
            "id": ID, "name": "Grizzly Bears", "lang": "en", "set": "lea",
            "collector_number": "1", "layout": "normal", "cmc": 2.0,
            "type_line": "Creature — Bear", "mana_cost": "{1}{G}",
            "oracle_text": "", "keywords": [], "power": "2", "toughness": "2",
            "colors": ["G"],
            "image_uris": { "png": "https://cards.scryfall.io/png/front/x.png" }
        }))
        .unwrap();
        crate::scryfall::cache::save(&s.db, &sf).unwrap();
        let mut bear = card(
            "oso",
            s.blobs
                .put_bytes(&s.db, &png(745, 1040, 1), ImageOrigin::ScryfallPng)
                .unwrap(),
        );
        bear.source = CardSource::Scryfall {
            scryfall_id: ID.into(),
        };
        // Uploaded and cropped.
        let mut own = card(
            "propia",
            s.blobs
                .put_bytes(&s.db, &png(630, 880, 2), ImageOrigin::Upload)
                .unwrap(),
        );
        own.edits.crop.zoom = 1.3;
        // Designed.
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
            Some(crate::design::draft::assemble_draft(&designed, data, None, &[]).design);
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
        let m = table_deck(&s, &Offline, &deck, None, Unidentified::No, &|_, _| {})
            .await
            .unwrap();
        // The three faces and the app's back (the deck has none of its own).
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
        // With Gatherer's sharp image, the others do not download Scryfall's blurry one.
        let mut sharper = deck.clone();
        sharper.cards.truncate(1);
        sharper.cards[0].meta.image_status = Some(crate::scryfall::image::GATHERER.into());
        let m3 = table_deck(&s, &Offline, &sharper, None, Unidentified::No, &|_, _| {})
            .await
            .unwrap();
        assert!(matches!(
            m3.cards[0].origin.faces[0],
            ImageRef::Custom { .. }
        ));
        // The second time, nothing to paint and the same references.
        let before = PAINTED.load(Ordering::SeqCst);
        let m2 = table_deck(&s, &Offline, &deck, None, Unidentified::No, &|_, _| {})
            .await
            .unwrap();
        assert_eq!(PAINTED.load(Ordering::SeqCst), before);
        assert_eq!(m, m2);
        // And they are served shrunk.
        let ImageRef::Custom { sha256, .. } = faces[1] else {
            unreachable!()
        };
        let b = images::serve(&s, &images::TableImage::Custom(sha256.clone()), 244).unwrap();
        assert_eq!(
            tapete_core::imaging::decode::decode(&b).unwrap().width(),
            244
        );
    }

    /// A deck led by an unlinked image, with a card in play and, in its list, two that were not
    /// found.
    fn with_unidentified(s: &AppState) -> Deck {
        use crate::store::missing_cards::{note, MissingLine};
        use tapete_core::decklist::Section;
        let d = crate::store::decks::create(&s.db, "Sirenas", None).unwrap();
        let front = |n| {
            s.blobs
                .put_bytes(&s.db, &png(63, 88, n), ImageOrigin::Upload)
                .unwrap()
        };
        let deck = Deck {
            decklist_text: "Commander\n1 Reina\n\nDeck\n1 Conocida\n2 Marea Nueva".into(),
            cards: vec![card("Reina", front(1)), {
                let mut c = card("Conocida", front(2));
                c.meta.type_line = Some("Instant".into());
                c
            }],
            ..d
        };
        crate::store::decks::save(&s.db, &deck).unwrap();
        let line = MissingLine {
            name: "Marea Nueva".into(),
            qty: 2,
            section: Section::Main,
        };
        note(&s.db, &deck.id, &[line], true).unwrap();
        deck
    }

    fn state(dir: &tempfile::TempDir) -> AppState {
        AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap()
    }

    #[tokio::test]
    async fn unidentified_cards_are_played_only_if_the_table_says_so() {
        let _one = PAINTING.lock().await;
        use table_engine::setup::TableSection;
        let dir = tempfile::tempdir().unwrap();
        let s = state(&dir);
        let deck = with_unidentified(&s);
        let prepare = |u| table_deck(&s, &Offline, &deck, None, u, &|_, _| {});
        let without = prepare(Unidentified::No).await.unwrap();
        assert_eq!(without.cards.len(), 2);
        assert!(without.cards.iter().all(|c| !c.origin.info.unidentified));

        let with = prepare(Unidentified::Yes).await.unwrap();
        let seen: Vec<_> = with
            .cards
            .iter()
            .map(|c| {
                (
                    c.origin.name.as_str(),
                    c.section,
                    c.origin.info.unidentified,
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                ("Reina", TableSection::Commander, true),
                ("Conocida", TableSection::Deck, false),
                ("Marea Nueva", TableSection::Deck, true),
                ("Marea Nueva", TableSection::Deck, true),
            ]
        );
        // The ones that were not found have a painted face, which the others can ask for.
        let ImageRef::Custom { sha256, .. } = &with.cards[2].origin.faces[0] else {
            panic!("{:?}", with.cards[2].origin.faces)
        };
        assert!(images::custom_path(&s, sha256).exists());

        // What a guest brings without knowing it: the host settles it.
        let guest = prepare(Unidentified::IfAllowed).await.unwrap();
        assert_eq!(guest, with);
        assert_eq!(crate::table::session::playable(&guest, true), with);
        assert_eq!(crate::table::session::playable(&guest, false), without);
    }

    #[tokio::test]
    async fn experimental_cards_play_with_their_data_only_if_allowed() {
        let _one = PAINTING.lock().await;
        use crate::design::own_cards::{create, OwnDraft};
        use table_engine::setup::TableSection;
        use tapete_core::design::own_card::{only_name, parse};
        let dir = tempfile::tempdir().unwrap();
        let s = state(&dir);
        let d = crate::store::decks::create(&s.db, "Merfolks", None).unwrap();
        let sheet = parse(
            "Captain Hanno {1}{G}{W}{U}\nLegendary Creature — Merfolk Pirate\nVigilance\n3/4",
        );
        let own = |s: &AppState, x| create(s, x, 1, &OwnDraft::default()).unwrap().remove(0);
        let photo = s
            .blobs
            .put_bytes(&s.db, &png(63, 88, 1), ImageOrigin::Upload)
            .unwrap();
        let deck = Deck {
            decklist_text: "Commander\n1 Captain Hanno\n\nDeck\n1 Bala\n1 Foto".into(),
            cards: vec![
                own(&s, &sheet),
                own(&s, &only_name("Bala")),
                card("Foto", photo),
            ],
            ..d
        };
        let prepare = |u| table_deck(&s, &Offline, &deck, None, u, &|_, _| {});
        let without = prepare(Unidentified::No).await.unwrap();
        assert_eq!(without.cards.len(), 1);
        assert_eq!(without.cards[0].origin.name, "Foto");

        let with = prepare(Unidentified::Yes).await.unwrap();
        let hanno = &with.cards[0];
        assert_eq!(hanno.section, TableSection::Commander);
        let i = &hanno.origin.info;
        assert!(i.experimental && !i.unidentified && i.is_creature && i.is_legendary);
        assert_eq!((i.cmc_tenths, i.power.as_deref()), (Some(40), Some("3")));
        assert_eq!(i.combat_traits, [["Vigilance"]]);
        // Only its name was written: nothing more is known of it.
        let bala = &with.cards[1].origin.info;
        assert!(bala.experimental && bala.unidentified);

        // A guest's: the host settles it.
        let guest = prepare(Unidentified::IfAllowed).await.unwrap();
        assert_eq!(crate::table::session::playable(&guest, true), with);
        assert_eq!(crate::table::session::playable(&guest, false), without);

        // In the list editor, it leads the deck because of its text.
        let all = list_cards(&s, &Offline, &deck, true).await.unwrap();
        assert_eq!(all.len(), 3);
        assert!(all[0].can_be_commander && !all[0].unidentified);
        assert_eq!(all[0].color_identity, ['W', 'U', 'G']);
        assert!(all[1].unidentified);
        let experimental: Vec<bool> = all.iter().map(|c| c.experimental).collect();
        assert_eq!(experimental, [true, true, false]);
        let known = list_cards(&s, &Offline, &deck, false).await.unwrap();
        assert_eq!(known.len(), 1);

        // The editor always shows them, whatever the game's option says (off by default).
        crate::store::decks::save(&s.db, &deck).unwrap();
        assert!(in_the_editor(&s, &deck, false).unwrap());
        let list = |cards: &[&str]| GameList {
            id: "l".into(),
            name: "L".into(),
            commanders: Vec::new(),
            cards: cards.iter().map(|x| x.to_string()).collect(),
        };
        assert!(asks_for_them(&deck, &list(&["Foto", &deck.cards[1].id])));
        assert!(!asks_for_them(&deck, &list(&["Foto"])));
    }

    #[test]
    fn the_editor_of_an_ordinary_deck_follows_the_option() {
        let dir = tempfile::tempdir().unwrap();
        let s = state(&dir);
        let deck = with_unidentified(&s);
        assert!(!in_the_editor(&s, &deck, false).unwrap());
        assert!(in_the_editor(&s, &deck, true).unwrap());
        // Marked as experimental, everything can be chosen, also what was not found.
        crate::store::tags::set_experimental(&s.db, std::slice::from_ref(&deck.id), true).unwrap();
        assert!(in_the_editor(&s, &deck, false).unwrap());
    }

    #[tokio::test]
    async fn a_list_can_choose_the_ones_not_found_and_an_unidentified_commander() {
        let _one = PAINTING.lock().await;
        use table_engine::format::Format;
        use table_engine::list::{check, ListWarning};
        use table_engine::setup::TableSection;
        let dir = tempfile::tempdir().unwrap();
        let s = state(&dir);
        let deck = with_unidentified(&s);
        let known = list_cards(&s, &Offline, &deck, false).await.unwrap();
        assert_eq!(known.len(), 2);
        assert!(known.iter().all(|c| !c.can_be_commander));
        let all = list_cards(&s, &Offline, &deck, true).await.unwrap();
        assert_eq!(all.len(), 4);
        assert!(all[0].can_be_commander && all[0].unidentified);
        assert!(!all[1].can_be_commander && !all[1].unidentified);
        let list = GameList {
            id: "l".into(),
            name: "L".into(),
            commanders: vec![all[2].id.clone()],
            cards: vec!["Reina".into(), "Conocida".into(), all[3].id.clone()],
        };
        // Only the size is wrong; without the option, those copies are not there.
        let notices = check(&all, &list, Format::Commander);
        assert!(
            matches!(notices[..], [ListWarning::Size { has: 4, .. }]),
            "{notices:?}"
        );
        assert!(
            check(&known, &list, Format::Commander).contains(&ListWarning::NoLongerThere { n: 2 })
        );
        let d = table_deck(
            &s,
            &Offline,
            &deck,
            Some(&list),
            Unidentified::Yes,
            &|_, _| {},
        )
        .await
        .unwrap();
        let at = |id: &str| d.cards.iter().find(|c| c.deck_card == id).unwrap().section;
        assert_eq!(d.cards.len(), 4);
        assert_eq!(at(&all[2].id), TableSection::Commander);
        assert_eq!(at("Reina"), TableSection::Deck);
    }

    /// `TAPETE_SHOW=<file.jpg> cargo test -p tapete shows_a_missing_card -- --ignored`: to look
    /// at how a card that was not found is painted.
    #[tokio::test]
    #[ignore]
    async fn shows_a_missing_card() {
        let dir = tempfile::tempdir().unwrap();
        let s = state(&dir);
        let deck = with_unidentified(&s);
        let d = table_deck(&s, &Offline, &deck, None, Unidentified::Yes, &|_, _| {})
            .await
            .unwrap();
        let ImageRef::Custom { sha256, .. } = &d.cards[2].origin.faces[0] else {
            panic!()
        };
        let to = std::env::var("TAPETE_SHOW").unwrap();
        std::fs::copy(images::custom_path(&s, sha256), to).unwrap();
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
        c.design = Some(crate::design::draft::assemble_draft(&c, data, None, &[]).design);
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
        c.design = Some(crate::design::draft::assemble_draft(&c, data, None, &[]).design);
        let l = list_card(&c, None);
        assert!(l.can_be_commander && !l.with_partner && !l.unlimited);
        assert_eq!(l.color_identity, vec!['G', 'U']);
        assert_eq!(l.image.as_deref(), Some("1".repeat(64).as_str()));
        assert_eq!(l.mark.as_deref(), Some("variant"));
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

    #[test]
    fn the_mana_of_a_land_is_scryfall_s_or_that_of_its_basic_types() {
        let from = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        // Scryfall's, in WUBRGC order and without repeats.
        assert_eq!(
            mana_of(&from(&["G", "R", "G"]), "land — mountain forest"),
            vec!['R', 'G']
        );
        // Without it, the basic types of a land (a designed card, no cache).
        assert_eq!(mana_of(&[], "land — forest island"), vec!['U', 'G']);
        assert_eq!(mana_of(&[], "basic land — wastes"), vec!['C']);
        // A land that makes no mana, and a creature, nothing.
        assert!(mana_of(&[], "land").is_empty());
        assert!(mana_of(&[], "creature — forest dryad").is_empty());
    }
}
