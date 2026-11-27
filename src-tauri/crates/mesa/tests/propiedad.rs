//! Tests de propiedad del motor (A6, A9, A10): mil intenciones al azar.

mod common;

use common::*;
use mesa::apply::apply;
use mesa::view::{apply_patch, patch, view};
use mesa::{fingerprint, Change, Event, PlayerId, Rng, UndoMode, Viewer};

fn play(semilla: u64, n: usize, pasos: usize, mirar: bool) -> String {
    let (mut r, _) = started(n, UndoMode::Unlimited);
    let mut azar = Rng::new(semilla);
    let mut gen = Rng::new(semilla ^ 0xabcdef);
    let miradores: Vec<Viewer> = (0..n)
        .map(|j| Viewer::Player(PlayerId(j as u8)))
        .chain([Viewer::Spectator])
        .collect();
    let mut vistas: Vec<_> = miradores.iter().map(|m| view(r.game(), *m)).collect();
    let mut validas = 0;
    for paso in 0..pasos {
        let i = random_intent(r.game(), &mut gen, n);
        let antes = fingerprint(r.game());
        match r.process(&i, &mut azar, 3_000 + paso as u64) {
            Ok(h) => {
                validas += 1;
                if mirar {
                    for (m, v) in miradores.iter().zip(vistas.iter_mut()) {
                        let pa = patch(r.game(), &h.touched, *m);
                        apply_patch(v, &pa);
                        let entera = view(r.game(), *m);
                        if *v != entera {
                            for (a, b) in v.cards.iter().zip(entera.cards.iter()) {
                                if a != b {
                                    panic!("carta distinta tras {:?}:\n{a:?}\n{b:?}", i.action);
                                }
                            }
                            assert_eq!(
                                v.cards.len(),
                                entera.cards.len(),
                                "nº de cartas tras {:?}",
                                i.action
                            );
                            assert_eq!(v.zones, entera.zones, "zonas tras {:?}", i.action);
                            assert_eq!(*v, entera, "parche ≠ vista tras {:?}", i.action);
                        }
                        no_leaks(r.game(), &entera, *m);
                    }
                }
            }
            Err(_) => assert_eq!(antes, fingerprint(r.game()), "un rechazo cambió la partida"),
        }
    }
    assert!(validas > pasos / 4, "muy pocas válidas: {validas}");
    fingerprint(r.game())
}

#[test]
fn thousand_intents_no_panic_and_deterministic() {
    let a = play(7, 4, 1_000, false);
    let b = play(7, 4, 1_000, false);
    assert_eq!(a, b);
    let c = play(8, 4, 1_000, false);
    assert_ne!(a, c);
}

#[test]
fn views_hide_hidden_info_and_patches_reach_the_view() {
    play(11, 3, 400, true);
    play(12, 1, 300, true);
}

#[test]
fn arbitrary_events_break_nothing() {
    let (r, _) = started(2, UndoMode::Unlimited);
    let mut p = r.game().clone();
    let mut gen = Rng::new(5);
    let mut aplicados = 0;
    for k in 0..2_000u64 {
        let mut i = random_intent(&p, &mut gen, 2);
        // Actores que no existen, cartas inventadas…
        if k % 7 == 0 {
            i.actor = PlayerId(9);
        }
        let ev = Event {
            seq: if k % 13 == 0 { p.seq + 5 } else { p.seq + 1 },
            actor: mesa::action::Actor::Player(i.actor),
            t_ms: k,
            change: Change::Action {
                action: i.action,
                random: if k % 3 == 0 { None } else { Some(k) },
            },
        };
        let antes = fingerprint(&p);
        match apply(&mut p, &ev) {
            Ok(_) => aplicados += 1,
            Err(_) => assert_eq!(antes, fingerprint(&p)),
        }
    }
    assert!(aplicados > 100);
}
