//! **The tokens some cards create, and the helper cards they need** (`all_parts`), for "Add tokens
//! automatically" when resolving the list and for "Detect tokens" in an already made deck.
//!
//! Scryfall marks as `component == "token"` only what is a token in the rules. The rest of what a
//! deck needs on the table comes as `combo_piece`, mixed with real cards (Frodo gives Sam and The
//! Ring): The Ring, The Monarch, the Initiative and the dungeons, City's Blessing, Day // Night,
//! emblems, energy, radiation… They are told apart by their type (`is_helper`).
//!
//! Scryfall only gives complete `all_parts` in the **English** printing: in translated ones it
//! comes empty or partial (2026-10-19: *Printlifter Ooze* in German, French, Italian or Japanese
//! does not bring its Ooze; neither do Lathliss's dragons in Spanish). So for every card that is
//! not in English, the parts of its English one are requested.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use tapete_core::model::{is_game_piece, DeckCard};

use super::client::CardApi;
use super::models::{Identifier, ScryCard};
use crate::design::draft::linked_scryfall_id;
use crate::error::{AppError, AppResult, ErrorCode};

const BATCH: usize = 75;

/// A token and the card that creates it (the first one seen).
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

/// Is it a helper card that is used while playing? Those that only remind of a rule or stand for a
/// card kept face down or apart, no: the card itself is what is on the table.
fn is_helper(name: &str, type_line: &str) -> bool {
    const REMINDERS: [&str; 3] = ["On an Adventure", "Foretell", "Plot"];
    is_game_piece(None, Some(type_line))
        && !type_line.to_lowercase().contains("token")
        && !REMINDERS.contains(&name)
        && !name.contains("Checklist")
}

/// What has to be asked for of a card: its tokens and its helper cards.
struct Part {
    id: String,
    created_by: String,
    /// A part saved in the cache before its type was read: it is only known whether it goes in when
    /// the card arrives.
    doubtful: bool,
}

fn parts_of(c: &ScryCard) -> impl Iterator<Item = Part> + '_ {
    c.all_parts.iter().filter(|p| p.id != c.id).filter_map(|p| {
        let doubtful = match (p.component.as_str(), p.type_line.as_deref()) {
            ("token", _) => false,
            ("combo_piece", Some(t)) if is_helper(&p.name, t) => false,
            ("combo_piece", None) => true,
            _ => return None,
        };
        Some(Part {
            id: p.id.clone(),
            created_by: c.name.clone(),
            doubtful,
        })
    })
}

/// What makes two tokens "the same" even if they are from different sets: their Oracle text (or,
/// without it, name, type and P/T).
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

/// The tokens `cards` create, one per distinct token, in the order they appear. Cards that are not
/// in English are looked up in their English printing. `on_progress(done, total)` goes by batches.
pub async fn tokens_of<A: CardApi>(
    api: &A,
    cards: &[ScryCard],
    cancelled: &AtomicBool,
    mut progress: impl FnMut(u32, u32) + Send,
) -> AppResult<Vec<FoundToken>> {
    // 1. The ids of the tokens, with who creates them.
    let mut ids: Vec<Part> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut record = |c: &ScryCard, ids: &mut Vec<Part>| {
        ids.extend(parts_of(c).filter(|p| seen.insert(p.id.clone())));
    };
    let mut english: Vec<String> = Vec::new();
    let mut requested: HashSet<String> = HashSet::new();
    for c in cards {
        if c.lang.is_empty() || c.lang == "en" {
            record(c, &mut ids);
        } else {
            // The ones it already has, in case the English one does not show up.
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

    // 2. The tokens, in the requested order; one per distinct token.
    let mut tokens: Vec<FoundToken> = Vec::new();
    let mut keys: HashSet<String> = HashSet::new();
    let mut asked = 0;
    while asked < ids.len() {
        check(cancelled)?;
        let end = ids.len().min(asked + BATCH);
        let to_request: Vec<Identifier> = ids[asked..end]
            .iter()
            .map(|p| Identifier::Id { id: p.id.clone() })
            .collect();
        let r = api.collection(&to_request).await?;
        // The rooms of a dungeon create tokens as well (a Skeleton, The Atropal).
        let mut from_dungeons: Vec<Part> = Vec::new();
        for p in &ids[asked..end] {
            let Some(t) = r.data.iter().find(|t| t.id == p.id) else {
                continue;
            };
            let kind = t.type_line.as_deref().unwrap_or("");
            if p.doubtful && !is_helper(&t.name, kind) {
                continue;
            }
            if keys.insert(token_key(t)) {
                if kind.starts_with("Dungeon") {
                    record(t, &mut from_dungeons);
                }
                tokens.push(FoundToken {
                    token: t.clone(),
                    created_by: p.created_by.clone(),
                });
            }
        }
        ids.extend(from_dungeons);
        asked = end;
        made += 1;
        progress(made.min(total), total);
    }
    Ok(tokens)
}

/// **The tokens missing from an already made deck**: those its cards create (Scryfall or linked
/// custom ones) and that the deck does not have yet, neither with the same id, nor the same token
/// from another set, nor a token with the same name (custom too: a linked or hand-made "Treasure").
/// `from_cache`: the card from the local cache, so as not to request what is already there.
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
    // The cards: from the cache or, if they are not there, from Scryfall in batches.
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

    // What there already is: ids, the same token from another set and token names.
    let existing_ids: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let existing_keys: HashSet<String> = cards
        .iter()
        .filter(|c| is_game_piece(Some(&c.layout), c.type_line.as_deref()))
        .map(token_key)
        .collect();
    let existing_names: HashSet<String> = deck
        .iter()
        .filter(|c| c.is_game_piece())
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
        // Dragon Fodder in Spanish, without `all_parts` (as in Scryfall).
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
        // Another card that creates an identical Goblin, from another set.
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

    /// A card and what it brings, as Scryfall gives it.
    fn with_helpers() -> crate::scryfall::resolve::tests::Fake {
        let mut api = fake();
        for v in [
            json!({"id": "frodo", "name": "Frodo, Adventurous Hobbit", "lang": "en", "set": "ltc",
                "collector_number": "2", "layout": "normal", "all_parts": [
                {"id": "sam", "component": "combo_piece", "name": "Sam, Loyal Attendant",
                 "type_line": "Legendary Creature — Halfling Peasant"},
                {"id": "ring", "component": "combo_piece",
                 "name": "The Ring // The Ring Tempts You", "type_line": "Emblem // Card"}]}),
            json!({"id": "ring", "oracle_id": "o-ring", "name": "The Ring // The Ring Tempts You",
                "lang": "en", "set": "tltr", "collector_number": "H13",
                "layout": "double_faced_token", "type_line": "Emblem // Card"}),
            json!({"id": "sam", "name": "Sam, Loyal Attendant", "lang": "en", "set": "ltc",
                "collector_number": "7", "layout": "normal",
                "type_line": "Legendary Creature — Halfling Peasant"}),
            json!({"id": "giant", "name": "Bonecrusher Giant", "lang": "en", "set": "eld",
                "collector_number": "115", "layout": "adventure", "all_parts": [
                {"id": "adventure", "component": "combo_piece", "name": "On an Adventure",
                 "type_line": "Card"},
                {"id": "monarch", "component": "combo_piece", "name": "The Monarch",
                 "type_line": "Card"},
                {"id": "undercity", "component": "combo_piece",
                 "name": "Undercity // The Initiative", "type_line": "Dungeon — Undercity // Card"}]}),
            json!({"id": "adventure", "name": "On an Adventure", "lang": "en", "layout": "token",
                "type_line": "Card"}),
            json!({"id": "monarch", "name": "The Monarch", "lang": "en", "layout": "token",
                "type_line": "Card"}),
            json!({"id": "undercity", "name": "Undercity // The Initiative", "lang": "en",
                "layout": "double_faced_token", "type_line": "Dungeon — Undercity // Card",
                "all_parts": [
                {"id": "skeleton", "component": "token", "name": "Skeleton",
                 "type_line": "Token Creature — Skeleton"},
                {"id": "giant", "component": "combo_piece", "name": "Bonecrusher Giant",
                 "type_line": "Creature — Giant"}]}),
            json!({"id": "skeleton", "name": "Skeleton", "lang": "en", "layout": "token",
                "type_line": "Token Creature — Skeleton"}),
        ] {
            api.cards.push(sample_card(v));
        }
        api
    }

    async fn found(api: &crate::scryfall::resolve::tests::Fake, id: &str) -> Vec<String> {
        let card = api.cards.iter().find(|c| c.id == id).cloned().unwrap();
        let no = AtomicBool::new(false);
        let f = tokens_of(api, &[card], &no, |_, _| {}).await.unwrap();
        f.into_iter().map(|f| f.token.id).collect()
    }

    #[tokio::test]
    async fn the_ring_comes_with_frodo_but_sam_does_not() {
        assert_eq!(found(&with_helpers(), "frodo").await, ["ring"]);
    }

    #[tokio::test]
    async fn a_part_cached_without_its_type_is_looked_at_when_it_arrives() {
        let mut api = with_helpers();
        for c in &mut api.cards {
            for p in &mut c.all_parts {
                p.type_line = None;
            }
        }
        assert_eq!(found(&api, "frodo").await, ["ring"]);
    }

    #[tokio::test]
    async fn helpers_with_the_tokens_of_a_dungeon_and_without_reminders() {
        let f = found(&with_helpers(), "giant").await;
        assert_eq!(f, ["monarch", "undercity", "skeleton"]);
    }

    /// Against the real Scryfall: `cargo test -- --ignored helpers_live`.
    #[tokio::test]
    #[ignore]
    async fn helpers_live() {
        let api = crate::scryfall::client::Scryfall::new().unwrap();
        for (name, expected) in [
            (
                "Frodo, Adventurous Hobbit",
                &["The Ring // The Ring Tempts You"][..],
            ),
            ("Palace Jailer", &["The Monarch"]),
            ("Wayward Swordtooth", &["City's Blessing"]),
            ("Tovolar, Dire Overlord", &["Day // Night"]),
            (
                "Teferi, Hero of Dominaria",
                &["Teferi, Hero of Dominaria Emblem"],
            ),
            (
                "White Plume Adventurer",
                &["Undercity // The Initiative", "Treasure", "Skeleton"],
            ),
            ("Bonecrusher Giant", &[]),
            ("Command Tower", &[]),
        ] {
            let id = Identifier::Name { name: name.into() };
            let card = api.collection(&[id]).await.unwrap().data;
            let no = AtomicBool::new(false);
            let f = tokens_of(&api, &card, &no, |_, _| {}).await.unwrap();
            let names: Vec<&str> = f.iter().map(|f| f.token.name.as_str()).collect();
            assert_eq!(names, expected, "{name}");
        }
    }

    fn card_in_deck(source: tapete_core::model::CardSource, name: &str, kind: &str) -> DeckCard {
        DeckCard {
            id: name.into(),
            source,
            front: None,
            back: tapete_core::model::BackSpec::DeckDefault,
            edits: Default::default(),
            locked: false,
            meta: tapete_core::model::CardMeta {
                name: name.into(),
                type_line: Some(kind.into()),
                ..Default::default()
            },
            design: None,
            mark: None,
            own_data: None,
        }
    }

    #[tokio::test]
    async fn missing_ones_include_linked_custom_cards() {
        use tapete_core::model::CardSource;
        let api = fake();
        // A custom one linked to Dragon Fodder (English, not in the cache).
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

        // With the Goblin already in the deck (as a Scryfall token), nothing.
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

        // Nor with a custom token with the same name.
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
        use tapete_core::model::CardSource;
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
        // Only the token request.
        assert_eq!(*api.collections.lock().unwrap(), 1);
    }
}

/// Live test with a copy of the database: `TAPETE_DB=<library.db> TAPETE_DECK=<name> cargo test --lib
/// auto_tokens::live_tests -- --ignored --nocapture`.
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
        std::fs::copy(std::env::var("TAPETE_DB").unwrap(), &copy).unwrap();
        let db = Db::open(&copy).unwrap();
        let name = std::env::var("TAPETE_DECK").unwrap();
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
