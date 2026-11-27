//! Las notas de los jugadores: quién las ve, quién las toca, cuándo se
//! borran y que deshacer no se las lleva.

mod common;

use common::*;
use mesa::action::{Action, Intent};
use mesa::{patch, view, Log, PlayerId, Rejection, Rng, UndoMode, Viewer};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn asks(r: &mut Log, azar: &mut Rng, actor: PlayerId, accion: Action) -> Result<(), Rejection> {
    let t = 10_000 + r.game().seq;
    r.process(
        &Intent {
            actor,
            action: accion,
        },
        azar,
        t,
    )
    .map(|_| ())
}

fn add(texto: &str, temporal: bool, privada: bool) -> Action {
    Action::AddNote {
        text: texto.into(),
        temporary: temporal,
        private: privada,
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
    let (mut r, mut azar) = started(2, UndoMode::Unlimited);
    asks(&mut r, &mut azar, A, add("2 de maná rojo", true, true)).unwrap();
    asks(
        &mut r,
        &mut azar,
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
    // Ni la repetición con todo a la vista enseña lo privado.
    assert_eq!(texts(&r, Viewer::Everything), vec!["Tesoro sacrificado"]);
}

#[test]
fn other_players_patch_omits_private() {
    let (mut r, mut azar) = started(2, UndoMode::Unlimited);
    let h = r
        .process(
            &Intent {
                actor: A,
                action: add("secreto", false, true),
            },
            &mut azar,
            5_000,
        )
        .unwrap();
    let del_otro = patch(r.game(), &h.touched, Viewer::Player(B));
    let notas = del_otro.general.map(|g| g.notes).unwrap_or_default();
    assert!(notas.is_empty());
    let propio = patch(r.game(), &h.touched, Viewer::Player(A));
    assert_eq!(propio.general.unwrap().notes.len(), 1);
}

#[test]
fn each_player_touches_only_their_own() {
    let (mut r, mut azar) = started(2, UndoMode::Unlimited);
    asks(&mut r, &mut azar, A, add("mía", false, false)).unwrap();
    let id = r.game().notes[0].id;
    let editar = |texto: &str| Action::EditNote {
        id,
        text: texto.into(),
        temporary: false,
        private: false,
    };
    assert_eq!(
        asks(&mut r, &mut azar, B, editar("de B")),
        Err(Rejection::NotPermitted)
    );
    assert_eq!(
        asks(&mut r, &mut azar, B, Action::RemoveNote { id }),
        Err(Rejection::NotPermitted)
    );
    asks(&mut r, &mut azar, A, editar("  cambiada  ")).unwrap();
    assert_eq!(r.game().notes[0].text, "cambiada");
    asks(&mut r, &mut azar, A, Action::RemoveNote { id }).unwrap();
    assert!(r.game().notes.is_empty());
    assert_eq!(
        asks(&mut r, &mut azar, A, Action::RemoveNote { id }),
        Err(Rejection::NotFound)
    );
}

#[test]
fn note_can_become_private_or_temporary_later() {
    let (mut r, mut azar) = started(2, UndoMode::Unlimited);
    asks(&mut r, &mut azar, A, add("x", false, false)).unwrap();
    let id = r.game().notes[0].id;
    asks(
        &mut r,
        &mut azar,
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
    let (mut r, mut azar) = started(2, UndoMode::Unlimited);
    assert_eq!(
        asks(&mut r, &mut azar, A, add("   ", false, false)),
        Err(Rejection::Limit)
    );
    let larga = "a".repeat(201);
    assert_eq!(
        asks(&mut r, &mut azar, A, add(&larga, false, false)),
        Err(Rejection::Limit)
    );
    for i in 0..30 {
        asks(&mut r, &mut azar, A, add(&format!("n{i}"), false, false)).unwrap();
    }
    assert_eq!(
        asks(&mut r, &mut azar, A, add("una más", false, false)),
        Err(Rejection::Limit)
    );
    // El tope es de cada jugador.
    asks(&mut r, &mut azar, B, add("de B", false, false)).unwrap();
}

#[test]
fn temporary_ones_clear_on_pass_turn() {
    let (mut r, mut azar) = started(2, UndoMode::Unlimited);
    asks(&mut r, &mut azar, A, add("hasta el final", true, false)).unwrap();
    asks(&mut r, &mut azar, B, add("temporal privada", true, true)).unwrap();
    asks(&mut r, &mut azar, A, add("fija", false, false)).unwrap();
    let activo = r.game().turn.active;
    asks(&mut r, &mut azar, activo, Action::PassTurn).unwrap();
    let quedan: Vec<_> = r.game().notes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(quedan, vec!["fija"]);
}

#[test]
fn undo_keeps_notes() {
    for modo in [UndoMode::Unlimited, UndoMode::OwnLast] {
        let (mut r, mut azar) = started(2, modo);
        asks(
            &mut r,
            &mut azar,
            A,
            Action::Life {
                player: A,
                delta: -3,
            },
        )
        .unwrap();
        asks(&mut r, &mut azar, A, add("tras la vida", false, false)).unwrap();
        // Una nota no cuenta como «la última acción»: se deshace la vida.
        asks(&mut r, &mut azar, A, Action::Undo { until: None }).unwrap();
        assert_eq!(r.game().player(A).unwrap().life, 40, "{modo:?}");
        assert_eq!(r.game().notes.len(), 1, "{modo:?}");
        // Quitar una nota tampoco se deshace: no vuelve con otro deshacer.
        let id = r.game().notes[0].id;
        asks(&mut r, &mut azar, A, Action::RemoveNote { id }).unwrap();
        let _ = asks(&mut r, &mut azar, A, Action::Undo { until: None });
        assert!(r.game().notes.is_empty(), "{modo:?}");
    }
}

#[test]
fn without_notes_fingerprint_is_unchanged() {
    let (r, _) = started(2, UndoMode::Unlimited);
    let json = serde_json::to_string(r.game()).unwrap();
    assert!(!json.contains("\"notas\""));
}
