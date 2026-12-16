//! **The combos of the decks**, for their Commander bracket (`tapete_core::stats::combos` says what
//! each one means).
//!
//! They come from Commander Spellbook through the Tapete server, which keeps them up to date and
//! answers for every app; only if it does not answer is Commander Spellbook asked, for that deck
//! (`client`). 🛑 What goes out are the identifiers of the cards and which ones lead the deck:
//! never its name, nor anything of the person. It can be turned off.
//!
//! No screen waits for them: the statistics count with what is saved (`store::combos`), queue what
//! is missing (`queue`) and count again when `combos://updated` arrives. What is saved is good until
//! the server renews it, at 00:00 UTC.

pub mod client;
pub mod queue;

use std::collections::HashSet;

use sha2::{Digest, Sha256};
use table_engine::list::GameList;
use table_engine::setup::{table_sections, TableSection};
use tapete_core::stats::combos::{CombosState, DeckCombos};
use tapete_core::stats::StatInput;

use crate::error::AppResult;
use crate::store::db::Db;
use crate::store::{combos as saved, decks, game_lists, settings};
use queue::ComboQueue;

/// What the server and Commander Spellbook accept in one request.
const MAX_CARDS: usize = 600;
const MAX_COMMANDERS: usize = 12;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// The library asks for those of every deck: those of a few days ago are good enough for it.
const LIBRARY_KEEPS_MS: i64 = 7 * DAY_MS;
const ONLINE: &str = "combos.online";

/// What is asked: the oracle ids, sorted and without repeats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub cards: Vec<String>,
    pub commanders: Vec<String>,
}

impl Question {
    /// `None` without any card that can be asked for, or with more than fit.
    pub fn of(input: &[StatInput]) -> Option<Question> {
        let ids = |only_commanders: bool| -> Vec<String> {
            let mut v: Vec<String> = input
                .iter()
                .filter(|c| !c.is_token && (c.is_commander || !only_commanders))
                .filter_map(|c| c.oracle_id.clone())
                .collect();
            v.sort();
            v.dedup();
            v
        };
        let q = Question {
            cards: ids(false),
            commanders: ids(true),
        };
        let fits = (1..=MAX_CARDS).contains(&q.cards.len()) && q.commanders.len() <= MAX_COMMANDERS;
        fits.then_some(q)
    }

    /// The same for two decks with the same cards and commanders.
    pub fn fingerprint(&self) -> String {
        let mut h = Sha256::new();
        for part in [&self.cards, &self.commanders] {
            for id in part {
                h.update(id.as_bytes());
                h.update([0]);
            }
            h.update([1]);
        }
        h.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// Who asks for the combos of a deck, and how much of a hurry there is.
#[derive(Default)]
pub struct Ask<'a> {
    /// The saved deck (its combos that are not meant).
    pub deck: Option<&'a str>,
    /// The copies that lead it.
    pub commanders: HashSet<String>,
    /// Where to ask for those that are missing; `None`: only what is saved.
    pub queue: Option<&'a ComboQueue>,
    /// The library: without hurry, and only to our server.
    pub in_background: bool,
    /// The person asked to look again.
    pub refresh: bool,
}

/// What is known of the combos of these cards.
#[derive(Debug, Default)]
pub struct Known {
    pub combos: DeckCombos,
    pub as_of: Option<String>,
    /// They are being asked for right now.
    pub pending: bool,
}

/// 00:00 UTC of this day: when the server renews them.
fn last_renewal(now: i64) -> i64 {
    now - now.rem_euclid(DAY_MS)
}

/// What is saved, queueing what is missing.
pub fn look(db: &Db, input: &[StatInput], ask: &Ask) -> AppResult<Known> {
    let dismissed: HashSet<String> = match ask.deck {
        Some(d) => saved::dismissed(db, d)?.into_iter().collect(),
        None => HashSet::new(),
    };
    let Some(question) = Question::of(input) else {
        return Ok(Known {
            combos: DeckCombos {
                dismissed,
                ..DeckCombos::default()
            },
            ..Known::default()
        });
    };
    let fingerprint = question.fingerprint();
    let found = saved::read(db, &fingerprint)?;
    let now = crate::store::now_ms();
    let is_new = |since: i64| found.as_ref().is_some_and(|s| s.fetched_at >= since);
    let fresh = is_new(last_renewal(now));
    let enough = if ask.in_background {
        is_new(now - LIBRARY_KEEPS_MS)
    } else {
        fresh
    };
    let pending = match ask.queue {
        Some(q) if is_online(db)? => {
            if !enough || ask.refresh {
                q.enqueue(
                    &fingerprint,
                    question,
                    ask.deck,
                    ask.in_background,
                    ask.refresh,
                );
            }
            q.is_pending(&fingerprint)
        }
        _ => false,
    };
    let state = match &found {
        None => CombosState::Unchecked,
        Some(_) if fresh => CombosState::Fresh,
        Some(_) => CombosState::Old,
    };
    let (list, as_of) = found.map(|s| (s.combos, s.as_of)).unwrap_or_default();
    Ok(Known {
        combos: DeckCombos {
            state,
            list,
            dismissed,
        },
        as_of,
        pending,
    })
}

/// Looking for combos on the internet is on unless the person turns it off.
pub fn is_online(db: &Db) -> AppResult<bool> {
    Ok(settings::get(db, ONLINE)?.as_deref() != Some("0"))
}

pub fn set_online(db: &Db, online: bool) -> AppResult<()> {
    settings::set(db, ONLINE, if online { "1" } else { "0" })
}

/// The copies that lead a whole deck: those its written list says and, if it does not, those of its
/// game lists, as long as they all agree.
pub fn leaders(db: &Db, deck: &tapete_core::model::Deck) -> AppResult<HashSet<String>> {
    let written: HashSet<String> = table_sections(deck, None)
        .into_iter()
        .filter(|(_, s)| *s == TableSection::Commander)
        .map(|(c, _)| c.id.clone())
        .collect();
    if !written.is_empty() {
        return Ok(written);
    }
    let of = |l: &GameList| l.commanders.iter().cloned().collect::<HashSet<String>>();
    let lists = game_lists::of_deck(db, &deck.id)?;
    let mut led = lists.iter().map(of).filter(|c| !c.is_empty());
    let first = led.next().unwrap_or_default();
    Ok(if led.all(|c| c == first) {
        first
    } else {
        HashSet::new()
    })
}

/// Like `leaders`, of a deck by its id (none if it is not saved).
pub fn leaders_of(db: &Db, deck: &str) -> AppResult<HashSet<String>> {
    match decks::open(db, deck) {
        Ok(d) => leaders(db, &d),
        Err(_) => Ok(HashSet::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tapete_core::stats::combos::DeckCombo;

    fn card(id: &str, leads: bool) -> StatInput {
        StatInput {
            id: format!("copy-{id}"),
            name: id.into(),
            oracle_id: Some(id.into()),
            is_commander: leads,
            ..StatInput::default()
        }
    }

    #[test]
    fn the_same_cards_are_the_same_question() {
        let a = Question::of(&[card("b", false), card("a", true), card("b", false)]).unwrap();
        assert_eq!(a.cards, ["a", "b"]);
        assert_eq!(a.commanders, ["a"]);
        let b = Question::of(&[card("a", true), card("b", false)]).unwrap();
        assert_eq!(a.fingerprint(), b.fingerprint());
        // Who leads it matters.
        let c = Question::of(&[card("a", false), card("b", true)]).unwrap();
        assert_ne!(a.fingerprint(), c.fingerprint());
        // Tokens and cards without data are not asked for.
        let token = StatInput {
            is_token: true,
            ..card("t", false)
        };
        assert!(Question::of(&[token, StatInput::default()]).is_none());
        let many: Vec<StatInput> = (0..601).map(|i| card(&format!("c{i}"), false)).collect();
        assert!(Question::of(&many).is_none());
    }

    #[test]
    fn counts_with_what_is_saved_and_asks_for_the_rest() {
        let db = Db::in_memory().unwrap();
        let input = [card("a", false), card("b", false)];
        let queue = ComboQueue::default();
        let ask = |in_background| Ask {
            queue: Some(&queue),
            in_background,
            ..Ask::default()
        };
        let k = look(&db, &input, &ask(false)).unwrap();
        assert_eq!((k.combos.state, k.pending), (CombosState::Unchecked, true));

        let fp = Question::of(&input).unwrap().fingerprint();
        let save = |fetched_at| {
            let s = saved::Saved {
                combos: vec![DeckCombo::default()],
                as_of: None,
                fetched_at,
            };
            saved::save(&db, &fp, &s).unwrap();
        };
        let now = crate::store::now_ms();
        save(now);
        let fresh = ComboQueue::default();
        let look_with = |q: &ComboQueue, in_background, refresh| {
            let k = look(
                &db,
                &input,
                &Ask {
                    queue: Some(q),
                    in_background,
                    refresh,
                    ..Ask::default()
                },
            )
            .unwrap();
            (k.combos.state, k.combos.list.len(), k.pending)
        };
        assert_eq!(
            look_with(&fresh, false, false),
            (CombosState::Fresh, 1, false)
        );
        // Those of yesterday count while they are asked for again; the library keeps them a week.
        save(last_renewal(now) - 1);
        assert_eq!(look_with(&fresh, true, false), (CombosState::Old, 1, false));
        assert_eq!(look_with(&fresh, false, false), (CombosState::Old, 1, true));

        // Turned off: nothing is asked for, not even by hand.
        set_online(&db, false).unwrap();
        let off = ComboQueue::default();
        assert_eq!(look_with(&off, false, true), (CombosState::Old, 1, false));
        assert_eq!(off.len(), 0);
    }

    #[test]
    fn the_renewal_is_at_midnight_utc() {
        // 2026-12-16 20:11:21 UTC.
        assert_eq!(last_renewal(1_797_451_881_000), 1_797_379_200_000);
        assert_eq!(last_renewal(1_797_379_200_000), 1_797_379_200_000);
    }
}
