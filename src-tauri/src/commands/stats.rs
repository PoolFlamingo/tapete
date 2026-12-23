//! Deck statistics: Rust reads the Scryfall data from the cache (and
//! requests in one go, through `/cards/collection`, what is missing and what was saved before the
//! app read rules text) and the core counts.
//!
//! 🛑 **A price already got is never asked for again by itself**, however old: only what is
//! missing (a new card, a card that changed printing) goes to Scryfall. Everything is asked for
//! again only when the person presses «Update prices» (`refresh`). `Prices.asOf` says how old the
//! oldest price counted is, so the person knows when it is worth it.
//!
//! Each card is priced on the printing `PriceBasis` says (`scryfall::price_basis`): by default
//! the cheapest one, not the one the deck has (often a promo or a foil-only printing). With the
//! chosen printing, a card whose printing has no price takes the cheapest one's instead of
//! counting as 0; each price says which printing it is from and why (`PriceFrom`). Those prices
//! are asked for in the background (`scryfall::price_queue`): the statistics wait a moment for
//! the currency on screen and then count with what there is, saying how many are still coming.
//!
//! Scryfall gives no price to printings not in English: for those
//! the price of the same printing in English is used (same set and number).
//!
//! The counts are of the whole deck (what `counted` leaves in) or of one of its game
//! lists: then exactly the list's copies count, marked or not, because the list is
//! what is played.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use table_engine::list::GameList;
use tapete_core::design::own_card::{is_blank, produced_mana};
use tapete_core::model::{CardMarker, CardSource, DeckCard, SetAside};
use tapete_core::stats::power::{report, BracketReport};
use tapete_core::stats::{
    deduce, stats, stats_with_combos, CardCount, DeckKind, DeckStats, ImagePrice, PriceFrom,
    PriceWhy, Prices as DeckPrices, StatInput,
};
use tauri::{AppHandle, State};
use ts_rs::TS;

use crate::combos::{self, Ask, Known};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::bracket_lists::{self, BracketLists};
use crate::scryfall::cache;
use crate::scryfall::client::CardApi;
use crate::scryfall::models::{Identifier, Prices, ScryCard};
use crate::scryfall::price_basis::{
    self, is_collector, is_oracle_id, price_in, price_pair, Currency, Pick, Picked, PriceBasis,
    PriceOptions,
};
use crate::scryfall::price_queue::{Key, PriceQueue};
use crate::state::AppState;
use crate::store::db::Db;

/// What `/cards/collection` accepts per request.
const PER_BATCH: usize = 75;
/// How long the statistics wait for the prices of the currency on screen before counting with
/// what there is (the rest arrives with `prices://updated`).
const WAIT_FOR_PRICES: std::time::Duration = std::time::Duration::from_secs(4);

/// How the prices on another printing are got.
pub(crate) enum Fetch<'a> {
    /// Through the background queue, the currency on screen first (the app).
    Queue(&'a PriceQueue, Currency),
    /// One search after another, right now (the tests).
    #[cfg_attr(not(test), allow(dead_code))]
    Now,
    /// Only what is saved (the library).
    Saved,
}

/// On which printing, and how its prices are got.
pub(crate) struct Pricing<'a> {
    pub basis: PriceBasis,
    pub fetch: Fetch<'a>,
    /// Ask for every price again («Update prices»), not only the missing ones.
    pub refresh: bool,
}

impl<'a> Pricing<'a> {
    /// Only what is saved.
    fn saved(basis: PriceBasis) -> Pricing<'a> {
        Pricing {
            basis,
            fetch: Fetch::Saved,
            refresh: false,
        }
    }

    /// What a screen asks for: through the background queue.
    fn queued(queue: &'a PriceQueue, o: PriceOptions) -> Pricing<'a> {
        Pricing {
            basis: o.basis,
            fetch: Fetch::Queue(queue, o.currency),
            refresh: o.refresh,
        }
    }
}

/// The Scryfall card that counts for the statistics: the Scryfall one, the token's
/// or the one linked to a custom image.
pub(crate) fn scryfall_id_of(c: &DeckCard) -> Option<&str> {
    match &c.source {
        CardSource::Scryfall { scryfall_id } | CardSource::Token { scryfall_id } => {
            Some(scryfall_id)
        }
        CardSource::Custom { scryfall_id, .. } => scryfall_id.as_deref(),
        CardSource::Blank => None,
    }
}

fn has_no_price(s: &ScryCard) -> bool {
    let (eur, usd) = price_pair(&s.prices);
    eur.is_none() && usd.is_none()
}

/// The deck printing's price in one currency (or, if it has none in any, its English
/// printing's), with where it is from.
fn chosen_price(
    s: &ScryCard,
    english: Option<&Prices>,
    currency: Currency,
) -> Option<(String, PriceFrom)> {
    let from = |why, foil| PriceFrom {
        set: s.set.clone(),
        why,
        foil,
        collector: is_collector(s),
    };
    if has_no_price(s) {
        let e = english?;
        return price_in(e, currency).map(|(p, foil)| (p, from(PriceWhy::English, foil)));
    }
    price_in(&s.prices, currency).map(|(p, foil)| (p, from(PriceWhy::Chosen, foil)))
}

/// The price of a card in one currency on the printing of the basis, where it is from, and
/// whether that price is still being asked for.
fn price_for(
    s: &ScryCard,
    english: Option<&Prices>,
    data: &CardsData,
    currency: Currency,
) -> (Option<(String, PriceFrom)>, bool) {
    let basis = data.basis;
    let key = s
        .oracle_id
        .as_ref()
        .map(|o| (basis.pick(), currency, o.clone()));
    let picked = |why| {
        let p = data.picked.get(key.as_ref()?)?;
        let price = p.price.clone()?;
        Some((
            price,
            PriceFrom {
                set: p.set.clone(),
                why,
                foil: p.foil,
                collector: p.collector,
            },
        ))
    };
    let chosen = chosen_price(s, english, currency);
    let price = match basis {
        PriceBasis::Chosen => chosen.or_else(|| picked(PriceWhy::ChosenHasNone)),
        PriceBasis::Cheapest => picked(PriceWhy::Cheapest).or(chosen),
        PriceBasis::Highest => picked(PriceWhy::Highest).or(chosen),
    };
    let pending = key.is_some_and(|k| data.pending.contains(&k));
    (price, pending)
}

/// The card's formats, with Commander's bans as they are now (the saved data of a card is not
/// asked for again by itself, and the bans change).
fn legalities(s: &ScryCard, lists: &BracketLists) -> BTreeMap<String, String> {
    let mut l = s.legalities.clone();
    if let Some(state) = l.get_mut("commander") {
        if lists.banned_in_commander.contains(&s.name) {
            *state = "banned".into();
        } else if state == "banned" {
            *state = "legal".into();
        }
    }
    l
}

fn stat_input(
    c: &DeckCard,
    s: &ScryCard,
    english: Option<&Prices>,
    data: &CardsData,
    is_token: bool,
) -> StatInput {
    let face = s.card_faces.first();
    // Each currency on its own: the cheapest in euros may have no price in dollars.
    let (eur, eur_pending) = price_for(s, english, data, Currency::Eur);
    let (usd, usd_pending) = price_for(s, english, data, Currency::Usd);
    let (price_eur, eur_from) = eur.unzip();
    let (price_usd, usd_from) = usd.unzip();
    StatInput {
        id: c.id.clone(),
        name: s.name.clone(),
        oracle_id: s.oracle_id.clone().filter(|o| is_oracle_id(o)),
        is_commander: false,
        cmc: s.cmc,
        mana_cost: s.cost(),
        colors: if s.colors.is_empty() {
            face.map(|f| f.colors.clone()).unwrap_or_default()
        } else {
            s.colors.clone()
        },
        color_identity: s.color_identity.clone(),
        type_line: s.type_line.clone(),
        oracle_text: s.full_text(),
        keywords: s.keywords.clone().unwrap_or_default(),
        produced_mana: s.produced_mana.clone(),
        power: s
            .power
            .clone()
            .or_else(|| face.and_then(|f| f.power.clone())),
        toughness: s
            .toughness
            .clone()
            .or_else(|| face.and_then(|f| f.toughness.clone())),
        rarity: s.rarity.clone(),
        set: (!s.set.is_empty()).then(|| s.set.clone()),
        set_name: (!s.set_name.is_empty()).then(|| s.set_name.clone()),
        released_at: s.released_at.clone(),
        price_eur,
        price_usd,
        eur_from,
        usd_from,
        price_pending: eur_pending || usd_pending,
        image_price: None,
        legalities: legalities(s, &data.lists),
        // From the lists, not from the card's saved data, which may be older than the rules.
        game_changer: data.lists.game_changers.contains(&s.name),
        fast_mana: data.lists.is_fast_mana(&s.name),
        land_denial: data.lists.land_denial.contains(&s.name),
        extra_turn: data.lists.extra_turns.contains(&s.name),
        is_token,
        unreleased: false,
    }
}

/// What a game list costs, for the list's row and editor.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ListPrices {
    pub prices: DeckPrices,
    /// Copies with data (those that may or may not have a price).
    pub cards: u32,
    /// Copies without Scryfall data (unlinked custom ones…): they are not in the price.
    pub unknown_cards: Vec<CardCount>,
}

/// The statistics of the whole deck or, with `list`, of that game list, with the prices on the
/// printing `basis` says (the cheapest if not given); `currency` is the one on screen, whose prices
/// are asked for first. With `refresh` («Update prices») every price is asked for again; without
/// it, only the missing ones.
#[tauri::command]
pub async fn deck_stats(
    app: AppHandle,
    state: State<'_, AppState>,
    cards: Vec<DeckCard>,
    kind: Option<DeckKind>,
    list: Option<GameList>,
    prices: Option<PriceOptions>,
    combos: Option<CombosOptions>,
) -> AppResult<DeckStats> {
    let api = state.scryfall.as_ref();
    state.prices.start(&app);
    bracket_lists::refresh_if_old(&app);
    state.combos.start(&app);
    let options = combos.unwrap_or_default();
    let ask = Ask {
        queue: Some(&state.combos),
        refresh: options.refresh,
        ..asking(&state.db, options.deck.as_deref(), list.as_ref())?
    };
    let pricing = Pricing::queued(&state.prices, prices.unwrap_or_default());
    match list {
        Some(list) => compute_list(&state.db, api, &cards, kind, &list, pricing, &ask).await,
        None => compute(&state.db, api, &cards, kind, pricing, &ask).await,
    }
}

/// How the combos of a deck are looked at.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CombosOptions {
    /// The saved deck: who leads it and which of its combos are not meant.
    pub deck: Option<String>,
    /// Ask for them again now.
    pub refresh: bool,
}

/// Who leads the deck (or its game list) and what is known of its combos, without asking for more.
fn asking<'a>(db: &Db, deck: Option<&'a str>, list: Option<&GameList>) -> AppResult<Ask<'a>> {
    let commanders = match (list, deck) {
        (Some(l), _) if !l.commanders.is_empty() => l.commanders.iter().cloned().collect(),
        (_, Some(d)) => combos::leaders_of(db, d)?,
        _ => HashSet::new(),
    };
    Ok(Ask {
        deck,
        commanders,
        ..Ask::default()
    })
}

/// How strong the deck plays and how fast it wins (`tapete_core::stats::power`), with the cards and
/// combos already saved. Apart from the statistics because it plays the deck a thousand times.
/// `None` if there is not enough deck.
#[tauri::command]
pub async fn deck_bracket_report(
    state: State<'_, AppState>,
    cards: Vec<DeckCard>,
    list: Option<GameList>,
    deck: Option<String>,
) -> AppResult<Option<BracketReport>> {
    let ask = asking(&state.db, deck.as_deref(), list.as_ref())?;
    let counted = match &list {
        Some(l) => in_list(&cards, l),
        None => tapete_core::model::counted(&cards).0,
    };
    let data = card_data(
        &state.db,
        &Offline,
        &counted,
        Pricing::saved(PriceBasis::default()),
    )
    .await?;
    let input = inputs(&counted, &data, &ask.commanders);
    let known = combos::look(&state.db, &input, &ask)?;
    tauri::async_runtime::spawn_blocking(move || report(&input, &known.combos))
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))
}

/// The person means a combo of their deck, or does not.
#[tauri::command]
pub fn combo_dismiss(
    state: State<'_, AppState>,
    deck: String,
    combo: String,
    dismissed: bool,
) -> AppResult<()> {
    crate::store::combos::set_dismissed(&state.db, &deck, &combo, dismissed)?;
    state.details.forget(&deck);
    Ok(())
}

/// Opens Commander Spellbook's page of a combo (or its home page) in the browser.
#[tauri::command]
pub fn combo_open(app: AppHandle, combo: Option<String>) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let path = match combo {
        Some(id) if id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') => {
            format!("combo/{id}/")
        }
        Some(_) => return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "combo")),
        None => String::new(),
    };
    app.opener()
        .open_url(
            format!("https://commanderspellbook.com/{path}"),
            None::<&str>,
        )
        .map_err(|e| AppError::new(ErrorCode::Io).with("detail", e))
}

/// Whether the combos are looked for on the internet.
#[tauri::command]
pub fn combos_online(state: State<'_, AppState>) -> AppResult<bool> {
    combos::is_online(&state.db)
}

#[tauri::command]
pub fn combos_online_set(state: State<'_, AppState>, online: bool) -> AppResult<()> {
    combos::set_online(&state.db, online)?;
    if !online {
        state.combos.clear();
    }
    Ok(())
}

/// The price of each of `lists` (saved or half chosen in the editor) over the saved deck,
/// in the same order.
#[tauri::command]
pub async fn deck_list_prices(
    app: AppHandle,
    state: State<'_, AppState>,
    deck: String,
    lists: Vec<GameList>,
    prices: Option<PriceOptions>,
) -> AppResult<Vec<ListPrices>> {
    let d = crate::store::decks::open(&state.db, &deck)?;
    state.prices.start(&app);
    bracket_lists::refresh_if_old(&app);
    let pricing = Pricing::queued(&state.prices, prices.unwrap_or_default());
    let kind = crate::store::decks::kind_of(&state.db, &deck)?;
    let api = state.scryfall.as_ref();
    list_prices(&state.db, api, &d.cards, kind, &lists, pricing).await
}

/// The copies of a list: all it names, whatever their mark. Those marked as "copy" act as
/// tokens at the table and do not go with the list; blank slots are nothing.
fn in_list<'a>(cards: &'a [DeckCard], list: &GameList) -> Vec<&'a DeckCard> {
    let ids: HashSet<&str> = list
        .commanders
        .iter()
        .chain(&list.cards)
        .map(String::as_str)
        .collect();
    cards
        .iter()
        .filter(|c| ids.contains(c.id.as_str()) && c.mark != Some(CardMarker::Copies))
        .collect()
}

/// A Scryfall that never answers: the counts come only from the cache.
struct Offline;

fn offline_error<T>() -> AppResult<T> {
    Err(crate::error::AppError::new(
        crate::error::ErrorCode::Network,
    ))
}

impl CardApi for Offline {
    async fn collection(&self, _: &[Identifier]) -> AppResult<crate::scryfall::models::Collection> {
        offline_error()
    }
    async fn card(&self, _: &str) -> AppResult<Option<ScryCard>> {
        offline_error()
    }
    async fn card_lang(&self, _: &str, _: &str, _: &str) -> AppResult<Option<ScryCard>> {
        offline_error()
    }
    async fn search(&self, _: &str, _: bool, _: usize) -> AppResult<Vec<ScryCard>> {
        offline_error()
    }
    async fn download(&self, _: &str) -> AppResult<Vec<u8>> {
        offline_error()
    }
}

/// The statistics with whatever is in the cache, without requesting anything (for the
/// library: fast and without a network). Prices on another printing, whatever their age.
pub(crate) async fn compute_offline(
    db: &Db,
    cards: &[DeckCard],
    kind: Option<DeckKind>,
    list: Option<&GameList>,
    basis: PriceBasis,
    ask: &Ask<'_>,
) -> AppResult<DeckStats> {
    let pricing = Pricing::saved(basis);
    match list {
        Some(l) => compute_list(db, &Offline, cards, kind, l, pricing, ask).await,
        None => compute(db, &Offline, cards, kind, pricing, ask).await,
    }
}

/// The statistics of the whole deck, with whatever cache and Scryfall it is given.
pub(crate) async fn compute<A: CardApi>(
    db: &Db,
    api: &A,
    cards: &[DeckCard],
    kind: Option<DeckKind>,
    pricing: Pricing<'_>,
    ask: &Ask<'_>,
) -> AppResult<DeckStats> {
    // Only what goes into the deck: those marked as optional, sideboard or
    // extra design variants are counted apart.
    let (cards, set_aside) = tapete_core::model::counted(cards);
    let data = card_data(db, api, &cards, pricing).await?;
    with_combos(db, &cards, &data, kind, set_aside, ask)
}

/// The statistics of one game list. A list with a commander is a Commander one, however
/// many cards it has so far (unless the format was chosen by hand).
pub(crate) async fn compute_list<A: CardApi>(
    db: &Db,
    api: &A,
    cards: &[DeckCard],
    kind: Option<DeckKind>,
    list: &GameList,
    pricing: Pricing<'_>,
    ask: &Ask<'_>,
) -> AppResult<DeckStats> {
    let cards = in_list(cards, list);
    let data = card_data(db, api, &cards, pricing).await?;
    let detected = kind_of_list(list);
    let mut s = with_combos(
        db,
        &cards,
        &data,
        kind.or(detected),
        SetAside::default(),
        ask,
    )?;
    if let Some(d) = detected {
        s.detected_kind = d;
    }
    Ok(s)
}

/// A list with a commander is a Commander one; otherwise its cards say it.
fn kind_of_list(list: &GameList) -> Option<DeckKind> {
    (!list.commanders.is_empty()).then_some(DeckKind::Commander)
}

/// The price of several lists of a deck, asking Scryfall only once for all of them.
async fn list_prices<A: CardApi>(
    db: &Db,
    api: &A,
    cards: &[DeckCard],
    kind: Option<DeckKind>,
    lists: &[GameList],
    pricing: Pricing<'_>,
) -> AppResult<Vec<ListPrices>> {
    let picked: Vec<Vec<&DeckCard>> = lists.iter().map(|l| in_list(cards, l)).collect();
    let data = card_data(db, api, &picked.concat(), pricing).await?;
    Ok(picked
        .iter()
        .zip(lists)
        .map(|(cards, list)| {
            let s = count(
                cards,
                &data,
                kind.or(kind_of_list(list)),
                SetAside::default(),
            );
            ListPrices {
                prices: s.prices,
                cards: s.cards,
                unknown_cards: s.unknown_cards,
            }
        })
        .collect())
}

/// The Scryfall data of some copies, the English prices of those that need them and the prices
/// on the printing of the `PriceBasis`.
struct CardsData {
    cards: HashMap<String, ScryCard>,
    /// By set and collector number.
    english: HashMap<(String, String), Prices>,
    basis: PriceBasis,
    /// The prices on another printing that are saved.
    picked: HashMap<Key, Picked>,
    /// Those still queued (missing, or being updated).
    pending: HashSet<Key>,
    /// When the oldest price counted was got (ms).
    as_of: Option<i64>,
    lists: BracketLists,
}

async fn card_data<A: CardApi>(
    db: &Db,
    api: &A,
    cards: &[&DeckCard],
    pricing: Pricing<'_>,
) -> AppResult<CardsData> {
    let mut data: HashMap<String, ScryCard> = HashMap::new();
    let mut to_request: Vec<String> = Vec::new();
    // When each card's data was got, for `as_of`.
    let mut got_at: HashMap<String, i64> = HashMap::new();
    let refresh = pricing.refresh;
    // The linked card and, of a custom image, the printing its footer shows.
    let ids = cards
        .iter()
        .flat_map(|c| [scryfall_id_of(c), image_printing_of(c)])
        .flatten();
    for id in ids {
        if data.contains_key(id) || to_request.iter().any(|p| p == id) {
            continue;
        }
        match cache::read(db, id)? {
            Some((card, t)) => {
                // Asked for again only if saved before the app read rules text, or by hand.
                if refresh || card.keywords.is_none() {
                    to_request.push(id.to_string());
                }
                got_at.insert(id.to_string(), t);
                // Meanwhile (and if there is no network), whatever there is will do.
                data.insert(id.to_string(), card);
            }
            None => to_request.push(id.to_string()),
        }
    }

    for batch in to_request.chunks(PER_BATCH) {
        let ids: Vec<Identifier> = batch
            .iter()
            .map(|id| Identifier::Id { id: id.clone() })
            .collect();
        match api.collection(&ids).await {
            Ok(r) => {
                for fresh_card in r.data {
                    cache::save(db, &fresh_card)?;
                    got_at.insert(fresh_card.id.clone(), crate::store::now_ms());
                    data.insert(fresh_card.id.clone(), fresh_card);
                }
            }
            // Without a network it counts with the cache.
            Err(e) => {
                tracing::warn!(code = ?e.code, "statistics not refreshed");
                break;
            }
        }
    }

    // The prices of printings in another language, from their English version.
    let mut english_prices: HashMap<(String, String), Prices> = HashMap::new();
    let mut english_to_request: Vec<(String, String)> = Vec::new();
    for s in data.values() {
        if s.lang == "en" || !has_no_price(s) || s.set.is_empty() {
            continue;
        }
        let key = (s.set.clone(), s.collector_number.clone());
        if english_prices.contains_key(&key) || english_to_request.contains(&key) {
            continue;
        }
        match cache::read_printing(db, &key.0, &key.1, "en")? {
            Some((c, _)) if !refresh => {
                english_prices.insert(key, c.prices);
            }
            _ => english_to_request.push(key),
        }
    }
    for batch in english_to_request.chunks(PER_BATCH) {
        let ids: Vec<Identifier> = batch
            .iter()
            .map(|(set, number)| Identifier::SetNumber {
                set: set.clone(),
                collector_number: number.clone(),
            })
            .collect();
        match api.collection(&ids).await {
            Ok(r) => {
                for c in r.data {
                    cache::save(db, &c)?;
                    english_prices.insert((c.set.clone(), c.collector_number.clone()), c.prices);
                }
            }
            Err(e) => {
                tracing::warn!(code = ?e.code, "English prices not refreshed");
                break;
            }
        }
    }

    // The prices on another printing: every card in both currencies, or with the chosen
    // printing only those whose printing has none.
    let basis = pricing.basis;
    let mut wanted: Vec<Key> = Vec::new();
    for s in data.values() {
        let Some(o) = s.oracle_id.as_deref().filter(|o| is_oracle_id(o)) else {
            continue;
        };
        let english = english_prices.get(&(s.set.clone(), s.collector_number.clone()));
        for currency in Currency::ALL {
            let needed =
                basis != PriceBasis::Chosen || chosen_price(s, english, currency).is_none();
            let k = (basis.pick(), currency, o.to_string());
            if needed && !wanted.contains(&k) {
                wanted.push(k);
            }
        }
    }
    let mut saved = read_picked(db, &wanted)?;
    // Only what is missing (a new card, another printing), or everything by hand.
    let missing: Vec<Key> = wanted
        .iter()
        .filter(|k| refresh || !saved.contains_key(*k))
        .cloned()
        .collect();
    let mut pending = HashSet::new();
    match pricing.fetch {
        Fetch::Saved => {}
        Fetch::Now => {
            for pick in [Pick::Cheapest, Pick::Highest] {
                for currency in Currency::ALL {
                    let ids: Vec<&str> = wanted
                        .iter()
                        .filter(|k| k.0 == pick && k.1 == currency)
                        .map(|k| k.2.as_str())
                        .collect();
                    price_basis::fetch_now(db, api, &ids, pick, currency, refresh).await?;
                }
            }
            saved = read_picked(db, &wanted)?;
        }
        Fetch::Queue(queue, on_screen) => {
            let (first, later): (Vec<Key>, Vec<Key>) =
                missing.into_iter().partition(|k| k.1 == on_screen);
            let new = queue.enqueue(first.clone(), true);
            queue.enqueue(later, false);
            // A moment for the currency on screen (only if this asked for it, and not when
            // updating: the old prices count meanwhile, and a later count, after
            // `prices://updated`, does not wait again).
            if new > 0 && !refresh {
                queue.wait_for(&first, WAIT_FOR_PRICES).await;
            }
            saved = read_picked(db, &wanted)?;
            pending = wanted
                .iter()
                .filter(|k| queue.is_pending(k))
                .cloned()
                .collect();
        }
    }

    // How old the oldest price counted is: the cards' own data and, on another printing, the
    // saved prices.
    let as_of = got_at
        .values()
        .chain(saved.values().map(|(_, t)| t))
        .copied()
        .min();
    Ok(CardsData {
        cards: data,
        english: english_prices,
        basis,
        picked: saved.into_iter().map(|(k, (p, _))| (k, p)).collect(),
        pending,
        as_of,
        lists: bracket_lists::read(db)?,
    })
}

/// The printing a custom image shows (read in its footer when linking), if it is not the one
/// linked.
fn image_printing_of(c: &DeckCard) -> Option<&str> {
    match &c.source {
        CardSource::Custom {
            scryfall_id: Some(linked),
            ..
        } => c.meta.image_printing.as_deref().filter(|p| p != linked),
        _ => None,
    }
}

/// What the printing of a custom image costs, to show it apart.
fn image_price(c: &DeckCard, data: &CardsData) -> Option<ImagePrice> {
    let p = data.cards.get(image_printing_of(c)?)?;
    let parse = |currency| price_in(&p.prices, currency).and_then(|(v, _)| v.parse::<f64>().ok());
    let (eur, usd) = (parse(Currency::Eur), parse(Currency::Usd));
    (eur.is_some() || usd.is_some()).then(|| ImagePrice {
        set: p.set.clone(),
        eur,
        usd,
        collector: is_collector(p),
    })
}

/// What is saved of these cards, whatever its age.
fn read_picked(db: &Db, keys: &[Key]) -> AppResult<HashMap<Key, (Picked, i64)>> {
    let mut out = HashMap::new();
    for pick in [Pick::Cheapest, Pick::Highest] {
        for currency in Currency::ALL {
            let ids: Vec<&str> = keys
                .iter()
                .filter(|k| k.0 == pick && k.1 == currency)
                .map(|k| k.2.as_str())
                .collect();
            if ids.is_empty() {
                continue;
            }
            for (id, row) in price_basis::read(db, &ids, pick, currency)? {
                out.insert((pick, currency, id), row);
            }
        }
    }
    Ok(out)
}

/// Each copy with its data, for the core to count.
fn inputs(cards: &[&DeckCard], data: &CardsData, commanders: &HashSet<String>) -> Vec<StatInput> {
    cards
        .iter()
        .copied()
        .filter(|c| !matches!(c.source, CardSource::Blank))
        .map(|c| {
            let is_token = matches!(c.source, CardSource::Token { .. });
            let card_data = scryfall_id_of(c).and_then(|id| data.cards.get(id));
            // A custom one linked to a token is also a token.
            let is_token = is_token
                || card_data.is_some_and(|s| {
                    s.type_line
                        .as_deref()
                        .is_some_and(|t| t.starts_with("Token"))
                })
                // And one linked to (or brought from) another source, by its type.
                || (matches!(&c.source, CardSource::Custom { external: Some(_), .. })
                    && c.meta
                        .type_line
                        .as_deref()
                        .is_some_and(|t| t.starts_with("Token")));
            match card_data {
                Some(s) => StatInput {
                    image_price: image_price(c, data),
                    is_commander: commanders.contains(&c.id),
                    ..stat_input(
                        c,
                        s,
                        data.english
                            .get(&(s.set.clone(), s.collector_number.clone())),
                        data,
                        is_token,
                    )
                },
                // An unlinked custom one counts with what was written of it by hand; otherwise, as
                // "no data".
                None if c.own().is_some_and(|d| !is_blank(d)) => StatInput {
                    is_commander: commanders.contains(&c.id),
                    ..own_input(c)
                },
                None => StatInput {
                    unreleased: c.own().is_some(),
                    id: c.id.clone(),
                    name: c.meta.name.clone(),
                    is_token,
                    ..StatInput::default()
                },
            }
        })
        .collect()
}

/// What is counted of a card written by hand.
fn own_input(c: &DeckCard) -> StatInput {
    let Some(d) = c.own() else {
        return StatInput::default();
    };
    let front = d.faces.first();
    StatInput {
        id: c.id.clone(),
        name: d.name(),
        cmc: Some(d.cmc),
        mana_cost: front.map(|f| f.mana_cost.clone()).filter(|m| !m.is_empty()),
        colors: d.colors.clone(),
        color_identity: d.color_identity.clone(),
        type_line: d.type_line(),
        oracle_text: d.oracle(),
        keywords: d.keywords.clone(),
        produced_mana: produced_mana(d),
        power: front.and_then(|f| f.power.clone()),
        toughness: front.and_then(|f| f.toughness.clone()),
        rarity: Some(d.rarity.clone()),
        is_token: d.is_token(),
        unreleased: true,
        ..StatInput::default()
    }
}

/// Counts some copies with their data (only for their prices: without combos).
fn count(
    cards: &[&DeckCard],
    data: &CardsData,
    kind: Option<DeckKind>,
    set_aside: SetAside,
) -> DeckStats {
    let mut s = stats(&inputs(cards, data, &HashSet::new()), kind);
    s.set_aside = set_aside;
    s.prices.as_of = data.as_of;
    s
}

/// Counts some copies with their data and, in a Commander deck, with its combos: those saved, while
/// the ones that are missing are asked for.
fn with_combos(
    db: &Db,
    cards: &[&DeckCard],
    data: &CardsData,
    kind: Option<DeckKind>,
    set_aside: SetAside,
    ask: &Ask<'_>,
) -> AppResult<DeckStats> {
    let input = inputs(cards, data, &ask.commanders);
    let is_commander = kind.unwrap_or_else(|| deduce(&input)) == DeckKind::Commander;
    let known = if is_commander {
        combos::look(db, &input, ask)?
    } else {
        Known::default()
    };
    let mut s = stats_with_combos(&input, kind, &known.combos);
    s.set_aside = set_aside;
    s.prices.as_of = data.as_of;
    if let Some(b) = &mut s.bracket {
        b.combos_as_of = known.as_of;
        b.combos_pending = known.pending;
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{AppError, ErrorCode};
    use crate::scryfall::models::Collection;
    use crate::scryfall::resolve::tests::sample_card;
    use serde_json::json;
    use std::sync::Mutex;
    use tapete_core::model::{BackSpec, CardEdits, CardMeta};

    /// A fake Scryfall that only knows about `/cards/collection` and records
    /// what it is asked for.
    struct Api {
        cards: Vec<ScryCard>,
        requests: Mutex<Vec<Vec<Identifier>>>,
        offline: bool,
        /// All the printings, for the searches with `prefer:` (by oracle id).
        printings: Vec<ScryCard>,
        searches: Mutex<Vec<String>>,
    }

    fn api(cards: Vec<ScryCard>) -> Api {
        Api {
            cards,
            requests: Mutex::new(Vec::new()),
            offline: false,
            printings: Vec::new(),
            searches: Mutex::new(Vec::new()),
        }
    }

    /// What Scryfall does with `(oracleid:a or …) prefer:eur-low`: one card per oracle id, on
    /// the printing with the lowest (or highest) price in that currency; those without a price,
    /// never chosen over one with it.
    fn prefer(printings: &[ScryCard], q: &str) -> Vec<ScryCard> {
        let usd = q.contains("prefer:usd");
        let high = q.contains("-high");
        let price = |c: &ScryCard| {
            let (e, u) = price_pair(&c.prices);
            if usd { u } else { e }.and_then(|p| p.parse::<f64>().ok())
        };
        q.split("oracleid:")
            .skip(1)
            .filter_map(|rest| {
                let id = &rest[..36];
                let mut of: Vec<&ScryCard> = printings
                    .iter()
                    .filter(|c| c.oracle_id.as_deref() == Some(id))
                    .collect();
                of.sort_by(|a, b| {
                    let (a, b) = (price(a), price(b));
                    match (a, b) {
                        (Some(a), Some(b)) if high => b.total_cmp(&a),
                        (Some(a), Some(b)) => a.total_cmp(&b),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => std::cmp::Ordering::Equal,
                    }
                });
                of.first().map(|c| (*c).clone())
            })
            .collect()
    }

    impl Api {
        fn requests(&self) -> Vec<Vec<Identifier>> {
            self.requests.lock().unwrap().clone()
        }
    }

    impl CardApi for Api {
        async fn collection(&self, ids: &[Identifier]) -> AppResult<Collection> {
            self.requests.lock().unwrap().push(ids.to_vec());
            if self.offline {
                return Err(AppError::new(ErrorCode::Network));
            }
            let data = ids
                .iter()
                .filter_map(|i| {
                    self.cards.iter().find(|c| match i {
                        Identifier::Id { id } => &c.id == id,
                        Identifier::SetNumber {
                            set,
                            collector_number,
                        } => {
                            &c.set == set
                                && &c.collector_number == collector_number
                                && c.lang == "en"
                        }
                        _ => false,
                    })
                })
                .cloned()
                .collect();
            Ok(Collection {
                data,
                not_found: Vec::new(),
            })
        }
        async fn card(&self, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn card_lang(&self, _: &str, _: &str, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn search(&self, q: &str, _: bool, _: usize) -> AppResult<Vec<ScryCard>> {
            self.searches.lock().unwrap().push(q.to_string());
            if self.offline {
                return Err(AppError::new(ErrorCode::Network));
            }
            Ok(prefer(&self.printings, q))
        }
        async fn download(&self, _: &str) -> AppResult<Vec<u8>> {
            Err(AppError::new(ErrorCode::Network))
        }
    }

    /// A printing of the card `oracle` with these prices (normal and foil, in euros and dollars).
    fn printing(
        id: &str,
        oracle: &str,
        eur: [Option<&str>; 2],
        usd: [Option<&str>; 2],
    ) -> ScryCard {
        sample_card(json!({
            "id": id, "oracle_id": oracle, "name": "Talon, Gates of Madara", "lang": "en",
            "set": id, "collector_number": "1", "layout": "normal", "type_line": "Land",
            "cmc": 0.0, "keywords": [],
            "prices": {"eur": eur[0], "eur_foil": eur[1], "usd": usd[0], "usd_foil": usd[1]}
        }))
    }

    /// Prices on another printing asked for right now, without a queue.
    fn now(basis: PriceBasis) -> Pricing<'static> {
        Pricing {
            basis,
            fetch: Fetch::Now,
            refresh: false,
        }
    }

    /// Nothing about other printings: the deck's printing's price.
    fn no_data() -> CardsData {
        CardsData {
            cards: HashMap::new(),
            english: HashMap::new(),
            basis: PriceBasis::Chosen,
            picked: HashMap::new(),
            pending: HashSet::new(),
            as_of: None,
            lists: BracketLists::default(),
        }
    }

    /// A Scryfall card with what the statistics look at.
    fn test_card(id: &str, kind: &str, eur: Option<&str>) -> ScryCard {
        sample_card(json!({
            "id": id, "name": format!("Carta {id}"), "lang": "en", "set": "m11",
            "collector_number": id, "layout": "normal", "type_line": kind, "cmc": 2.0,
            "mana_cost": "{1}{G}", "colors": ["G"], "keywords": [],
            "prices": {"eur": eur, "usd": null, "eur_foil": null, "usd_foil": null}
        }))
    }

    fn card_copy(id: &str, source: CardSource) -> DeckCard {
        DeckCard {
            id: id.into(),
            source,
            front: None,
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta {
                name: format!("Propia {id}"),
                ..CardMeta::default()
            },
            design: None,
            mark: None,
            own_data: None,
        }
    }

    fn for_scryfall(copy_id: &str, id: &str) -> DeckCard {
        card_copy(
            copy_id,
            CardSource::Scryfall {
                scryfall_id: id.into(),
            },
        )
    }

    fn age_cache(db: &Db, id: &str) {
        db.conn()
            .unwrap()
            .execute(
                "UPDATE scryfall_cards SET fetched_at = 0 WHERE id = ?1",
                [id],
            )
            .unwrap();
    }

    #[test]
    fn what_is_written_by_hand_counts() {
        use tapete_core::design::own_card::{build, only_name, parse};
        let unlinked = || CardSource::Custom {
            scryfall_id: None,
            external: None,
        };
        let written = |id: &str, text: &str| DeckCard {
            own_data: Some(build(&parse(text), 0)),
            ..card_copy(id, unlinked())
        };
        let mut only = card_copy("c", unlinked());
        only.own_data = Some(build(&only_name("Bala"), 0));
        let cards = [
            written(
                "a",
                "Hanno 1GWU\nLegendary Creature — Merfolk\nVigilance\n3/4",
            ),
            written("b", "Reef\nLand — Island\n{T}: Add {G}."),
            only,
            card_copy("d", unlinked()),
        ];
        let refs: Vec<&DeckCard> = cards.iter().collect();
        let s = count(&refs, &no_data(), None, SetAside::default());
        assert_eq!((s.deck_size, s.lands, s.unknown), (4, 1, 2));
        assert_eq!(s.color_identity, ["W", "U", "G"]);
        assert_eq!(s.average_cmc, 4.0);
        assert_eq!(s.creatures.count, 1);
        assert_eq!(s.unreleased, ["Hanno", "Reef", "Propia c"]);
        // Nothing is known of where they will be legal: they do not make the deck illegal.
        assert!(s.legality.iter().all(|l| l.offenders.is_empty()));
    }

    // ── Individual pieces ──

    #[test]
    fn which_scryfall_card_counts() {
        let id = |s| scryfall_id_of(&card_copy("c", s)).map(str::to_string);
        assert_eq!(
            id(CardSource::Scryfall {
                scryfall_id: "a".into()
            }),
            Some("a".into())
        );
        assert_eq!(
            id(CardSource::Token {
                scryfall_id: "t".into()
            }),
            Some("t".into())
        );
        assert_eq!(
            id(CardSource::Custom {
                scryfall_id: Some("v".into()),
                external: None,
            }),
            Some("v".into())
        );
        assert_eq!(
            id(CardSource::Custom {
                scryfall_id: None,
                external: None
            }),
            None
        );
        assert_eq!(id(CardSource::Blank), None);
    }

    #[test]
    fn foil_price_used_without_normal() {
        let p = Prices {
            eur: None,
            eur_foil: Some("9.00".into()),
            usd: Some("1.00".into()),
            usd_foil: Some("5.00".into()),
        };
        assert_eq!(price_pair(&p), (Some("9.00".into()), Some("1.00".into())));
        assert_eq!(price_pair(&Prices::default()), (None, None));
    }

    #[test]
    fn stat_input_fills_gaps_from_first_face() {
        let s = sample_card(json!({
            "id": "dfc", "name": "Delver // Aberration", "lang": "es", "set": "",
            "collector_number": "51", "layout": "transform", "keywords": ["Flying"],
            "card_faces": [
                {"name": "Delver", "colors": ["U"], "power": "1", "toughness": "1", "oracle_text": "A"},
                {"name": "Aberration", "colors": ["U"], "power": "3", "toughness": "2", "oracle_text": "B"}
            ]
        }));
        let english = Prices {
            eur: Some("0.50".into()),
            ..Prices::default()
        };
        let e = stat_input(
            &card_copy("c1", CardSource::Blank),
            &s,
            Some(&english),
            &no_data(),
            true,
        );
        assert_eq!(e.id, "c1");
        assert_eq!(e.colors, ["U"]);
        assert_eq!(
            (e.power.as_deref(), e.toughness.as_deref()),
            (Some("1"), Some("1"))
        );
        assert_eq!(e.oracle_text, "A\nB");
        assert_eq!(e.keywords, ["Flying"]);
        // Without its own price, that of the English printing.
        assert_eq!(e.price_eur.as_deref(), Some("0.50"));
        // An empty set is not a set.
        assert_eq!(e.set, None);
        assert!(e.is_token);
    }

    #[test]
    fn own_price_wins_over_english() {
        let s = test_card("a", "Instant", Some("3.00"));
        let english = Prices {
            eur: Some("0.10".into()),
            usd: Some("0.20".into()),
            ..Prices::default()
        };
        let e = stat_input(
            &card_copy("c", CardSource::Blank),
            &s,
            Some(&english),
            &no_data(),
            false,
        );
        assert_eq!(e.price_eur.as_deref(), Some("3.00"));
        // Nor for the other currency: it all comes from the same printing.
        assert_eq!(e.price_usd, None);
    }

    // ── The whole calculation ──

    #[tokio::test]
    async fn requests_only_stale_cards_at_once() {
        let db = Db::in_memory().unwrap();
        // «b» is in the cache and fresh; «a» is not.
        cache::save(&db, &test_card("b", "Instant", Some("1.00"))).unwrap();
        let a = api(vec![
            test_card("a", "Creature — Elf", Some("2.00")),
            test_card("b", "Instant", Some("1.00")),
        ]);
        let cards = vec![
            for_scryfall("1", "a"),
            for_scryfall("2", "a"),
            for_scryfall("3", "b"),
        ];
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert_eq!(
            a.requests(),
            vec![vec![Identifier::Id { id: "a".into() }]],
            "one request and without repeating the copy"
        );
        assert_eq!(st.cards, 3);
        assert_eq!(st.unknown, 0);
        assert!((st.prices.total_eur - 5.0).abs() < 1e-9);
        // What was requested stays in the cache: the second time nothing is requested.
        let st2 = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert_eq!(a.requests().len(), 1);
        assert_eq!(st2.cards, 3);
    }

    #[tokio::test]
    async fn old_prices_are_kept_until_updated_by_hand() {
        let db = Db::in_memory().unwrap();
        cache::save(&db, &test_card("viejo", "Instant", Some("1.00"))).unwrap();
        age_cache(&db, "viejo");
        // Saved before the app read keywords: that one is asked for (data, not price).
        let mut old_card = test_card("antigua", "Instant", Some("1.00"));
        old_card.keywords = None;
        cache::save(&db, &old_card).unwrap();
        let a = api(vec![
            test_card("viejo", "Instant", Some("4.00")),
            test_card("antigua", "Instant", Some("1.00")),
        ]);
        let cards = vec![for_scryfall("1", "viejo"), for_scryfall("2", "antigua")];
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert_eq!(
            a.requests().concat(),
            vec![Identifier::Id {
                id: "antigua".into()
            }],
            "an old price is not asked for again by itself"
        );
        assert!((st.prices.total_eur - 2.0).abs() < 1e-9);
        // How old the oldest price counted is (the aged one: 0).
        assert_eq!(st.prices.as_of, Some(0));

        // «Update prices»: everything again, and the new price counts.
        let pricing = Pricing {
            refresh: true,
            ..now(PriceBasis::Chosen)
        };
        let st = compute(&db, &a, &cards, None, pricing, &Ask::default())
            .await
            .unwrap();
        assert_eq!(a.requests().len(), 2);
        assert_eq!(a.requests()[1].len(), 2);
        assert!((st.prices.total_eur - 5.0).abs() < 1e-9);
        assert!(st.prices.as_of.is_some_and(|t| t > 0));
    }

    #[tokio::test]
    async fn printing_prices_are_not_asked_for_twice() {
        let db = Db::in_memory().unwrap();
        let a = talon_api();
        let cards = vec![for_scryfall("1", "m3c")];
        compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Cheapest),
            &Ask::default(),
        )
        .await
        .unwrap();
        let searches = a.searches.lock().unwrap().len();
        // However old they are.
        db.conn()
            .unwrap()
            .execute("UPDATE scryfall_price_basis SET fetched_at = 0", [])
            .unwrap();
        compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Cheapest),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert_eq!(a.searches.lock().unwrap().len(), searches);
        // Only by hand.
        let pricing = Pricing {
            refresh: true,
            ..now(PriceBasis::Cheapest)
        };
        compute(&db, &a, &cards, None, pricing, &Ask::default())
            .await
            .unwrap();
        assert_eq!(a.searches.lock().unwrap().len(), searches * 2);
    }

    #[tokio::test]
    async fn offline_counts_from_cache() {
        let db = Db::in_memory().unwrap();
        cache::save(&db, &test_card("b", "Instant", Some("1.00"))).unwrap();
        age_cache(&db, "b");
        let mut a = api(Vec::new());
        a.offline = true;
        let cards = vec![for_scryfall("1", "b"), for_scryfall("2", "nueva")];
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        // The old stuff will do; what was never requested stays as "no data".
        assert_eq!(st.cards, 1);
        assert_eq!(st.unknown, 1);
        assert!((st.prices.total_eur - 1.0).abs() < 1e-9);
        // After the first failure it stops requesting.
        assert_eq!(a.requests().len(), 1);
    }

    #[tokio::test]
    async fn over_75_cards_go_in_batches() {
        let db = Db::in_memory().unwrap();
        let ids: Vec<String> = (0..80).map(|i| format!("c{i}")).collect();
        let a = api(ids.iter().map(|i| test_card(i, "Instant", None)).collect());
        let cards: Vec<DeckCard> = ids.iter().map(|i| for_scryfall(i, i)).collect();
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        let sizes: Vec<usize> = a.requests().iter().map(Vec::len).collect();
        assert_eq!(sizes, [75, 5]);
        assert_eq!(st.cards, 80);
    }

    #[tokio::test]
    async fn a_priceless_printing_uses_the_english_price() {
        let db = Db::in_memory().unwrap();
        let mut spanish = test_card("x-es", "Instant", None);
        spanish.lang = "es".into();
        spanish.collector_number = "28".into();
        let mut english = test_card("x-en", "Instant", Some("2.50"));
        english.collector_number = "28".into();
        let a = api(vec![spanish, english]);
        let cards = vec![for_scryfall("1", "x-es"), for_scryfall("2", "x-es")];
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert!((st.prices.total_eur - 5.0).abs() < 1e-9);
        assert_eq!(st.prices.without_eur, 0);
        assert_eq!(
            a.requests()[1],
            vec![Identifier::SetNumber {
                set: "m11".into(),
                collector_number: "28".into()
            }],
            "the English one, once even with two copies"
        );
        // The English one stays in the cache: next time it is not requested.
        compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert_eq!(a.requests().len(), 2);
    }

    #[tokio::test]
    async fn tokens_custom_cards_and_gaps() {
        let db = Db::in_memory().unwrap();
        let a = api(vec![
            test_card("goblin", "Token Creature — Goblin", None),
            test_card("elfo", "Creature — Elf", None),
        ]);
        let cards = vec![
            card_copy(
                "1",
                CardSource::Token {
                    scryfall_id: "goblin".into(),
                },
            ),
            // A custom one linked to a token is also a token.
            card_copy(
                "2",
                CardSource::Custom {
                    scryfall_id: Some("goblin".into()),
                    external: None,
                },
            ),
            card_copy(
                "3",
                CardSource::Custom {
                    scryfall_id: Some("elfo".into()),
                    external: None,
                },
            ),
            card_copy(
                "4",
                CardSource::Custom {
                    scryfall_id: None,
                    external: None,
                },
            ),
            card_copy("5", CardSource::Blank),
            // A Cockatrice token (Kelp): a token by its type.
            {
                let mut k = card_copy(
                    "6",
                    CardSource::Custom {
                        scryfall_id: None,
                        external: Some(tapete_core::model::ExternalRef {
                            source: tapete_core::model::CardSourceKind::Cockatrice,
                            id: "kelp".into(),
                        }),
                    },
                );
                k.meta.type_line = Some("Token Creature — Plant Wall".into());
                k
            },
        ];
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert_eq!(st.tokens, 3);
        assert_eq!(st.cards, 1);
        // The unlinked custom one counts as "no data", with its name; the
        // blank slot does not count at all.
        assert_eq!(st.unknown, 1);
        assert_eq!(st.unknown_cards[0].name, "Propia 4");
        assert_eq!(st.deck_size, 2);
    }

    #[tokio::test]
    async fn marked_cards_do_not_count_for_deck() {
        use tapete_core::model::CardMarker;
        let db = Db::in_memory().unwrap();
        let a = api(Vec::new());
        let own = || CardSource::Custom {
            scryfall_id: None,
            external: None,
        };
        let mut cards: Vec<DeckCard> = (0..100).map(|i| card_copy(&i.to_string(), own())).collect();
        // A design variant of the first one, an optional one and a sideboard
        // one: the Commander deck is still 100.
        let mut variant = card_copy("0", own());
        variant.mark = Some(CardMarker::Variant);
        let mut optional = card_copy("opc", own());
        optional.mark = Some(CardMarker::Optional);
        let mut sideboard = card_copy("sb", own());
        sideboard.mark = Some(CardMarker::Sideboard);
        cards.extend([variant, optional, sideboard]);
        let st = compute(
            &db,
            &a,
            &cards,
            Some(DeckKind::Commander),
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert_eq!(st.deck_size, 100);
        assert!(
            !st.problems.iter().any(|p| p.code == "size"),
            "{:?}",
            st.problems
        );
        assert_eq!(
            (
                st.set_aside.variants,
                st.set_aside.optional_ones,
                st.set_aside.sideboard
            ),
            (1, 1, 1)
        );
    }

    #[tokio::test]
    async fn an_empty_deck_requests_nothing() {
        let db = Db::in_memory().unwrap();
        let a = api(Vec::new());
        let st = compute(&db, &a, &[], None, now(PriceBasis::Chosen), &Ask::default())
            .await
            .unwrap();
        assert!(a.requests().is_empty());
        assert_eq!((st.cards, st.deck_size, st.unknown), (0, 0, 0));
    }

    // ── A game list ──

    fn game_list(commanders: &[&str], cards: &[&str]) -> GameList {
        let owned = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
        GameList {
            id: "l".into(),
            name: "Lista".into(),
            commanders: owned(commanders),
            cards: owned(cards),
        }
    }

    #[tokio::test]
    async fn a_list_counts_exactly_its_cards_marked_or_not() {
        let db = Db::in_memory().unwrap();
        let a = api(vec![
            test_card("cmd", "Legendary Creature — Elf", Some("10.00")),
            test_card("a", "Instant", Some("1.00")),
            test_card("b", "Instant", Some("2.00")),
            test_card("out", "Instant", Some("100.00")),
        ]);
        let marked = |id: &str, scry: &str, mark: CardMarker| {
            let mut c = for_scryfall(id, scry);
            c.mark = Some(mark);
            c
        };
        let cards = vec![
            for_scryfall("1", "cmd"),
            marked("2", "a", CardMarker::Optional),
            marked("3", "b", CardMarker::Sideboard),
            marked("4", "b", CardMarker::Variant),
            for_scryfall("5", "out"),
            marked("6", "a", CardMarker::Copies),
        ];
        let l = game_list(&["1"], &["2", "3", "4", "6", "gone"]);
        let st = compute_list(
            &db,
            &a,
            &cards,
            None,
            &l,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        // The commander and the three marked ones; not the "copy" one, nor what is not listed.
        assert_eq!((st.cards, st.deck_size), (4, 4));
        assert!((st.prices.total_eur - 15.0).abs() < 1e-9);
        assert_eq!(st.set_aside, SetAside::default());
        // It has a commander: a Commander list, although it is far from 100.
        assert_eq!(st.kind, DeckKind::Commander);
        assert_eq!(st.detected_kind, DeckKind::Commander);
        assert!(st.bracket.is_some());
        // Only the list's cards are asked for.
        assert!(!a
            .requests()
            .concat()
            .contains(&Identifier::Id { id: "out".into() }));
        // A format chosen by hand rules.
        let st = compute_list(
            &db,
            &a,
            &cards,
            Some(DeckKind::Limited),
            &l,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert_eq!(
            (st.kind, st.detected_kind),
            (DeckKind::Limited, DeckKind::Commander)
        );
        // Without a commander it is deduced from the list.
        let l = game_list(&[], &["2", "3"]);
        let st = compute_list(
            &db,
            &a,
            &cards,
            None,
            &l,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert_eq!(st.kind, DeckKind::Limited);
        assert_eq!(st.cards, 2);
    }

    #[tokio::test]
    async fn several_list_prices_ask_scryfall_once() {
        let db = Db::in_memory().unwrap();
        let a = api(vec![
            test_card("a", "Instant", Some("1.00")),
            test_card("b", "Instant", Some("2.00")),
            test_card("c", "Instant", None),
        ]);
        let cards = vec![
            for_scryfall("1", "a"),
            for_scryfall("2", "b"),
            for_scryfall("3", "c"),
            card_copy(
                "4",
                CardSource::Custom {
                    scryfall_id: None,
                    external: None,
                },
            ),
        ];
        let lists = [
            game_list(&[], &["1", "3", "4"]),
            game_list(&["2"], &["1"]),
            game_list(&[], &[]),
        ];
        let p = list_prices(&db, &a, &cards, None, &lists, now(PriceBasis::Chosen))
            .await
            .unwrap();
        assert_eq!(a.requests().len(), 1);
        assert_eq!(a.requests()[0].len(), 3);
        assert_eq!(p.len(), 3);
        assert!((p[0].prices.total_eur - 1.0).abs() < 1e-9);
        assert_eq!((p[0].cards, p[0].prices.without_eur), (2, 1));
        assert_eq!(p[0].unknown_cards[0].name, "Propia 4");
        assert!((p[1].prices.total_eur - 3.0).abs() < 1e-9);
        // Only the one with a commander is a Commander list: its cards say their bracket.
        assert!(p[1].prices.cards.iter().all(|c| c.bracket.is_some()));
        assert!(p[0].prices.cards.iter().all(|c| c.bracket.is_none()));
        assert_eq!(
            p[1].prices
                .cards
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            ["Carta b", "Carta a"],
            "from most to least expensive"
        );
        assert_eq!((p[2].cards, p[2].prices.total_eur), (0, 0.0));
    }

    // ── On which printing ──

    const TALON: &str = "0a1b2c3d-0000-4000-8000-000000000001";

    /// Talon as the report found it: the deck has the foil-only `m3c` (87 €), the cheapest is
    /// 16 € in euros and another one is the cheapest in dollars.
    fn talon_api() -> Api {
        let m3c = printing("m3c", TALON, [None, Some("87.23")], [Some("41.29"), None]);
        let mut a = api(vec![m3c.clone()]);
        a.printings = vec![
            m3c,
            printing(
                "sds",
                TALON,
                [Some("16.34"), Some("37.50")],
                [Some("17.65"), None],
            ),
            printing(
                "cheapusd",
                TALON,
                [Some("25.09"), None],
                [Some("12.00"), None],
            ),
            printing("digital", TALON, [None, None], [None, None]),
        ];
        a
    }

    #[tokio::test]
    async fn priced_on_the_cheapest_printing_by_default() {
        let db = Db::in_memory().unwrap();
        let a = talon_api();
        let cards = vec![for_scryfall("1", "m3c")];
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Cheapest),
            &Ask::default(),
        )
        .await
        .unwrap();
        // Each currency on its own cheapest printing.
        assert!((st.prices.total_eur - 16.34).abs() < 1e-9);
        assert!((st.prices.total_usd - 12.00).abs() < 1e-9);
        // One search per currency, for all the cards at once.
        let searches = a.searches.lock().unwrap().clone();
        assert_eq!(searches.len(), 2);
        assert!(searches[0].contains(&format!("oracleid:{TALON}")));
        assert!(searches[0].contains("prefer:eur-low"));
        assert!(searches[1].contains("prefer:usd-low"));
        // Saved for a day: the second time nothing is searched, and the library (offline) has it.
        compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Cheapest),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert_eq!(a.searches.lock().unwrap().len(), 2);
        let st = compute_offline(
            &db,
            &cards,
            None,
            None,
            PriceBasis::Cheapest,
            &Ask::default(),
        )
        .await
        .unwrap();
        assert!((st.prices.total_eur - 16.34).abs() < 1e-9);
    }

    #[tokio::test]
    async fn the_chosen_and_the_most_expensive_printing() {
        let db = Db::in_memory().unwrap();
        let a = talon_api();
        let cards = vec![for_scryfall("1", "m3c")];
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert!(
            (st.prices.total_eur - 87.23).abs() < 1e-9,
            "the foil one, without another"
        );
        assert!(
            a.searches.lock().unwrap().is_empty(),
            "the chosen one searches nothing"
        );
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Highest),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert!((st.prices.total_eur - 87.23).abs() < 1e-9);
        assert!((st.prices.total_usd - 41.29).abs() < 1e-9);
    }

    #[tokio::test]
    async fn without_a_price_on_any_printing_or_a_network_the_chosen_one() {
        let db = Db::in_memory().unwrap();
        let mut a = talon_api();
        // No printing has a price in dollars.
        for p in &mut a.printings {
            p.prices.usd = None;
            p.prices.usd_foil = None;
        }
        a.cards[0].prices.usd = Some("41.29".into());
        let cards = vec![for_scryfall("1", "m3c")];
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Cheapest),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert!((st.prices.total_eur - 16.34).abs() < 1e-9);
        assert!((st.prices.total_usd - 41.29).abs() < 1e-9);

        // Without a network and nothing saved: the chosen printing.
        let db = Db::in_memory().unwrap();
        let mut a = talon_api();
        cache::save(&db, &a.cards[0]).unwrap();
        a.offline = true;
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Cheapest),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert!((st.prices.total_eur - 87.23).abs() < 1e-9);
    }

    #[tokio::test]
    async fn each_price_says_where_it_is_from() {
        let db = Db::in_memory().unwrap();
        let a = talon_api();
        let cards = vec![for_scryfall("1", "m3c")];
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Cheapest),
            &Ask::default(),
        )
        .await
        .unwrap();
        let c = &st.prices.cards[0];
        let from = c.eur_from.as_ref().unwrap();
        assert_eq!((from.set.as_str(), from.why), ("sds", PriceWhy::Cheapest));
        assert!(!from.foil);
        // On the chosen printing: the foil one, said so.
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        let from = st.prices.cards[0].eur_from.clone().unwrap();
        assert_eq!(
            (from.set.as_str(), from.why, from.foil),
            ("m3c", PriceWhy::Chosen, true)
        );
    }

    #[tokio::test]
    async fn a_chosen_printing_without_a_price_takes_the_cheapest() {
        let db = Db::in_memory().unwrap();
        let mut a = talon_api();
        // The deck's printing has no price at all (Scryfall gives none to some printings).
        a.cards[0].prices = Prices::default();
        let cards = vec![for_scryfall("1", "m3c")];
        let st = compute(
            &db,
            &a,
            &cards,
            None,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert_eq!(st.prices.without_eur, 0, "it does not count as 0");
        assert!((st.prices.total_eur - 16.34).abs() < 1e-9);
        let from = st.prices.cards[0].eur_from.clone().unwrap();
        assert_eq!(
            (from.set.as_str(), from.why),
            ("sds", PriceWhy::ChosenHasNone)
        );
    }

    #[tokio::test]
    async fn from_the_queue_it_counts_with_what_there_is_and_says_what_is_coming() {
        let db = Db::in_memory().unwrap();
        let a = talon_api();
        let queue = PriceQueue::default();
        cache::save(&db, &a.cards[0]).unwrap();
        let cards = vec![for_scryfall("1", "m3c")];
        let pricing = Pricing {
            basis: PriceBasis::Cheapest,
            fetch: Fetch::Queue(&queue, Currency::Eur),
            refresh: false,
        };
        // Nobody empties the queue here: it waits its moment and counts with the chosen one.
        let st = compute(&db, &a, &cards, None, pricing, &Ask::default())
            .await
            .unwrap();
        assert!((st.prices.total_eur - 87.23).abs() < 1e-9);
        assert_eq!(st.prices.pending, 1);
        assert_eq!(queue.pending(), 2, "both currencies are queued");
        assert!(
            a.searches.lock().unwrap().is_empty(),
            "the screen asks Scryfall nothing"
        );
    }

    #[tokio::test]
    async fn the_image_printing_price_is_shown_but_not_added() {
        let db = Db::in_memory().unwrap();
        let mut a = talon_api();
        // Linked on the cheapest; its image shows the foil-only `m3c`.
        a.cards.push(a.printings[1].clone());
        let mut copy = card_copy(
            "1",
            CardSource::Custom {
                scryfall_id: Some("sds".into()),
                external: None,
            },
        );
        copy.meta.image_printing = Some("m3c".into());
        let st = compute(
            &db,
            &a,
            &[copy],
            None,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        assert!(
            (st.prices.total_eur - 16.34).abs() < 1e-9,
            "what it costs to play it"
        );
        let image = st.prices.cards[0].image_price.clone().unwrap();
        assert_eq!(image.set, "m3c");
        assert_eq!(image.eur, Some(87.23));
    }

    /// The saved data of a card may be from before a change of the rules: the lists say it.
    #[tokio::test]
    async fn the_bracket_comes_from_the_lists_not_from_old_card_data() {
        let db = Db::in_memory().unwrap();
        let named = |id: &str, name: &str, state: &str| {
            let mut c = test_card(id, "Land", Some("1.00"));
            c.name = name.into();
            c.legalities.insert("commander".into(), state.into());
            c
        };
        let a = api(vec![
            named("caverns", "Gemstone Caverns", "legal"),
            named("gris", "Griselbrand", "banned"),
            named("cataclysm", "Cataclysm", "legal"),
        ]);
        let cards = ["caverns", "gris", "cataclysm"].map(|id| for_scryfall(id, id));
        let kind = Some(DeckKind::Commander);
        let st = compute(
            &db,
            &a,
            &cards,
            kind,
            now(PriceBasis::Chosen),
            &Ask::default(),
        )
        .await
        .unwrap();
        let level = |name: &str| {
            let c = st.prices.cards.iter().find(|c| c.name == name).unwrap();
            c.bracket.unwrap().level
        };
        assert_eq!(level("Gemstone Caverns"), Some(4));
        assert_eq!(level("Griselbrand"), Some(3), "no longer banned");
        assert_eq!(level("Cataclysm"), Some(5));
        assert_eq!(st.bracket.unwrap().level, 5);
    }

    /// The bracket is the same in the statistics, in the library and in the report, and the combos
    /// are only asked for in a Commander deck.
    #[tokio::test]
    async fn the_combos_count_the_same_everywhere() {
        use crate::combos::queue::ComboQueue;
        use crate::store::combos::{save, set_dismissed, Saved};
        use tapete_core::stats::combos::{ComboResult, DeckCombo};

        let db = Db::in_memory().unwrap();
        let id = |i: usize| format!("{i:08}-0000-4000-8000-000000000000");
        let mut cards = Vec::new();
        for i in 0..100 {
            let mut s = test_card(&format!("s{i}"), "Creature — Bear", None);
            s.name = format!("Card {i}");
            s.legalities.insert("commander".into(), "legal".into());
            s.oracle_id = Some(id(i));
            cache::save(&db, &s).unwrap();
            cards.push(for_scryfall(&format!("c{i}"), &format!("s{i}")));
        }
        let mut deck = crate::store::decks::create(&db, "Bears", None).unwrap();
        deck.cards = cards.clone();
        // The written list says who leads it.
        deck.cards[0].meta.name = "Card 0".into();
        deck.decklist_text = "Commander\n1 Card 0\n\nDeck\n1 Card 1\n".into();
        crate::store::decks::save(&db, &deck).unwrap();

        let queue = ComboQueue::default();
        let ask = || Ask {
            queue: Some(&queue),
            ..asking(&db, Some(&deck.id), None).unwrap()
        };
        assert_eq!(ask().commanders, HashSet::from(["c0".to_string()]));
        let level = |kind| {
            let ask = ask();
            let (db, cards) = (&db, &deck.cards);
            async move {
                compute_offline(db, cards, kind, None, PriceBasis::Cheapest, &ask)
                    .await
                    .unwrap()
                    .bracket
            }
        };
        // A deck of sixty asks nothing.
        assert!(level(Some(DeckKind::Constructed)).await.is_none());
        assert!(queue.is_empty());
        let b = level(None).await.unwrap();
        assert_eq!((b.level, b.combos_pending, queue.len()), (2, true, 1));

        let counted: Vec<&DeckCard> = deck.cards.iter().collect();
        let data = card_data(
            &db,
            &Offline,
            &counted,
            Pricing::saved(PriceBasis::Cheapest),
        )
        .await
        .unwrap();
        let input = inputs(&counted, &data, &ask().commanders);
        let question = combos::Question::of(&input).unwrap();
        assert_eq!(
            (question.cards.len(), question.commanders),
            (100, vec![id(0)])
        );
        let saved = Saved {
            combos: vec![DeckCombo {
                id: "1-2".into(),
                cards: vec![id(1), id(2)],
                pieces: 2,
                results: vec![ComboResult {
                    name: "Win the game".into(),
                    status: "S".into(),
                }],
                ..DeckCombo::default()
            }],
            as_of: Some("2026-12-16T20:11:21Z".into()),
            fetched_at: crate::store::now_ms(),
        };
        let fingerprint = combos::Question::of(&input).unwrap().fingerprint();
        save(&db, &fingerprint, &saved).unwrap();

        let library = || async {
            crate::library::details_of(&db, &deck, PriceBasis::Cheapest, None, None)
                .await
                .unwrap()
                .bracket
        };
        let report = || {
            let known = combos::look(&db, &input, &asking(&db, Some(&deck.id), None).unwrap());
            report(&input, &known.unwrap().combos).unwrap().level
        };
        let b = level(None).await.unwrap();
        assert_eq!(b.combos_as_of.as_deref(), Some("2026-12-16T20:11:21Z"));
        assert_eq!((b.level, library().await, report()), (4, Some(4), 4));
        set_dismissed(&db, &deck.id, "1-2", true).unwrap();
        let b = level(None).await.unwrap();
        assert_eq!((b.level, library().await, report()), (2, Some(2), 2));
        // A copy of the deck keeps what was not meant.
        let copy = crate::store::decks::duplicate(&db, &deck.id, "Copy").unwrap();
        assert_eq!(
            crate::store::combos::dismissed(&db, &copy.id)
                .unwrap()
                .len(),
            1
        );
    }
}
