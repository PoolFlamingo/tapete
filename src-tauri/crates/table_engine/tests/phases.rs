//! The optional phases, the reminders and proliferate (catalogue 10).

mod common;

use common::*;
use table_engine::action::{Action, Destination, DestinationZone, Intent, Position};
use table_engine::model::{ReminderMoment, TableStep, Zone, ZoneRef};
use table_engine::{view, CardId, Log, PlayerId, Rejection, Rng, UndoMode, Viewer};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn asks(r: &mut Log, random: &mut Rng, actor: PlayerId, action: Action) -> Result<(), Rejection> {
    let t = 10_000 + r.game().seq;
    r.process(&Intent { actor, action }, random, t).map(|_| ())
}

/// A card of `actor`'s library or hand that starts with `name`, on their battlefield.
fn bring(r: &mut Log, random: &mut Rng, actor: PlayerId, name: &str) -> CardId {
    let id = *r
        .game()
        .zone(&ZoneRef::from(actor, Zone::Hand))
        .iter()
        .chain(r.game().zone(&ZoneRef::from(actor, Zone::Library)).iter())
        .find(|id| r.game().cards[id].origin.name.starts_with(name))
        .unwrap();
    asks(
        r,
        random,
        actor,
        Action::Move {
            cards: vec![id],
            to: Destination {
                zone: DestinationZone::Owned(Zone::Battlefield),
                player: None,
                position: Position::Top,
            },
            how: None,
        },
    )
    .unwrap();
    id
}

fn counter(r: &mut Log, random: &mut Rng, id: CardId, kind: &str, delta: i32) {
    asks(
        r,
        random,
        A,
        Action::Counter {
            cards: vec![id],
            kind: kind.into(),
            delta,
        },
    )
    .unwrap();
}

#[test]
fn without_phases_there_is_no_step_and_it_cannot_be_set() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    assert_eq!(r.game().turn.step, None);
    assert!(!r.game().variants.steps);
    assert_eq!(
        asks(
            &mut r,
            &mut random,
            A,
            Action::SetStep {
                step: TableStep::Combat
            }
        ),
        Err(Rejection::NotAllowed)
    );
    asks(&mut r, &mut random, A, Action::PassTurn).unwrap();
    assert_eq!(r.game().turn.step, None);
}

#[test]
fn with_phases_each_turn_starts_at_the_beginning_and_only_the_active_player_moves_it() {
    let (mut r, mut random) = started_with_steps(2, UndoMode::Unlimited);
    assert!(r.game().variants.steps);
    assert_eq!(r.game().turn.active, A);
    assert_eq!(r.game().turn.step, Some(TableStep::Beginning), "first turn");
    asks(
        &mut r,
        &mut random,
        A,
        Action::SetStep {
            step: TableStep::Main1,
        },
    )
    .unwrap();
    assert_eq!(r.game().turn.step, Some(TableStep::Main1));
    assert_eq!(
        asks(
            &mut r,
            &mut random,
            B,
            Action::SetStep {
                step: TableStep::End
            }
        ),
        Err(Rejection::OutOfTurn)
    );
    assert_eq!(r.game().turn.step, Some(TableStep::Main1));
    asks(&mut r, &mut random, A, Action::PassTurn).unwrap();
    assert_eq!(r.game().turn.active, B);
    assert_eq!(
        r.game().turn.step,
        Some(TableStep::Beginning),
        "passing resets"
    );
    // The step is part of the game: undoing the move puts it back.
    asks(
        &mut r,
        &mut random,
        B,
        Action::SetStep {
            step: TableStep::Combat,
        },
    )
    .unwrap();
    asks(&mut r, &mut random, B, Action::Undo { until: None }).unwrap();
    assert_eq!(r.game().turn.step, Some(TableStep::Beginning));
}

#[test]
fn a_reminder_is_private_to_its_author_and_stays_through_turns_and_undo() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    let bear = bring(&mut r, &mut random, A, "Bear");
    asks(
        &mut r,
        &mut random,
        A,
        Action::Reminder {
            card: bear,
            text: "Pay the upkeep".into(),
            at: ReminderMoment::TurnStart,
        },
    )
    .unwrap();
    let note = r.game().notes[0].clone();
    assert!(note.private && !note.temporary);
    assert_eq!(note.card, Some(bear));
    assert_eq!(note.reminder, Some(ReminderMoment::TurnStart));
    for m in [Viewer::Player(B), Viewer::Spectator, Viewer::Everything] {
        let v = view(r.game(), m);
        assert!(v.general.notes.is_empty(), "{m:?}");
        if m != Viewer::Everything {
            no_leaks(r.game(), &v, m);
        }
    }
    let mine = view(r.game(), Viewer::Player(A));
    assert_eq!(mine.general.notes.len(), 1);
    no_leaks(r.game(), &mine, Viewer::Player(A));
    // Only on a battlefield card.
    let in_library = r.game().zone(&ZoneRef::from(A, Zone::Library))[0];
    assert_eq!(
        asks(
            &mut r,
            &mut random,
            A,
            Action::Reminder {
                card: in_library,
                text: "x".into(),
                at: ReminderMoment::Attack,
            }
        ),
        Err(Rejection::NotAllowed)
    );
    // Editing it keeps it a reminder and keeps it private, even if asked to make it public.
    asks(
        &mut r,
        &mut random,
        A,
        Action::EditNote {
            id: note.id,
            text: "Pay the upkeep twice".into(),
            temporary: false,
            private: false,
        },
    )
    .unwrap();
    let edited = r.game().notes[0].clone();
    assert!(edited.private, "a reminder never becomes public");
    assert_eq!(edited.reminder, Some(ReminderMoment::TurnStart));
    // It stays when the turn passes, and undo skips it like any note.
    asks(&mut r, &mut random, A, Action::PassTurn).unwrap();
    assert_eq!(r.game().notes.len(), 1);
    asks(&mut r, &mut random, B, Action::Undo { until: None }).unwrap();
    assert_eq!(r.game().notes.len(), 1);
    // Whoever wrote it removes it with the usual `RemoveNote`; the other cannot.
    assert_eq!(
        asks(&mut r, &mut random, B, Action::RemoveNote { id: note.id }),
        Err(Rejection::NotPermitted)
    );
    asks(&mut r, &mut random, A, Action::RemoveNote { id: note.id }).unwrap();
    assert!(r.game().notes.is_empty());
}

#[test]
fn a_reminder_comes_loose_when_its_card_leaves_the_battlefield() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    let bear = bring(&mut r, &mut random, A, "Bear");
    asks(
        &mut r,
        &mut random,
        A,
        Action::Reminder {
            card: bear,
            text: "x".into(),
            at: ReminderMoment::TurnEnd,
        },
    )
    .unwrap();
    asks(
        &mut r,
        &mut random,
        A,
        Action::Move {
            cards: vec![bear],
            to: Destination {
                zone: DestinationZone::Owned(Zone::Graveyard),
                player: None,
                position: Position::Top,
            },
            how: None,
        },
    )
    .unwrap();
    assert_eq!(r.game().notes[0].card, None, "the note is loose");
}

#[test]
fn proliferate_adds_one_to_each_permanent_kind_and_to_the_players() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    let a = bring(&mut r, &mut random, A, "Bear");
    let b = bring(&mut r, &mut random, A, "Ring");
    let c = bring(&mut r, &mut random, A, "Saga");
    counter(&mut r, &mut random, a, "+1/+1", 1);
    counter(&mut r, &mut random, a, "~mana-R", 1);
    counter(&mut r, &mut random, b, "charge", 2);
    counter(&mut r, &mut random, c, "+1/+1", 1);
    counter(&mut r, &mut random, c, "-1/-1", 2);
    let d = bring(&mut r, &mut random, A, "Bear");
    // Net −1/−1 written as a negative «+1/+1».
    counter(&mut r, &mut random, d, "+1/+1", -1);
    asks(
        &mut r,
        &mut random,
        A,
        Action::Poison {
            player: B,
            delta: 2,
        },
    )
    .unwrap();
    asks(
        &mut r,
        &mut random,
        A,
        Action::PlayerCounter {
            player: B,
            kind: "energy".into(),
            delta: 1,
        },
    )
    .unwrap();
    asks(
        &mut r,
        &mut random,
        A,
        Action::Proliferate {
            cards: vec![a, b, c, d],
            players: vec![A, B],
        },
    )
    .unwrap();
    let game = r.game();
    assert_eq!(game.cards[&a].counters["+1/+1"], 2);
    assert_eq!(
        game.cards[&a].counters["~mana-R"], 1,
        "the temporary one is left alone"
    );
    assert_eq!(game.cards[&b].counters["charge"], 3);
    assert_eq!(game.cards[&c].counters["+1/+1"], 2);
    assert_eq!(game.cards[&c].counters["-1/-1"], 3);
    assert_eq!(
        game.cards[&d].counters["+1/+1"], -2,
        "a negative net amount grows away from zero"
    );
    assert_eq!(game.player(B).unwrap().poison, 3);
    assert_eq!(game.player(B).unwrap().counters["energy"], 2);
    assert_eq!(
        game.player(A).unwrap().poison,
        0,
        "nothing to add: it stays at 0"
    );
    assert!(game.player(A).unwrap().counters.is_empty());
}

#[test]
fn proliferate_touches_only_what_you_may_touch_and_leaves_the_ghost_alone() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    let bear = bring(&mut r, &mut random, B, "Bear");
    // The default is that the others' battlefield is protected: it is not touched.
    let protected = r.game().options.others_battlefield_protected
        && !r.game().options.everyone_touches_everything;
    let res = asks(
        &mut r,
        &mut random,
        A,
        Action::Proliferate {
            cards: vec![bear],
            players: vec![],
        },
    );
    if protected {
        assert_eq!(res, Err(Rejection::NotPermitted));
    } else {
        assert_eq!(res, Ok(()));
    }
    assert_eq!(
        asks(
            &mut r,
            &mut random,
            A,
            Action::Proliferate {
                cards: vec![CardId(99_999)],
                players: vec![],
            }
        ),
        Err(Rejection::NotFound)
    );
    assert_eq!(
        asks(
            &mut r,
            &mut random,
            A,
            Action::Proliferate {
                cards: vec![],
                players: vec![PlayerId(9)],
            }
        ),
        Err(Rejection::NotFound)
    );
    // Solo: the ghost's poison does not count.
    let (mut s, mut random) = started(1, UndoMode::Unlimited);
    asks(&mut s, &mut random, A, Action::GhostPoison { delta: 2 }).unwrap();
    asks(
        &mut s,
        &mut random,
        A,
        Action::Proliferate {
            cards: vec![],
            players: vec![A],
        },
    )
    .unwrap();
    assert_eq!(s.game().ghost.as_ref().unwrap().poison, 2);
}
