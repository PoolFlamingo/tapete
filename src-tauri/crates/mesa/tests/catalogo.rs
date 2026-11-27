//! Los eventos guardados con versiones anteriores del catálogo se siguen
//! leyendo (A4): las repeticiones viejas y las partidas guardadas dependen
//! de ello. `catalogo/v<N>.json` se escribe una vez con su versión
//! (`PB_CATALOGO_ESCRIBIR=1 cargo test -p mesa --test catalogo`) y no se
//! toca nunca más.

mod common;

use common::*;
use mesa::action::{Action, Event, Intent};
use mesa::{PlayerId, Rng, UndoMode, CATALOG_VERSION};

fn sample_events() -> Vec<Event> {
    let (mut r, mut azar) = started(2, UndoMode::Unlimited);
    let mut gen = Rng::new(77);
    let mut t = 0;
    while r.events.len() < 120 {
        t += 1;
        let i = random_intent(r.game(), &mut gen, 2);
        let _ = r.process(&i, &mut azar, t);
    }
    r.process(
        &Intent {
            actor: PlayerId(0),
            action: Action::Chat { text: "gg".into() },
        },
        &mut azar,
        t,
    )
    .unwrap();
    // Sin las restauraciones (llevan la partida entera).
    let mut eventos: Vec<Event> = r
        .events
        .into_iter()
        .filter(|e| !matches!(e.change, mesa::Change::Restore { .. }))
        .collect();
    // Lo que añadió cada versión, a mano, por si el azar no lo generó (v2: `TomarControl`).
    let ultimo = eventos.last().cloned().unwrap();
    eventos.push(Event {
        seq: ultimo.seq + 1,
        change: mesa::Change::Action {
            action: Action::TakeControl {
                cards: vec![mesa::CardId(1)],
                until_end_of_turn: true,
            },
            random: None,
        },
        ..ultimo
    });
    // v3: las notas.
    for (k, accion) in [
        Action::AddNote {
            text: "2 de maná rojo".into(),
            temporary: true,
            private: true,
        },
        Action::EditNote {
            id: 1,
            text: "3 de maná".into(),
            temporary: false,
            private: false,
        },
        Action::RemoveNote { id: 1 },
        // v4: el fantasma como uno más y las notas atadas a cartas.
        Action::GhostPoison { delta: 2 },
        Action::Place {
            cards: vec![(mesa::CardId(1), mesa::model::Pos::is_new(10, 20))],
            player: None,
        },
        Action::Arrow {
            from: mesa::model::Endpoint::Card(mesa::CardId(1)),
            to: mesa::model::Endpoint::Ghost,
            kind: mesa::model::ArrowKind::Attack,
        },
        Action::NoteOnCard {
            text: "+2/+0 hasta el final del turno".into(),
            temporary: true,
            private: false,
            card: Some(mesa::CardId(1)),
        },
        Action::AttachNote { id: 2, card: None },
        // v5: las frases amigables del chat.
        Action::QuickNotice {
            kind: mesa::action::QuickMessage::GoodGame,
        },
        Action::QuickNotice {
            kind: mesa::action::QuickMessage::BeRightBack,
        },
        // v6: más rivales imaginados en solitario.
        Action::AddGhost,
        Action::OtherGhostLife {
            ghost: 0,
            delta: -3,
        },
        Action::OtherGhostPoison { ghost: 0, delta: 1 },
        Action::OtherGhostCommanderDamage {
            ghost: 0,
            commander: mesa::CardId(1),
            delta: 2,
        },
        Action::Arrow {
            from: mesa::model::Endpoint::Card(mesa::CardId(1)),
            to: mesa::model::Endpoint::OtherGhost(0),
            kind: mesa::model::ArrowKind::Attack,
        },
        Action::RemoveGhost { ghost: 0 },
        // v7: quitar una sola flecha.
        Action::RemoveArrow {
            from: mesa::model::Endpoint::Card(mesa::CardId(1)),
            to: mesa::model::Endpoint::Ghost,
            kind: mesa::model::ArrowKind::Attack,
        },
        // v8: cambiar el tapete a media partida.
        Action::ChangePlaymat {
            playmat: Some(mesa::model::ImageRef::Custom {
                sha256: "ab".repeat(32),
                width: 1920,
                height: 1080,
            }),
        },
    ]
    .into_iter()
    .enumerate()
    {
        eventos.push(Event {
            seq: ultimo.seq + 2 + k as u64,
            change: mesa::Change::Action {
                action: accion,
                random: None,
            },
            ..ultimo.clone()
        });
    }
    eventos
}

#[test]
fn events_of_every_version_still_read() {
    let dir = format!("{}/tests/catalogo", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("PB_CATALOGO_ESCRIBIR").is_ok() {
        let j = serde_json::to_string_pretty(&sample_events()).unwrap();
        std::fs::write(format!("{dir}/v{CATALOG_VERSION}.json"), j).unwrap();
    }
    for v in 1..=CATALOG_VERSION {
        let txt = std::fs::read_to_string(format!("{dir}/v{v}.json"))
            .unwrap_or_else(|_| panic!("falta catalogo/v{v}.json"));
        let evs: Vec<Event> = serde_json::from_str(&txt).unwrap();
        assert!(!evs.is_empty());
    }
}
