//! With the game paused nothing moves until someone resumes it.

mod common;

use common::*;
use table_engine::action::*;
use table_engine::model::*;
use table_engine::{fingerprint, CardId, Log, PlayerId, Rejection, Rng, UndoMode};

const ME: PlayerId = PlayerId(0);
const OTHER: PlayerId = PlayerId(1);

struct Bench {
    r: Log,
    random: Rng,
}

impl Bench {
    fn new_card(mode: UndoMode) -> Self {
        let (r, random) = started(2, mode);
        Bench { r, random }
    }

    fn how(&mut self, actor: PlayerId, action: Action) -> Result<(), Rejection> {
        let t = 10_000 + self.r.game().seq;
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

    fn hand(&self) -> Vec<CardId> {
        self.r.game().zone(&ZoneRef::from(ME, Zone::Hand)).to_vec()
    }
}

fn play(card: CardId) -> Action {
    Action::Move {
        cards: vec![card],
        to: Destination {
            zone: DestinationZone::Owned(Zone::Battlefield),
            player: None,
            position: Position::Top,
        },
        how: None,
    }
}

const DRAW: Action = Action::Draw { n: 1 };
const PAUSE: Action = Action::Pause { value: true };
const RESUME: Action = Action::Pause { value: false };
const UNDO: Action = Action::Undo { until: None };

#[test]
fn paused_nothing_is_played_by_anyone() {
    for mode in [UndoMode::Unlimited, UndoMode::OwnLast] {
        let mut b = Bench::new_card(mode);
        b.ok(ME, DRAW);
        let card = b.hand()[0];
        b.ok(ME, PAUSE);
        let before = fingerprint(b.r.game());
        for who in [ME, OTHER] {
            for a in [
                DRAW,
                play(card),
                Action::Shuffle,
                Action::PassTurn,
                Action::Tap {
                    cards: vec![card],
                    tapped: true,
                },
                Action::RollDice {
                    dice: vec![(20, 1)],
                },
                Action::PerPlayer {
                    player: OTHER,
                    action: Box::new(DRAW),
                },
                UNDO,
                Action::Redo,
            ] {
                let shown = format!("{a:?}");
                assert_eq!(b.how(who, a), Err(Rejection::Paused), "{shown}");
            }
        }
        assert_eq!(fingerprint(b.r.game()), before);
        // Either of them resumes it, and it goes on.
        b.ok(OTHER, RESUME);
        b.ok(ME, play(card));
    }
}

#[test]
fn paused_one_still_talks_writes_notes_and_ends_the_game() {
    let mut b = Bench::new_card(UndoMode::Unlimited);
    b.ok(ME, Action::Search { from: ME });
    b.ok(ME, PAUSE);
    b.ok(OTHER, Action::Chat { text: "!".into() });
    b.ok(
        ME,
        Action::AddNote {
            text: "dinner".into(),
            temporary: false,
            private: true,
        },
    );
    // The library that was open is put away.
    b.ok(ME, Action::StopLooking { from: ME });
    let end = Action::Finish {
        outcome: Outcome {
            winners: vec![ME],
            how: WinMethod::Combat,
            note: String::new(),
        },
    };
    b.ok(ME, end);
    // A mistaken end is undone, and the game is still paused.
    b.ok(ME, UNDO);
    assert!(b.r.game().end.is_none());
    assert_eq!(b.how(ME, DRAW), Err(Rejection::Paused));
    b.ok(ME, RESUME);
    b.ok(ME, DRAW);
}

#[test]
fn a_pause_is_not_a_play_to_undo() {
    for mode in [UndoMode::Unlimited, UndoMode::OwnLast] {
        let mut b = Bench::new_card(mode);
        let at_start = b.hand().len();
        b.ok(ME, DRAW);
        // The other player's pause does not stop me from undoing mine either.
        b.ok(OTHER, PAUSE);
        b.ok(OTHER, RESUME);
        b.ok(ME, UNDO);
        assert_eq!(b.hand().len(), at_start, "the draw is what is undone");
        assert!(!b.r.game().paused);
        // And pausing in between does not lose what was left to redo.
        b.ok(ME, PAUSE);
        b.ok(ME, RESUME);
        b.ok(ME, Action::Redo);
        assert_eq!(b.hand().len(), at_start + 1);
    }
}

/// Earlier versions let play go on while paused: undoing back into there does not pause it again.
#[test]
fn undoing_into_an_old_pause_leaves_the_game_going_on() {
    let mut b = Bench::new_card(UndoMode::Unlimited);
    b.ok(ME, PAUSE);
    for _ in 0..2 {
        b.r.process_even_paused(
            &Intent {
                actor: ME,
                action: DRAW,
            },
            &mut b.random,
            20_000,
        )
        .unwrap();
    }
    b.ok(ME, RESUME);
    b.ok(ME, UNDO);
    assert!(!b.r.game().paused);
    b.ok(ME, UNDO);
}
