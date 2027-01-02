//! **Data written by Tapete 4.1.1 still reads the same.** Every file in `compat-4.1/` was written
//! by the code whose formats had the 4.1.1 names, and `compat-4.1/expected/` holds the value each
//! one was read into (its `Debug` text). Rust identifiers do not change when stored names do, so a
//! member that stopped being read (and silently took its default) shows up as a difference.
//!
//! 🛑 These files are never regenerated: a newer version writes other names, and rewriting them
//! would throw the proof away.

use std::fmt::Debug;
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use table_engine::action::Event;
use table_engine::list::GameList;
use table_engine::matches::Match;
use table_engine::model::Game;
use table_engine::setup::{Config, TableDeck};
use table_engine::summary::GameSummary;
use table_engine::view::{TableView, ViewPatch};
use table_engine::{Log, UndoMode};

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/compat-4.1")
}

fn text(name: &str) -> String {
    std::fs::read_to_string(folder().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn read<T: DeserializeOwned>(name: &str) -> T {
    serde_json::from_str(&text(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

// Members renamed after the expected files were written: shown under the recorded name.
const RECORDED: [(&str, &str); 4] = [
    ("player_deck: ", "library_zone: "),
    ("coin_flips: ", "cast_count: "),
    ("non_targeting: ", "not_logged: "),
    ("being_viewed: ", "gaze: "),
];

// Members added after 4.1.1 (catalogues 10 and 11), with the value they have in anything 4.1.1 wrote:
// those lines did not exist then, so they are left out of what is compared. A different value
// would show as a difference.
const ADDED: [&str; 41] = [
    "step: None,",
    // Catalogue 20: a pause stops the clock of the turn.
    "clock: false,",
    // Catalogue 21: what is piled keeps what it has.
    "as_they_are: false,",
    "paused_at: None,",
    "paused_ms: 0,",
    "steps: false,",
    "reminder: None,",
    // Catalogue 11.
    "mana: [],",
    "controller: None,",
    "next_controllers: [],",
    // Catalogue 12: the combat assistance.
    "combat: false,",
    "combat_traits: [],",
    "grants: [],",
    "combat_effect: None,",
    "combat_effects: {},",
    "combat_effects: [],",
    "combat_deaths: [],",
    "combat: None,",
    // The shared commander tax (protocol 15).
    "shared_tax: false,",
    "shares_tax: false,",
    // Unidentified cards.
    "unidentified: false,",
    // Experimental cards, written by hand.
    "experimental: false,",
    // Catalogue 13: the linked effects.
    "linked: [],",
    "holds: [],",
    "offers: [],",
    "table_rules: [],",
    // Catalogue 16: who has dealt its combat damage.
    "dealt_damage: [],",
    // Catalogue 17: the paired creatures.
    "pairs: [],",
    "pair_text: None,",
    // Catalogue 18: the ghosts that fight (the variant, their board and what they do in an event).
    "ghosts: None,",
    "board: None,",
    // The ghosts that attack: what has been faced, its summary and who pays for a reaction.
    "faced: [],",
    "pressure: None,",
    "seat: None,",
    "paid: 0,",
    // Catalogue 19: the loyalty abilities.
    "loyalty_text: None,",
    "loyalty_used: false,",
    // And what the assistance counts by itself, and the groups by toughness.
    "given: [],",
    "min_toughness: None,",
    "max_toughness: None,",
    "power_or_toughness: false,",
];

fn check<T: Debug>(name: &str, value: &T) {
    // One member per line, without the indentation (it would be most of the file).
    let got: String = format!("{value:#?}")
        .lines()
        .map(str::trim_start)
        .filter(|l| !ADDED.contains(l))
        .map(|l| format!("{l}\n"))
        .collect();
    let got = RECORDED
        .iter()
        .fold(got, |text, (now, then)| text.replace(now, then));
    let path = folder().join("expected").join(format!("{name}.txt"));
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    if got != want {
        let line = got
            .lines()
            .zip(want.lines())
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        let from = line.saturating_sub(8);
        let around = |s: &str| s.lines().skip(from).take(16).collect::<Vec<_>>().join("\n");
        panic!(
            "{name} reads differently from line {line}\n--- now\n{}\n--- 4.1.1\n{}",
            around(&got),
            around(&want)
        );
    }
}

#[test]
fn the_catalogue_of_every_version_reads_the_same() {
    for v in 1..=8 {
        let path = format!("{}/tests/catalogo/v{v}.json", env!("CARGO_MANIFEST_DIR"));
        let events: Vec<Event> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        check(&format!("catalogue-v{v}"), &events);
    }
}

#[test]
fn whole_games_read_the_same_and_replay() {
    for name in ["game-duel", "game-teams", "game-solo"] {
        let initial: Game = read(&format!("{name}-initial.json"));
        let events: Vec<Event> = read(&format!("{name}-events.json"));
        let end: Game = read(&format!("{name}-end.json"));
        check(&format!("{name}-initial"), &initial);
        check(&format!("{name}-events"), &events);
        check(&format!("{name}-end"), &end);
        let log = Log::rebuild(initial, events, UndoMode::Unlimited).unwrap();
        // Replaying the old events with this engine ends in the same game.
        assert_eq!(log.game(), &end, "{name}");
    }
}

#[test]
fn views_and_patches_read_the_same() {
    let views: Vec<TableView> = read("views.json");
    check("views", &views);
    let patches: Vec<ViewPatch> = read("patches.json");
    check("patches", &patches);
}

#[test]
fn setups_decks_lists_matches_and_summaries_read_the_same() {
    check("configs", &read::<Vec<Config>>("configs.json"));
    check("table-decks", &read::<Vec<TableDeck>>("table-decks.json"));
    check("game-lists", &read::<Vec<GameList>>("game-lists.json"));
    check("matches", &read::<Vec<Match>>("matches.json"));
    check("summaries", &read::<Vec<GameSummary>>("summaries.json"));
}

#[test]
fn the_fingerprint_of_an_old_game_is_computed() {
    // Not stable across the renaming (it hashes the JSON), but host and guest of the same version
    // have to agree on it for a game read from an old file.
    let a: Game = read("game-duel-end.json");
    let b: Game = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
    assert_eq!(a, b);
    assert_eq!(table_engine::fingerprint(&a), table_engine::fingerprint(&b));
}

#[test]
fn every_variant_reads_the_same() {
    use table_engine::action::Action;
    use table_engine::death::Cause;
    use table_engine::format::{Format, Options, TeamMode};
    use table_engine::list::{ListCard, ListWarning};
    use table_engine::setup::TableSection;
    use table_engine::sparring::SparringReaction;

    check("every-actions", &read::<Vec<Action>>("every-actions.json"));
    check(
        "every-reactions",
        &read::<Vec<SparringReaction>>("every-reactions.json"),
    );
    check("every-game", &read::<Game>("every-game.json"));
    check("every-view", &read::<TableView>("every-view.json"));
    check("every-events", &read::<Vec<Event>>("every-events.json"));
    check("every-formats", &read::<Vec<Format>>("every-formats.json"));
    check("every-options", &read::<Vec<Options>>("every-options.json"));
    check(
        "every-team-modes",
        &read::<Vec<TeamMode>>("every-team-modes.json"),
    );
    check(
        "every-sections",
        &read::<Vec<TableSection>>("every-sections.json"),
    );
    check("every-causes", &read::<Vec<Cause>>("every-causes.json"));
    check(
        "every-warnings",
        &read::<Vec<ListWarning>>("every-warnings.json"),
    );
    check(
        "every-list-cards",
        &read::<Vec<ListCard>>("every-list-cards.json"),
    );
}

#[test]
fn the_embedded_ghost_cards_read_the_same() {
    check("ghost-cards", &table_engine::sparring::cards::all());
}
