//! Who is out of the game (G8): life, poison and commander damage, with the teams'
//! shared life, and that the view tells it.

mod common;

use common::*;
use table_engine::action::Intent;
use table_engine::format::{Format, Options, TeamMode, Variants};
use table_engine::model::{Team, Zone, ZoneRef};
use table_engine::setup::initialize;
use table_engine::{
    out_of_game, patch, view, Action, CardId, Cause, Log, PlayerId, Rng, TeamId, UndoMode, Viewer,
};

fn table(n: usize) -> (Log, Rng) {
    let mut r = Log::new_card(game(n), UndoMode::Unlimited);
    let mut random = Rng::new(5);
    for j in 0..n as u8 {
        do_it(
            &mut r,
            &mut random,
            j,
            Action::KeepHand { to_bottom: vec![] },
        );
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

fn commander(r: &Log, from: u8) -> CardId {
    *r.game()
        .zone(&ZoneRef::from(PlayerId(from), Zone::Command))
        .first()
        .expect("the commander is in the command zone")
}

fn cause(r: &Log, j: u8) -> Option<Cause> {
    out_of_game(r.game(), PlayerId(j))
}

#[test]
fn no_one_is_out_at_start() {
    let (r, _) = table(3);
    assert!((0..3).all(|j| cause(&r, j).is_none()));
}

#[test]
fn at_zero_life_or_less() {
    let (mut r, mut random) = table(2);
    do_it(
        &mut r,
        &mut random,
        1,
        Action::Life {
            player: PlayerId(0),
            delta: -39,
        },
    );
    assert_eq!(cause(&r, 0), None, "with 1 life still in play");
    do_it(
        &mut r,
        &mut random,
        1,
        Action::Life {
            player: PlayerId(0),
            delta: -5,
        },
    );
    assert_eq!(cause(&r, 0), Some(Cause::Life));
    assert_eq!(cause(&r, 1), None);
}

#[test]
fn at_poison_limit() {
    let (mut r, mut random) = table(2);
    do_it(
        &mut r,
        &mut random,
        1,
        Action::Poison {
            player: PlayerId(0),
            delta: 9,
        },
    );
    assert_eq!(cause(&r, 0), None);
    do_it(
        &mut r,
        &mut random,
        1,
        Action::Poison {
            player: PlayerId(0),
            delta: 1,
        },
    );
    assert_eq!(cause(&r, 0), Some(Cause::Poison));
}

#[test]
fn twenty_one_from_one_commander_and_says_whose() {
    let (mut r, mut random) = table(3);
    let of_two = commander(&r, 2);
    // 20 from one are not enough, nor adding 11 + 11 from different commanders.
    do_it(
        &mut r,
        &mut random,
        2,
        Action::CommanderDamage {
            player: PlayerId(0),
            commander: of_two,
            delta: 20,
        },
    );
    assert_eq!(cause(&r, 0), None);
    do_it(
        &mut r,
        &mut random,
        2,
        Action::CommanderDamage {
            player: PlayerId(0),
            commander: of_two,
            delta: 1,
        },
    );
    assert_eq!(
        cause(&r, 0),
        Some(Cause::Commander {
            from: PlayerId(2),
            card: of_two
        })
    );
}

#[test]
fn eliminated_players_are_not_warned_again() {
    let (mut r, mut random) = table(2);
    do_it(
        &mut r,
        &mut random,
        1,
        Action::Life {
            player: PlayerId(0),
            delta: -50,
        },
    );
    assert!(cause(&r, 0).is_some());
    do_it(
        &mut r,
        &mut random,
        0,
        Action::Eliminate {
            player: PlayerId(0),
            by: Some(PlayerId(1)),
        },
    );
    assert_eq!(cause(&r, 0), None);
    assert_eq!(
        r.game().player(PlayerId(0)).unwrap().eliminated,
        Some(table_engine::model::Elimination {
            round: 1,
            by: Some(PlayerId(1))
        })
    );
}

#[test]
fn shared_life_uses_the_team_total() {
    let variants = Variants {
        teams: TeamMode::Teams {
            friendly_fire: false,
        },
        ..Variants::default()
    };
    let mut c = config(4);
    c.options = Options::factory_default(Format::Commander, &variants, 4);
    let life = c.options.starting_life;
    c.variants = variants;
    c.teams = [0u8, 1]
        .into_iter()
        .map(|i| Team {
            id: TeamId(i),
            name: format!("E{i}"),
            color: "#fff".into(),
            shared_life: Some(life),
        })
        .collect();
    for (i, j) in c.players.iter_mut().enumerate() {
        j.team = Some(TeamId((i / 2) as u8));
    }
    let mut r = Log::new_card(
        initialize("p".into(), c, 7, 1_000).unwrap(),
        UndoMode::Unlimited,
    );
    let mut random = Rng::new(3);
    for j in 0..4u8 {
        do_it(
            &mut r,
            &mut random,
            j,
            Action::KeepHand { to_bottom: vec![] },
        );
    }
    do_it(
        &mut r,
        &mut random,
        2,
        Action::Life {
            player: PlayerId(0),
            delta: -life,
        },
    );
    // Each one's life is not touched, but both of the team are out.
    assert_eq!(cause(&r, 0), Some(Cause::Life));
    assert_eq!(cause(&r, 1), Some(Cause::Life));
    assert_eq!(cause(&r, 2), None);
    // And the patch also carries the teammate, who did not change as a player.
    let touched = table_engine::apply::Touched {
        general: true,
        ..Default::default()
    };
    let p = patch(r.game(), &touched, Viewer::Everything);
    let in_patch = |id: u8| p.players.iter().find(|j| j.id == PlayerId(id));
    assert!(in_patch(1).is_some_and(|j| j.out_of_game == Some(Cause::Life)));
    assert!(
        in_patch(2).is_some_and(|j| j.out_of_game.is_none()),
        "the other team goes too (general changed), without warnings"
    );
}

#[test]
fn view_carries_cause_to_each_viewer() {
    let (mut r, mut random) = table(2);
    do_it(
        &mut r,
        &mut random,
        1,
        Action::Poison {
            player: PlayerId(0),
            delta: 10,
        },
    );
    for m in [
        Viewer::Everything,
        Viewer::Player(PlayerId(1)),
        Viewer::Spectator,
    ] {
        let v = view(r.game(), m);
        assert_eq!(v.players[0].out_of_game, Some(Cause::Poison));
        assert_eq!(v.players[1].out_of_game, None);
    }
}

#[test]
fn keeping_for_absent_player_respects_mulligan() {
    use table_engine::absence::default_keep;
    let mut r = Log::new_card(game(2), UndoMode::Unlimited);
    let mut random = Rng::new(5);
    // With a hand of 7 and no mulligans: keeps them all.
    let Some(Action::KeepHand { to_bottom }) = default_keep(r.game(), PlayerId(0)) else {
        panic!("in the mulligan one can keep");
    };
    assert!(to_bottom.is_empty());
    // Two mulligans (the first free): one to the bottom, and it is accepted as is.
    do_it(&mut r, &mut random, 0, Action::Mulligan);
    do_it(&mut r, &mut random, 0, Action::Mulligan);
    let Some(a) = default_keep(r.game(), PlayerId(0)) else {
        panic!("still undecided");
    };
    match &a {
        Action::KeepHand { to_bottom } => assert_eq!(to_bottom.len(), 1),
        another => panic!("{another:?}"),
    }
    do_it(&mut r, &mut random, 0, a);
    // Already decided: there is nothing to do for them; and the other is still pending.
    assert!(default_keep(r.game(), PlayerId(0)).is_none());
    assert!(default_keep(r.game(), PlayerId(1)).is_some());
    // Outside the mulligan neither.
    do_it(
        &mut r,
        &mut random,
        1,
        Action::KeepHand { to_bottom: vec![] },
    );
    assert!(default_keep(r.game(), PlayerId(1)).is_none());
}
