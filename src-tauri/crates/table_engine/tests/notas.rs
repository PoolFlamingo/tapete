//! The players' notes: who sees them, who touches them, when they are deleted and that
//! undo does not take them away.

mod common;

use common::*;
use table_engine::action::{Action, Intent};
use table_engine::{patch, view, Log, PlayerId, Rejection, Rng, UndoMode, Viewer};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn asks(r: &mut Log, random: &mut Rng, actor: PlayerId, action: Action) -> Result<(), Rejection> {
    let t = 10_000 + r.game().seq;
    r.process(&Intent { actor, action }, random, t).map(|_| ())
}

fn add(text: &str, temporary: bool, private: bool) -> Action {
    Action::AddNote {
        text: text.into(),
        temporary,
        private,
    }
}

fn texts(r: &Log, m: Viewer) -> Vec<String> {
    view(r.game(), m)
        .general
        .notes
        .into_iter()
        .map(|n| n.text)
        .collect()
}

#[test]
fn private_ones_only_visible_to_author() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    asks(&mut r, &mut random, A, add("2 de maná rojo", true, true)).unwrap();
    asks(
        &mut r,
        &mut random,
        A,
        add("Tesoro sacrificado", false, false),
    )
    .unwrap();
    assert_eq!(
        texts(&r, Viewer::Player(A)),
        vec!["2 de maná rojo", "Tesoro sacrificado"]
    );
    assert_eq!(texts(&r, Viewer::Player(B)), vec!["Tesoro sacrificado"]);
    assert_eq!(texts(&r, Viewer::Spectator), vec!["Tesoro sacrificado"]);
    // Not even the replay with everything in sight shows the private ones.
    assert_eq!(texts(&r, Viewer::Everything), vec!["Tesoro sacrificado"]);
}

#[test]
fn other_players_patch_omits_private() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    let h = r
        .process(
            &Intent {
                actor: A,
                action: add("secreto", false, true),
            },
            &mut random,
            5_000,
        )
        .unwrap();
    let of_the_other = patch(r.game(), &h.touched, Viewer::Player(B));
    let notes = of_the_other.general.map(|g| g.notes).unwrap_or_default();
    assert!(notes.is_empty());
    let own = patch(r.game(), &h.touched, Viewer::Player(A));
    assert_eq!(own.general.unwrap().notes.len(), 1);
}

#[test]
fn each_player_touches_only_their_own() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    asks(&mut r, &mut random, A, add("mía", false, false)).unwrap();
    let id = r.game().notes[0].id;
    let edit = |text: &str| Action::EditNote {
        id,
        text: text.into(),
        temporary: false,
        private: false,
    };
    assert_eq!(
        asks(&mut r, &mut random, B, edit("de B")),
        Err(Rejection::NotPermitted)
    );
    assert_eq!(
        asks(&mut r, &mut random, B, Action::RemoveNote { id }),
        Err(Rejection::NotPermitted)
    );
    asks(&mut r, &mut random, A, edit("  cambiada  ")).unwrap();
    assert_eq!(r.game().notes[0].text, "cambiada");
    asks(&mut r, &mut random, A, Action::RemoveNote { id }).unwrap();
    assert!(r.game().notes.is_empty());
    assert_eq!(
        asks(&mut r, &mut random, A, Action::RemoveNote { id }),
        Err(Rejection::NotFound)
    );
}

#[test]
fn note_can_become_private_or_temporary_later() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    asks(&mut r, &mut random, A, add("x", false, false)).unwrap();
    let id = r.game().notes[0].id;
    asks(
        &mut r,
        &mut random,
        A,
        Action::EditNote {
            id,
            text: "x".into(),
            temporary: true,
            private: true,
        },
    )
    .unwrap();
    assert!(texts(&r, Viewer::Player(B)).is_empty());
    assert!(r.game().notes[0].temporary);
}

#[test]
fn the_limits() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    assert_eq!(
        asks(&mut r, &mut random, A, add("   ", false, false)),
        Err(Rejection::Limit)
    );
    let long = "a".repeat(201);
    assert_eq!(
        asks(&mut r, &mut random, A, add(&long, false, false)),
        Err(Rejection::Limit)
    );
    for i in 0..30 {
        asks(&mut r, &mut random, A, add(&format!("n{i}"), false, false)).unwrap();
    }
    assert_eq!(
        asks(&mut r, &mut random, A, add("una más", false, false)),
        Err(Rejection::Limit)
    );
    // The cap is per player.
    asks(&mut r, &mut random, B, add("de B", false, false)).unwrap();
}

#[test]
fn temporary_ones_clear_on_pass_turn() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    asks(&mut r, &mut random, A, add("hasta el final", true, false)).unwrap();
    asks(&mut r, &mut random, B, add("temporal privada", true, true)).unwrap();
    asks(&mut r, &mut random, A, add("fija", false, false)).unwrap();
    let active = r.game().turn.active;
    asks(&mut r, &mut random, active, Action::PassTurn).unwrap();
    let remaining: Vec<_> = r.game().notes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(remaining, vec!["fija"]);
}

#[test]
fn undo_keeps_notes() {
    for mode in [UndoMode::Unlimited, UndoMode::OwnLast] {
        let (mut r, mut random) = started(2, mode);
        asks(
            &mut r,
            &mut random,
            A,
            Action::Life {
                player: A,
                delta: -3,
            },
        )
        .unwrap();
        asks(&mut r, &mut random, A, add("tras la vida", false, false)).unwrap();
        // A note does not count as "the last action": the life change is undone.
        asks(&mut r, &mut random, A, Action::Undo { until: None }).unwrap();
        assert_eq!(r.game().player(A).unwrap().life, 40, "{mode:?}");
        assert_eq!(r.game().notes.len(), 1, "{mode:?}");
        // Removing a note is not undone either: it does not come back with another undo.
        let id = r.game().notes[0].id;
        asks(&mut r, &mut random, A, Action::RemoveNote { id }).unwrap();
        let _ = asks(&mut r, &mut random, A, Action::Undo { until: None });
        assert!(r.game().notes.is_empty(), "{mode:?}");
    }
}

#[test]
fn without_notes_fingerprint_is_unchanged() {
    let (r, _) = started(2, UndoMode::Unlimited);
    let json = serde_json::to_string(r.game()).unwrap();
    assert!(!json.contains("\"notes\""));
}
