//! **The card lists the Commander brackets are worked out with**: Game Changers, mass land denial,
//! extra turns and what is banned. They come from Scryfall as lists, not from each card's saved
//! data, because the official rules change them all at once several times a year and the saved data
//! of a card is never asked for again by itself: a card would go on being (or not being) a Game
//! Changer for good. Nor are they read from the rules text: of the hundred or so cards that deny
//! lands en masse, the text patterns only caught a quarter.
//!
//! The app ships with the lists (`assets/bracket-lists.json`), so it works without a network, and
//! renews them **once a week** in the background: four searches, through the client's slow limiter,
//! apart from the prices. They are kept in `app_settings`; the newest of the two is used.

use std::collections::HashSet;
use std::sync::atomic::{AtomicI64, Ordering};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use super::client::CardApi;
use super::price_basis;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::db::Db;
use crate::store::settings;

const KEY: &str = "scryfall.bracketLists";
const BUILT_IN: &str = include_str!("../../assets/bracket-lists.json");
const EXPIRES_AFTER_MS: i64 = 7 * 24 * 60 * 60 * 1000;
/// After a failed try (no network, Scryfall's limit).
const RETRY_AFTER_MS: i64 = 60 * 60 * 1000;
/// More than any list has: a search stops at 175 cards, and a list cut there would be wrong.
const CAP: usize = 175;

/// The Game Changers of the official «Permanent Fast Mana» category, which count apart. Scryfall
/// does not tell them: they are the ones of Wizards' announcement of 14 December 2026, to be looked
/// at again with each bracket update.
const FAST_MANA: [&str; 12] = [
    "Ancient Tomb",
    "Chrome Mox",
    "Gaea's Cradle",
    "Gemstone Caverns",
    "Grim Monolith",
    "Lion's Eye Diamond",
    "Mana Vault",
    "Mishra's Workshop",
    "Mox Amber",
    "Mox Diamond",
    "Mox Opal",
    "Serra's Sanctum",
];

/// The searches. Those of land denial and extra turns are Scryfall's community tags, without
/// planeswalkers: they only do it with their last ability (Liliana of the Veil), and the official
/// definition is of cards that do it regularly. Nor the two that give no extra turn to whoever
/// plays them.
const GAME_CHANGERS: &str = "is:gamechanger";
const LAND_DENIAL: &str = "otag:mass-land-denial -t:planeswalker";
const EXTRA_TURNS: &str =
    "otag:extra-turn -t:planeswalker -!\"Ugin's Nexus\" -!\"Emrakul, the Promised End\"";
const BANNED: &str = "banned:commander";

/// Cards by their English name (whole, «A // B»).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BracketLists {
    /// When they were got (ms).
    pub as_of: i64,
    pub game_changers: HashSet<String>,
    pub land_denial: HashSet<String>,
    pub extra_turns: HashSet<String>,
    pub banned_in_commander: HashSet<String>,
}

impl BracketLists {
    /// A Game Changer that is permanent fast mana.
    pub fn is_fast_mana(&self, name: &str) -> bool {
        self.game_changers.contains(name) && FAST_MANA.contains(&name)
    }
}

/// The lists to use: those saved or, if the app brings newer ones, the app's.
pub fn read(db: &Db) -> AppResult<BracketLists> {
    let built_in: BracketLists = serde_json::from_str(BUILT_IN)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    let saved = settings::get(db, KEY)?.and_then(|s| serde_json::from_str::<BracketLists>(&s).ok());
    Ok(match saved {
        Some(s) if s.as_of > built_in.as_of => s,
        _ => built_in,
    })
}

/// Asks for the four lists. All or nothing: an empty one (a tag Scryfall renamed) or one cut at the
/// cap would say that decks are in a lower bracket than they are.
async fn fetch<A: CardApi>(api: &A) -> AppResult<BracketLists> {
    let mut lists = Vec::with_capacity(4);
    for q in [GAME_CHANGERS, LAND_DENIAL, EXTRA_TURNS, BANNED] {
        let names: HashSet<String> = api
            .search(q, false, CAP)
            .await?
            .into_iter()
            .map(|c| c.name)
            .collect();
        if names.is_empty() || names.len() >= CAP {
            return Err(AppError::new(ErrorCode::NotFound).with("list", q));
        }
        lists.push(names);
    }
    let mut lists = lists.into_iter();
    let mut next = || lists.next().unwrap_or_default();
    Ok(BracketLists {
        as_of: crate::store::now_ms(),
        game_changers: next(),
        land_denial: next(),
        extra_turns: next(),
        banned_in_commander: next(),
    })
}

fn save(db: &Db, lists: &BracketLists) -> AppResult<()> {
    let json = serde_json::to_string(lists)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    settings::set(db, KEY, &json)?;
    // The library's details carry the bracket: they are counted again.
    price_basis::bump_generation();
    Ok(())
}

/// Renews the lists in the background if they are more than a week old. `brackets://updated` tells
/// the screen when they change.
pub fn refresh_if_old(app: &AppHandle) {
    static LAST_TRY: AtomicI64 = AtomicI64::new(0);
    let state = app.state::<AppState>();
    let now = crate::store::now_ms();
    let old = read(&state.db).is_ok_and(|l| now - l.as_of >= EXPIRES_AFTER_MS);
    if !old || now - LAST_TRY.load(Ordering::SeqCst) < RETRY_AFTER_MS {
        return;
    }
    LAST_TRY.store(now, Ordering::SeqCst);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let saved = match fetch(state.scryfall.as_ref()).await {
            Ok(lists) => save(&state.db, &lists),
            Err(e) => Err(e),
        };
        match saved {
            Ok(()) => {
                let _ = app.emit("brackets://updated", ());
            }
            Err(e) => tracing::warn!(code = ?e.code, "bracket lists not renewed"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scryfall::models::{Collection, Identifier, ScryCard};

    /// A Scryfall that gives these names to every search, or none to the one that says `empty`.
    struct Api {
        names: usize,
        empty: &'static str,
    }

    impl CardApi for Api {
        async fn collection(&self, _: &[Identifier]) -> AppResult<Collection> {
            Err(AppError::new(ErrorCode::Network))
        }
        async fn card(&self, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn card_lang(&self, _: &str, _: &str, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn search(&self, q: &str, _: bool, limit: usize) -> AppResult<Vec<ScryCard>> {
            let n = if q == self.empty { 0 } else { self.names };
            Ok((0..n.min(limit))
                .map(|i| ScryCard {
                    name: format!("{q} {i}"),
                    ..ScryCard::default()
                })
                .collect())
        }
        async fn download(&self, _: &str) -> AppResult<Vec<u8>> {
            Err(AppError::new(ErrorCode::Network))
        }
    }

    #[test]
    fn the_built_in_lists_follow_the_current_rules() {
        let l = read(&Db::in_memory().unwrap()).unwrap();
        // Every fast mana one is a Game Changer (if not, the category has changed).
        for n in FAST_MANA {
            assert!(l.is_fast_mana(n), "{n}");
        }
        assert!(l.game_changers.contains("Rhystic Study") && !l.is_fast_mana("Rhystic Study"));
        // Sol Ring is neither, on purpose.
        assert!(!l.game_changers.contains("Sol Ring"));
        for n in [
            "Armageddon",
            "Ruination",
            "Sunder",
            "Winter Orb",
            "Blood Moon",
            "Cataclysm",
        ] {
            assert!(l.land_denial.contains(n), "{n}");
        }
        assert!(!l.land_denial.contains("Liliana of the Veil"));
        assert!(l.extra_turns.contains("Time Warp"));
        assert!(l.banned_in_commander.contains("Primeval Titan"));
        assert!(!l.banned_in_commander.contains("Griselbrand"));
    }

    #[tokio::test]
    async fn renewed_lists_win_until_the_app_brings_newer_ones() {
        let db = Db::in_memory().unwrap();
        let fresh = fetch(&Api {
            names: 3,
            empty: "",
        })
        .await
        .unwrap();
        assert!(fresh.game_changers.contains("is:gamechanger 0"));
        assert!(fresh.banned_in_commander.contains("banned:commander 2"));
        save(&db, &fresh).unwrap();
        assert_eq!(read(&db).unwrap(), fresh);
        save(&db, &BracketLists { as_of: 1, ..fresh }).unwrap();
        assert!(read(&db).unwrap().game_changers.contains("Rhystic Study"));
    }

    #[tokio::test]
    async fn an_empty_or_cut_list_is_not_believed() {
        assert!(fetch(&Api {
            names: 3,
            empty: LAND_DENIAL
        })
        .await
        .is_err());
        assert!(fetch(&Api {
            names: 500,
            empty: ""
        })
        .await
        .is_err());
    }
}
