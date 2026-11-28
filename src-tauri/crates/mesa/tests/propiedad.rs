//! Tests de propiedad del motor (A6, A9, A10): mil intenciones al azar.

mod common;

use common::*;
use mesa::apply::apply;
use mesa::view::{apply_patch, patch, view};
use mesa::{fingerprint, Change, Event, PlayerId, Rng, UndoMode, Viewer};

fn play(seed: u64, n: usize, steps: usize, look: bool) -> String {
    let (mut r, _) = started(n, UndoMode::Unlimited);
    let mut random = Rng::new(seed);
    let mut gen = Rng::new(seed ^ 0xabcdef);
    let viewers: Vec<Viewer> = (0..n)
        .map(|j| Viewer::Player(PlayerId(j as u8)))
        .chain([Viewer::Spectator])
        .collect();
    let mut views: Vec<_> = viewers.iter().map(|m| view(r.game(), *m)).collect();
    let mut valid = 0;
    for step in 0..steps {
        let i = random_intent(r.game(), &mut gen, n);
        let before = fingerprint(r.game());
        match r.process(&i, &mut random, 3_000 + step as u64) {
            Ok(h) => {
                valid += 1;
                if look {
                    for (m, v) in viewers.iter().zip(views.iter_mut()) {
                        let pa = patch(r.game(), &h.touched, *m);
                        apply_patch(v, &pa);
                        let whole = view(r.game(), *m);
                        if *v != whole {
                            for (a, b) in v.cards.iter().zip(whole.cards.iter()) {
                                if a != b {
                                    panic!("carta distinta tras {:?}:\n{a:?}\n{b:?}", i.action);
                                }
                            }
                            assert_eq!(
                                v.cards.len(),
                                whole.cards.len(),
                                "nº de cartas tras {:?}",
                                i.action
                            );
                            assert_eq!(v.zones, whole.zones, "zonas tras {:?}", i.action);
                            assert_eq!(*v, whole, "parche ≠ vista tras {:?}", i.action);
                        }
                        no_leaks(r.game(), &whole, *m);
                    }
                }
            }
            Err(_) => assert_eq!(
                before,
                fingerprint(r.game()),
                "un rechazo cambió la partida"
            ),
        }
    }
    assert!(valid > steps / 4, "muy pocas válidas: {valid}");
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
    let mut applied = 0;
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
        let before = fingerprint(&p);
        match apply(&mut p, &ev) {
            Ok(_) => applied += 1,
            Err(_) => assert_eq!(before, fingerprint(&p)),
        }
    }
    assert!(applied > 100);
}
