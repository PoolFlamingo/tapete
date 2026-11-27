//! La vista y los parches de una partida de ejemplo, para el test del store
//! de la pantalla (`src/stores/__tests__/mesa-store.test.ts`): aplicar los
//! parches sobre la primera vista tiene que dar la última. Se reescribe con
//! `PB_FIXTURES=1 cargo test -p mesa --test fixtures`.

mod common;

use common::*;
use mesa::view::{patch, view};
use mesa::{PlayerId, Rng, UndoMode, Viewer};

#[test]
fn sample_view_and_patches() {
    let (mut r, mut azar) = started(2, UndoMode::Unlimited);
    let yo = Viewer::Player(PlayerId(0));
    let inicial = view(r.game(), yo);
    let mut gen = Rng::new(21);
    let mut parches = Vec::new();
    let mut t = 0;
    while parches.len() < 60 {
        t += 1;
        let i = random_intent(r.game(), &mut gen, 2);
        if let Ok(h) = r.process(&i, &mut azar, t) {
            if matches!(h.event.change, mesa::Change::Restore { .. }) {
                continue;
            }
            parches.push(patch(r.game(), &h.touched, yo));
        }
    }
    let fin = view(r.game(), yo);
    let mut v = inicial.clone();
    for p in &parches {
        mesa::view::apply_patch(&mut v, p);
    }
    assert_eq!(v, fin);
    if std::env::var("PB_FIXTURES").is_ok() {
        let j = serde_json::json!({ "inicial": inicial, "parches": parches, "final": fin });
        let ruta = format!(
            "{}/../../../src/stores/__tests__/fixtures/mesa-parches.json",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::write(ruta, serde_json::to_string(&j).unwrap()).unwrap();
    }
}
