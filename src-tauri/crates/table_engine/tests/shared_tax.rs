//! **Several commanders** (partner, a background, the four Ninja Turtles) and their tax: each one
//! its own by default; with `Variants::shared_tax`, losing one raises it for all of them.

mod common;

use common::*;
use table_engine::action::*;
use table_engine::model::*;
use table_engine::view::view;
use table_engine::{CardId, Log, PlayerId, Rng, Viewer};

const ME: PlayerId = PlayerId(0);
/// The one with a single commander.
const OTHER: PlayerId = PlayerId(1);

struct Bench {
    r: Log,
    random: Rng,
}

impl Bench {
    fn new_card(shared_tax: bool) -> Self {
        let (r, random) = started_with_two_commanders(2, shared_tax);
        Bench { r, random }
    }

    fn ok(&mut self, actor: PlayerId, action: Action) {
        let t = 10_000 + self.r.game().seq;
        let shown = format!("{action:?}");
        if let Err(e) = self
            .r
            .process(&Intent { actor, action }, &mut self.random, t)
        {
            panic!("{shown}: {e:?}");
        }
    }

    fn commanders(&self, j: PlayerId) -> Vec<CardId> {
        self.r
            .game()
            .zone(&ZoneRef::from(j, Zone::Command))
            .to_vec()
    }

    fn go(&mut self, card: CardId, zone: DestinationZone, how: Option<MoveStyle>) {
        let actor = self.r.game().cards[&card].owner;
        self.ok(
            actor,
            Action::Move {
                cards: vec![card],
                to: Destination {
                    zone,
                    player: None,
                    position: Position::Top,
                },
                how,
            },
        );
    }

    /// Cast from the command zone and resolved.
    fn cast(&mut self, card: CardId) {
        let stack = DestinationZone::Common(SharedZone::Stack);
        self.go(card, stack, Some(MoveStyle::Cast));
        self.ok(
            self.r.game().cards[&card].owner,
            Action::Resolve {
                card,
                how: ResolveMode::Auto,
            },
        );
    }

    /// Back to the command zone.
    fn lose(&mut self, card: CardId) {
        self.go(card, DestinationZone::Owned(Zone::Command), None);
    }

    fn count(&self, card: CardId) -> u32 {
        let g = self.r.game();
        let owner = g.player(g.cards[&card].owner).unwrap();
        owner.cast_count.get(&card).copied().unwrap_or(0)
    }

    fn counts(&self, cards: &[CardId]) -> Vec<u32> {
        cards.iter().map(|c| self.count(*c)).collect()
    }
}

#[test]
fn two_commanders_start_in_the_command_zone_each_with_its_tax() {
    let mut m = Bench::new_card(false);
    let c = m.commanders(ME);
    assert_eq!(c.len(), 2);
    assert!(!m.r.game().shares_tax(ME));
    m.cast(c[0]);
    assert_eq!(m.counts(&c), [1, 0]);
    m.lose(c[0]);
    assert_eq!(m.counts(&c), [1, 0], "only casting counts");
    m.cast(c[0]);
    m.cast(c[1]);
    assert_eq!(m.counts(&c), [2, 1]);
}

#[test]
fn with_the_shared_tax_losing_one_raises_it_for_both() {
    let mut m = Bench::new_card(true);
    let c = m.commanders(ME);
    assert!(m.r.game().shares_tax(ME));
    m.cast(c[0]);
    m.cast(c[1]);
    assert_eq!(m.counts(&c), [0, 0], "casting the second one costs no more");
    // It dies: the graveyard is not yet the command zone.
    m.go(c[0], DestinationZone::Owned(Zone::Graveyard), None);
    assert_eq!(m.counts(&c), [0, 0]);
    m.lose(c[0]);
    assert_eq!(m.counts(&c), [1, 1]);
    m.lose(c[1]);
    assert_eq!(m.counts(&c), [2, 2]);
    m.cast(c[1]);
    assert_eq!(m.counts(&c), [2, 2]);
    // Moving it within the command zone is not losing it.
    m.lose(c[0]);
    assert_eq!(m.counts(&c), [2, 2]);
    m.ok(ME, Action::Undo { until: None });
    m.ok(ME, Action::Undo { until: None });
    m.ok(ME, Action::Undo { until: None });
    m.ok(ME, Action::Undo { until: None });
    assert_eq!(m.counts(&c), [1, 1], "undone with the move");
}

#[test]
fn the_shared_tax_is_corrected_for_both_and_never_goes_below_zero() {
    let mut m = Bench::new_card(true);
    let c = m.commanders(ME);
    let change = |delta| Action::CastCount {
        commander: c[1],
        delta,
    };
    m.ok(ME, change(3));
    assert_eq!(m.counts(&c), [3, 3]);
    m.ok(ME, change(-1));
    assert_eq!(m.counts(&c), [2, 2]);
    m.ok(ME, change(-9));
    assert!(m.r.game().player(ME).unwrap().cast_count.is_empty());
}

#[test]
fn four_commanders_share_it_too() {
    let mut c = config(1);
    c.variants.shared_tax = true;
    let deck = &mut c.players[0].player_deck.cards;
    for name in ["Leonardo", "Donatello", "Raphael"] {
        let mut turtle = deck[20].clone();
        turtle.origin.name = name.into();
        turtle.section = table_engine::setup::TableSection::Commander;
        deck.push(turtle);
    }
    let g = table_engine::setup::initialize("p".into(), c, 1234, 1_000).unwrap();
    let (r, random) = started_with(g, 1, table_engine::UndoMode::Unlimited);
    let mut m = Bench { r, random };
    let c = m.commanders(ME);
    assert_eq!(c.len(), 4);
    for id in &c {
        m.cast(*id);
    }
    assert_eq!(m.counts(&c), [0, 0, 0, 0]);
    m.lose(c[2]);
    m.lose(c[0]);
    assert_eq!(m.counts(&c), [2, 2, 2, 2]);
}

#[test]
fn a_single_commander_pays_for_its_casts_as_always() {
    let mut m = Bench::new_card(true);
    let c = m.commanders(OTHER);
    assert_eq!(c.len(), 1);
    assert!(!m.r.game().shares_tax(OTHER));
    m.ok(ME, Action::PassTurn);
    m.cast(c[0]);
    assert_eq!(m.count(c[0]), 1);
    m.lose(c[0]);
    assert_eq!(m.count(c[0]), 1);
    let v = view(m.r.game(), Viewer::Player(OTHER));
    let shares: Vec<bool> = v.players.iter().map(|j| j.shares_tax).collect();
    assert_eq!(shares, [true, false]);
}

#[test]
fn a_copy_of_a_commander_is_not_another_commander() {
    let mut m = Bench::new_card(true);
    let c = m.commanders(OTHER)[0];
    m.ok(ME, Action::PassTurn);
    m.cast(c);
    m.ok(OTHER, Action::TokenCopy { cards: vec![c] });
    assert!(!m.r.game().shares_tax(OTHER));
}

#[test]
fn without_the_automatic_tax_nothing_is_counted() {
    let mut c = config(1);
    c.variants.shared_tax = true;
    c.options.assists.automatic_tax = false;
    let mut sam = c.players[0].player_deck.cards[0].clone();
    sam.section = table_engine::setup::TableSection::Commander;
    c.players[0].player_deck.cards.push(sam);
    let g = table_engine::setup::initialize("p".into(), c, 1234, 1_000).unwrap();
    let (r, random) = started_with(g, 1, table_engine::UndoMode::Unlimited);
    let mut m = Bench { r, random };
    let c = m.commanders(ME);
    m.cast(c[0]);
    m.lose(c[0]);
    assert_eq!(m.counts(&c), [0, 0]);
}

#[test]
fn an_unidentified_card_stays_on_the_battlefield_when_it_resolves() {
    // Nothing is known of it, not even its type: only in games that play them (the app marks it).
    let mut c = config(1);
    let deck = &mut c.players[0].player_deck.cards;
    for (name, unidentified) in [("Known by name", true), ("Of no type", false)] {
        let mut x = deck[0].clone();
        x.origin.name = name.into();
        x.origin.info = CardInfo {
            unidentified,
            ..CardInfo::default()
        };
        x.section = table_engine::setup::TableSection::Commander;
        deck.push(x);
    }
    let g = table_engine::setup::initialize("p".into(), c, 1234, 1_000).unwrap();
    let (r, random) = started_with(g, 1, table_engine::UndoMode::Unlimited);
    let mut m = Bench { r, random };
    let c = m.commanders(ME);
    m.cast(c[1]);
    m.cast(c[2]);
    let zone = |m: &Bench, id| m.r.game().location(id).unwrap().0;
    assert!(zone(&m, c[1]).is(Zone::Battlefield));
    assert!(zone(&m, c[2]).is(Zone::Graveyard));
}

#[test]
fn games_without_it_do_not_write_the_new_fields() {
    let mut m = Bench::new_card(false);
    let c = m.commanders(ME)[0];
    m.cast(c);
    let g = serde_json::to_string(m.r.game()).unwrap();
    assert!(!g.contains("sharedTax"));
    let v = serde_json::to_string(&view(m.r.game(), Viewer::Player(ME))).unwrap();
    assert!(!v.contains("sharesTax"));
}
