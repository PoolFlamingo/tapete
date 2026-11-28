//! The game summary (H1): places by elimination order, with draws, concessions and
//! teams.

mod common;

use common::*;
use table_engine::action::Intent;
use table_engine::format::{Format, Options, TeamMode, Variants};
use table_engine::model::{Outcome, Team, WinMethod};
use table_engine::setup::initialize;
use table_engine::{summarize, Action, Log, PlayerId, Rng, TeamId, UndoMode};

fn start(mut r: Log, n: u8) -> (Log, Rng) {
    let mut random = Rng::new(5);
    for j in 0..n {
        do_it(
            &mut r,
            &mut random,
            j,
            Action::KeepHand { to_bottom: vec![] },
            1_000,
        );
    }
    (r, random)
}

fn do_it(r: &mut Log, random: &mut Rng, actor: u8, action: Action, t: u64) {
    r.process(
        &Intent {
            actor: PlayerId(actor),
            action,
        },
        random,
        t,
    )
    .unwrap();
}

fn placings(r: &Log) -> Vec<(u8, u32)> {
    summarize(r)
        .placings
        .iter()
        .map(|x| (x.player.0, x.placing))
        .collect()
}

fn out(r: &mut Log, random: &mut Rng, j: u8, by: u8, t: u64) {
    do_it(
        r,
        random,
        by,
        Action::Eliminate {
            player: PlayerId(j),
            by: Some(PlayerId(by)),
        },
        t,
    );
}

fn finish(winners: &[u8], how: WinMethod) -> Action {
    Action::Finish {
        outcome: Outcome {
            winners: winners.iter().map(|g| PlayerId(*g)).collect(),
            how,
            note: String::new(),
        },
    }
}

#[test]
fn last_to_fall_places_better_in_the_same_round() {
    let (mut r, mut random) = start(Log::new_card(game(4), UndoMode::Unlimited), 4);
    out(&mut r, &mut random, 2, 0, 2_000);
    out(&mut r, &mut random, 1, 0, 3_000);
    out(&mut r, &mut random, 3, 0, 4_000);
    // 0 wins; 2, 1 and 3 fell in that order (all three in round 1).
    assert_eq!(placings(&r), vec![(0, 1), (3, 2), (1, 3), (2, 4)]);
    let s = summarize(&r);
    assert!(s
        .placings
        .iter()
        .all(|x| x.player.0 == 0 || x.round == Some(1)));
    assert_eq!(s.placings[1].by, Some(PlayerId(0)));
    assert_eq!(s.duration_ms, 4_000 - 1_000);
}

#[test]
fn conceding_counts_as_losing() {
    let (mut r, mut random) = start(Log::new_card(game(3), UndoMode::Unlimited), 3);
    do_it(&mut r, &mut random, 1, Action::Concede, 2_000);
    do_it(&mut r, &mut random, 2, Action::Concede, 3_000);
    assert_eq!(placings(&r), vec![(0, 1), (2, 2), (1, 3)]);
    assert_eq!(summarize(&r).placings[2].by, None);
}

#[test]
fn outcome_ranks_winners_and_a_draw_shares_first() {
    let (mut r, mut random) = start(Log::new_card(game(3), UndoMode::Unlimited), 3);
    out(&mut r, &mut random, 2, 0, 2_000);
    do_it(
        &mut r,
        &mut random,
        0,
        finish(&[0, 1], WinMethod::Draw),
        3_000,
    );
    assert_eq!(placings(&r), vec![(0, 1), (1, 1), (2, 3)]);
}

#[test]
fn survivors_without_winning_rank_after_winners() {
    let (mut r, mut random) = start(Log::new_card(game(3), UndoMode::Unlimited), 3);
    do_it(
        &mut r,
        &mut random,
        0,
        finish(&[1], WinMethod::Combo),
        2_000,
    );
    assert_eq!(placings(&r), vec![(1, 1), (0, 2), (2, 2)]);
}

#[test]
fn teammates_share_placing() {
    let variants = Variants {
        teams: TeamMode::Teams {
            friendly_fire: false,
        },
        ..Variants::default()
    };
    let mut c = config(4);
    c.options = Options::factory_default(Format::Commander, &variants, 4);
    c.variants = variants;
    c.teams = [0u8, 1]
        .into_iter()
        .map(|i| Team {
            id: TeamId(i),
            name: format!("E{i}"),
            color: "#fff".into(),
            shared_life: None,
        })
        .collect();
    for (i, j) in c.players.iter_mut().enumerate() {
        j.team = Some(TeamId((i / 2) as u8));
    }
    let (mut r, mut random) = start(
        Log::new_card(
            initialize("p".into(), c, 7, 1_000).unwrap(),
            UndoMode::Unlimited,
        ),
        4,
    );
    out(&mut r, &mut random, 2, 0, 2_000);
    out(&mut r, &mut random, 3, 0, 3_000);
    // Team 0 (0 and 1) is still standing; 3 fell later than 2, but they are teammates and
    // share the place of the best one.
    assert_eq!(placings(&r), vec![(0, 1), (1, 1), (2, 3), (3, 3)]);
}

#[test]
fn losing_to_the_solo_opponent_is_not_winning() {
    let (mut r, mut random) = start(Log::new_card(game(1), UndoMode::Unlimited), 1);
    do_it(
        &mut r,
        &mut random,
        0,
        finish(&[], WinMethod::Combat),
        2_000,
    );
    assert_eq!(placings(&r), vec![(0, 2)]);
}

#[test]
fn nameless_draw_is_shared_by_survivors() {
    let (mut r, mut random) = start(Log::new_card(game(3), UndoMode::Unlimited), 3);
    out(&mut r, &mut random, 2, 0, 2_000);
    do_it(&mut r, &mut random, 0, finish(&[], WinMethod::Draw), 3_000);
    assert_eq!(placings(&r), vec![(0, 1), (1, 1), (2, 3)]);
}
