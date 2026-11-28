//! Las estadísticas del deck: Rust lee los datos de Scryfall de la caché (y
//! pide de una vez, por `/cards/collection`, los que falten, los que tengan
//! precios de más de 24 h y los guardados antes de que la app leyera el texto
//! de reglas) y el núcleo cuenta.
//!
//! Scryfall no da precio a las impresiones que no están en inglés: para esas
//! se usa el de la misma impresión en inglés (mismo set y número).

use std::collections::HashMap;

use proxy_core::model::{CardSource, DeckCard};
use proxy_core::stats::{stats, DeckKind, DeckStats, StatInput};
use tauri::State;

use crate::error::AppResult;
use crate::scryfall::cache;
use crate::scryfall::client::CardApi;
use crate::scryfall::models::{Identifier, Prices, ScryCard};
use crate::state::AppState;
use crate::store::db::Db;

/// Los precios se refrescan si tienen más de un día.
const PRICES_TTL_MS: i64 = 24 * 60 * 60 * 1000;
/// Lo que admite `/cards/collection` por petición.
const PER_BATCH: usize = 75;

/// La carta de Scryfall que cuenta para las estadísticas: la de Scryfall, la
/// del token o la vinculada a una imagen propia.
fn scryfall_id_of(c: &DeckCard) -> Option<&str> {
    match &c.source {
        CardSource::Scryfall { scryfall_id } | CardSource::Token { scryfall_id } => {
            Some(scryfall_id)
        }
        CardSource::Custom { scryfall_id, .. } => scryfall_id.as_deref(),
        CardSource::Blank => None,
    }
}

/// Sin precio normal, el foil (hay impresiones que solo existen en foil).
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

#[tauri::command]
pub async fn deck_stats(
    state: State<'_, AppState>,
    cards: Vec<DeckCard>,
    kind: Option<DeckKind>,
) -> AppResult<DeckStats> {
    compute(&state.db, state.scryfall.as_ref(), &cards, kind).await
}

/// Un Scryfall que nunca contesta: las cuentas salen solo de la caché.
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

/// Las estadísticas con lo que haya en la caché, sin pedir nada (para la
/// biblioteca: rápido y sin red).
pub(crate) async fn compute_offline(db: &Db, cards: &[DeckCard]) -> AppResult<DeckStats> {
    compute(db, &Offline, cards, None).await
}

/// Lo que hace `deck_stats`, con la caché y el Scryfall que se le den.
pub(crate) async fn compute<A: CardApi>(
    db: &Db,
    api: &A,
    cards: &[DeckCard],
    kind: Option<DeckKind>,
) -> AppResult<DeckStats> {
    // Solo lo que entra en el mazo: las marcadas como opcionales, banquillo o
    // variantes de diseño de más se cuentan aparte.
    let (cards, set_aside) = proxy_core::model::counted(cards);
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
                // Mientras tanto (y si no hay red), lo que haya vale.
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
            // Sin red se cuenta con la caché.
            Err(e) => {
                tracing::warn!(codigo = ?e.code, "estadísticas sin refrescar");
                break;
            }
        }
    }

    // Los precios de las impresiones en otro idioma, de su versión en inglés.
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
                tracing::warn!(codigo = ?e.code, "precios en inglés sin refrescar");
                break;
            }
        }
    }

    let input: Vec<StatInput> = cards
        .iter()
        .copied()
        .filter(|c| !matches!(c.source, CardSource::Blank))
        .map(|c| {
            let is_token = matches!(c.source, CardSource::Token { .. });
            let card_data = scryfall_id_of(c).and_then(|id| data.get(id));
            // Una propia vinculada a una ficha también es una ficha.
            let is_token = is_token
                || card_data.is_some_and(|s| {
                    s.type_line
                        .as_deref()
                        .is_some_and(|t| t.starts_with("Token"))
                })
                // Y una vinculada a (o traída de) otra fuente, por su tipo.
                || (matches!(&c.source, CardSource::Custom { external: Some(_), .. })
                    && c.meta
                        .type_line
                        .as_deref()
                        .is_some_and(|t| t.starts_with("Token")));
            match card_data {
                Some(s) => stat_input(
                    c,
                    s,
                    english_prices.get(&(s.set.clone(), s.collector_number.clone())),
                    is_token,
                ),
                // Las propias sin vincular cuentan como «sin datos».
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
    Ok(s)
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

    /// Un Scryfall de mentira que solo sabe de `/cards/collection` y apunta
    /// lo que se le pide.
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

    /// Una carta de Scryfall con lo que miran las estadísticas.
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

    // ── Piezas sueltas ──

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
        // Sin precio propio, el de la impresión inglesa.
        assert_eq!(e.price_eur.as_deref(), Some("0.50"));
        // Un set vacío no es un set.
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
        // Tampoco para la otra moneda: va todo de la misma impresión.
        assert_eq!(e.price_usd, None);
    }

    // ── El cálculo entero ──

    #[tokio::test]
    async fn requests_only_stale_cards_at_once() {
        let db = Db::in_memory().unwrap();
        // «b» está en la caché y fresca; «a» no está.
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
            "una petición y sin repetir la copia"
        );
        assert_eq!(st.cards, 3);
        assert_eq!(st.unknown, 0);
        assert!((st.prices.total_eur - 5.0).abs() < 1e-9);
        // Lo pedido queda en la caché: la segunda vez no se pide nada.
        let st2 = compute(&db, &a, &cards, None).await.unwrap();
        assert_eq!(a.requests().len(), 1);
        assert_eq!(st2.cards, 3);
    }

    #[tokio::test]
    async fn old_prices_and_old_cache_are_refetched() {
        let db = Db::in_memory().unwrap();
        cache::save(&db, &test_card("viejo", "Instant", Some("1.00"))).unwrap();
        age_cache(&db, "viejo");
        // Guardada antes de que la app leyera las palabras clave.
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
        // Cuenta el precio nuevo.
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
        // Lo viejo vale; lo que nunca se pidió queda «sin datos».
        assert_eq!(st.cards, 1);
        assert_eq!(st.unknown, 1);
        assert!((st.prices.total_eur - 1.0).abs() < 1e-9);
        // Al primer fallo se deja de pedir.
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
            "la inglesa, una vez aunque haya dos copias"
        );
        // La inglesa queda en la caché: la próxima vez no se pide.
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
            // Una propia vinculada a una ficha también es ficha.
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
            // Una ficha de Cockatrice (Kelp): ficha por su tipo.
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
        // La propia sin vincular cuenta como «sin datos», con su nombre; el
        // hueco en blanco no cuenta para nada.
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
        // Una variante de diseño de la primera, una opcional y una del
        // banquillo: el Commander sigue siendo de 100.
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
}
