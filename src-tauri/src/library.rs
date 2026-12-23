//! **The details of each deck for the library**: colors, deck kind, price, languages, designed
//! cards… They come from the cards and the Scryfall cache, without network, and are kept in memory
//! while the deck does not change (by its modification date) nor the prices on another printing
//! (`price_basis::generation`). Those prices are asked for apart, in the background
//! (`warm_prices`): the library is never kept waiting for the network.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use serde::Serialize;
use tapete_core::model::{CardSource, Deck, DeckCard};
use tapete_core::stats::DeckKind;
use ts_rs::TS;

use crate::combos::queue::ComboQueue;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::price_basis::{self, Currency, Pick, PriceBasis};
use crate::scryfall::price_queue::{Key, PriceQueue};
use crate::store::db::Db;
use crate::store::decks;

/// What is counted of a deck for the list view, the filters and the groups.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeckDetails {
    pub id: String,
    /// Commander, constructed or limited (deduced from the cards).
    pub kind: DeckKind,
    /// Color identity, in WUBRG order (empty: colorless).
    pub color_identity: Vec<String>,
    /// Copies that are not tokens.
    pub deck_size: u32,
    pub lands: u32,
    pub tokens: u32,
    /// Copies without Scryfall data (unlinked custom ones, no cache…).
    pub unknown: u32,
    /// Average cost without lands.
    pub average_cmc: f64,
    /// Estimated value with the prices of the cache, on the printing of the `PriceBasis` (`None`:
    /// none with a price).
    pub price_eur: Option<f64>,
    pub price_usd: Option<f64>,
    /// Copies with an editor design and, of those, the ones ready to print.
    pub designed: u32,
    pub designed_ready: u32,
    /// Copies with a custom image and, of those, the ones linked to Scryfall.
    pub custom: u32,
    pub custom_linked: u32,
    /// Double-faced copies.
    pub dfc: u32,
    /// Languages of the cards (`es`, `en`…), from the most used to the least.
    pub langs: Vec<String>,
    /// Formats in which all the cards are legal.
    pub legal_formats: Vec<String>,
    /// Minimum Commander bracket the cards allow.
    pub bracket: Option<u8>,
    /// The names of its cards, without repeats (for searching "decks with…").
    pub card_names: Vec<String>,
}

/// When some details were computed: the deck's modification date, the printing the prices are on
/// and the generation of those prices.
type Computed = (i64, PriceBasis, u64);

/// What has already been computed: deck → (when, details).
#[derive(Default)]
pub struct DetailsCache {
    m: Mutex<HashMap<String, (Computed, DeckDetails)>>,
}

impl DetailsCache {
    /// Something apart from the deck changed (its combos): its details are counted again.
    pub fn forget(&self, deck: &str) {
        if let Ok(mut m) = self.m.lock() {
            m.remove(deck);
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> AppResult<std::sync::MutexGuard<'_, T>> {
    m.lock().map_err(|_| AppError::new(ErrorCode::Internal))
}

const WUBRG: [&str; 5] = ["W", "U", "B", "R", "G"];

/// The language a card counts with. For custom ones, that of its image: that of the linked card is
/// usually English even if the image is in Spanish, and it would make a deck "English" when it is
/// not.
fn deck_card_language(c: &DeckCard) -> Option<&str> {
    let l = match c.source {
        CardSource::Custom { .. } => c.meta.image_lang.as_deref(),
        _ => c.meta.lang.as_deref(),
    };
    l.filter(|l| !l.is_empty())
}

/// The details of an already opened deck.
///
/// The combos it does not know of are queued in `queue`, for later.
pub async fn details_of(
    db: &Db,
    deck: &Deck,
    basis: PriceBasis,
    kind: Option<DeckKind>,
    queue: Option<&ComboQueue>,
) -> AppResult<DeckDetails> {
    let ask = crate::combos::Ask {
        deck: Some(&deck.id),
        commanders: crate::combos::leaders(db, deck)?,
        queue,
        in_background: true,
        refresh: false,
    };
    let s =
        crate::commands::stats::compute_offline(db, &deck.cards, kind, None, basis, &ask).await?;
    let mut color_identity: Vec<String> = s.color_identity.clone();
    color_identity.sort_by_key(|c| WUBRG.iter().position(|w| w == c).unwrap_or(9));
    let mut languages: BTreeMap<String, u32> = BTreeMap::new();
    let mut names: Vec<String> = Vec::new();
    let (mut designed, mut ready, mut custom, mut linked, mut dfc) = (0, 0, 0, 0, 0);
    for c in &deck.cards {
        if matches!(c.source, CardSource::Blank) {
            continue;
        }
        if let Some(d) = &c.design {
            designed += 1;
            if d.status == tapete_core::design::model::DesignStatus::Ready {
                ready += 1;
            }
            *languages
                .entry(format!("{:?}", deck.settings.design_lang).to_lowercase())
                .or_default() += 1;
        } else if let Some(l) = deck_card_language(c) {
            *languages.entry(l.to_lowercase()).or_default() += 1;
        }
        if let CardSource::Custom { scryfall_id, .. } = &c.source {
            custom += 1;
            if scryfall_id.is_some() {
                linked += 1;
            }
        }
        if c.meta.is_dfc {
            dfc += 1;
        }
        let n = c.meta.name.trim();
        if !n.is_empty() && !names.iter().any(|x| x == n) {
            names.push(n.to_string());
        }
    }
    let mut langs: Vec<(String, u32)> = languages.into_iter().collect();
    langs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let has_eur = s.prices.cards.iter().any(|c| c.eur.is_some());
    let has_usd = s.prices.cards.iter().any(|c| c.usd.is_some());
    Ok(DeckDetails {
        id: deck.id.clone(),
        kind: s.detected_kind,
        color_identity,
        deck_size: s.deck_size,
        lands: s.lands,
        tokens: s.tokens,
        unknown: s.unknown,
        average_cmc: s.average_cmc,
        price_eur: has_eur.then_some(s.prices.total_eur),
        price_usd: has_usd.then_some(s.prices.total_usd),
        designed,
        designed_ready: ready,
        custom,
        custom_linked: linked,
        dfc,
        langs: langs.into_iter().map(|(l, _)| l).collect(),
        legal_formats: s
            .legality
            .iter()
            .filter(|l| l.legal)
            .map(|l| l.format.clone())
            .collect(),
        bracket: s.bracket.as_ref().map(|b| b.level),
        card_names: names,
    })
}

/// The details of the requested decks (all of them if `ids` is empty), from memory if the deck has
/// not changed.
pub async fn details(
    db: &Db,
    cache: &DetailsCache,
    ids: &[String],
    basis: PriceBasis,
    queue: Option<&ComboQueue>,
) -> AppResult<Vec<DeckDetails>> {
    let list = decks::list(db)?;
    let mut out = Vec::new();
    for d in list
        .iter()
        .filter(|d| ids.is_empty() || ids.contains(&d.id))
    {
        let when = (d.updated_at, basis, price_basis::generation());
        let cached_entry = lock(&cache.m)?
            .get(&d.id)
            .filter(|(t, _)| *t == when)
            .map(|(_, x)| x.clone());
        let det = match cached_entry {
            Some(x) => x,
            None => {
                let deck = decks::open(db, &d.id)?;
                let x = details_of(db, &deck, basis, d.kind_override, queue).await?;
                lock(&cache.m)?.insert(d.id.clone(), (when, x.clone()));
                x
            }
        };
        // The one chosen by hand rules (it goes apart from the cache: it does not change
        // `updated_at`).
        out.push(match d.kind_override {
            Some(kind) => DeckDetails { kind, ..det },
            None => det,
        });
    }
    Ok(out)
}

/// Queues, behind whatever a screen asks for, the prices on the printing of `basis` of the cards of
/// every deck that has none saved yet (never again those already saved: only «Update prices»); first those
/// of the currency on screen. How many were queued: as they arrive (`prices://updated`) the
/// details are asked for again.
pub fn warm_prices(
    db: &Db,
    queue: &PriceQueue,
    basis: PriceBasis,
    on_screen: Currency,
) -> AppResult<u32> {
    let mut wanted: Vec<Key> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for d in decks::list(db)? {
        let deck = decks::open(db, &d.id)?;
        for c in &deck.cards {
            let id = crate::commands::stats::scryfall_id_of(c);
            let Some(id) = id.filter(|id| seen.insert(id.to_string())) else {
                continue;
            };
            let Some((card, _)) = crate::scryfall::cache::read(db, id)? else {
                continue;
            };
            let Some(o) = card.oracle_id.filter(|o| price_basis::is_oracle_id(o)) else {
                continue;
            };
            for currency in [on_screen, on_screen.other()] {
                // With the chosen printing, only those whose printing has no price.
                if basis == PriceBasis::Chosen
                    && price_basis::price_in(&card.prices, currency).is_some()
                {
                    continue;
                }
                wanted.push((basis.pick(), currency, o.clone()));
            }
        }
    }
    let mut missing: Vec<Key> = Vec::new();
    for currency in [on_screen, on_screen.other()] {
        for pick in [Pick::Cheapest, Pick::Highest] {
            let ids: Vec<&str> = wanted
                .iter()
                .filter(|k| k.0 == pick && k.1 == currency)
                .map(|k| k.2.as_str())
                .collect();
            if ids.is_empty() {
                continue;
            }
            let saved = price_basis::read(db, &ids, pick, currency)?;
            missing.extend(
                ids.into_iter()
                    .filter(|id| !saved.contains_key(*id))
                    .map(|id| (pick, currency, id.to_string())),
            );
        }
    }
    Ok(queue.enqueue(missing, false) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::blobs::{tests::png, BlobStore};
    use tapete_core::model::*;

    fn card(id: &str, source: CardSource, lang: &str, img: &FaceImage) -> DeckCard {
        DeckCard {
            id: id.into(),
            source,
            front: Some(img.clone()),
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta {
                name: format!("Carta {id}"),
                lang: (!lang.is_empty()).then(|| lang.to_string()),
                ..Default::default()
            },
            design: None,
            mark: None,
            own_data: None,
        }
    }

    #[tokio::test]
    async fn counts_custom_languages_and_caches() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::in_memory().unwrap();
        let s = BlobStore::new(dir.path().join("blobs"));
        let img = s
            .put_bytes(&db, &png(3, 4, 1), ImageOrigin::Upload)
            .unwrap();
        let mut deck = decks::create(&db, "Mezcla", None).unwrap();
        let mut custom_es = card(
            "a",
            CardSource::Custom {
                scryfall_id: None,
                external: None,
            },
            "",
            &img,
        );
        custom_es.meta.image_lang = Some("es".into());
        // Linked to the English printing, with the image in Spanish.
        let mut linked_card = card(
            "b",
            CardSource::Custom {
                scryfall_id: Some("x".into()),
                external: None,
            },
            "en",
            &img,
        );
        linked_card.meta.image_lang = Some("es".into());
        // Linked in English without knowing the image language: it does not count.
        let no_language = card(
            "e",
            CardSource::Custom {
                scryfall_id: Some("z".into()),
                external: None,
            },
            "en",
            &img,
        );
        deck.cards = vec![
            custom_es,
            linked_card,
            card(
                "c",
                CardSource::Scryfall {
                    scryfall_id: "y".into(),
                },
                "en",
                &img,
            ),
            card("d", CardSource::Blank, "", &img),
            no_language,
        ];
        decks::save(&db, &deck).unwrap();
        let cache = DetailsCache::default();
        let v = details(&db, &cache, &[], PriceBasis::Cheapest, None)
            .await
            .unwrap();
        assert_eq!(v.len(), 1);
        let d = &v[0];
        assert_eq!(d.langs, vec!["es", "en"]);
        assert_eq!((d.custom, d.custom_linked), (3, 2));
        // Without Scryfall cache: nothing is known about those cards.
        assert_eq!(d.unknown, 4);
        assert_eq!(d.price_eur, None);
        assert_eq!(
            d.card_names,
            vec!["Carta a", "Carta b", "Carta c", "Carta e"]
        );
        // It stays in memory with the date of the deck.
        assert!(cache.m.lock().unwrap().contains_key(&deck.id));
        // The format chosen by hand takes precedence over the deduced one, even if it is in the
        // cache (it does not change `updated_at`), and removing it goes back to the deduced one.
        let deduced = d.kind;
        let other = if deduced == DeckKind::Commander {
            DeckKind::Constructed
        } else {
            DeckKind::Commander
        };
        crate::store::tags::set_kind(&db, std::slice::from_ref(&deck.id), Some(other)).unwrap();
        assert_eq!(
            details(&db, &cache, &[], PriceBasis::Cheapest, None)
                .await
                .unwrap()[0]
                .kind,
            other
        );
        assert_eq!(decks::kind_of(&db, &deck.id).unwrap(), Some(other));
        crate::store::tags::set_kind(&db, std::slice::from_ref(&deck.id), None).unwrap();
        assert_eq!(
            details(&db, &cache, &[], PriceBasis::Cheapest, None)
                .await
                .unwrap()[0]
                .kind,
            deduced
        );
        // Only the requested ones.
        assert!(
            details(&db, &cache, &["otro".into()], PriceBasis::Cheapest, None)
                .await
                .unwrap()
                .is_empty()
        );
    }
}
