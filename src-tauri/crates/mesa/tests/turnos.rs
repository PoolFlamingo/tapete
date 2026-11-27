//! El orden de los turnos (G7): se juega por asientos desde el primer
//! jugador, se salta a los eliminados y la ronda sube al pasar por el primero.

mod common;

use common::*;
use mesa::action::Intent;
use mesa::setup::initialize;
use mesa::{Action, Log, PlayerId, Rng, UndoMode};

/// `n` jugadores que ya se han quedado con su mano y empieza `primero`.
fn table(n: usize, primero: u8) -> (Log, Rng) {
    let mut c = config(n);
    c.first = Some(PlayerId(primero));
    let mut r = Log::new_card(
        initialize("p".into(), c, 5, 0).unwrap(),
        UndoMode::Unlimited,
    );
    let mut azar = Rng::new(1);
    for j in 0..n as u8 {
        r.process(
            &Intent {
                actor: PlayerId(j),
                action: Action::KeepHand { to_bottom: vec![] },
            },
            &mut azar,
            1_000,
        )
        .unwrap();
    }
    (r, azar)
}

fn do_it(r: &mut Log, azar: &mut Rng, actor: u8, accion: Action) {
    r.process(
        &Intent {
            actor: PlayerId(actor),
            action: accion,
        },
        azar,
        2_000,
    )
    .unwrap();
}

/// Pasa el turno `veces` veces y devuelve (quién juega, ronda) tras cada una.
fn passes(r: &mut Log, azar: &mut Rng, veces: usize) -> Vec<(u8, u32)> {
    (0..veces)
        .map(|_| {
            let activo = r.game().turn.active.0;
            do_it(r, azar, activo, Action::PassTurn);
            let t = &r.game().turn;
            (t.active.0, t.round)
        })
        .collect()
}

#[test]
fn eliminated_player_is_skipped_and_round_rises_at_first() {
    // Empieza el asiento 2 y el 4 está fuera.
    let (mut r, mut azar) = table(5, 2);
    do_it(
        &mut r,
        &mut azar,
        0,
        Action::Eliminate {
            player: PlayerId(4),
            by: None,
        },
    );
    assert_eq!(r.game().turn.active, PlayerId(2));
    assert_eq!(r.game().turn.round, 1);
    let v = passes(&mut r, &mut azar, 8);
    assert_eq!(
        v,
        vec![
            (3, 1), // 2 → 3
            (0, 1), // 3 → 0 (pasa por el asiento 0, pero el primero es el 2)
            (1, 1), // 0 → 1
            (2, 2), // 1 → salta al 4 → 2: ronda nueva
            (3, 2),
            (0, 2),
            (1, 2),
            (2, 3),
        ]
    );
}

#[test]
fn if_first_player_leaves_rounds_still_advance() {
    let (mut r, mut azar) = table(4, 1);
    do_it(
        &mut r,
        &mut azar,
        0,
        Action::Eliminate {
            player: PlayerId(1),
            by: None,
        },
    );
    // El que empezaba era el 1 y ha salido: pasa el turno solo, al 2.
    let t = &r.game().turn;
    assert_eq!((t.active.0, t.round), (2, 1));
    let v = passes(&mut r, &mut azar, 6);
    assert_eq!(
        v,
        vec![
            (3, 1),
            (0, 1),
            (2, 2), // del 0 pasa por el asiento 1 (vacío): ronda nueva
            (3, 2),
            (0, 2),
            (2, 3),
        ]
    );
}

#[test]
fn starting_at_seat_zero_changes_nothing() {
    let (mut r, mut azar) = table(3, 0);
    let v = passes(&mut r, &mut azar, 4);
    assert_eq!(v, vec![(1, 1), (2, 1), (0, 2), (1, 2)]);
}

#[test]
fn alone_each_turn_is_a_round() {
    let (mut r, mut azar) = table(2, 1);
    do_it(
        &mut r,
        &mut azar,
        0,
        Action::Eliminate {
            player: PlayerId(0),
            by: None,
        },
    );
    let v = passes(&mut r, &mut azar, 2);
    assert_eq!(v, vec![(1, 2), (1, 3)]);
}
