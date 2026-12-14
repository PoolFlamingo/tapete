//! **On which printing a card is priced.** The printing a deck has is often not the one anybody
//! would buy: a list resolved by name gets Scryfall's default printing, which may be a promo or a
//! foil-only one (Talon, Gates of Madara: 87 € on the foil-only printing of `m3c`, 16 € on the
//! cheapest). So by default the price is that of the cheapest printing; the chosen one and the
//! most expensive one can be asked for.
//!
//! Scryfall picks the printing itself: a search with `unique=cards` and `prefer:eur-low`
//! (`usd-low`, `eur-high`, `usd-high`) gives one card per name, on that printing. Many cards go in
//! one search (`oracleid:a or oracleid:b…`), and each currency is a separate search, since the
//! cheapest in euros need not be the cheapest in dollars. What comes back is kept in
//! `scryfall_price_basis` for a day, like the prices of `scryfall_cards`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::client::CardApi;
use super::models::{Prices, ScryCard};
use crate::error::AppResult;
use crate::store::db::Db;

/// Which printing a card is priced on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PriceBasis {
    /// The cheapest printing that has a price (the factory one).
    #[default]
    Cheapest,
    /// The printing the deck has.
    Chosen,
    /// The most expensive printing.
    Highest,
}

/// A currency, for choosing a printing by its price.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Currency {
    #[default]
    Eur,
    Usd,
}

impl Currency {
    /// The search keyword that picks the cheapest printing in this currency.
    pub fn prefer_cheapest(self) -> &'static str {
        match self {
            Currency::Eur => "prefer:eur-low",
            Currency::Usd => "prefer:usd-low",
        }
    }
}

impl PriceBasis {
    fn key(self) -> &'static str {
        match self {
            PriceBasis::Cheapest => "cheapest",
            PriceBasis::Chosen => "chosen",
            PriceBasis::Highest => "highest",
        }
    }

    /// The searches for the euro and the dollar price (`None`: the chosen printing).
    fn prefer(self) -> Option<[&'static str; 2]> {
        match self {
            PriceBasis::Cheapest => Some(["prefer:eur-low", "prefer:usd-low"]),
            PriceBasis::Highest => Some(["prefer:eur-high", "prefer:usd-high"]),
            PriceBasis::Chosen => None,
        }
    }
}

/// Prices are refreshed if older than a day.
const TTL_MS: i64 = 24 * 60 * 60 * 1000;
/// Cards per search: Scryfall rejects a query longer than about 1000 characters ("unclosed
/// parentheses"), and each `oracleid:… or ` takes 49.
pub const PER_SEARCH: usize = 18;
/// What each search adds: tokens and other extras are also priced (without art cards).
const EXTRAS: &str = "include:extras -layout:art_series -layout:front_card";

/// Bumped each time prices are saved: what was computed with the previous ones (the details of
/// the library) is computed again.
static GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn generation() -> u64 {
    GENERATION.load(Ordering::SeqCst)
}

/// The price of one copy on a printing (in each currency, on its own printing). `None`: no
/// printing has one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BasisPrice {
    pub eur: Option<String>,
    pub usd: Option<String>,
}

/// Without a normal price, the foil one (some printings only exist in foil).
pub fn price_pair(p: &Prices) -> (Option<String>, Option<String>) {
    (
        p.eur.clone().or_else(|| p.eur_foil.clone()),
        p.usd.clone().or_else(|| p.usd_foil.clone()),
    )
}

/// What is saved of each card, with when it was requested (ms), whatever its age.
pub fn read(
    db: &Db,
    oracle_ids: &[&str],
    basis: PriceBasis,
) -> AppResult<HashMap<String, (BasisPrice, i64)>> {
    let mut out = HashMap::new();
    if basis.prefer().is_none() {
        return Ok(out);
    }
    let conn = db.conn()?;
    let mut st = conn.prepare(
        "SELECT eur, usd, fetched_at FROM scryfall_price_basis WHERE oracle_id = ?1 AND basis = ?2",
    )?;
    for id in oracle_ids {
        if out.contains_key(*id) {
            continue;
        }
        let row = st
            .query_row((id, basis.key()), |r| {
                Ok((
                    BasisPrice {
                        eur: r.get(0)?,
                        usd: r.get(1)?,
                    },
                    r.get::<_, i64>(2)?,
                ))
            })
            .optional()?;
        if let Some(row) = row {
            out.insert((*id).to_string(), row);
        }
    }
    Ok(out)
}

fn save(db: &Db, basis: PriceBasis, prices: &HashMap<String, BasisPrice>) -> AppResult<()> {
    let now = crate::store::now_ms();
    let conn = db.conn()?;
    let mut st = conn.prepare(
        "INSERT INTO scryfall_price_basis (oracle_id, basis, eur, usd, fetched_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(oracle_id, basis) DO UPDATE SET
            eur = excluded.eur, usd = excluded.usd, fetched_at = excluded.fetched_at",
    )?;
    for (id, p) in prices {
        st.execute((id, basis.key(), &p.eur, &p.usd, now))?;
    }
    GENERATION.fetch_add(1, Ordering::SeqCst);
    Ok(())
}

/// The search of some cards on the printing `prefer` picks.
fn query(oracle_ids: &[&str], prefer: &str) -> String {
    let ids: Vec<String> = oracle_ids
        .iter()
        .map(|id| format!("oracleid:{id}"))
        .collect();
    format!("({}) {prefer} {EXTRAS}", ids.join(" or "))
}

/// Is this a well-formed oracle id? (It comes from the cache, but it goes into a query.)
fn is_oracle_id(s: &str) -> bool {
    s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// Asks Scryfall for the price of the cards in `oracle_ids` that have none saved (or an older
/// one than a day, with `refresh_old`). `false` if nothing was saved; without a network it stops
/// at the first failure and keeps what there is.
pub async fn fetch<A: CardApi>(
    db: &Db,
    api: &A,
    oracle_ids: &[&str],
    basis: PriceBasis,
    refresh_old: bool,
) -> AppResult<bool> {
    let Some([prefer_eur, prefer_usd]) = basis.prefer() else {
        return Ok(false);
    };
    let saved = read(db, oracle_ids, basis)?;
    let now = crate::store::now_ms();
    let mut missing: Vec<&str> = Vec::new();
    for id in oracle_ids.iter().copied() {
        let wanted = match saved.get(id) {
            None => true,
            Some((_, t)) => refresh_old && now - t >= TTL_MS,
        };
        if wanted && is_oracle_id(id) && !missing.contains(&id) {
            missing.push(id);
        }
    }
    let mut any = false;
    for batch in missing.chunks(PER_SEARCH) {
        let mut found: HashMap<String, BasisPrice> = batch
            .iter()
            .map(|id| ((*id).to_string(), BasisPrice::default()))
            .collect();
        for (i, prefer) in [prefer_eur, prefer_usd].into_iter().enumerate() {
            let cards: Vec<ScryCard> = match api
                .search(&query(batch, prefer), false, batch.len() * 2)
                .await
            {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!(code = ?e.code, "printing prices not refreshed");
                    return Ok(any);
                }
            };
            for c in cards {
                let Some(p) = c.oracle_id.as_ref().and_then(|o| found.get_mut(o)) else {
                    continue;
                };
                let (eur, usd) = price_pair(&c.prices);
                if i == 0 {
                    p.eur = eur;
                } else {
                    p.usd = usd;
                }
            }
        }
        // Those with no price on any printing are saved too: they are not asked for again
        // for a day (the chosen printing's price, if it has one, is used for them).
        save(db, basis, &found)?;
        any = true;
    }
    Ok(any)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_fits_and_picks_the_printing() {
        let id = "d2f5d1a7-2a5b-4d5c-9b4e-2f8e6c1a0b3d";
        let ids = vec![id; PER_SEARCH];
        let q = query(&ids, "prefer:usd-high");
        // Scryfall's limit is about 1000 characters.
        assert!(q.len() <= 1000, "{}", q.len());
        assert!(q.starts_with(&format!("(oracleid:{id} or ")));
        assert!(q.contains(") prefer:usd-high include:extras"));
    }

    #[test]
    fn only_oracle_ids_go_into_a_query() {
        assert!(is_oracle_id("d2f5d1a7-2a5b-4d5c-9b4e-2f8e6c1a0b3d"));
        assert!(!is_oracle_id("x) or name:y"));
        assert!(!is_oracle_id(""));
    }

    #[test]
    fn the_chosen_printing_asks_nothing() {
        assert_eq!(PriceBasis::Chosen.prefer(), None);
        assert_eq!(PriceBasis::default(), PriceBasis::Cheapest);
    }
}
