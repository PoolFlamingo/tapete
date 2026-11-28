//! Quién está fuera de juego (G8): vida, veneno y daño de comandante, con la
//! vida compartida de los equipos, y que la vista lo cuente.

mod common;

use common::*;
use mesa::action::Intent;
use mesa::format::{Format, Options, TeamMode, Variants};
use mesa::model::{Team, Zone, ZoneRef};
use mesa::setup::initialize;
use mesa::{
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
        .expect("el comandante está en la zona de mando")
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
    assert_eq!(cause(&r, 0), None, "con 1 vida sigue en juego");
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
    // 20 de uno no bastan, ni sumar 11 + 11 de comandantes distintos.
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
        Some(mesa::model::Elimination {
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
    // La vida de cada uno no se toca, pero los dos del equipo están fuera.
    assert_eq!(cause(&r, 0), Some(Cause::Life));
    assert_eq!(cause(&r, 1), Some(Cause::Life));
    assert_eq!(cause(&r, 2), None);
    // Y el parche lleva también al compañero, que no cambió como jugador.
    let touched = mesa::apply::Touched {
        general: true,
        ..Default::default()
    };
    let p = patch(r.game(), &touched, Viewer::Everything);
    let in_patch = |id: u8| p.players.iter().find(|j| j.id == PlayerId(id));
    assert!(in_patch(1).is_some_and(|j| j.out_of_game == Some(Cause::Life)));
    assert!(
        in_patch(2).is_some_and(|j| j.out_of_game.is_none()),
        "el otro equipo también va (cambió general), sin avisos"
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
    use mesa::absence::default_keep;
    let mut r = Log::new_card(game(2), UndoMode::Unlimited);
    let mut random = Rng::new(5);
    // Con la mano de 7 y sin mulligans: se queda con todas.
    let Some(Action::KeepHand { to_bottom }) = default_keep(r.game(), PlayerId(0)) else {
        panic!("en el mulligan se puede quedar");
    };
    assert!(to_bottom.is_empty());
    // Dos mulligans (el primero gratis): una al fondo, y se acepta tal cual.
    do_it(&mut r, &mut random, 0, Action::Mulligan);
    do_it(&mut r, &mut random, 0, Action::Mulligan);
    let Some(a) = default_keep(r.game(), PlayerId(0)) else {
        panic!("sigue sin decidir");
    };
    match &a {
        Action::KeepHand { to_bottom } => assert_eq!(to_bottom.len(), 1),
        another => panic!("{another:?}"),
    }
    do_it(&mut r, &mut random, 0, a);
    // Ya decidió: no hay nada que hacer por él; y el otro sigue pendiente.
    assert!(default_keep(r.game(), PlayerId(0)).is_none());
    assert!(default_keep(r.game(), PlayerId(1)).is_some());
    // Fuera del mulligan tampoco.
    do_it(
        &mut r,
        &mut random,
        1,
        Action::KeepHand { to_bottom: vec![] },
    );
    assert!(default_keep(r.game(), PlayerId(1)).is_none());
}
