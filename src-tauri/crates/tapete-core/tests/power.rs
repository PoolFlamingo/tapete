//! The score and the clock of real decks. The figures of `stats/power.rs` are set with them: the
//! average decks EDHREC gives for each bracket, preconstructed ones (MTGJSON) and the app's sample
//! decks, with Scryfall's data and Commander Spellbook's combos of 16 December 2026.

use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;
use tapete_core::stats::combos::{CombosState, DeckCombo, DeckCombos};
use tapete_core::stats::power::{report, BracketReport};
use tapete_core::stats::StatInput;

/// A card's data, without what is empty.
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct CardData {
    name: String,
    oracle_id: Option<String>,
    cmc: Option<f64>,
    mana_cost: Option<String>,
    type_line: Option<String>,
    oracle_text: String,
    keywords: Vec<String>,
    produced_mana: Vec<String>,
    power: Option<String>,
    toughness: Option<String>,
    game_changer: bool,
    fast_mana: bool,
    land_denial: bool,
    extra_turn: bool,
}

#[derive(Deserialize)]
struct Deck {
    name: String,
    commanders: Vec<String>,
    cards: BTreeMap<String, u32>,
    combos: Vec<DeckCombo>,
}

#[derive(Deserialize)]
struct Data {
    decks: Vec<Deck>,
    cards: HashMap<String, CardData>,
}

fn data() -> Data {
    let path = std::env::var("TAPETE_POWER_DECKS")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/power.json").into());
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

impl Data {
    fn input(&self, d: &Deck) -> (Vec<StatInput>, DeckCombos) {
        let card = |name: &String, is_commander: bool| {
            let c = self.cards[name].clone();
            StatInput {
                id: name.clone(),
                name: c.name,
                oracle_id: c.oracle_id,
                is_commander,
                cmc: c.cmc,
                mana_cost: c.mana_cost,
                type_line: c.type_line,
                oracle_text: c.oracle_text,
                keywords: c.keywords,
                produced_mana: c.produced_mana,
                power: c.power,
                toughness: c.toughness,
                game_changer: c.game_changer,
                fast_mana: c.fast_mana,
                land_denial: c.land_denial,
                extra_turn: c.extra_turn,
                legalities: BTreeMap::from([("commander".to_string(), "legal".to_string())]),
                ..StatInput::default()
            }
        };
        let mut v: Vec<StatInput> = d.commanders.iter().map(|n| card(n, true)).collect();
        for (n, k) in &d.cards {
            v.extend((0..*k).map(|_| card(n, false)));
        }
        let combos = DeckCombos {
            state: CombosState::Fresh,
            list: d.combos.clone(),
            ..DeckCombos::default()
        };
        (v, combos)
    }

    fn reports(&self) -> Vec<(&str, BracketReport)> {
        self.decks
            .iter()
            .map(|d| {
                let (v, c) = self.input(d);
                (d.name.as_str(), report(&v, &c).unwrap())
            })
            .collect()
    }
}

/// To look at the figures while setting them: `cargo test -p tapete-core --release --test power --
/// --ignored --nocapture` (`TAPETE_POWER_DECKS` reads another file of decks).
#[test]
#[ignore]
fn table() {
    for (name, r) in data().reports() {
        let c = &r.clock;
        let parts: Vec<String> = r
            .parts
            .iter()
            .map(|p| format!("{:?} {:.1}", p.part, p.score))
            .collect();
        let by: Vec<String> = c
            .wins_by
            .iter()
            .map(|w| format!("{:?} {:.0}%", w.by, w.share * 100.0))
            .collect();
        println!(
            "{name:38} B{} plays {} {:4.1} ±{:.1} {:?} T{:?}/{:?} fast {:?} loop {:?} [{}] [{}]",
            r.level,
            r.plays_like,
            r.score,
            r.margin,
            r.confidence,
            c.first_out.unwrap_or(99),
            c.table_out.unwrap_or(99),
            c.first_out_fast.unwrap_or(99),
            c.loop_ready.unwrap_or(99),
            parts.join(", "),
            by.join(", ")
        );
    }
}

const EXPECTED: [(&str, f64, u8); 22] = [
    ("sample/bat_night", 3.6, 3),
    ("sample/goblin_horde", 5.8, 5),
    ("sample/cat_king", 5.9, 2),
    ("sample/squirrel_draw", 3.7, 2),
    ("sample/drake_spells", 4.3, 3),
    ("sample/rabbit_gifts", 3.7, 4),
    ("sample/squirrel_army", 6.0, 4),
    ("sample/raccoon_bard", 4.4, 2),
    ("sample/dragon_draw", 6.3, 4),
    ("sample/tiefling_exile", 4.4, 3),
    ("cedh/kinnan-bonder-prodigy", 7.3, 5),
    ("core/kinnan-bonder-prodigy", 7.2, 4),
    ("cedh/najeela-the-blade-blossom", 8.9, 5),
    ("core/najeela-the-blade-blossom", 5.6, 4),
    ("cedh/magda-brazen-outlaw", 7.9, 5),
    ("core/magda-brazen-outlaw", 6.3, 2),
    ("optimized/arcades-the-strategist", 6.1, 5),
    ("core/arcades-the-strategist", 5.4, 4),
    ("precon/WretchedRanks_FDC", 5.3, 2),
    ("precon/ReignOfDragons_FDC", 5.3, 2),
    ("precon/KeenEngineering_FDC", 3.8, 2),
    ("precon/KlingonFury_TRC", 4.2, 2),
];

/// The score of each deck. If one moves more than this without meaning to, something changed in how
/// the cards are read or played.
#[test]
fn the_scores_stay_where_they_were_set() {
    let data = data();
    let reports = data.reports();
    assert_eq!(reports.len(), EXPECTED.len());
    for ((name, r), (n, score, level)) in reports.iter().zip(EXPECTED) {
        assert_eq!(*name, n);
        assert!(
            (r.score - score).abs() <= 0.3,
            "{name}: {} and it was {score}",
            r.score
        );
        assert_eq!(r.level, level, "{name}");
    }
}

#[test]
fn each_kind_of_deck_falls_where_it_should() {
    let data = data();
    let reports = data.reports();
    let score = |n: &str| reports.iter().find(|(x, _)| *x == n).unwrap().1.score;
    for (name, r) in &reports {
        let range = match name.split('/').next() {
            Some("precon") => 2.0..=5.5,
            Some("sample") => 3.0..=7.5,
            Some("cedh") => 7.0..=10.0,
            _ => 4.0..=8.0,
        };
        assert!(range.contains(&r.score), "{name}: {}", r.score);
        assert!((0.3..=2.0).contains(&r.margin));
        let total: f64 = r.parts.iter().map(|p| p.score * p.weight).sum();
        assert!((total - r.score).abs() < 0.11, "what it is made of adds up");
    }
    for c in [
        "kinnan-bonder-prodigy",
        "najeela-the-blade-blossom",
        "magda-brazen-outlaw",
    ] {
        assert!(
            score(&format!("cedh/{c}")) > score(&format!("core/{c}")),
            "{c}"
        );
    }
}

#[test]
fn the_same_cards_in_another_order_give_the_same() {
    let data = data();
    let deck = &data.decks[0];
    let (mut v, c) = data.input(deck);
    let first = report(&v, &c).unwrap();
    v.reverse();
    v.swap(3, 40);
    assert_eq!(report(&v, &c).unwrap(), first);
}

#[test]
fn fast_mana_never_makes_it_weaker() {
    let data = data();
    for name in ["precon/KlingonFury_TRC", "core/arcades-the-strategist"] {
        let deck = data.decks.iter().find(|d| d.name == name).unwrap();
        let (mut v, c) = data.input(deck);
        let before = report(&v, &c).unwrap().score;
        // Five spells that do little give way to Mox-like rocks.
        let mox = StatInput {
            name: "Mox".into(),
            cmc: Some(0.0),
            type_line: Some("Artifact".into()),
            oracle_text: "{T}: Add one mana of any color.".into(),
            produced_mana: ["W", "U", "B", "R", "G"].map(String::from).to_vec(),
            fast_mana: true,
            game_changer: true,
            ..StatInput::default()
        };
        let mut left = 5;
        for x in &mut v {
            let is_instant = x
                .type_line
                .as_deref()
                .is_some_and(|t| t.starts_with("Instant"));
            if is_instant && left > 0 {
                *x = StatInput {
                    name: format!("Mox {left}"),
                    ..mox.clone()
                };
                left -= 1;
            }
        }
        assert_eq!(left, 0);
        assert!(report(&v, &c).unwrap().score >= before, "{name}");
    }
}

#[test]
fn without_combos_or_data_it_is_not_sure() {
    use tapete_core::stats::power::BracketConfidence;
    let data = data();
    let deck = data
        .decks
        .iter()
        .find(|d| d.name.starts_with("precon/"))
        .unwrap();
    let (mut v, c) = data.input(deck);
    let sure = report(&v, &c).unwrap();
    assert_eq!(sure.confidence, BracketConfidence::Firm);
    let unchecked = report(&v, &DeckCombos::default()).unwrap();
    assert_eq!(unchecked.confidence, BracketConfidence::Low);
    assert!(unchecked.margin > sure.margin);
    for x in v.iter_mut().take(10) {
        *x = StatInput {
            name: x.name.clone(),
            ..StatInput::default()
        };
    }
    let r = report(&v, &c).unwrap();
    assert_eq!(
        (r.confidence, r.clock.unknown_cards),
        (BracketConfidence::Low, 10)
    );
    // Too few cards to play with.
    assert!(report(&v[..30], &c).is_none());
}
