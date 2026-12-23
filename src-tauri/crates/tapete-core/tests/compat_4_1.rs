//! **Data written by Tapete 4.1.1 still reads the same.** Every file in `compat-4.1/` has the 4.1.1
//! names (decks, designs, collections, print settings and frame packs, third-party ones too), and
//! `compat-4.1/expected/` holds the value each one was read into (its `Debug` text). Rust
//! identifiers do not change when stored names do, so a member that stopped being read (and
//! silently took its default) shows up as a difference. The embedded data files are checked the
//! same way: rewriting them with other names must not change what they say (the embedded frame
//! packs are in version 4, so they are compared under the names 4.1 had, listed here on their own).
//!
//! 🛑 These files are never regenerated: a newer version writes other names, and rewriting them
//! would throw the proof away.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use tapete_core::design::effective::{effective, EffectiveDesign};
use tapete_core::design::layout_engine::CardLayout;
use tapete_core::design::model::{CardDesign, Collection, DesignDraft, DesignLang};
use tapete_core::design::pack::{
    FrameSlot, Layer, NumExpr, Pack, PackDef, StyleDef, ORIGINAL, ORIGINAL_IMAGES,
};
use tapete_core::model::{Deck, Offset, PrintSettings, SetAside};

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/compat-4.1")
}

fn read<T: DeserializeOwned>(name: &str) -> T {
    let text =
        std::fs::read_to_string(folder().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Members added after 4.1.1, as they read with their factory value (the look of the Tapete seal in
/// the print settings, the printing a linked custom image shows): they did not exist then, so they
/// are left out of what is compared. A different value would show as a difference.
const ADDED_BLOCKS: [&str; 3] = [
    "seal: SealStyle {\nsize: 100,\nweight: Normal,\nposition: Auto,\npill: false,\n},\n",
    "image_printing: None,\n",
    // What is written by hand of a card that is not out yet.
    "own_data: None,\n",
];

fn check<T: Debug>(name: &str, value: &T) {
    // One member per line, without the indentation (it would be most of the file).
    let got: String = format!("{value:#?}")
        .lines()
        .map(|l| format!("{}\n", l.trim_start()))
        .collect();
    let got = ADDED_BLOCKS
        .iter()
        .fold(got, |got, block| got.replace(block, ""));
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

/// Version 4 names and the ones 4.1 had.
const OLD: &[(&str, &str)] = &[
    // Slots and font roles.
    ("title", "titulo"),
    ("cost", "coste"),
    ("type", "tipo"),
    ("emblem", "emblema"),
    ("rules", "reglas"),
    ("pt", "fr"),
    ("footer", "pie"),
    ("ribbon", "cinta"),
    ("symbol", "simbolo"),
    ("hand", "mano"),
    ("life", "vida"),
    // Layouts and the pack's own styles.
    ("token", "ficha"),
    ("tall", "alto"),
    ("class", "clase"),
    ("dungeon", "mazmorra"),
    ("aftermathTop", "secuelaArriba"),
    ("aftermathBottom", "secuelaAbajo"),
    ("fuse", "fusionar"),
    ("battle", "batalla"),
    ("plane", "plano"),
    ("scheme", "plan"),
    ("noRules", "sinReglas"),
    // Template variables.
    ("boxInk", "tintaCaja"),
    ("creamInk", "tintaCrema"),
    ("ptInk", "tintaFr"),
    ("boxRaise", "subeCaja"),
    ("artExtension", "extensionArte"),
    ("yRules", "yReglas"),
    ("rulesHeight", "altoReglas"),
    ("yType", "yTipo"),
];

/// Files of the embedded packs and the paths 4.1 had.
const OLD_FILES: &[(&str, &str)] = &[
    ("borderless/mask.svg", "despejado/mascara.svg"),
    ("borderless/crown.svg", "despejado/corona.svg"),
    ("borderless/title.svg", "despejado/titulo.svg"),
    ("borderless/ribbon.svg", "despejado/cinta.svg"),
    ("borderless/rules.svg", "despejado/reglas.svg"),
    ("borderless/pt.svg", "despejado/fr.svg"),
    ("extended/frame.svg", "extendido/marco.svg"),
    ("extended/frame-tall.svg", "extendido/marco-alto.svg"),
    ("extended/ribbon.svg", "extendido/cinta.svg"),
    ("extended/crown.svg", "extendido/corona.svg"),
    ("extended/pt.svg", "extendido/fr.svg"),
    ("classic/frame.svg", "clasico/marco.svg"),
    ("classic/frame-tall.svg", "clasico/marco-alto.svg"),
    ("classic/ribbon.svg", "clasico/cinta.svg"),
    ("classic/crown.svg", "clasico/corona.svg"),
    ("classic/pt.svg", "clasico/fr.svg"),
    ("landscape/band.svg", "paisaje/franja.svg"),
    ("layouts/saga.svg", "layouts/saga.svg"),
    ("layouts/dungeon.svg", "layouts/mazmorra.svg"),
    ("layouts/aftermath-top.svg", "layouts/secuela-arriba.svg"),
    ("layouts/aftermath-bottom.svg", "layouts/secuela-abajo.svg"),
    ("layouts/fuse.svg", "layouts/fusionar.svg"),
    ("layouts/flip.svg", "layouts/flip.svg"),
    ("layouts/battle.svg", "layouts/batalla.svg"),
    ("layouts/plane.svg", "layouts/plano.svg"),
    ("layouts/scheme.svg", "layouts/plan.svg"),
    ("layouts/vanguard.svg", "layouts/vanguard.svg"),
    ("ribbon.svg", "cinta.svg"),
    ("crown-cover.svg", "cubierta-corona.svg"),
    ("footer-shadow.svg", "sombra-pie.svg"),
    ("box-boost.svg", "refuerzo-caja.svg"),
];

fn old(name: &str) -> String {
    OLD.iter()
        .find(|(new, _)| *new == name)
        .map_or(name, |(_, old)| old)
        .to_string()
}

/// Every identifier of a text (an expression, a `{{variable}}`) under its old name.
fn old_words(text: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for c in text.chars().chain(std::iter::once('\0')) {
        if c.is_ascii_alphabetic() {
            word.push(c);
        } else {
            out.push_str(&old(&word));
            word.clear();
            if c != '\0' {
                out.push(c);
            }
        }
    }
    out
}

fn old_keys<V>(map: &mut BTreeMap<String, V>) {
    *map = std::mem::take(map)
        .into_iter()
        .map(|(k, v)| (old(&k), v))
        .collect();
}

fn old_expr(n: &mut NumExpr) {
    if let NumExpr::Expr(e) = n {
        *e = old_words(e);
    }
}

fn old_slot(s: &mut FrameSlot) {
    for n in [&mut s.x, &mut s.y, &mut s.w, &mut s.h] {
        old_expr(n);
    }
    s.role = s.role.as_deref().map(old);
    s.color = s.color.as_deref().map(|c| {
        if c.starts_with('#') {
            c.to_string()
        } else {
            old_words(c)
        }
    });
}

fn old_slots(map: &mut BTreeMap<String, FrameSlot>) {
    map.values_mut().for_each(old_slot);
    old_keys(map);
}

fn old_layer(l: &mut Layer) {
    if !l.svg.is_empty() {
        let (_, path) = OLD_FILES
            .iter()
            .find(|(new, _)| *new == l.svg)
            .unwrap_or_else(|| panic!("unknown file {}", l.svg));
        l.svg = (*path).to_string();
    }
    for area in [&mut l.en, &mut l.from].into_iter().flatten() {
        for n in [&mut area.x, &mut area.y, &mut area.w, &mut area.h] {
            old_expr(n);
        }
    }
}

fn old_style(s: &mut StyleDef) {
    old_slot(&mut s.art);
    old_slots(&mut s.slots);
    s.layers.iter_mut().for_each(old_layer);
    s.background.iter_mut().for_each(old_layer);
    for l in s.layouts.values_mut() {
        if let Some(art) = &mut l.art {
            old_slot(art);
        }
        old_slots(&mut l.slots);
        l.layers.iter_mut().flatten().for_each(old_layer);
        l.background.iter_mut().flatten().for_each(old_layer);
    }
    old_keys(&mut s.layouts);
    for rule in &mut s.layout_rules {
        rule.layout = old(&rule.layout);
    }
}

/// A version 4 definition under the names (and the version) it had in 4.1.
fn as_in_4_1(json: &str, version: u32) -> PackDef {
    let mut def: PackDef = serde_json::from_str(json).unwrap();
    assert_eq!(def.version, 4);
    def.version = version;
    old_keys(&mut def.fonts);
    def.styles.values_mut().for_each(old_style);
    old_keys(&mut def.styles);
    def.layouts.values_mut().for_each(old_style);
    old_keys(&mut def.layouts);
    def
}

fn pack_json<'a>(mut files: impl Iterator<Item = (&'a str, &'a str)>) -> &'a str {
    files.find(|(n, _)| *n == "pack.json").unwrap().1
}

#[test]
fn the_embedded_packs_and_images_say_the_same() {
    let builtin = Pack::factory_default().unwrap().files;
    let builtin = pack_json(builtin.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    check("embedded-builtin", &as_in_4_1(builtin, 1));
    let original = pack_json(ORIGINAL.iter().copied());
    check("embedded-original", &as_in_4_1(original, 3));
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
                tapete_core::seal::card_text(l),
                tapete_core::seal::sheet_text(l),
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
                    .map(|t| tapete_core::design::language_types::type_line_in(t, l))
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
        &read::<Vec<tapete_core::design::pack::Layer>>("layers.json"),
    );
    check(
        "palettes",
        &read::<Vec<tapete_core::design::model::Palette>>("palettes.json"),
    );
}
