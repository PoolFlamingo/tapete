//! Engine property tests (A6, A9, A10): a thousand random intents.

mod common;

use common::*;
use table_engine::action::{Destination, DestinationZone, Intent, Position};
use table_engine::apply::apply;
use table_engine::model::{ArrowKind, Endpoint, Zone, ZoneRef};
use table_engine::view::{apply_patch, patch, view};
use table_engine::{
    fingerprint, Action, CardId, Change, Event, Game, Log, PlayerId, Rng, UndoMode, Viewer,
};

fn play(seed: u64, n: usize, steps: usize, look: bool) -> String {
    play_with(started(n, UndoMode::Unlimited).0, seed, n, steps, look)
}

fn play_with(mut r: Log, seed: u64, n: usize, steps: usize, look: bool) -> String {
    let mut random = Rng::new(seed);
    let mut gen = Rng::new(seed ^ 0xabcdef);
    let viewers: Vec<Viewer> = (0..n)
        .map(|j| Viewer::Player(PlayerId(j as u8)))
        .chain([Viewer::Spectator])
        .collect();
    let mut views: Vec<_> = viewers.iter().map(|m| view(r.game(), *m)).collect();
    let mut valid = 0;
    for step in 0..steps {
        let i = with_ghosts(r.game(), &mut gen, n);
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

/// Like `random_intent`; if the ghosts fight, sometimes one of them is attacked, or their
/// creatures are touched, or they are asked to block.
fn with_ghosts(p: &Game, gen: &mut Rng, n: usize) -> Intent {
    let fights = p.variants.ghosts.is_some();
    if !fights || gen.below(4) > 0 {
        return random_intent(p, gen, n);
    }
    let ghost = if gen.coin() {
        Endpoint::Ghost
    } else {
        Endpoint::OtherGhost(gen.below(3) as u8)
    };
    let me = p.turn.active;
    let any = |gen: &mut Rng, seat: PlayerId| {
        let v = p.zone(&ZoneRef::from(seat, Zone::Battlefield));
        v.get(gen.below(v.len() as u64) as usize)
            .copied()
            .unwrap_or(CardId(99_998))
    };
    let seat = PlayerId(200 + gen.below(3) as u8);
    let theirs = any(gen, seat);
    let to = |zone: Zone, player: Option<PlayerId>| Action::Move {
        cards: vec![theirs],
        to: Destination {
            zone: DestinationZone::Owned(zone),
            player,
            position: Position::Top,
        },
        how: None,
    };
    let action = match gen.below(12) {
        0..=2 => Action::Arrow {
            from: Endpoint::Card(any(gen, me)),
            to: ghost,
            kind: ArrowKind::Attack,
        },
        3 | 4 => Action::GhostBlocks { ghost },
        5 => to(Zone::Graveyard, None),
        6 => to(Zone::Hand, None),
        7 => to(Zone::Exile, None),
        8 => Action::TakeControl {
            cards: vec![theirs],
            until_end_of_turn: gen.coin(),
        },
        9 => Action::GiveControl {
            cards: vec![any(gen, me)],
            to: seat,
        },
        10 => Action::GhostMana {
            ghost,
            lands: gen.below(3) as i32 - 1,
            rocks: 0,
        },
        _ => {
            if gen.below(4) == 0 {
                Action::RemoveGhost { ghost: 0 }
            } else {
                Action::AddGhost
            }
        }
    };
    Intent { actor: me, action }
}

#[test]
fn ghosts_that_fight_keep_the_rules_of_the_table() {
    for seed in [3, 4, 5] {
        let look = seed == 3;
        let a = play_with(started_with_ghosts(2).0, seed, 1, 600, look);
        let b = play_with(started_with_ghosts(2).0, seed, 1, 600, false);
        assert_eq!(a, b);
    }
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
                ghosts: None,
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
