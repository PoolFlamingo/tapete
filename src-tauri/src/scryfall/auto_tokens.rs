//! **Las fichas que crean unas cartas** (`all_parts` con `component ==
//! "token"`), para «Añadir tokens automáticamente» al resolver la lista y para
//! «Detectar fichas» en un deck ya hecho.
//!
//! Scryfall solo da `all_parts` completos en la impresión **inglesa**: en las
//! traducidas viene vacío o a medias (19/10/2026: *Printlifter Ooze* en
//! alemán, francés, italiano o japonés no trae su Ooze; los dragones de
//! Lathliss en español tampoco). Así que de cada carta que no está en inglés
//! se piden las partes de su inglesa.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use proxy_core::model::DeckCard;

use super::client::CardApi;
use super::models::{Identifier, ScryCard};
use crate::design::draft::linked_scryfall_id;
use crate::error::{AppError, AppResult, ErrorCode};

const BATCH: usize = 75;

/// Una ficha y la carta que la crea (la primera que se vio).
#[derive(Debug, Clone, PartialEq)]
pub struct FoundToken {
    pub token: ScryCard,
    pub created_by: String,
}

fn check(cancelled: &AtomicBool) -> AppResult<()> {
    if cancelled.load(Ordering::SeqCst) {
        Err(AppError::new(ErrorCode::Cancelled))
    } else {
        Ok(())
    }
}

fn token_parts(c: &ScryCard) -> impl Iterator<Item = &str> {
    c.all_parts
        .iter()
        .filter(|p| p.component == "token" && p.id != c.id)
        .map(|p| p.id.as_str())
}

/// Lo que hace que dos fichas sean «la misma» aunque sean de colecciones
/// distintas: su texto de Oracle (o, sin él, nombre, tipo y F/R).
pub fn token_key(c: &ScryCard) -> String {
    c.oracle_id.clone().unwrap_or_else(|| {
        format!(
            "{}|{}|{}/{}",
            c.name,
            c.type_line.as_deref().unwrap_or(""),
            c.power.as_deref().unwrap_or(""),
            c.toughness.as_deref().unwrap_or("")
        )
    })
}

/// Las fichas que crean `cartas`, una por ficha distinta, en el orden en que
/// aparecen. Las cartas que no están en inglés se miran en su impresión
/// inglesa. `progreso(hechas, total)` va por lotes.
pub async fn tokens_of<A: CardApi>(
    api: &A,
    cards: &[ScryCard],
    cancelled: &AtomicBool,
    mut progress: impl FnMut(u32, u32) + Send,
) -> AppResult<Vec<FoundToken>> {
    // 1. Los ids de las fichas, con quién las crea.
    let mut ids: Vec<(String, String)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut record = |c: &ScryCard, ids: &mut Vec<(String, String)>| {
        for id in token_parts(c) {
            if seen.insert(id.to_string()) {
                ids.push((id.to_string(), c.name.clone()));
            }
        }
    };
    let mut english: Vec<String> = Vec::new();
    let mut requested: HashSet<String> = HashSet::new();
    for c in cards {
        if c.lang.is_empty() || c.lang == "en" {
            record(c, &mut ids);
        } else {
            // Las que tenga ya, por si la inglesa no aparece.
            record(c, &mut ids);
            let name = c.name.split(" // ").next().unwrap_or(&c.name).to_string();
            if requested.insert(name.clone()) {
                english.push(name);
            }
        }
    }
    let total = (english.len().div_ceil(BATCH) + ids.len().div_ceil(BATCH).max(1)) as u32;
    let mut made = 0u32;
    for batch in english.chunks(BATCH) {
        check(cancelled)?;
        let to_request: Vec<Identifier> = batch
            .iter()
            .map(|n| Identifier::Name { name: n.clone() })
            .collect();
        let r = api.collection(&to_request).await?;
        for c in &r.data {
            record(c, &mut ids);
        }
        made += 1;
        progress(made, total);
    }

    // 2. Las fichas, en el orden pedido; una por ficha distinta.
    let mut tokens: Vec<FoundToken> = Vec::new();
    let mut keys: HashSet<String> = HashSet::new();
    for batch in ids.chunks(BATCH) {
        check(cancelled)?;
        let to_request: Vec<Identifier> = batch
            .iter()
            .map(|(id, _)| Identifier::Id { id: id.clone() })
            .collect();
        let r = api.collection(&to_request).await?;
        for (id, creator) in batch {
            if let Some(t) = r.data.iter().find(|t| &t.id == id) {
                if keys.insert(token_key(t)) {
                    tokens.push(FoundToken {
                        token: t.clone(),
                        created_by: creator.clone(),
                    });
                }
            }
        }
        made += 1;
        progress(made.min(total), total);
    }
    Ok(tokens)
}

/// ¿Es una ficha (por su línea de tipo, en inglés o en español)?
fn is_token(type_line: Option<&str>) -> bool {
    type_line.is_some_and(|t| {
        let t = t.to_lowercase();
        t.contains("token") || t.contains("ficha")
    })
}

/// **Las fichas que faltan en un deck ya hecho**: las que crean sus cartas
/// (de Scryfall o propias vinculadas) y que el deck no tiene ya, ni con el
/// mismo id, ni la misma ficha de otra colección, ni una ficha con el mismo
/// nombre (también propia: «Treasure» vinculada o hecha a mano).
/// `de_la_cache`: la carta de la caché local, para no pedir lo que ya se tiene.
pub async fn missing_from_deck<A: CardApi>(
    api: &A,
    deck: &[DeckCard],
    from_cache: impl Fn(&str) -> Option<ScryCard>,
    cancelled: &AtomicBool,
) -> AppResult<Vec<FoundToken>> {
    let mut ids: Vec<String> = Vec::new();
    for c in deck {
        if let Some(id) = linked_scryfall_id(c) {
            if !ids.iter().any(|x| x == id) {
                ids.push(id.to_string());
            }
        }
    }
    // Las cartas: de la caché o, si no están, de Scryfall en lotes.
    let mut cards: Vec<ScryCard> = Vec::new();
    let mut to_request: Vec<String> = Vec::new();
    for id in &ids {
        match from_cache(id) {
            Some(c) => cards.push(c),
            None => to_request.push(id.clone()),
        }
    }
    for batch in to_request.chunks(BATCH) {
        check(cancelled)?;
        let r = api
            .collection(
                &batch
                    .iter()
                    .map(|id| Identifier::Id { id: id.clone() })
                    .collect::<Vec<_>>(),
            )
            .await?;
        cards.extend(r.data);
    }

    // Lo que ya hay: ids, la misma ficha de otra colección y nombres de ficha.
    let existing_ids: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let existing_keys: HashSet<String> = cards
        .iter()
        .filter(|c| c.layout.contains("token") || is_token(c.type_line.as_deref()))
        .map(token_key)
        .collect();
    let existing_names: HashSet<String> = deck
        .iter()
        .filter(|c| is_token(c.meta.type_line.as_deref()))
        .map(|c| c.meta.name.to_lowercase())
        .collect();

    let sources: Vec<ScryCard> = cards
        .into_iter()
        .filter(|c| !c.layout.contains("token"))
        .collect();
    Ok(tokens_of(api, &sources, cancelled, |_, _| {})
        .await?
        .into_iter()
        .filter(|f| {
            !existing_ids.contains(f.token.id.as_str())
                && !existing_keys.contains(&token_key(&f.token))
                && !existing_names.contains(&f.token.name.to_lowercase())
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scryfall::resolve::tests::{fake, sample_card};
    use serde_json::json;

    #[tokio::test]
    async fn from_english_printing_even_if_translated_lacks_them() {
        let mut api = fake();
        // Dragon Fodder en español, sin `all_parts` (como en Scryfall).
        api.cards.push(sample_card(json!({
            "id": "fodder-es", "name": "Dragon Fodder", "lang": "es", "set": "fdn",
            "collector_number": "535", "layout": "normal"
        })));
        let spanish = api.cards.last().cloned().unwrap();
        let no = AtomicBool::new(false);
        let f = tokens_of(&api, &[spanish], &no, |_, _| {}).await.unwrap();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].token.id, "goblin");
        assert_eq!(f[0].created_by, "Dragon Fodder");
    }

    #[tokio::test]
    async fn one_per_distinct_token() {
        let mut api = fake();
        // Otra carta que crea un Goblin igual, de otra colección.
        api.cards.push(sample_card(json!({
            "id": "goblin-2", "oracle_id": "o-goblin", "name": "Goblin", "lang": "en",
            "set": "tm21", "collector_number": "5", "layout": "token"
        })));
        for c in api.cards.iter_mut().filter(|c| c.id == "goblin") {
            c.oracle_id = Some("o-goblin".into());
        }
        api.cards.push(sample_card(json!({
            "id": "krenko", "name": "Krenko's Command", "lang": "en", "set": "m21",
            "collector_number": "152", "layout": "normal",
            "all_parts": [{"id": "goblin-2", "component": "token", "name": "Goblin"}]
        })));
        let cards: Vec<ScryCard> = api
            .cards
            .iter()
            .filter(|c| c.id == "fodder" || c.id == "krenko")
            .cloned()
            .collect();
        let no = AtomicBool::new(false);
        let f = tokens_of(&api, &cards, &no, |_, _| {}).await.unwrap();
        assert_eq!(f.len(), 1);
    }

    fn card_in_deck(source: proxy_core::model::CardSource, name: &str, kind: &str) -> DeckCard {
        DeckCard {
            id: name.into(),
            source,
            front: None,
            back: proxy_core::model::BackSpec::DeckDefault,
            edits: Default::default(),
            locked: false,
            meta: proxy_core::model::CardMeta {
                name: name.into(),
                type_line: Some(kind.into()),
                ..Default::default()
            },
            design: None,
            mark: None,
        }
    }

    #[tokio::test]
    async fn missing_ones_include_linked_custom_cards() {
        use proxy_core::model::CardSource;
        let api = fake();
        // Una propia vinculada a Dragon Fodder (inglesa, fuera de la caché).
        let deck = vec![card_in_deck(
            CardSource::Custom {
                scryfall_id: Some("fodder".into()),
                external: None,
            },
            "Dragon Fodder",
            "Sorcery",
        )];
        let no = AtomicBool::new(false);
        let f = missing_from_deck(&api, &deck, |_| None, &no).await.unwrap();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].token.id, "goblin");

        // Con el Goblin ya en el deck (como ficha de Scryfall), nada.
        let mut full = deck.clone();
        full.push(card_in_deck(
            CardSource::Token {
                scryfall_id: "goblin".into(),
            },
            "Goblin",
            "Token Creature — Goblin",
        ));
        assert!(missing_from_deck(&api, &full, |_| None, &no)
            .await
            .unwrap()
            .is_empty());

        // Ni con una ficha propia que se llama igual.
        let mut own = deck.clone();
        own.push(card_in_deck(
            CardSource::Custom {
                scryfall_id: None,
                external: None,
            },
            "Goblin",
            "Ficha de criatura — Trasgo",
        ));
        assert!(missing_from_deck(&api, &own, |_| None, &no)
            .await
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn uses_cache_before_scryfall() {
        use proxy_core::model::CardSource;
        let api = fake();
        let fodder = api.cards.iter().find(|c| c.id == "fodder").cloned();
        let deck = vec![card_in_deck(
            CardSource::Scryfall {
                scryfall_id: "fodder".into(),
            },
            "Dragon Fodder",
            "Sorcery",
        )];
        let no = AtomicBool::new(false);
        let f = missing_from_deck(&api, &deck, |_| fodder.clone(), &no)
            .await
            .unwrap();
        assert_eq!(f.len(), 1);
        // Solo la petición de la ficha.
        assert_eq!(*api.collections.lock().unwrap(), 1);
    }
}

/// Prueba en vivo con una copia de la base de datos: `PB_DB=<library.db>
/// PB_DECK=<nombre> cargo test --lib fichas_auto::en_vivo -- --ignored --nocapture`.
#[cfg(test)]
mod live_tests {
    use super::*;
    use crate::scryfall::cache;
    use crate::scryfall::client::Scryfall;
    use crate::store::{db::Db, decks};

    #[tokio::test]
    #[ignore]
    async fn tokens_of_a_real_deck() {
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join("copia.db");
        std::fs::copy(std::env::var("PB_DB").unwrap(), &copy).unwrap();
        let db = Db::open(&copy).unwrap();
        let name = std::env::var("PB_DECK").unwrap();
        let id = decks::list(&db)
            .unwrap()
            .into_iter()
            .find(|d| d.name == name)
            .unwrap()
            .id;
        let deck = decks::open(&db, &id).unwrap();
        let s = Scryfall::new().unwrap();
        let f = missing_from_deck(
            &s,
            &deck.cards,
            |id| cache::read(&db, id).ok().flatten().map(|(c, _)| c),
            &AtomicBool::new(false),
        )
        .await
        .unwrap();
        for x in &f {
            println!(
                "{} ({}) <- {}",
                x.token.name,
                x.token.type_line.as_deref().unwrap_or(""),
                x.created_by
            );
        }
    }
}
