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
const PAUSE: Action = Action::Pause {
    value: true,
    clock: false,
};
const RESUME: Action = Action::Pause {
    value: false,
    clock: false,
};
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

/// Does it at that time.
fn at(b: &mut Bench, actor: PlayerId, action: Action, t: u64) {
    b.r.process(&Intent { actor, action }, &mut b.random, t)
        .unwrap();
}

#[test]
fn the_clock_of_the_turn_stands_still_while_paused() {
    let mut b = Bench::new_card(UndoMode::Unlimited);
    let clock = |b: &Bench, now: u64| {
        let t = &b.r.game().turn;
        t.paused_at.unwrap_or(now) - t.since_ms - t.paused_ms
    };
    at(&mut b, ME, Action::PassTurn, 100_000);
    at(&mut b, OTHER, DRAW, 130_000);
    // Thirty seconds of turn, and a pause of an hour.
    at(&mut b, ME, PAUSE, 130_000);
    assert_eq!(b.r.game().turn.paused_at, Some(130_000));
    // Pausing again does not start it again.
    at(&mut b, OTHER, PAUSE, 150_000);
    assert_eq!(b.r.game().turn.paused_at, Some(130_000));
    assert_eq!(clock(&b, 2_000_000), 30_000);
    at(&mut b, OTHER, RESUME, 3_730_000);
    assert_eq!(b.r.game().turn.paused_at, None);
    assert_eq!(clock(&b, 3_730_000), 30_000);
    // It is still the same turn for whoever tells them apart by when they start.
    assert_eq!(b.r.game().turn.since_ms, 100_000);
    // Undoing what was played before the pause does not give the clock the hour back.
    at(&mut b, OTHER, UNDO, 3_740_000);
    assert_eq!(clock(&b, 3_740_000), 40_000);
    // Resuming what is not paused changes nothing.
    at(&mut b, OTHER, RESUME, 3_750_000);
    assert_eq!(clock(&b, 3_750_000), 50_000);
    // The next turn starts from nothing.
    at(&mut b, OTHER, Action::PassTurn, 3_800_000);
    assert_eq!(clock(&b, 3_801_000), 1_000);
}

/// A game of an earlier version is played again as it was: its clock went on.
#[test]
fn a_pause_of_an_earlier_version_leaves_the_clock_alone() {
    let (r, _) = started(2, UndoMode::Unlimited);
    let mut p = r.game().clone();
    let before = p.turn.clone();
    for (k, json) in [
        r#"{"type":"pause","value":true}"#,
        r#"{"type":"pause","value":false}"#,
    ]
    .into_iter()
    .enumerate()
    {
        let ev = Event {
            seq: p.seq + 1,
            actor: Actor::Player(ME),
            t_ms: 50_000 * (k as u64 + 1),
            change: Change::Action {
                action: serde_json::from_str(json).unwrap(),
                random: None,
                dealt_damage: Vec::new(),
                ghosts: None,
            },
        };
        table_engine::apply(&mut p, &ev).unwrap();
    }
    assert_eq!(p.turn, before);
}
