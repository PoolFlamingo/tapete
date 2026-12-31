//! Undo, redo and replay (A8), fingerprint (A9) and mulligan (A7).

mod common;

use common::*;
use table_engine::action::{Action, Change, Intent};
use table_engine::format::MulliganMode;
use table_engine::model::{Zone, ZoneRef};
use table_engine::{fingerprint, Log, PlayerId, Rejection, Rng, UndoMode};

fn action_count(r: &mut Log, random: &mut Rng, gen: &mut Rng, n: usize, players: usize) {
    let mut made = 0;
    let mut t = 5_000;
    while made < n {
        let i = random_intent(r.game(), gen, players);
        t += 1;
        if matches!(i.action, Action::Undo { .. } | Action::Redo) {
            continue;
        }
        if r.process(&i, random, t).is_ok() {
            made += 1;
        }
    }
}

#[test]
fn undoing_20_of_300_is_as_if_never_done() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    // With a seed whose redo does not resolve a `Reorder` again after a shuffle: redone,
    // the shuffle gives a different order (as at the table) and that `Reorder` is no longer
    // valid, and is rejected.
    let mut gen = Rng::new(3);
    action_count(&mut r, &mut random, &mut gen, 280, 2);
    let at_280 = fingerprint(r.game());
    let seq_280 = r.game().seq;
    action_count(&mut r, &mut random, &mut gen, 20, 2);
    for _ in 0..20 {
        r.process(
            &Intent {
                actor: PlayerId(0),
                action: Action::Undo { until: None },
            },
            &mut random,
            9_999,
        )
        .unwrap();
    }
    assert_eq!(fingerprint(r.game()), at_280);
    assert_eq!(fingerprint(&r.within(seq_280).unwrap()), at_280);
    // Redo 10: ten new events.
    let before = r.events.len();
    for _ in 0..10 {
        r.process(
            &Intent {
                actor: PlayerId(0),
                action: Action::Redo,
            },
            &mut random,
            10_000,
        )
        .unwrap();
    }
    assert_eq!(r.events.len(), before + 10);
}

#[test]
fn undo_up_to_a_log_line() {
    let (mut r, mut random) = started(1, UndoMode::Unlimited);
    let mut gen = Rng::new(2);
    action_count(&mut r, &mut random, &mut gen, 30, 1);
    let seq = r.game().seq;
    let target = fingerprint(&r.within(seq - 10).unwrap());
    // The `seq - 9` line and everything after.
    let from_side = r
        .events
        .iter()
        .find(|e| e.seq > seq - 10)
        .map(|e| e.seq)
        .unwrap();
    r.process(
        &Intent {
            actor: PlayerId(0),
            action: Action::Undo {
                until: Some(from_side),
            },
        },
        &mut random,
        1,
    )
    .unwrap();
    assert_eq!(fingerprint(r.game()), target);
    // The log that is shown no longer has what was undone or the `Restore`.
    let in_effect = r.in_effect();
    assert!(in_effect.iter().all(|e| e.seq < from_side));
    assert_eq!(
        in_effect.len(),
        r.events.iter().filter(|e| e.seq < from_side).count()
    );
}

#[test]
fn multiplayer_only_own_last() {
    let (mut r, mut random) = started(2, UndoMode::OwnLast);
    let draw = |j: u8| Intent {
        actor: PlayerId(j),
        action: Action::Life {
            player: PlayerId(j),
            delta: 1,
        },
    };
    let undo_it = |j: u8| Intent {
        actor: PlayerId(j),
        action: Action::Undo { until: None },
    };
    r.process(&draw(0), &mut random, 1).unwrap();
    r.process(&draw(1), &mut random, 2).unwrap();
    assert_eq!(
        r.process(&undo_it(0), &mut random, 3).err(),
        Some(Rejection::NotAllowed),
        "someone else did something afterwards"
    );
    r.process(&undo_it(1), &mut random, 4).unwrap();
    assert_eq!(r.game().player(PlayerId(1)).unwrap().life, 40);
    // Nobody has done anything since: it is redone, but only by whoever undid it.
    let redo_it = |j: u8| Intent {
        actor: PlayerId(j),
        action: Action::Redo,
    };
    assert_eq!(
        r.process(&redo_it(0), &mut random, 5).err(),
        Some(Rejection::NotAllowed)
    );
    r.process(&redo_it(1), &mut random, 6).unwrap();
    assert_eq!(r.game().player(PlayerId(1)).unwrap().life, 41);
    // Someone else plays: what was undone can no longer come back.
    r.process(&undo_it(1), &mut random, 7).unwrap();
    r.process(&draw(0), &mut random, 8).unwrap();
    assert_eq!(
        r.process(&redo_it(1), &mut random, 9).err(),
        Some(Rejection::NotAllowed),
        "the table is another one"
    );
}

#[test]
fn late_guest_follows_host() {
    let (mut host, mut random) = started(2, UndoMode::Unlimited);
    let mut gen = Rng::new(3);
    action_count(&mut host, &mut random, &mut gen, 60, 2);
    // Joins with a snapshot.
    let mut guest = Log::new_card(host.game().clone(), UndoMode::OwnLast);
    let from_side = host.events.len();
    action_count(&mut host, &mut random, &mut gen, 20, 2);
    host.process(
        &Intent {
            actor: PlayerId(0),
            action: Action::Undo { until: None },
        },
        &mut random,
        1,
    )
    .unwrap();
    for ev in &host.events[from_side..] {
        guest.receive(ev.clone()).unwrap();
    }
    assert_eq!(fingerprint(guest.game()), fingerprint(host.game()));
    // An out-of-order event is rejected and changes nothing.
    let old = host.events[from_side].clone();
    let h = fingerprint(guest.game());
    assert!(guest.receive(old).is_err());
    assert_eq!(fingerprint(guest.game()), h);
}

#[test]
fn replay_reaches_any_moment() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    let mut gen = Rng::new(4);
    action_count(&mut r, &mut random, &mut gen, 130, 2);
    // Applying one by one from the beginning.
    let mut p = r.initial.clone();
    for ev in &r.events {
        table_engine::apply(&mut p, ev).unwrap();
        assert_eq!(
            fingerprint(&r.within(ev.seq).unwrap()),
            fingerprint(&p),
            "en({})",
            ev.seq
        );
    }
    assert!(!r.snapshots.is_empty());
}

#[test]
fn fingerprint_stable_and_sensitive() {
    let p = game(2);
    assert_eq!(fingerprint(&p), fingerprint(&p.clone()));
    assert_eq!(fingerprint(&p).len(), 16);
    let mut q = p.clone();
    q.players[0].life -= 1;
    assert_ne!(fingerprint(&p), fingerprint(&q));
    // No HashMap in the model (code review).
    for f in ["model.rs", "format.rs", "sparring/mod.rs"] {
        let src =
            std::fs::read_to_string(format!("{}/src/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        assert!(
            !src.contains("HashMap<") && !src.contains("HashSet<"),
            "{f} uses HashMap"
        );
    }
    // No clock or outside randomness in the crate.
    for f in std::fs::read_dir(format!("{}/src", env!("CARGO_MANIFEST_DIR"))).unwrap() {
        let f = f.unwrap().path();
        if f.is_file() {
            let src = std::fs::read_to_string(&f).unwrap();
            for forbidden in ["SystemTime", "Instant::", "rand::"] {
                assert!(!src.contains(forbidden), "{f:?} uses {forbidden}");
            }
        }
    }
}

fn mulligan(mode: MulliganMode, mulligans: usize, to_bottom: usize) -> Result<(), Rejection> {
    let mut cfg = config(1);
    cfg.options.mulligan = mode;
    let p = table_engine::setup::initialize("m".into(), cfg, 5, 0).unwrap();
    let mut r = Log::new_card(p, UndoMode::Unlimited);
    let mut random = Rng::new(6);
    let me = PlayerId(0);
    for _ in 0..mulligans {
        r.process(
            &Intent {
                actor: me,
                action: Action::Mulligan,
            },
            &mut random,
            0,
        )?;
        assert_eq!(r.game().zone(&ZoneRef::from(me, Zone::Hand)).len(), 7);
    }
    let hand = r.game().zone(&ZoneRef::from(me, Zone::Hand)).to_vec();
    let bottom = hand[..to_bottom].to_vec();
    r.process(
        &Intent {
            actor: me,
            action: Action::KeepHand {
                to_bottom: bottom.clone(),
            },
        },
        &mut random,
        0,
    )?;
    let lib = r.game().zone(&ZoneRef::from(me, Zone::Library));
    assert_eq!(&lib[lib.len() - to_bottom..], &bottom[..]);
    assert!(r.game().mulligan.is_none());
    assert_eq!(r.game().turn.number, 1);
    Ok(())
}

#[test]
fn london_mulligan() {
    assert!(mulligan(MulliganMode::London, 0, 0).is_ok());
    assert!(mulligan(MulliganMode::London, 1, 1).is_ok());
    assert!(mulligan(MulliganMode::London, 2, 2).is_ok());
    assert_eq!(mulligan(MulliganMode::London, 2, 1), Err(Rejection::Limit));
    assert!(mulligan(MulliganMode::LondonFirstFree, 1, 0).is_ok());
    assert!(mulligan(MulliganMode::LondonFirstFree, 2, 1).is_ok());
    assert_eq!(
        mulligan(MulliganMode::LondonFirstFree, 1, 1),
        Err(Rejection::Limit)
    );
    assert!(mulligan(MulliganMode::Friendly, 3, 0).is_ok());
    assert!(mulligan(MulliganMode::Free, 1, 3).is_ok());
}

#[test]
fn no_one_starts_until_all_decide() {
    let p = game(3);
    let mut r = Log::new_card(p, UndoMode::Unlimited);
    let mut random = Rng::new(1);
    let keep_hand = |j: u8| Intent {
        actor: PlayerId(j),
        action: Action::KeepHand { to_bottom: vec![] },
    };
    r.process(&keep_hand(0), &mut random, 0).unwrap();
    assert_eq!(
        r.process(
            &Intent {
                actor: PlayerId(0),
                action: Action::PassTurn
            },
            &mut random,
            0
        )
        .err(),
        Some(Rejection::NotAllowed)
    );
    r.process(&keep_hand(1), &mut random, 0).unwrap();
    assert!(r.game().mulligan.is_some());
    r.process(&keep_hand(2), &mut random, 0).unwrap();
    assert!(r.game().mulligan.is_none());
    // With 3 players the first one does draw.
    assert_eq!(
        r.game().zone(&ZoneRef::from(PlayerId(0), Zone::Hand)).len(),
        8
    );
}

#[test]
fn saved_game_rebuilds_identically() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    let mut gen = Rng::new(9);
    action_count(&mut r, &mut random, &mut gen, 120, 2);
    let json = serde_json::to_string(&(&r.initial, &r.events)).unwrap();
    let (initial, events): (table_engine::Game, Vec<table_engine::Event>) =
        serde_json::from_str(&json).unwrap();
    let mut another = Log::rebuild(initial, events, UndoMode::Unlimited).unwrap();
    assert_eq!(fingerprint(another.game()), fingerprint(r.game()));
    // And what came before saving can be undone.
    another
        .process(
            &Intent {
                actor: PlayerId(0),
                action: Action::Undo { until: None },
            },
            &mut random,
            1,
        )
        .unwrap();
}

#[test]
fn undoing_mine_keeps_what_others_said() {
    let (mut r, mut random) = started(2, UndoMode::OwnLast);
    let from = |j: u8, action: Action| Intent {
        actor: PlayerId(j),
        action,
    };
    let life = Action::Life {
        player: PlayerId(0),
        delta: -3,
    };
    r.process(&from(0, life), &mut random, 1).unwrap();
    let chat = r.game().seq + 1;
    r.process(
        &from(
            1,
            Action::Chat {
                text: "¡ay!".into(),
            },
        ),
        &mut random,
        2,
    )
    .unwrap();
    r.process(&from(0, Action::Undo { until: None }), &mut random, 3)
        .unwrap();
    assert_eq!(r.game().player(PlayerId(0)).unwrap().life, 40);
    let in_effect: Vec<u64> = r.in_effect().iter().map(|e| e.seq).collect();
    assert!(in_effect.contains(&chat), "the chat is still in the log");
    assert!(r.in_undone(chat), "but its moment no longer exists");
    assert!(!r.in_undone(chat - 2));
}

fn life(j: u8, delta: i32) -> Intent {
    Intent {
        actor: PlayerId(j),
        action: Action::Life {
            player: PlayerId(j),
            delta,
        },
    }
}

fn ask(j: u8, action: Action) -> Intent {
    Intent {
        actor: PlayerId(j),
        action,
    }
}

const UNDO: Action = Action::Undo { until: None };

#[test]
fn multiplayer_undoes_and_redoes_all_of_mine_in_a_row() {
    let (mut r, mut random) = started(2, UndoMode::OwnLast);
    let lives = |r: &Log| [0, 1].map(|j| r.game().player(PlayerId(j)).unwrap().life);
    r.process(&life(1, -1), &mut random, 1).unwrap();
    for _ in 0..3 {
        r.process(&life(0, -1), &mut random, 2).unwrap();
    }
    for _ in 0..3 {
        r.process(&ask(0, UNDO), &mut random, 3).unwrap();
    }
    assert_eq!(lives(&r), [40, 39]);
    assert!(
        r.process(&ask(0, UNDO), &mut random, 4).is_err(),
        "the next one is someone else's"
    );
    // A chat in the middle changes nothing.
    r.process(&ask(1, Action::Chat { text: "ok".into() }), &mut random, 5)
        .unwrap();
    for _ in 0..3 {
        r.process(&ask(0, Action::Redo), &mut random, 6).unwrap();
    }
    assert_eq!(lives(&r), [37, 39]);
    assert!(r.process(&ask(0, Action::Redo), &mut random, 7).is_err());
    // With mine undone, the other one's is again the last that counts.
    for _ in 0..3 {
        r.process(&ask(0, UNDO), &mut random, 8).unwrap();
    }
    r.process(&ask(1, UNDO), &mut random, 9).unwrap();
    assert_eq!(lives(&r), [40, 40]);
    // They come back in order: first theirs, which was undone last.
    assert!(r.process(&ask(0, Action::Redo), &mut random, 10).is_err());
    r.process(&ask(1, Action::Redo), &mut random, 11).unwrap();
    r.process(&ask(0, Action::Redo), &mut random, 12).unwrap();
    assert_eq!(lives(&r), [39, 39]);
}

#[test]
fn multiplayer_undoes_up_to_a_line_only_over_mine() {
    let (mut r, mut random) = started(2, UndoMode::OwnLast);
    r.process(&life(1, -1), &mut random, 1).unwrap();
    let theirs = r.game().seq;
    for _ in 0..3 {
        r.process(&life(0, -1), &mut random, 2).unwrap();
    }
    let up_to = |k: u64| ask(0, Action::Undo { until: Some(k) });
    assert!(r.process(&up_to(theirs), &mut random, 3).is_err());
    r.process(&up_to(theirs + 1), &mut random, 4).unwrap();
    assert_eq!(r.game().player(PlayerId(0)).unwrap().life, 40);
    assert_eq!(r.game().player(PlayerId(1)).unwrap().life, 39);
}

/// What was undone is known by whoever has the events: the guest who carries on as host and the
/// game that is saved and resumed.
#[test]
fn redo_survives_saving_and_changing_host() {
    for mode in [UndoMode::Unlimited, UndoMode::OwnLast] {
        let (mut r, mut random) = started(1, mode);
        let mut guest = Log::new_card(r.game().clone(), mode);
        let from = r.events.len();
        r.process(
            &ask(
                0,
                Action::RollDice {
                    dice: vec![(20, 2), (6, 1)],
                },
            ),
            &mut random,
            1,
        )
        .unwrap();
        r.process(
            &ask(
                0,
                Action::Coin {
                    count: 3,
                    until_lost: false,
                    thumbs: 1,
                },
            ),
            &mut random,
            1,
        )
        .unwrap();
        r.process(&life(0, -2), &mut random, 1).unwrap();
        r.process(&life(0, -5), &mut random, 2).unwrap();
        for _ in 0..4 {
            r.process(&ask(0, UNDO), &mut random, 3).unwrap();
        }
        for ev in r.events[from..].iter().cloned() {
            guest.receive(ev).unwrap();
        }
        let saved = Log::rebuild(r.initial.clone(), r.events.clone(), mode).unwrap();
        for mut other in [r, guest, saved] {
            let mut redo = || {
                other
                    .process(&ask(0, Action::Redo), &mut random, 4)
                    .unwrap()
                    .event
                    .change
            };
            assert!(
                matches!(redo(), Change::Dice { rolls, .. } if rolls.iter().map(|r| r.faces).eq([20, 20, 6]))
            );
            assert!(
                matches!(redo(), Change::Coins { coin_flips, until_lost: false, .. }
                    if coin_flips.len() == 3 && coin_flips.iter().all(|c| c.len() == 2))
            );
            redo();
            redo();
            assert_eq!(other.game().player(PlayerId(0)).unwrap().life, 33);
            assert!(!other.can_redo());
        }
    }
}
