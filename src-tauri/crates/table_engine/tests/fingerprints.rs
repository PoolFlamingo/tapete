//! **The fingerprint of a game does not change when a catalogue adds optional members.** The
//! fingerprint is the SHA-256 of the game's JSON, and host and guests compare it every 50 events:
//! a member added to `Game` (or to what it holds) must not be written while it has its default
//! value (`skip_serializing_if`), or a game saved before the change would hash differently.
//!
//! 🛑 The constants were computed with the code of 4.1.3, before catalogue 10 (the optional phases,
//! the reminders): they are never recomputed. If one stops matching, the change is wrong.

mod common;

use common::*;
use std::path::PathBuf;
use table_engine::model::Game;
use table_engine::{fingerprint, UndoMode};

fn fixture(name: &str) -> Game {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/compat-4.1")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

const FIXTURES: [(&str, &str); 7] = [
    ("game-duel-initial.json", "ce2ef66430d2b47d"),
    ("game-duel-end.json", "836465b2ee4b184f"),
    ("game-teams-initial.json", "7c5c9afdd156f3bd"),
    ("game-teams-end.json", "b7092a0636f0e357"),
    ("game-solo-initial.json", "24f999aec1446bfa"),
    ("game-solo-end.json", "5f348ac511d2a20d"),
    ("every-game.json", "4f44ba06583640ed"),
];

#[test]
fn the_fingerprint_of_the_games_written_by_4_1_is_the_same() {
    for (name, want) in FIXTURES {
        let got = fingerprint(&fixture(name));
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn the_fingerprint_of_a_new_game_is_the_same() {
    let (log, _) = started(2, UndoMode::Unlimited);
    let got = fingerprint(log.game());
    assert_eq!(got, "a4941639197db225", "a game that has just started");
    let solo = fingerprint(&game(1));
    assert_eq!(solo, "a7cb2d81a612ce7e", "a solo game before the mulligan");
}
