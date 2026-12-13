//! Deck statistics: Rust reads the Scryfall data from the cache (and
//! requests in one go, through `/cards/collection`, what is missing, what has
//! prices older than 24 h and what was saved before the app read rules
//! text) and the core counts.
//!
//! Scryfall gives no price to printings not in English: for those
//! the price of the same printing in English is used (same set and number).
//!
//! The counts are of the whole deck (what `counted` leaves in) or of one of its game
//! lists: then exactly the list's copies count, marked or not, because the list is
//! what is played.

use std::collections::{HashMap, HashSet};

use proxy_core::model::{CardMarker, CardSource, DeckCard, SetAside};
use proxy_core::stats::{stats, CardCount, DeckKind, DeckStats, Prices as DeckPrices, StatInput};
use serde::Serialize;
use table_engine::list::GameList;
use tauri::State;
use ts_rs::TS;

use crate::error::AppResult;
use crate::scryfall::cache;
use crate::scryfall::client::CardApi;
use crate::scryfall::models::{Identifier, Prices, ScryCard};
use crate::state::AppState;
use crate::store::db::Db;

/// Prices are refreshed if older than a day.
const PRICES_TTL_MS: i64 = 24 * 60 * 60 * 1000;
/// What `/cards/collection` accepts per request.
const PER_BATCH: usize = 75;

/// The Scryfall card that counts for the statistics: the Scryfall one, the token's
/// or the one linked to a custom image.
fn scryfall_id_of(c: &DeckCard) -> Option<&str> {
    match &c.source {
        CardSource::Scryfall { scryfall_id } | CardSource::Token { scryfall_id } => {
            Some(scryfall_id)
        }
        CardSource::Custom { scryfall_id, .. } => scryfall_id.as_deref(),
        CardSource::Blank => None,
    }
}

/// Without a normal price, the foil one (some printings only exist in foil).
fn price_pair(p: &Prices) -> (Option<String>, Option<String>) {
    (
        p.eur.clone().or_else(|| p.eur_foil.clone()),
        p.usd.clone().or_else(|| p.usd_foil.clone()),
    )
}

fn has_no_price(s: &ScryCard) -> bool {
    let (eur, usd) = price_pair(&s.prices);
    eur.is_none() && usd.is_none()
}

fn stat_input(c: &DeckCard, s: &ScryCard, english: Option<&Prices>, is_token: bool) -> StatInput {
    let face = s.card_faces.first();
    let (price_eur, price_usd) = match english {
        Some(p) if has_no_price(s) => price_pair(p),
        _ => price_pair(&s.prices),
    };
    StatInput {
        id: c.id.clone(),
        name: s.name.clone(),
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
        legalities: s.legalities.clone(),
        game_changer: s.game_changer,
        is_token,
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

/// The statistics of the whole deck or, with `list`, of that game list.
#[tauri::command]
pub async fn deck_stats(
    state: State<'_, AppState>,
    cards: Vec<DeckCard>,
    kind: Option<DeckKind>,
    list: Option<GameList>,
) -> AppResult<DeckStats> {
    let api = state.scryfall.as_ref();
    match list {
        Some(list) => compute_list(&state.db, api, &cards, kind, &list).await,
        None => compute(&state.db, api, &cards, kind).await,
    }
}

/// The price of each of `lists` (saved or half chosen in the editor) over the saved deck,
/// in the same order.
#[tauri::command]
pub async fn deck_list_prices(
    state: State<'_, AppState>,
    deck: String,
    lists: Vec<GameList>,
) -> AppResult<Vec<ListPrices>> {
    let d = crate::store::decks::open(&state.db, &deck)?;
    list_prices(&state.db, state.scryfall.as_ref(), &d.cards, &lists).await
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
/// library: fast and without a network).
pub(crate) async fn compute_offline(db: &Db, cards: &[DeckCard]) -> AppResult<DeckStats> {
    compute(db, &Offline, cards, None).await
}

/// The statistics of the whole deck, with whatever cache and Scryfall it is given.
pub(crate) async fn compute<A: CardApi>(
    db: &Db,
    api: &A,
    cards: &[DeckCard],
    kind: Option<DeckKind>,
) -> AppResult<DeckStats> {
    // Only what goes into the deck: those marked as optional, sideboard or
    // extra design variants are counted apart.
    let (cards, set_aside) = proxy_core::model::counted(cards);
    let data = card_data(db, api, &cards).await?;
    Ok(count(&cards, &data, kind, set_aside))
}

/// The statistics of one game list. A list with a commander is a Commander one, however
/// many cards it has so far (unless the format was chosen by hand).
pub(crate) async fn compute_list<A: CardApi>(
    db: &Db,
    api: &A,
    cards: &[DeckCard],
    kind: Option<DeckKind>,
    list: &GameList,
) -> AppResult<DeckStats> {
    let cards = in_list(cards, list);
    let data = card_data(db, api, &cards).await?;
    let detected = (!list.commanders.is_empty()).then_some(DeckKind::Commander);
    let mut s = count(&cards, &data, kind.or(detected), SetAside::default());
    if let Some(d) = detected {
        s.detected_kind = d;
    }
    Ok(s)
}

/// The price of several lists of a deck, asking Scryfall only once for all of them.
async fn list_prices<A: CardApi>(
    db: &Db,
    api: &A,
    cards: &[DeckCard],
    lists: &[GameList],
) -> AppResult<Vec<ListPrices>> {
    let picked: Vec<Vec<&DeckCard>> = lists.iter().map(|l| in_list(cards, l)).collect();
    let data = card_data(db, api, &picked.concat()).await?;
    Ok(picked
        .iter()
        .map(|cards| {
            let s = count(cards, &data, None, SetAside::default());
            ListPrices {
                prices: s.prices,
                cards: s.cards,
                unknown_cards: s.unknown_cards,
            }
        })
        .collect())
}

/// The Scryfall data of some copies, and the English prices of those that need them.
struct CardsData {
    cards: HashMap<String, ScryCard>,
    /// By set and collector number.
    english: HashMap<(String, String), Prices>,
}

async fn card_data<A: CardApi>(db: &Db, api: &A, cards: &[&DeckCard]) -> AppResult<CardsData> {
    let mut data: HashMap<String, ScryCard> = HashMap::new();
    let mut to_request: Vec<String> = Vec::new();
    let now = crate::store::now_ms();
    for c in cards.iter().copied() {
        let Some(id) = scryfall_id_of(c) else {
            continue;
        };
        if data.contains_key(id) || to_request.iter().any(|p| p == id) {
            continue;
        }
        match cache::read(db, id)? {
            Some((card, t)) => {
                let fresh = now - t < PRICES_TTL_MS && card.keywords.is_some();
                if !fresh {
                    to_request.push(id.to_string());
                }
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
            Some((c, t)) if now - t < PRICES_TTL_MS => {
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

    Ok(CardsData {
        cards: data,
        english: english_prices,
    })
}

/// Counts some copies with their data.
fn count(
    cards: &[&DeckCard],
    data: &CardsData,
    kind: Option<DeckKind>,
    set_aside: SetAside,
) -> DeckStats {
    let input: Vec<StatInput> = cards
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
                Some(s) => stat_input(
                    c,
                    s,
                    data.english
                        .get(&(s.set.clone(), s.collector_number.clone())),
                    is_token,
                ),
                // Unlinked custom ones count as "no data".
                None => StatInput {
                    id: c.id.clone(),
                    name: c.meta.name.clone(),
                    is_token,
                    ..StatInput::default()
                },
            }
        })
        .collect();
    let mut s = stats(&input, kind);
    s.set_aside = set_aside;
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{AppError, ErrorCode};
    use crate::scryfall::models::Collection;
    use crate::scryfall::resolve::tests::sample_card;
    use proxy_core::model::{BackSpec, CardEdits, CardMeta};
    use serde_json::json;
    use std::sync::Mutex;

    /// A fake Scryfall that only knows about `/cards/collection` and records
    /// what it is asked for.
    struct Api {
        cards: Vec<ScryCard>,
        requests: Mutex<Vec<Vec<Identifier>>>,
        offline: bool,
    }

    fn api(cards: Vec<ScryCard>) -> Api {
        Api {
            cards,
            requests: Mutex::new(Vec::new()),
            offline: false,
        }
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
        async fn search(&self, _: &str, _: bool, _: usize) -> AppResult<Vec<ScryCard>> {
            Ok(Vec::new())
        }
        async fn download(&self, _: &str) -> AppResult<Vec<u8>> {
            Err(AppError::new(ErrorCode::Network))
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
        let st = compute(&db, &a, &cards, None).await.unwrap();
        assert_eq!(
            a.requests(),
            vec![vec![Identifier::Id { id: "a".into() }]],
            "one request and without repeating the copy"
        );
        assert_eq!(st.cards, 3);
        assert_eq!(st.unknown, 0);
        assert!((st.prices.total_eur - 5.0).abs() < 1e-9);
        // What was requested stays in the cache: the second time nothing is requested.
        let st2 = compute(&db, &a, &cards, None).await.unwrap();
        assert_eq!(a.requests().len(), 1);
        assert_eq!(st2.cards, 3);
    }

    #[tokio::test]
    async fn old_prices_and_old_cache_are_refetched() {
        let db = Db::in_memory().unwrap();
        cache::save(&db, &test_card("viejo", "Instant", Some("1.00"))).unwrap();
        age_cache(&db, "viejo");
        // Saved before the app read keywords.
        let mut old_card = test_card("antigua", "Instant", Some("1.00"));
        old_card.keywords = None;
        cache::save(&db, &old_card).unwrap();
        let a = api(vec![
            test_card("viejo", "Instant", Some("4.00")),
            test_card("antigua", "Instant", Some("1.00")),
        ]);
        let cards = vec![for_scryfall("1", "viejo"), for_scryfall("2", "antigua")];
        let st = compute(&db, &a, &cards, None).await.unwrap();
        let mut requested = a.requests().concat();
        requested.sort_by_key(|i| format!("{i:?}"));
        assert_eq!(
            requested,
            vec![
                Identifier::Id {
                    id: "antigua".into()
                },
                Identifier::Id { id: "viejo".into() }
            ]
        );
        // The new price counts.
        assert!((st.prices.total_eur - 5.0).abs() < 1e-9);
    }

    #[tokio::test]
    async fn offline_counts_from_cache() {
        let db = Db::in_memory().unwrap();
        cache::save(&db, &test_card("b", "Instant", Some("1.00"))).unwrap();
        age_cache(&db, "b");
        let mut a = api(Vec::new());
        a.offline = true;
        let cards = vec![for_scryfall("1", "b"), for_scryfall("2", "nueva")];
        let st = compute(&db, &a, &cards, None).await.unwrap();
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
        let st = compute(&db, &a, &cards, None).await.unwrap();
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
        let st = compute(&db, &a, &cards, None).await.unwrap();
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
        compute(&db, &a, &cards, None).await.unwrap();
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
                        external: Some(proxy_core::model::ExternalRef {
                            source: proxy_core::model::CardSourceKind::Cockatrice,
                            id: "kelp".into(),
                        }),
                    },
                );
                k.meta.type_line = Some("Token Creature — Plant Wall".into());
                k
            },
        ];
        let st = compute(&db, &a, &cards, None).await.unwrap();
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
        use proxy_core::model::CardMarker;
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
        let st = compute(&db, &a, &cards, Some(DeckKind::Commander))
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
        let st = compute(&db, &a, &[], None).await.unwrap();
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
        let st = compute_list(&db, &a, &cards, None, &l).await.unwrap();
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
        let st = compute_list(&db, &a, &cards, Some(DeckKind::Limited), &l)
            .await
            .unwrap();
        assert_eq!(
            (st.kind, st.detected_kind),
            (DeckKind::Limited, DeckKind::Commander)
        );
        // Without a commander it is deduced from the list.
        let l = game_list(&[], &["2", "3"]);
        let st = compute_list(&db, &a, &cards, None, &l).await.unwrap();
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
        let p = list_prices(&db, &a, &cards, &lists).await.unwrap();
        assert_eq!(a.requests().len(), 1);
        assert_eq!(a.requests()[0].len(), 3);
        assert_eq!(p.len(), 3);
        assert!((p[0].prices.total_eur - 1.0).abs() < 1e-9);
        assert_eq!((p[0].cards, p[0].prices.without_eur), (2, 1));
        assert_eq!(p[0].unknown_cards[0].name, "Propia 4");
        assert!((p[1].prices.total_eur - 3.0).abs() < 1e-9);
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
}
