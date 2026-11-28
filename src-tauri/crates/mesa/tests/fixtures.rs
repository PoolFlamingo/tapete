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
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    let me = Viewer::Player(PlayerId(0));
    let initial = view(r.game(), me);
    let mut gen = Rng::new(21);
    let mut patches = Vec::new();
    let mut t = 0;
    while patches.len() < 60 {
        t += 1;
        let i = random_intent(r.game(), &mut gen, 2);
        if let Ok(h) = r.process(&i, &mut random, t) {
            if matches!(h.event.change, mesa::Change::Restore { .. }) {
                continue;
            }
            patches.push(patch(r.game(), &h.touched, me));
        }
    }
    let end = view(r.game(), me);
    let mut v = initial.clone();
    for p in &patches {
        mesa::view::apply_patch(&mut v, p);
    }
    assert_eq!(v, end);
    if std::env::var("PB_FIXTURES").is_ok() {
        let j = serde_json::json!({ "inicial": initial, "parches": patches, "final": end });
        let path = format!(
            "{}/../../../src/stores/__tests__/fixtures/mesa-parches.json",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::write(path, serde_json::to_string(&j).unwrap()).unwrap();
    }
}
