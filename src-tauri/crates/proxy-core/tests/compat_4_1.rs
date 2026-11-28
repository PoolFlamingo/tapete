//! **Data written by Tapete 4.1.1 still reads the same.** Every file in `compat-4.1/` has the 4.1.1
//! names (decks, designs, collections, print settings and frame packs, third-party ones too), and
//! `compat-4.1/expected/` holds the value each one was read into (its `Debug` text). Rust
//! identifiers do not change when stored names do, so a member that stopped being read (and
//! silently took its default) shows up as a difference. The embedded data files are checked the
//! same way: rewriting them with other names must not change what they say.
//!
//! 🛑 These files are never regenerated: a newer version writes other names, and rewriting them
//! would throw the proof away.

use std::fmt::Debug;
use std::path::PathBuf;

use proxy_core::design::effective::{effective, EffectiveDesign};
use proxy_core::design::layout_engine::CardLayout;
use proxy_core::design::model::{CardDesign, Collection, DesignDraft, DesignLang};
use proxy_core::design::pack::{Pack, PackDef, ORIGINAL, ORIGINAL_IMAGES};
use proxy_core::model::{Deck, Offset, PrintSettings, SetAside};
use serde::de::DeserializeOwned;

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/compat-4.1")
}

fn read<T: DeserializeOwned>(name: &str) -> T {
    let text =
        std::fs::read_to_string(folder().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn check<T: Debug>(name: &str, value: &T) {
    // One member per line, without the indentation (it would be most of the file).
    let got: String = format!("{value:#?}")
        .lines()
        .map(|l| format!("{}\n", l.trim_start()))
        .collect();
    let path = folder().join("expected").join(format!("{name}.txt"));
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    if got != want {
        let line = got
            .lines()
            .zip(want.lines())
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        let from = line.saturating_sub(8);
        let around = |s: &str| s.lines().skip(from).take(16).collect::<Vec<_>>().join("\n");
        panic!(
            "{name} reads differently from line {line}\n--- now\n{}\n--- 4.1.1\n{}",
            around(&got),
            around(&want)
        );
    }
}

#[test]
fn decks_with_designs_read_the_same() {
    check("decks", &read::<Vec<Deck>>("decks.json"));
    check("collections", &read::<Vec<Collection>>("collections.json"));
    check(
        "print-settings",
        &read::<Vec<PrintSettings>>("print-settings.json"),
    );
    check("offsets", &read::<Vec<Offset>>("offsets.json"));
    check(
        "design-drafts",
        &read::<Vec<DesignDraft>>("design-drafts.json"),
    );
    check("design-2.5.9", &read::<CardDesign>("design-2.5.9.json"));
    check(
        "card-layouts",
        &read::<Vec<CardLayout>>("card-layouts.json"),
    );
    check("set-aside", &read::<Vec<SetAside>>("set-aside.json"));
    check("effective", &read::<Vec<EffectiveDesign>>("effective.json"));
}

#[test]
fn designs_resolve_the_same() {
    // What a stored design and its collection mean together (not only that they parse).
    let decks: Vec<Deck> = read("decks.json");
    let collections: Vec<Collection> = read("collections.json");
    let resolved: Vec<EffectiveDesign> = decks
        .iter()
        .flat_map(|d| &d.cards)
        .filter_map(|c| c.design.as_ref())
        .map(|d| {
            let c = collections
                .iter()
                .find(|c| Some(&c.id) == d.collection.as_ref());
            effective(d, c)
        })
        .collect();
    check("resolved-designs", &resolved);
}

#[test]
fn frame_packs_with_the_old_names_read_the_same() {
    // The house pack, the "Original" one and a downloadable (third-party shaped) one, as 4.1.1
    // had them on disk.
    for name in ["pack-builtin", "pack-original", "pack-balatro"] {
        check(name, &read::<PackDef>(&format!("{name}.json")));
    }
}

#[test]
fn the_embedded_packs_and_images_say_the_same() {
    check("embedded-builtin", &Pack::factory_default().unwrap().def);
    let original = ORIGINAL
        .iter()
        .find(|(n, _)| *n == "pack.json")
        .map(|(_, t)| serde_json::from_str::<PackDef>(t).unwrap())
        .unwrap();
    check("embedded-original", &original);
    // The list of images: only the values (its keys are free to change name).
    let list: serde_json::Value = serde_json::from_str(ORIGINAL_IMAGES).unwrap();
    let mut values = Vec::new();
    leaves(&list, &mut values);
    values.sort();
    check("embedded-original-images", &values);
}

fn leaves(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(o) => o.values().for_each(|x| leaves(x, out)),
        serde_json::Value::Array(a) => a.iter().for_each(|x| leaves(x, out)),
        other => out.push(other.to_string()),
    }
}

#[test]
fn the_embedded_texts_say_the_same() {
    let seal: Vec<(DesignLang, &str, &str)> = DesignLang::ALL
        .into_iter()
        .map(|l| {
            (
                l,
                proxy_core::seal::card_text(l),
                proxy_core::seal::sheet_text(l),
            )
        })
        .collect();
    check("seal-texts", &seal);
    let types = [
        "Legendary Creature — Elf Druid",
        "Artifact — Equipment",
        "Basic Land — Forest",
        "Instant — Adventure",
        "Legendary Planeswalker — Jace",
        "Enchantment Creature — God",
        "Token Artifact Creature — Golem",
        "Sorcery",
    ];
    let lines: Vec<(DesignLang, Vec<Option<String>>)> = DesignLang::ALL
        .into_iter()
        .map(|l| {
            (
                l,
                types
                    .iter()
                    .map(|t| proxy_core::design::language_types::type_line_in(t, l))
                    .collect(),
            )
        })
        .collect();
    check("type-lines", &lines);
}

#[test]
fn layers_and_palettes_read_the_same() {
    check(
        "layers",
        &read::<Vec<proxy_core::design::pack::Layer>>("layers.json"),
    );
    check(
        "palettes",
        &read::<Vec<proxy_core::design::model::Palette>>("palettes.json"),
    );
}
