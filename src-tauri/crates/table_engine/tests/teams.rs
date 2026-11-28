//! Teams (G4): who counts as an opponent and shared life.

mod common;

use common::*;
use table_engine::action::Intent;
use table_engine::format::{Format, Options, TeamMode, Variants};
use table_engine::model::{Outcome, Team, WinMethod};
use table_engine::setup::initialize;
use table_engine::{Action, Log, PlayerId, Rng, TeamId, UndoMode, Viewer};

const A: TeamId = TeamId(0);
const B: TeamId = TeamId(1);

/// Four players in two teams (0 and 1 against 2 and 3), all already with their hands.
fn team_table(mode: TeamMode, shared: bool) -> (Log, Rng) {
    team_table_with(mode, shared, false)
}

fn team_table_with(mode: TeamMode, shared: bool, private_hands_in_team: bool) -> (Log, Rng) {
    let variants = Variants {
        teams: mode,
        private_hands_in_team,
        ..Variants::default()
    };
    let mut c = config(4);
    c.options = Options::factory_default(Format::Commander, &variants, 4);
    let life = c.options.starting_life;
    c.variants = variants;
    c.teams = [(A, "Rojo"), (B, "Azul")]
        .into_iter()
        .map(|(id, name)| Team {
            id,
            name: name.into(),
            color: "#fff".into(),
            shared_life: shared.then_some(life),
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
        r.process(
            &Intent {
                actor: PlayerId(j),
                action: Action::KeepHand { to_bottom: vec![] },
            },
            &mut random,
            2_000,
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
        3_000,
    )
    .unwrap();
}

fn life(r: &Log, j: u8) -> i32 {
    r.game().player(PlayerId(j)).unwrap().life
}

fn lives(r: &Log) -> [i32; 4] {
    [life(r, 0), life(r, 1), life(r, 2), life(r, 3)]
}

#[test]
fn without_friendly_fire_drain_spares_teammate() {
    let (mut r, mut random) = team_table(
        TeamMode::Teams {
            friendly_fire: false,
        },
        false,
    );
    do_it(&mut r, &mut random, 0, Action::Drain { n: 2 });
    // 1 is on 0's team: does not lose; 2 and 3 lose 2 each and 0 gains 4.
    assert_eq!(lives(&r), [44, 40, 38, 38]);
}

#[test]
fn friendly_fire_drain_hits_everyone_else() {
    let (mut r, mut random) = team_table(
        TeamMode::Teams {
            friendly_fire: true,
        },
        false,
    );
    do_it(&mut r, &mut random, 0, Action::Drain { n: 2 });
    assert_eq!(lives(&r), [46, 38, 38, 38]);
}

#[test]
fn life_to_all_opponents_respects_friendly_fire() {
    let (mut r, mut random) = team_table(
        TeamMode::Teams {
            friendly_fire: false,
        },
        false,
    );
    do_it(
        &mut r,
        &mut random,
        2,
        Action::LifeToAll {
            delta: -3,
            opponents_only: true,
        },
    );
    assert_eq!(lives(&r), [37, 37, 40, 40]);

    let (mut r, mut random) = team_table(
        TeamMode::Teams {
            friendly_fire: true,
        },
        false,
    );
    do_it(
        &mut r,
        &mut random,
        2,
        Action::LifeToAll {
            delta: -3,
            opponents_only: true,
        },
    );
    assert_eq!(lives(&r), [37, 37, 40, 37]);
}

#[test]
fn without_teams_everyone_is_an_opponent() {
    let (mut r, mut random) = {
        let mut r = Log::new_card(game(4), UndoMode::Unlimited);
        let mut random = Rng::new(3);
        for j in 0..4u8 {
            do_it(
                &mut r,
                &mut random,
                j,
                Action::KeepHand { to_bottom: vec![] },
            );
        }
        (r, random)
    };
    do_it(&mut r, &mut random, 0, Action::Drain { n: 1 });
    assert_eq!(lives(&r), [43, 39, 39, 39]);
}

#[test]
fn opponents_exclude_eliminated_players() {
    let (mut r, mut random) = team_table(
        TeamMode::Teams {
            friendly_fire: false,
        },
        false,
    );
    do_it(
        &mut r,
        &mut random,
        0,
        Action::Eliminate {
            player: PlayerId(3),
            by: None,
        },
    );
    assert_eq!(
        r.game().opponents(PlayerId(0)),
        vec![PlayerId(2)],
        "the teammate does not count and neither does the eliminated one"
    );
}

#[test]
fn shared_life_damage_to_one_lowers_the_team() {
    let (mut r, mut random) = team_table(
        TeamMode::Teams {
            friendly_fire: false,
        },
        true,
    );
    do_it(
        &mut r,
        &mut random,
        2,
        Action::Life {
            player: PlayerId(0),
            delta: -7,
        },
    );
    let p = r.game();
    let red = p.teams.iter().find(|e| e.id == A).unwrap();
    assert_eq!(red.shared_life, Some(33));
    // Each player's is not touched: the one that counts is the team's.
    assert_eq!(life(&r, 0), 40);
    assert_eq!(life(&r, 1), 40);
    // And both read it the same in the view, with the other team's intact.
    for me in [0u8, 1, 2] {
        let v = table_engine::view(r.game(), Viewer::Player(PlayerId(me)));
        let red = v.general.teams.iter().find(|e| e.id == A).unwrap();
        let blue = v.general.teams.iter().find(|e| e.id == B).unwrap();
        assert_eq!(red.shared_life, Some(33));
        assert_eq!(blue.shared_life, Some(40));
    }
}

#[test]
fn shared_life_drain_hits_each_opponent_and_adds_to_own_team() {
    let (mut r, mut random) = team_table(
        TeamMode::Teams {
            friendly_fire: false,
        },
        true,
    );
    do_it(&mut r, &mut random, 0, Action::Drain { n: 2 });
    let p = r.game();
    let get = |e| p.teams.iter().find(|x| x.id == e).unwrap().shared_life;
    // Blue has two opponents at 0: loses 2 for each; red gains what was drained.
    assert_eq!(get(B), Some(36));
    assert_eq!(get(A), Some(44));
}

#[test]
fn two_headed_gives_30_shared_life_per_pair() {
    let variants = Variants {
        teams: TeamMode::TwoHeadedGiant,
        ..Variants::default()
    };
    let mut c = config(4);
    c.options = Options::factory_default(Format::Commander, &variants, 4);
    c.variants = variants;
    let p = initialize("p".into(), c, 1, 0).unwrap();
    assert_eq!(p.teams.len(), 2);
    assert!(p.teams.iter().all(|e| e.shared_life == Some(30)));
    let eq = |j: u8| p.player(PlayerId(j)).unwrap().team;
    assert_eq!(eq(0), eq(1));
    assert_eq!(eq(2), eq(3));
    assert_ne!(eq(0), eq(2));
    // Without friendly fire.
    assert_eq!(p.opponents(PlayerId(0)), vec![PlayerId(2), PlayerId(3)]);
}

#[test]
fn a_team_wins_together() {
    let (mut r, mut random) = team_table(
        TeamMode::Teams {
            friendly_fire: false,
        },
        false,
    );
    do_it(
        &mut r,
        &mut random,
        0,
        Action::Finish {
            outcome: Outcome {
                winners: vec![PlayerId(0), PlayerId(1)],
                how: WinMethod::Combat,
                note: String::new(),
            },
        },
    );
    let end = r.game().end.clone().unwrap();
    assert_eq!(end.winners, vec![PlayerId(0), PlayerId(1)]);
}

#[test]
fn unknown_team_is_an_error_at_start() {
    let mut c = config(2);
    c.players[0].team = Some(TeamId(5));
    assert!(initialize("p".into(), c, 1, 0).is_err());
}

/// How many cards of `from`'s hand `looks` sees (with their ids), according to their view.
fn sees_hand(r: &Log, looks: Viewer, from: u8) -> Option<usize> {
    let v = table_engine::view::view(r.game(), looks);
    let z = v
        .zones
        .iter()
        .find(|z| {
            z.zone
                == table_engine::model::ZoneRef::Owned {
                    player: PlayerId(from),
                    zone: table_engine::model::Zone::Hand,
                }
        })
        .unwrap();
    // `count` always arrives; the ids and faces, only if seen.
    assert!(z.count > 0);
    z.cards.as_ref().map(|c| c.len())
}

#[test]
fn teammates_see_hands_and_opponents_do_not() {
    let (r, _) = team_table(
        TeamMode::Teams {
            friendly_fire: false,
        },
        false,
    );
    let j = |i: u8| Viewer::Player(PlayerId(i));
    // 0 and 1 are teammates; 2 and 3, opponents of both.
    assert!(sees_hand(&r, j(0), 1).is_some());
    assert!(sees_hand(&r, j(1), 0).is_some());
    assert!(sees_hand(&r, j(2), 3).is_some());
    assert!(sees_hand(&r, j(0), 2).is_none());
    assert!(sees_hand(&r, j(2), 0).is_none());
    // A spectator sees none.
    assert!(sees_hand(&r, Viewer::Spectator, 0).is_none());
    assert!(sees_hand(&r, Viewer::Spectator, 1).is_none());
}

#[test]
fn two_headed_too_and_without_teams_no_one_sees_other_hands() {
    let (r, _) = team_table(TeamMode::TwoHeadedGiant, true);
    assert!(sees_hand(&r, Viewer::Player(PlayerId(0)), 1).is_some());
    assert!(sees_hand(&r, Viewer::Player(PlayerId(0)), 2).is_none());
    // Without teams (everyone for themselves) someone else's hand is still theirs.
    let p = initialize("p".into(), config(4), 7, 1_000).unwrap();
    let r = Log::new_card(p, UndoMode::Unlimited);
    assert!(sees_hand(&r, Viewer::Player(PlayerId(0)), 1).is_none());
}

#[test]
fn private_team_hands_hide_from_teammates() {
    let (r, _) = team_table_with(
        TeamMode::Teams {
            friendly_fire: false,
        },
        false,
        true,
    );
    assert!(sees_hand(&r, Viewer::Player(PlayerId(0)), 1).is_none());
    assert!(sees_hand(&r, Viewer::Player(PlayerId(1)), 0).is_none());
    // Their own, yes.
    assert!(sees_hand(&r, Viewer::Player(PlayerId(0)), 0).is_some());
}

#[test]
fn draws_show_in_teammate_patch_not_opponent() {
    let (mut r, mut random) = team_table(
        TeamMode::Teams {
            friendly_fire: false,
        },
        false,
    );
    do_it(&mut r, &mut random, 1, Action::Draw { n: 1 });
    let ok = |m: Viewer| {
        // The view after the event shows the hand to the teammate and not to the opponent.
        let v = table_engine::view::view(r.game(), m);
        v.zones
            .iter()
            .find(|z| {
                z.zone
                    == table_engine::model::ZoneRef::Owned {
                        player: PlayerId(1),
                        zone: table_engine::model::Zone::Hand,
                    }
            })
            .unwrap()
            .cards
            .is_some()
    };
    assert!(ok(Viewer::Player(PlayerId(0))));
    assert!(!ok(Viewer::Player(PlayerId(2))));
}
