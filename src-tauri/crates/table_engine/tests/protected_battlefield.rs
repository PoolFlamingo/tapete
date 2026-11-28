//! `Options::others_battlefield_protected` (network): on the battlefield you only touch
//! what you control; someone else's is taken with `TakeControl` and, once yours, its
//! owner does not touch it. Graveyard, exile and stack remain open. Off, everything
//! as usual.

mod common;

use common::*;
use table_engine::action::*;
use table_engine::model::*;
use table_engine::setup::initialize;
use table_engine::{CardId, Log, PlayerId, Rejection, Rng, UndoMode};

const ME: PlayerId = PlayerId(0);
const OTHER: PlayerId = PlayerId(1);

struct Bench {
    r: Log,
    random: Rng,
}

impl Bench {
    /// Two players with their hands, with the protection on or off.
    fn new_card(protected: bool) -> Self {
        let mut cfg = config(2);
        cfg.options.others_battlefield_protected = protected;
        let mut r = Log::new_card(
            initialize("p".into(), cfg, 1234, 1_000).unwrap(),
            UndoMode::Unlimited,
        );
        let mut random = Rng::new(99);
        for j in [ME, OTHER] {
            r.process(
                &Intent {
                    actor: j,
                    action: Action::KeepHand { to_bottom: vec![] },
                },
                &mut random,
                2_000,
            )
            .unwrap();
        }
        Bench { r, random }
    }

    fn how(&mut self, actor: PlayerId, action: Action) -> Result<(), Rejection> {
        let t = 10_000 + self.r.game().seq;
        self.r
            .process(&Intent { actor, action }, &mut self.random, t)
            .map(|_| ())
    }

    /// A card from `j`'s hand to `j`'s battlefield.
    fn put_on_battlefield(&mut self, j: PlayerId) -> CardId {
        let id = self.r.game().zone(&ZoneRef::from(j, Zone::Hand))[0];
        self.move_card(j, id, Zone::Battlefield).unwrap();
        id
    }

    fn move_card(&mut self, actor: PlayerId, id: CardId, a: Zone) -> Result<(), Rejection> {
        self.how(
            actor,
            Action::Move {
                cards: vec![id],
                to: Destination {
                    zone: DestinationZone::Owned(a),
                    player: None,
                    position: Position::Top,
                },
                how: None,
            },
        )
    }

    fn tap(&mut self, actor: PlayerId, id: CardId) -> Result<(), Rejection> {
        self.how(
            actor,
            Action::Tap {
                cards: vec![id],
                tapped: true,
            },
        )
    }

    fn controls(&self, id: CardId) -> PlayerId {
        self.r.game().cards[&id].controller
    }
}

#[test]
fn others_battlefield_is_closed_online() {
    let mut b = Bench::new_card(true);
    let theirs = b.put_on_battlefield(OTHER);
    assert_eq!(b.tap(ME, theirs), Err(Rejection::NotPermitted));
    assert_eq!(
        b.move_card(ME, theirs, Zone::Graveyard),
        Err(Rejection::NotPermitted)
    );
    // Their own things, yes.
    b.tap(OTHER, theirs).unwrap();
    // And mine too.
    let mine = b.put_on_battlefield(ME);
    b.tap(ME, mine).unwrap();
}

#[test]
fn taking_control_opens_card_and_closes_owner() {
    let mut b = Bench::new_card(true);
    let theirs = b.put_on_battlefield(OTHER);
    b.how(
        ME,
        Action::TakeControl {
            cards: vec![theirs],
            until_end_of_turn: false,
        },
    )
    .unwrap();
    assert_eq!(b.controls(theirs), ME);
    // It is already mine: I touch it and its owner does not.
    b.tap(ME, theirs).unwrap();
    assert_eq!(b.tap(OTHER, theirs), Err(Rejection::NotPermitted));
    // To recover it, the owner takes it back (it goes into the log).
    b.how(
        OTHER,
        Action::TakeControl {
            cards: vec![theirs],
            until_end_of_turn: false,
        },
    )
    .unwrap();
    assert_eq!(b.controls(theirs), OTHER);
}

#[test]
fn graveyard_and_exile_stay_open() {
    let mut b = Bench::new_card(true);
    let theirs = b.put_on_battlefield(OTHER);
    b.move_card(OTHER, theirs, Zone::Graveyard).unwrap();
    // Reanimating it from their graveyard, to my battlefield.
    b.move_card(ME, theirs, Zone::Battlefield).unwrap();
    assert_eq!(b.controls(theirs), ME);
    // And exiling the one in their graveyard.
    let another = b.put_on_battlefield(OTHER);
    b.move_card(OTHER, another, Zone::Graveyard).unwrap();
    b.move_card(ME, another, Zone::Exile).unwrap();
}

#[test]
fn off_keeps_previous_behavior() {
    let mut b = Bench::new_card(false);
    let theirs = b.put_on_battlefield(OTHER);
    b.tap(ME, theirs).unwrap();
    b.move_card(ME, theirs, Zone::Graveyard).unwrap();
}

#[test]
fn saved_game_without_option_loads_it_off() {
    let mut v = serde_json::to_value(config(2).options).unwrap();
    v.as_object_mut().unwrap().remove("campoAjenoProtegido");
    let o: table_engine::format::Options = serde_json::from_value(v).unwrap();
    assert!(!o.others_battlefield_protected);
}

#[test]
fn cannot_untap_or_arrange_a_closed_battlefield() {
    let by = |action: Action| Action::PerPlayer {
        player: OTHER,
        action: Box::new(action),
    };
    let mut b = Bench::new_card(true);
    b.put_on_battlefield(OTHER);
    assert_eq!(
        b.how(ME, by(Action::UntapAll)),
        Err(Rejection::NotPermitted)
    );
    assert_eq!(b.how(ME, by(Action::Arrange)), Err(Rejection::NotPermitted));
    // Their own things, their owner can; and without the protection, anyone (a local table).
    assert!(b.how(OTHER, Action::UntapAll).is_ok());
    let mut b = Bench::new_card(false);
    b.put_on_battlefield(OTHER);
    assert!(b.how(ME, by(Action::UntapAll)).is_ok());
    assert!(b.how(ME, by(Action::Arrange)).is_ok());
}
