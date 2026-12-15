//! The view and patches of a sample game, for the screen store's test
//! (`src/stores/__tests__/table-store.test.ts`): applying the patches to the first view
//! has to give the last one. It is rewritten with
//! `TAPETE_FIXTURES=1 cargo test -p table_engine --test fixtures`.

mod common;

use common::*;
use table_engine::view::{patch, view};
use table_engine::{PlayerId, Rng, UndoMode, Viewer};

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
            if matches!(h.event.change, table_engine::Change::Restore { .. }) {
                continue;
            }
            patches.push(patch(r.game(), &h.touched, me));
        }
    }
    let end = view(r.game(), me);
    let mut v = initial.clone();
    for p in &patches {
        table_engine::view::apply_patch(&mut v, p);
    }
    assert_eq!(v, end);
    if std::env::var("TAPETE_FIXTURES").is_ok() {
        let j = serde_json::json!({ "initial": initial, "patches": patches, "final": end });
        let path = format!(
            "{}/../../../src/stores/__tests__/fixtures/table-patches.json",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::write(path, serde_json::to_string(&j).unwrap()).unwrap();
    }
}
