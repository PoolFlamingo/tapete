//! Engine property tests (A6, A9, A10): a thousand random intents.

mod common;

use common::*;
use table_engine::apply::apply;
use table_engine::view::{apply_patch, patch, view};
use table_engine::{fingerprint, Change, Event, PlayerId, Rng, UndoMode, Viewer};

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
                                    panic!("different card after {:?}:\n{a:?}\n{b:?}", i.action);
                                }
                            }
                            assert_eq!(
                                v.cards.len(),
                                whole.cards.len(),
                                "number of cards after {:?}",
                                i.action
                            );
                            assert_eq!(v.zones, whole.zones, "zones after {:?}", i.action);
                            assert_eq!(*v, whole, "patch ≠ view after {:?}", i.action);
                        }
                        no_leaks(r.game(), &whole, *m);
                    }
                }
            }
            Err(_) => assert_eq!(
                before,
                fingerprint(r.game()),
                "a rejection changed the game"
            ),
        }
    }
    assert!(valid > steps / 4, "too few valid ones: {valid}");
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
        // Actors that do not exist, made-up cards…
        if k % 7 == 0 {
            i.actor = PlayerId(9);
        }
        let ev = Event {
            seq: if k % 13 == 0 { p.seq + 5 } else { p.seq + 1 },
            actor: table_engine::action::Actor::Player(i.actor),
            t_ms: k,
            change: Change::Action {
                action: i.action,
                random: if k % 3 == 0 { None } else { Some(k) },
                dealt_damage: Vec::new(),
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
