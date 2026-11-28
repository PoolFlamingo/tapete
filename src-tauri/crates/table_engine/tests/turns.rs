//! Turn order (G7): play goes by seats from the first player, eliminated ones are
//! skipped and the round goes up when passing the first one.

mod common;

use common::*;
use table_engine::action::Intent;
use table_engine::setup::initialize;
use table_engine::{Action, Log, PlayerId, Rng, UndoMode};

/// `n` players who have already kept their hand, and `first` starts.
fn table(n: usize, first: u8) -> (Log, Rng) {
    let mut c = config(n);
    c.first = Some(PlayerId(first));
    let mut r = Log::new_card(
        initialize("p".into(), c, 5, 0).unwrap(),
        UndoMode::Unlimited,
    );
    let mut random = Rng::new(1);
    for j in 0..n as u8 {
        r.process(
            &Intent {
                actor: PlayerId(j),
                action: Action::KeepHand { to_bottom: vec![] },
            },
            &mut random,
            1_000,
        )
        .unwrap();
    }
    (r, random)
}

fn do_it(r: &mut Log, random: &mut Rng, actor: u8, action: Action) {
    r.process(
        &Intent {
            actor: PlayerId(actor),
            action,
        },
        random,
        2_000,
    )
    .unwrap();
}

/// Passes the turn `times` times and returns (who plays, round) after each one.
fn passes(r: &mut Log, random: &mut Rng, times: usize) -> Vec<(u8, u32)> {
    (0..times)
        .map(|_| {
            let active = r.game().turn.active.0;
            do_it(r, random, active, Action::PassTurn);
            let t = &r.game().turn;
            (t.active.0, t.round)
        })
        .collect()
}

#[test]
fn eliminated_player_is_skipped_and_round_rises_at_first() {
    // Seat 2 starts and 4 is out.
    let (mut r, mut random) = table(5, 2);
    do_it(
        &mut r,
        &mut random,
        0,
        Action::Eliminate {
            player: PlayerId(4),
            by: None,
        },
    );
    assert_eq!(r.game().turn.active, PlayerId(2));
    assert_eq!(r.game().turn.round, 1);
    let v = passes(&mut r, &mut random, 8);
    assert_eq!(
        v,
        vec![
            (3, 1), // 2 → 3
            (0, 1), // 3 → 0 (passes seat 0, but the first one is 2)
            (1, 1), // 0 → 1
            (2, 2), // 1 → skips to 4 → 2: new round
            (3, 2),
            (0, 2),
            (1, 2),
            (2, 3),
        ]
    );
}

#[test]
fn if_first_player_leaves_rounds_still_advance() {
    let (mut r, mut random) = table(4, 1);
    do_it(
        &mut r,
        &mut random,
        0,
        Action::Eliminate {
            player: PlayerId(1),
            by: None,
        },
    );
    // The one who started was 1 and has left: the turn passes by itself, to 2.
    let t = &r.game().turn;
    assert_eq!((t.active.0, t.round), (2, 1));
    let v = passes(&mut r, &mut random, 6);
    assert_eq!(
        v,
        vec![
            (3, 1),
            (0, 1),
            (2, 2), // from 0 it passes through seat 1 (empty): new round
            (3, 2),
            (0, 2),
            (2, 3),
        ]
    );
}

#[test]
fn starting_at_seat_zero_changes_nothing() {
    let (mut r, mut random) = table(3, 0);
    let v = passes(&mut r, &mut random, 4);
    assert_eq!(v, vec![(1, 1), (2, 1), (0, 2), (1, 2)]);
}

#[test]
fn alone_each_turn_is_a_round() {
    let (mut r, mut random) = table(2, 1);
    do_it(
        &mut r,
        &mut random,
        0,
        Action::Eliminate {
            player: PlayerId(0),
            by: None,
        },
    );
    let v = passes(&mut r, &mut random, 2);
    assert_eq!(v, vec![(1, 2), (1, 3)]);
}
