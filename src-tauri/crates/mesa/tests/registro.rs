//! Deshacer, rehacer y repetición (A8), huella (A9) y mulligan (A7).

mod common;

use common::*;
use mesa::action::{Action, Intent};
use mesa::format::MulliganMode;
use mesa::model::{Zone, ZoneRef};
use mesa::{fingerprint, Log, PlayerId, Rejection, Rng, UndoMode};

fn action_count(r: &mut Log, azar: &mut Rng, gen: &mut Rng, n: usize, jugadores: usize) {
    let mut hechas = 0;
    let mut t = 5_000;
    while hechas < n {
        let i = random_intent(r.game(), gen, jugadores);
        t += 1;
        if matches!(i.action, Action::Undo { .. } | Action::Redo) {
            continue;
        }
        if r.process(&i, azar, t).is_ok() {
            hechas += 1;
        }
    }
}

#[test]
fn undoing_20_of_300_is_as_if_never_done() {
    let (mut r, mut azar) = started(2, UndoMode::Unlimited);
    // Con una semilla cuyo rehacer no vuelve a resolver un `Ordenar` tras un
    // barajado: rehecho, el barajado da otro orden (como en la mesa) y ese
    // `Ordenar` ya no vale, y se rechaza.
    let mut gen = Rng::new(3);
    action_count(&mut r, &mut azar, &mut gen, 280, 2);
    let a_los_280 = fingerprint(r.game());
    let seq_280 = r.game().seq;
    action_count(&mut r, &mut azar, &mut gen, 20, 2);
    for _ in 0..20 {
        r.process(
            &Intent {
                actor: PlayerId(0),
                action: Action::Undo { until: None },
            },
            &mut azar,
            9_999,
        )
        .unwrap();
    }
    assert_eq!(fingerprint(r.game()), a_los_280);
    assert_eq!(fingerprint(&r.within(seq_280).unwrap()), a_los_280);
    // Rehacer 10: diez eventos nuevos.
    let antes = r.events.len();
    for _ in 0..10 {
        r.process(
            &Intent {
                actor: PlayerId(0),
                action: Action::Redo,
            },
            &mut azar,
            10_000,
        )
        .unwrap();
    }
    assert_eq!(r.events.len(), antes + 10);
}

#[test]
fn undo_up_to_a_log_line() {
    let (mut r, mut azar) = started(1, UndoMode::Unlimited);
    let mut gen = Rng::new(2);
    action_count(&mut r, &mut azar, &mut gen, 30, 1);
    let seq = r.game().seq;
    let objetivo = fingerprint(&r.within(seq - 10).unwrap());
    // La línea `seq - 9` y todo lo de después.
    let desde = r
        .events
        .iter()
        .find(|e| e.seq > seq - 10)
        .map(|e| e.seq)
        .unwrap();
    r.process(
        &Intent {
            actor: PlayerId(0),
            action: Action::Undo { until: Some(desde) },
        },
        &mut azar,
        1,
    )
    .unwrap();
    assert_eq!(fingerprint(r.game()), objetivo);
    // El registro que se enseña ya no tiene lo deshecho ni el `Restaurar`.
    let vigentes = r.in_effect();
    assert!(vigentes.iter().all(|e| e.seq < desde));
    assert_eq!(
        vigentes.len(),
        r.events.iter().filter(|e| e.seq < desde).count()
    );
}

#[test]
fn multiplayer_only_own_last() {
    let (mut r, mut azar) = started(2, UndoMode::OwnLast);
    let robar = |j: u8| Intent {
        actor: PlayerId(j),
        action: Action::Life {
            player: PlayerId(j),
            delta: 1,
        },
    };
    let deshacer = |j: u8| Intent {
        actor: PlayerId(j),
        action: Action::Undo { until: None },
    };
    r.process(&robar(0), &mut azar, 1).unwrap();
    r.process(&robar(1), &mut azar, 2).unwrap();
    assert_eq!(
        r.process(&deshacer(0), &mut azar, 3).err(),
        Some(Rejection::NotAllowed),
        "otro hizo algo después"
    );
    r.process(&deshacer(1), &mut azar, 4).unwrap();
    assert_eq!(r.game().player(PlayerId(1)).unwrap().life, 40);
    assert_eq!(
        r.process(
            &Intent {
                actor: PlayerId(1),
                action: Action::Redo
            },
            &mut azar,
            5
        )
        .err(),
        Some(Rejection::NotAllowed)
    );
}

#[test]
fn late_guest_follows_host() {
    let (mut host, mut azar) = started(2, UndoMode::Unlimited);
    let mut gen = Rng::new(3);
    action_count(&mut host, &mut azar, &mut gen, 60, 2);
    // Entra con una instantánea.
    let mut invitado = Log::new_card(host.game().clone(), UndoMode::OwnLast);
    let desde = host.events.len();
    action_count(&mut host, &mut azar, &mut gen, 20, 2);
    host.process(
        &Intent {
            actor: PlayerId(0),
            action: Action::Undo { until: None },
        },
        &mut azar,
        1,
    )
    .unwrap();
    for ev in &host.events[desde..] {
        invitado.receive(ev.clone()).unwrap();
    }
    assert_eq!(fingerprint(invitado.game()), fingerprint(host.game()));
    // Un evento fuera de orden se rechaza y no cambia nada.
    let viejo = host.events[desde].clone();
    let h = fingerprint(invitado.game());
    assert!(invitado.receive(viejo).is_err());
    assert_eq!(fingerprint(invitado.game()), h);
}

#[test]
fn replay_reaches_any_moment() {
    let (mut r, mut azar) = started(2, UndoMode::Unlimited);
    let mut gen = Rng::new(4);
    action_count(&mut r, &mut azar, &mut gen, 130, 2);
    // Aplicando uno a uno desde el principio.
    let mut p = r.initial.clone();
    for ev in &r.events {
        mesa::apply(&mut p, ev).unwrap();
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
    // Ningún HashMap en el modelo (revisión del código).
    for f in ["model.rs", "format.rs", "sparring/mod.rs"] {
        let src =
            std::fs::read_to_string(format!("{}/src/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        assert!(
            !src.contains("HashMap<") && !src.contains("HashSet<"),
            "{f} usa HashMap"
        );
    }
    // Sin reloj ni azar de fuera en el crate.
    for f in std::fs::read_dir(format!("{}/src", env!("CARGO_MANIFEST_DIR"))).unwrap() {
        let f = f.unwrap().path();
        if f.is_file() {
            let src = std::fs::read_to_string(&f).unwrap();
            for prohibido in ["SystemTime", "Instant::", "rand::"] {
                assert!(!src.contains(prohibido), "{f:?} usa {prohibido}");
            }
        }
    }
}

fn mulligan(modo: MulliganMode, mulligans: usize, al_fondo: usize) -> Result<(), Rejection> {
    let mut cfg = config(1);
    cfg.options.mulligan = modo;
    let p = mesa::setup::initialize("m".into(), cfg, 5, 0).unwrap();
    let mut r = Log::new_card(p, UndoMode::Unlimited);
    let mut azar = Rng::new(6);
    let yo = PlayerId(0);
    for _ in 0..mulligans {
        r.process(
            &Intent {
                actor: yo,
                action: Action::Mulligan,
            },
            &mut azar,
            0,
        )?;
        assert_eq!(r.game().zone(&ZoneRef::from(yo, Zone::Hand)).len(), 7);
    }
    let mano = r.game().zone(&ZoneRef::from(yo, Zone::Hand)).to_vec();
    let fondo = mano[..al_fondo].to_vec();
    r.process(
        &Intent {
            actor: yo,
            action: Action::KeepHand {
                to_bottom: fondo.clone(),
            },
        },
        &mut azar,
        0,
    )?;
    let lib = r.game().zone(&ZoneRef::from(yo, Zone::Library));
    assert_eq!(&lib[lib.len() - al_fondo..], &fondo[..]);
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
    let mut azar = Rng::new(1);
    let quedarse = |j: u8| Intent {
        actor: PlayerId(j),
        action: Action::KeepHand { to_bottom: vec![] },
    };
    r.process(&quedarse(0), &mut azar, 0).unwrap();
    assert_eq!(
        r.process(
            &Intent {
                actor: PlayerId(0),
                action: Action::PassTurn
            },
            &mut azar,
            0
        )
        .err(),
        Some(Rejection::NotAllowed)
    );
    r.process(&quedarse(1), &mut azar, 0).unwrap();
    assert!(r.game().mulligan.is_some());
    r.process(&quedarse(2), &mut azar, 0).unwrap();
    assert!(r.game().mulligan.is_none());
    // Con 3 jugadores el primero sí roba.
    assert_eq!(
        r.game().zone(&ZoneRef::from(PlayerId(0), Zone::Hand)).len(),
        8
    );
}

#[test]
fn saved_game_rebuilds_identically() {
    let (mut r, mut azar) = started(2, UndoMode::Unlimited);
    let mut gen = Rng::new(9);
    action_count(&mut r, &mut azar, &mut gen, 120, 2);
    let json = serde_json::to_string(&(&r.initial, &r.events)).unwrap();
    let (inicial, eventos): (mesa::Game, Vec<mesa::Event>) = serde_json::from_str(&json).unwrap();
    let mut otra = Log::rebuild(inicial, eventos, UndoMode::Unlimited).unwrap();
    assert_eq!(fingerprint(otra.game()), fingerprint(r.game()));
    // Y se puede deshacer lo de antes de guardar.
    otra.process(
        &Intent {
            actor: PlayerId(0),
            action: Action::Undo { until: None },
        },
        &mut azar,
        1,
    )
    .unwrap();
}

#[test]
fn undoing_mine_keeps_what_others_said() {
    let (mut r, mut azar) = started(2, UndoMode::OwnLast);
    let de = |j: u8, accion: Action| Intent {
        actor: PlayerId(j),
        action: accion,
    };
    let vida = Action::Life {
        player: PlayerId(0),
        delta: -3,
    };
    r.process(&de(0, vida), &mut azar, 1).unwrap();
    let chat = r.game().seq + 1;
    r.process(
        &de(
            1,
            Action::Chat {
                text: "¡ay!".into(),
            },
        ),
        &mut azar,
        2,
    )
    .unwrap();
    r.process(&de(0, Action::Undo { until: None }), &mut azar, 3)
        .unwrap();
    assert_eq!(r.game().player(PlayerId(0)).unwrap().life, 40);
    let vigentes: Vec<u64> = r.in_effect().iter().map(|e| e.seq).collect();
    assert!(vigentes.contains(&chat), "el chat sigue en el registro");
    assert!(r.in_undone(chat), "pero su momento ya no existe");
    assert!(!r.in_undone(chat - 2));
}
