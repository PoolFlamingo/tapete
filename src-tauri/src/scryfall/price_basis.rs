//! **On which printing a card is priced.** The printing a deck has is often not the one anybody
//! would buy: a list resolved by name gets Scryfall's default printing, which may be a promo or a
//! foil-only one (Talon, Gates of Madara: 87 € on the foil-only printing of `m3c`, 16 € on the
//! cheapest). So by default the price is that of the cheapest printing; the chosen one and the
//! most expensive one can be asked for, and the chosen one without a price takes the cheapest
//! one's (marked) instead of counting as 0.
//!
//! Scryfall picks the printing itself: a search with `unique=cards` and `prefer:eur-low`
//! (`usd-low`, `eur-high`, `usd-high`) gives one card per name, on that printing. Many cards go in
//! one search (`oracleid:a or oracleid:b…`), and each currency is a separate search, since the
//! cheapest in euros need not be the cheapest in dollars. Only playable paper printings count:
//! not the memorabilia ones (Collectors' Edition, gold-bordered World Championship decks), which
//! cannot be played. What comes back is kept in `scryfall_price_basis` and 🛑 never asked for again by
//! itself: only with «Update prices».
//!
//! These searches never go out from a screen: `price_queue` asks for them in the background, at
//! a pace far from Scryfall's limit.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::client::CardApi;
use super::models::{Prices, ScryCard};
use crate::error::AppResult;
use crate::store::db::Db;

/// Which printing each card is priced on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PriceBasis {
    /// The cheapest playable printing that has a price (the factory one).
    #[default]
    Cheapest,
    /// The printing the deck has (without a price, the cheapest one's).
    Chosen,
    /// The most expensive playable printing.
    Highest,
}

/// How the screen wants a deck priced.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct PriceOptions {
    pub basis: PriceBasis,
    /// The one on screen: its prices are asked for first.
    pub currency: Currency,
    /// «Update prices»: every price is asked for again (otherwise only what is missing).
    pub refresh: bool,
}

/// A currency, for choosing a printing by its price.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Currency {
    #[default]
    Eur,
    Usd,
}

impl Currency {
    pub const ALL: [Currency; 2] = [Currency::Eur, Currency::Usd];

    /// The search keyword that picks the cheapest printing in this currency.
    pub fn prefer_cheapest(self) -> &'static str {
        Pick::Cheapest.prefer(self)
    }

    fn key(self) -> &'static str {
        match self {
            Currency::Eur => "eur",
            Currency::Usd => "usd",
        }
    }

    pub fn other(self) -> Currency {
        match self {
            Currency::Eur => Currency::Usd,
            Currency::Usd => Currency::Eur,
        }
    }
}

/// Which printing Scryfall is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pick {
    Cheapest,
    Highest,
}

impl Pick {
    fn key(self) -> &'static str {
        match self {
            Pick::Cheapest => "cheapest",
            Pick::Highest => "highest",
        }
    }

    fn prefer(self, currency: Currency) -> &'static str {
        match (self, currency) {
            (Pick::Cheapest, Currency::Eur) => "prefer:eur-low",
            (Pick::Cheapest, Currency::Usd) => "prefer:usd-low",
            (Pick::Highest, Currency::Eur) => "prefer:eur-high",
            (Pick::Highest, Currency::Usd) => "prefer:usd-high",
        }
    }
}

impl PriceBasis {
    /// What is asked for every card (the chosen printing asks for the cheapest only of the cards
    /// whose printing has no price).
    pub fn pick(self) -> Pick {
        match self {
            PriceBasis::Highest => Pick::Highest,
            PriceBasis::Cheapest | PriceBasis::Chosen => Pick::Cheapest,
        }
    }
}

/// Cards per search: Scryfall rejects a query longer than about 1000 characters ("unclosed
/// parentheses"), and each `oracleid:… or ` takes 49.
pub const PER_SEARCH: usize = 18;
/// The printings that can be played: paper, not memorabilia (Collectors' Edition, gold-bordered
/// World Championship decks).
pub const PLAYABLE: &str = "game:paper -st:memorabilia -border:gold";
/// What each search adds: playable printings (tokens included), without art cards.
const FILTERS: &str = concat!(
    "include:extras game:paper -st:memorabilia -border:gold",
    " -layout:art_series -layout:front_card"
);

/// Bumped each time prices (or the bracket lists) are saved: what was computed with the previous ones (the details of
/// the library) is computed again.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// What is kept computed (the library's details) has to be counted again.
pub fn bump_generation() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
}

pub fn generation() -> u64 {
    GENERATION.load(Ordering::SeqCst)
}

/// The price of a card on the printing that was picked, in one currency.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picked {
    /// `None`: no printing has a price in that currency.
    pub price: Option<String>,
    pub set: String,
    /// Only the foil price (that printing has no normal one).
    pub foil: bool,
    pub collector: bool,
}

/// Without a normal price, the foil one (some printings only exist in foil).
pub fn price_pair(p: &Prices) -> (Option<String>, Option<String>) {
    (
        p.eur.clone().or_else(|| p.eur_foil.clone()),
        p.usd.clone().or_else(|| p.usd_foil.clone()),
    )
}

/// The price in one currency and whether it is the foil one.
pub fn price_in(p: &Prices, currency: Currency) -> Option<(String, bool)> {
    let (normal, foil) = match currency {
        Currency::Eur => (&p.eur, &p.eur_foil),
        Currency::Usd => (&p.usd, &p.usd_foil),
    };
    normal
        .clone()
        .map(|n| (n, false))
        .or_else(|| foil.clone().map(|f| (f, true)))
}

/// Is it a collector printing, priced for its look and scarcity rather than for what it does in a
/// game? Borderless, showcase, extended art, special foils, serialized, promos…
pub fn is_collector(c: &ScryCard) -> bool {
    const FRAMES: [&str; 5] = [
        "showcase",
        "extendedart",
        "inverted",
        "etched",
        "shatteredglass",
    ];
    let basic = c
        .type_line
        .as_deref()
        .is_some_and(|t| t.starts_with("Basic"));
    c.border_color.as_deref() == Some("borderless")
        || c.frame_effects.iter().any(|f| FRAMES.contains(&f.as_str()))
        || c.promo
        || !c.promo_types.is_empty()
        || (c.full_art == Some(true) && !basic)
}

/// What is saved of each card for `pick` and `currency`, with when it was requested (ms),
/// whatever its age.
pub fn read(
    db: &Db,
    oracle_ids: &[&str],
    pick: Pick,
    currency: Currency,
) -> AppResult<HashMap<String, (Picked, i64)>> {
    let mut out = HashMap::new();
    let conn = db.conn()?;
    let mut st = conn.prepare(
        "SELECT price, set_code, foil, collector, fetched_at FROM scryfall_price_basis
         WHERE oracle_id = ?1 AND pick = ?2 AND currency = ?3",
    )?;
    for id in oracle_ids {
        if out.contains_key(*id) {
            continue;
        }
        let row = st
            .query_row((id, pick.key(), currency.key()), |r| {
                Ok((
                    Picked {
                        price: r.get(0)?,
                        set: r.get(1)?,
                        foil: r.get::<_, i64>(2)? != 0,
                        collector: r.get::<_, i64>(3)? != 0,
                    },
                    r.get::<_, i64>(4)?,
                ))
            })
            .optional()?;
        if let Some(row) = row {
            out.insert((*id).to_string(), row);
        }
    }
    Ok(out)
}

pub fn save(
    db: &Db,
    pick: Pick,
    currency: Currency,
    prices: &HashMap<String, Picked>,
) -> AppResult<()> {
    let now = crate::store::now_ms();
    {
        let conn = db.conn()?;
        let mut st = conn.prepare(
            "INSERT INTO scryfall_price_basis
                (oracle_id, pick, currency, price, set_code, foil, collector, fetched_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(oracle_id, pick, currency) DO UPDATE SET
                price = excluded.price, set_code = excluded.set_code, foil = excluded.foil,
                collector = excluded.collector, fetched_at = excluded.fetched_at",
        )?;
        for (id, p) in prices {
            st.execute((
                id,
                pick.key(),
                currency.key(),
                &p.price,
                &p.set,
                i64::from(p.foil),
                i64::from(p.collector),
                now,
            ))?;
        }
    }
    bump_generation();
    Ok(())
}

/// The search of some cards on the printing `pick` chooses in `currency`.
fn query(oracle_ids: &[&str], pick: Pick, currency: Currency) -> String {
    let ids: Vec<String> = oracle_ids
        .iter()
        .map(|id| format!("oracleid:{id}"))
        .collect();
    format!("({}) {} {FILTERS}", ids.join(" or "), pick.prefer(currency))
}

/// Is this a well-formed oracle id? (It comes from the cache, but it goes into a query.)
pub fn is_oracle_id(s: &str) -> bool {
    s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// One search: the price of these cards (at most `PER_SEARCH`) on the printing `pick` chooses in
/// `currency`. Every card asked for comes back: those Scryfall does not price, without a price
/// (so they are not asked for again for a day).
pub async fn fetch_batch<A: CardApi>(
    api: &A,
    oracle_ids: &[&str],
    pick: Pick,
    currency: Currency,
) -> AppResult<HashMap<String, Picked>> {
    let ids: Vec<&str> = oracle_ids
        .iter()
        .copied()
        .filter(|id| is_oracle_id(id))
        .collect();
    let mut found: HashMap<String, Picked> = ids
        .iter()
        .map(|id| ((*id).to_string(), Picked::default()))
        .collect();
    if ids.is_empty() {
        return Ok(found);
    }
    let cards = api
        .search(&query(&ids, pick, currency), false, ids.len() * 2)
        .await?;
    for c in cards {
        let Some(p) = c.oracle_id.as_ref().and_then(|o| found.get_mut(o)) else {
            continue;
        };
        if let Some((price, foil)) = price_in(&c.prices, currency) {
            *p = Picked {
                price: Some(price),
                set: c.set.clone(),
                foil,
                collector: is_collector(&c),
            };
        }
    }
    Ok(found)
}

/// Asks, one search after another, for what is missing (or everything, with `refresh`).
/// Only for the tests and for whoever has no queue: the app goes through `price_queue`. Without a
/// network it stops at the first failure and keeps what there is.
pub async fn fetch_now<A: CardApi>(
    db: &Db,
    api: &A,
    oracle_ids: &[&str],
    pick: Pick,
    currency: Currency,
    refresh: bool,
) -> AppResult<()> {
    let saved = read(db, oracle_ids, pick, currency)?;
    let mut missing: Vec<&str> = Vec::new();
    for id in oracle_ids.iter().copied() {
        let wanted = refresh || !saved.contains_key(id);
        if wanted && is_oracle_id(id) && !missing.contains(&id) {
            missing.push(id);
        }
    }
    for batch in missing.chunks(PER_SEARCH) {
        match fetch_batch(api, batch, pick, currency).await {
            Ok(found) => save(db, pick, currency, &found)?,
            Err(e) => {
                tracing::warn!(code = ?e.code, "printing prices not refreshed");
                break;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_fits_and_picks_the_printing() {
        let id = "d2f5d1a7-2a5b-4d5c-9b4e-2f8e6c1a0b3d";
        let ids = vec![id; PER_SEARCH];
        let q = query(&ids, Pick::Highest, Currency::Usd);
        // Scryfall's limit is about 1000 characters.
        assert!(q.len() <= 1000, "{}", q.len());
        assert!(q.starts_with(&format!("(oracleid:{id} or ")));
        assert!(q.contains(") prefer:usd-high include:extras game:paper -st:memorabilia"));
    }

    #[test]
    fn only_oracle_ids_go_into_a_query() {
        assert!(is_oracle_id("d2f5d1a7-2a5b-4d5c-9b4e-2f8e6c1a0b3d"));
        assert!(!is_oracle_id("x) or name:y"));
        assert!(!is_oracle_id(""));
    }

    #[test]
    fn the_chosen_printing_asks_for_the_cheapest() {
        assert_eq!(PriceBasis::Chosen.pick(), Pick::Cheapest);
        assert_eq!(PriceBasis::Highest.pick(), Pick::Highest);
        assert_eq!(PriceBasis::default(), PriceBasis::Cheapest);
    }

    #[test]
    fn foil_only_when_there_is_no_normal_price() {
        let p = Prices {
            eur: None,
            eur_foil: Some("87.23".into()),
            usd: Some("41.29".into()),
            usd_foil: Some("60.00".into()),
        };
        assert_eq!(price_in(&p, Currency::Eur), Some(("87.23".into(), true)));
        assert_eq!(price_in(&p, Currency::Usd), Some(("41.29".into(), false)));
    }

    #[test]
    fn collector_printings() {
        let card = |v: serde_json::Value| -> ScryCard { serde_json::from_value(v).unwrap() };
        let base = serde_json::json!({"id": "a", "name": "A", "type_line": "Instant"});
        assert!(!is_collector(&card(base.clone())));
        let mut b = base.clone();
        b["border_color"] = "borderless".into();
        assert!(is_collector(&card(b)));
        let mut b = base.clone();
        b["promo_types"] = serde_json::json!(["serialized"]);
        assert!(is_collector(&card(b)));
        let mut b = base.clone();
        b["frame_effects"] = serde_json::json!(["legendary"]);
        assert!(
            !is_collector(&card(b)),
            "a legendary frame is not a collector one"
        );
        let land = serde_json::json!({"id": "l", "name": "Forest", "type_line": "Basic Land — Forest", "full_art": true});
        assert!(!is_collector(&card(land)), "full-art basics cost nothing");
    }
}
