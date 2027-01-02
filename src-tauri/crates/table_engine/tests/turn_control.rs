//! Catalogue v11: **controlling another player's turn** (Mindslaver, Emrakul, the Promised End),
//! **piling lands by colour** and **no land in the command zone**.

mod common;

use common::*;
use table_engine::action::*;
use table_engine::model::*;
use table_engine::view::view;
use table_engine::{CardId, Log, PlayerId, Rejection, Rng, UndoMode, Viewer};

const ME: PlayerId = PlayerId(0);
const OTHER: PlayerId = PlayerId(1);
const THIRD: PlayerId = PlayerId(2);

struct Bench {
    r: Log,
    random: Rng,
}

impl Bench {
    /// `n` players, with lands that make mana; `online`: the others' battlefields closed.
    fn new_card(n: usize, online: bool) -> Self {
        let (r, random) = started_with_mana(n, online, UndoMode::Unlimited);
        Bench { r, random }
    }

    fn p(&self) -> &Game {
        self.r.game()
    }

    fn how(&mut self, actor: PlayerId, action: Action) -> Result<(), Rejection> {
        let t = 10_000 + self.p().seq;
        self.r
            .process(&Intent { actor, action }, &mut self.random, t)
            .map(|_| ())
    }

    fn ok(&mut self, actor: PlayerId, action: Action) {
        let shown = format!("{action:?}");
        if let Err(e) = self.how(actor, action) {
            panic!("{shown}: {e:?}");
        }
    }

    fn pass(&mut self) {
        let active = self.p().turn.active;
        self.ok(active, Action::PassTurn);
    }

    fn zone(&self, j: PlayerId, z: Zone) -> Vec<CardId> {
        self.p().zone(&ZoneRef::from(j, z)).to_vec()
    }

    fn control(
        &mut self,
        actor: PlayerId,
        player: PlayerId,
        mode: TurnControlMode,
    ) -> Result<(), Rejection> {
        self.how(actor, Action::ControlTurn { player, mode })
    }

    /// Whether `viewer` sees the cards of `player`'s hand.
    fn sees_hand(&self, viewer: PlayerId, player: PlayerId) -> bool {
        let v = view(self.p(), Viewer::Player(viewer));
        let hand = ZoneRef::from(player, Zone::Hand);
        v.zones
            .iter()
            .find(|z| z.zone == hand)
            .is_some_and(|z| z.cards.is_some())
    }

    /// `j`'s lands, from the library to the battlefield.
    fn lands_to_battlefield(&mut self, j: PlayerId, n: usize) -> Vec<CardId> {
        let lands: Vec<CardId> = self
            .zone(j, Zone::Library)
            .into_iter()
            .filter(|id| self.p().cards[id].origin.info.is_land)
            .take(n)
            .collect();
        self.ok(
            j,
            Action::Move {
                cards: lands.clone(),
                to: to(Zone::Battlefield, Some(j)),
                how: None,
            },
        );
        lands
    }
}

fn to(z: Zone, player: Option<PlayerId>) -> Destination {
    Destination {
        zone: DestinationZone::Owned(z),
        player,
        position: Position::Top,
    }
}

fn play_for(player: PlayerId, card: CardId) -> Action {
    Action::PerPlayer {
        player,
        action: Box::new(Action::Move {
            cards: vec![card],
            to: to(Zone::Battlefield, Some(player)),
            how: None,
        }),
    }
}

#[test]
fn the_next_turn_is_controlled_and_ends_when_it_passes() {
    let mut b = Bench::new_card(2, true);
    assert_eq!(b.p().turn.active, ME);
    b.control(ME, OTHER, TurnControlMode::Next).unwrap();
    // Promised, not yet under way: my turn goes on as usual.
    assert_eq!(b.p().turn.controller, None);
    assert!(!b.sees_hand(ME, OTHER));
    b.pass();
    assert_eq!(b.p().turn.active, OTHER);
    assert_eq!(b.p().turn.controller, Some(ME));
    assert!(b.p().turn.next_controllers.is_empty());
    assert!(b.sees_hand(ME, OTHER), "the controller sees their hand");
    assert!(!b.sees_hand(OTHER, ME), "and not the other way round");
    // The controller passes their turn for them.
    b.ok(
        ME,
        Action::PerPlayer {
            player: OTHER,
            action: Box::new(Action::PassTurn),
        },
    );
    assert_eq!(b.p().turn.active, ME);
    assert_eq!(b.p().turn.controller, None);
    assert!(!b.sees_hand(ME, OTHER));
}

#[test]
fn the_controller_plays_their_cards_in_their_name() {
    let mut b = Bench::new_card(2, true);
    let theirs = b.zone(OTHER, Zone::Hand)[0];
    // Without control, playing someone else's hand is not done for them.
    assert_eq!(
        b.how(ME, play_for(OTHER, theirs)),
        Err(Rejection::NotAllowed)
    );
    b.control(ME, OTHER, TurnControlMode::Next).unwrap();
    b.pass();
    b.ok(ME, play_for(OTHER, theirs));
    assert!(b.zone(OTHER, Zone::Battlefield).contains(&theirs));
    assert_eq!(b.p().cards[&theirs].controller, OTHER, "it is still theirs");
    // And with their permanents, as if they did it.
    b.ok(
        ME,
        Action::PerPlayer {
            player: OTHER,
            action: Box::new(Action::Tap {
                cards: vec![theirs],
                tapped: true,
            }),
        },
    );
    assert!(b.p().cards[&theirs].tapped);
}

#[test]
fn online_the_controlled_player_only_talks_or_ends_it() {
    let mut b = Bench::new_card(2, true);
    b.control(ME, OTHER, TurnControlMode::Next).unwrap();
    b.pass();
    let theirs = b.zone(OTHER, Zone::Hand)[0];
    assert_eq!(
        b.how(
            OTHER,
            Action::Move {
                cards: vec![theirs],
                to: to(Zone::Battlefield, None),
                how: None,
            }
        ),
        Err(Rejection::TurnControlled)
    );
    assert_eq!(
        b.how(OTHER, Action::PassTurn),
        Err(Rejection::TurnControlled)
    );
    b.ok(OTHER, Action::Chat { text: "!".into() });
    // Ending it gives them back their turn.
    b.control(OTHER, OTHER, TurnControlMode::End).unwrap();
    assert_eq!(b.p().turn.controller, None);
    b.ok(
        OTHER,
        Action::Move {
            cards: vec![theirs],
            to: to(Zone::Battlefield, None),
            how: None,
        },
    );
}

#[test]
fn at_a_local_table_nobody_is_blocked() {
    let mut b = Bench::new_card(2, false);
    b.control(ME, OTHER, TurnControlMode::Next).unwrap();
    b.pass();
    let theirs = b.zone(OTHER, Zone::Hand)[0];
    b.ok(
        OTHER,
        Action::Move {
            cards: vec![theirs],
            to: to(Zone::Battlefield, None),
            how: None,
        },
    );
}

#[test]
fn who_may_take_and_end_it() {
    let mut b = Bench::new_card(3, true);
    assert_eq!(
        b.control(ME, ME, TurnControlMode::Next),
        Err(Rejection::NotAllowed)
    );
    // "The turn under way" only if it is theirs.
    assert_eq!(
        b.control(ME, OTHER, TurnControlMode::Current),
        Err(Rejection::NotAllowed)
    );
    // The last one wins.
    b.control(ME, OTHER, TurnControlMode::Next).unwrap();
    b.control(THIRD, OTHER, TurnControlMode::Next).unwrap();
    assert_eq!(b.p().turn.next_controllers, vec![(OTHER, THIRD)]);
    // Online, someone who is neither the player nor the controller does not end it.
    assert_eq!(
        b.control(ME, OTHER, TurnControlMode::End),
        Err(Rejection::NotPermitted)
    );
    b.control(THIRD, OTHER, TurnControlMode::End).unwrap();
    assert!(b.p().turn.next_controllers.is_empty());
    // Nothing to end.
    assert_eq!(
        b.control(OTHER, OTHER, TurnControlMode::End),
        Err(Rejection::NotAllowed)
    );
    // Forgotten when cast: the turn under way.
    b.pass();
    b.control(ME, OTHER, TurnControlMode::Current).unwrap();
    assert_eq!(b.p().turn.controller, Some(ME));
    assert!(b.sees_hand(ME, OTHER));
}

#[test]
fn whoever_leaves_neither_controls_nor_is_controlled() {
    let mut b = Bench::new_card(3, true);
    b.control(THIRD, OTHER, TurnControlMode::Next).unwrap();
    b.ok(THIRD, Action::Concede);
    assert!(b.p().turn.next_controllers.is_empty());
    b.pass();
    assert_eq!(b.p().turn.active, OTHER);
    assert_eq!(b.p().turn.controller, None);
}

#[test]
fn undoing_brings_back_who_controlled_it() {
    let (mut r, mut random) = started_with_mana(2, true, UndoMode::Unlimited);
    r.process(
        &Intent {
            actor: ME,
            action: Action::ControlTurn {
                player: OTHER,
                mode: TurnControlMode::Next,
            },
        },
        &mut random,
        10,
    )
    .unwrap();
    r.process(
        &Intent {
            actor: ME,
            action: Action::PassTurn,
        },
        &mut random,
        11,
    )
    .unwrap();
    assert_eq!(r.game().turn.controller, Some(ME));
    r.process(
        &Intent {
            actor: ME,
            action: Action::Undo { until: None },
        },
        &mut random,
        12,
    )
    .unwrap();
    assert_eq!(r.game().turn.active, ME);
    assert_eq!(r.game().turn.next_controllers, vec![(OTHER, ME)]);
}

/// Each (colour, tapped) group of `j`'s lands has a single base, and what is under it is
/// like it and in its place.
fn one_pile_per_group(b: &Bench, lands: &[CardId]) {
    let mut bases = std::collections::BTreeMap::new();
    for id in lands {
        let x = &b.p().cards[id];
        let key = (x.origin.info.mana.clone(), x.tapped);
        match x.grouped_under {
            None => assert!(
                bases.insert(key.clone(), *id).is_none(),
                "two piles of {key:?}"
            ),
            Some(base) => {
                let y = &b.p().cards[&base];
                assert_eq!((y.origin.info.mana.clone(), y.tapped), key);
                assert_eq!(x.pos, y.pos, "under its base");
            }
        }
    }
}

#[test]
fn lands_are_piled_by_colour_and_tapped_apart() {
    let mut b = Bench::new_card(2, true);
    let mut lands = b.lands_to_battlefield(ME, 6);
    b.ok(
        ME,
        Action::Tap {
            cards: vec![lands[0]],
            tapped: true,
        },
    );
    b.ok(ME, Action::PileLands);
    one_pile_per_group(&b, &lands);
    assert!(lands
        .iter()
        .any(|id| b.p().cards[id].grouped_under.is_some()));
    // Nothing left to pile: rejected, the game does not change.
    let before = b.p().clone();
    assert_eq!(b.how(ME, Action::PileLands), Err(Rejection::NotAllowed));
    assert_eq!(*b.p(), before);
    // Splitting a pile gives each one back.
    let base = lands
        .iter()
        .copied()
        .find(|id| b.p().cards.values().any(|c| c.grouped_under == Some(*id)))
        .unwrap();
    b.ok(
        ME,
        Action::Detach {
            pile: base,
            as_they_are: false,
        },
    );
    assert!(b.p().cards.values().all(|c| c.grouped_under != Some(base)));
    // More lands, and a pile already there: they join it.
    lands.extend(b.lands_to_battlefield(ME, 4));
    b.ok(ME, Action::PileLands);
    one_pile_per_group(&b, &lands);
}

#[test]
fn lands_with_something_attached_or_without_mana_stay_out() {
    let mut b = Bench::new_card(2, true);
    let lands = b.lands_to_battlefield(ME, 4);
    let bear = b
        .zone(ME, Zone::Library)
        .into_iter()
        .find(|id| b.p().cards[id].origin.name.starts_with("Bear"))
        .unwrap();
    b.ok(
        ME,
        Action::Move {
            cards: vec![bear],
            to: to(Zone::Battlefield, None),
            how: None,
        },
    );
    b.ok(
        ME,
        Action::Attach {
            card: bear,
            to: Some(lands[0]),
        },
    );
    b.ok(ME, Action::PileLands);
    assert_eq!(b.p().cards[&lands[0]].grouped_under, None);
    assert!(b
        .p()
        .cards
        .values()
        .all(|c| c.grouped_under != Some(lands[0])));
}

#[test]
fn a_land_never_goes_to_the_command_zone() {
    let mut b = Bench::new_card(2, true);
    let lands = b.lands_to_battlefield(ME, 1);
    assert_eq!(
        b.how(
            ME,
            Action::Move {
                cards: lands.clone(),
                to: to(Zone::Command, None),
                how: None,
            }
        ),
        Err(Rejection::NotAllowed)
    );
    assert!(b.zone(ME, Zone::Battlefield).contains(&lands[0]));
    // The commander does go back.
    let commander = b.zone(ME, Zone::Command)[0];
    b.ok(
        ME,
        Action::Move {
            cards: vec![commander],
            to: to(Zone::Battlefield, None),
            how: None,
        },
    );
    b.ok(
        ME,
        Action::Move {
            cards: vec![commander],
            to: to(Zone::Command, None),
            how: None,
        },
    );
    assert!(b.zone(ME, Zone::Command).contains(&commander));
}
