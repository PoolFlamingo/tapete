//! **Frame packs of versions 1 to 3 keep painting exactly as Tapete 4.1 painted them**, and
//! version 4 says the same with English names.
//!
//! The packs are our own drawings. `compat-4.1/packs/` are written as 4.1 wrote them (Spanish
//! names): third-party packs of versions 2 and 3 that use every feature of the format, and small
//! packs with the ids of Tapete's own (`balatro`, `original`), whose style ids version 4 renamed
//! and decks store. `packs-v4/` are the same packs in version 4.
//!
//! 🛑 `compat-4.1/packs/golden/` was painted by the engine that only knew the old names. It is
//! never regenerated.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use image::RgbaImage;
use tapete_core::design::effective::effective;
use tapete_core::design::model::*;
use tapete_core::design::pack::{Pack, PackError};
use tapete_core::design::render::{render, Engine, RenderTarget, Resources};
use tapete_core::model::{BackSpec, CardEdits, CardSize, CardSource};

use common::*;

const SIDE: u32 = 200;

fn tests_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// A pack folder as the app reads it.
fn pack(folder: &str) -> Pack {
    let base = tests_dir().join(folder);
    let (mut files, mut images) = (BTreeMap::new(), BTreeMap::new());
    let mut stack = vec![base.clone()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            let rel = p
                .strip_prefix(&base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if p.is_dir() {
                stack.push(p);
            } else if rel.ends_with(".png") {
                images.insert(rel, Arc::new(std::fs::read(&p).unwrap()));
            } else {
                files.insert(rel, std::fs::read_to_string(&p).unwrap());
            }
        }
    }
    Pack::load_with_images(files, images).unwrap_or_else(|e| panic!("{folder}: {e}"))
}

/// The cards of the test decks.
#[derive(Clone, Copy)]
enum Card {
    Legend,
    Land,
    Token,
    TextlessToken,
    Long,
    Saga,
    Planeswalker,
}

fn card_data(card: Card) -> CardData {
    let file = match card {
        Card::Saga => Some("saga"),
        Card::Planeswalker => Some("pw-3"),
        _ => None,
    };
    if let Some(file) = file {
        let path = tests_dir().join(format!("goldens/layouts/data/{file}.json"));
        return serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    }
    let (name, type_line, cost, rules, colors, pt, rarity, layout) = match card {
        Card::Legend => (
            "Prueba, the Old One",
            "Legendary Creature — Elder Dragon",
            "{1}{W}{U}",
            "Flying — vigilance.\n{T}: [[Draw]] a card.",
            &["W", "U"][..],
            Some(("3", "5")),
            "rare",
            "normal",
        ),
        Card::Land => (
            "Cave",
            "Land",
            "",
            "{T}: Add {C}.\n{T}: Add {G} or {U}.",
            &[][..],
            None,
            "uncommon",
            "normal",
        ),
        Card::Token => (
            "Goblin",
            "Token Creature — Goblin",
            "",
            "Haste.",
            &["R"][..],
            Some(("1", "1")),
            "common",
            "token",
        ),
        Card::TextlessToken => (
            "Spirit",
            "Token Creature — Spirit",
            "",
            "",
            &["W"][..],
            Some(("1", "1")),
            "common",
            "token",
        ),
        Card::Long => (
            "A very long name for a very long spell indeed",
            "Sorcery",
            "{2}{B}{B}{X}",
            "Draw a card, then discard a card. Draw a card, then discard a card. Draw a card, \
             then discard a card.\n{T}: Add {B}. Add one mana of any color. Add one more.\n\
             Draw a card, then discard a card. Draw a card, then discard a card.",
            &["B"][..],
            None,
            "mythic",
            "normal",
        ),
        Card::Saga | Card::Planeswalker => unreachable!(),
    };
    let both = |v: &str| ByLang {
        es: v.to_string(),
        en: v.to_string(),
        others: Default::default(),
    };
    let colors: Vec<String> = colors.iter().map(|c| c.to_string()).collect();
    CardData {
        rarity: rarity.into(),
        layout: layout.into(),
        set: "tst".into(),
        collector_number: "7".into(),
        color_identity: if matches!(card, Card::Land) {
            vec!["U".into(), "G".into()]
        } else {
            colors.clone()
        },
        colors: colors.clone(),
        faces: vec![FaceData {
            name: name.into(),
            mana_cost: cost.into(),
            type_line: both(type_line),
            rules: both(rules),
            colors,
            power: pt.map(|p| p.0.into()),
            toughness: pt.map(|p| p.1.into()),
            ..FaceData::default()
        }],
        ..CardData::default()
    }
}

/// A card of a deck as 4.1 saved it: its style, the pack's own style and its variant.
struct Case {
    name: &'static str,
    card: Card,
    style: DesignStyle,
    pack_style: Option<&'static str>,
    variant: Option<&'static str>,
    ribbon: bool,
    rules_box: RulesBox,
    box_height: Option<f64>,
}

fn case(
    name: &'static str,
    card: Card,
    style: DesignStyle,
    pack_style: Option<&'static str>,
) -> Case {
    Case {
        name,
        card,
        style,
        pack_style,
        variant: None,
        ribbon: false,
        rules_box: RulesBox::Auto,
        box_height: None,
    }
}

fn design(c: &Case) -> CardDesign {
    let card = card_data(c.card);
    let faces = card
        .faces
        .iter()
        .map(|f| FaceDesign {
            art: Some(ArtRef {
                image: img("art"),
                source: ArtSource::Upload,
                framing: ArtFraming::default(),
            }),
            texts: ByLang {
                es: FaceTexts {
                    name: f.name.clone(),
                    ..FaceTexts::default()
                },
                en: FaceTexts {
                    name: f.name.clone(),
                    ..FaceTexts::default()
                },
                others: Default::default(),
            },
            settings: None,
        })
        .collect();
    CardDesign {
        version: DESIGN_VERSION,
        status: DesignStatus::Ready,
        collection: None,
        style: c.style,
        pack_style: c.pack_style.map(Into::into),
        pack_variant: c.variant.map(Into::into),
        frame: Some(FrameOptions {
            rules_box: c.rules_box.clone(),
            ..FrameOptions::default()
        }),
        faces,
        before: BeforeDesign {
            source: CardSource::Blank,
            front: None,
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
        },
        footer: FooterOptions {
            number: "0007".into(),
            credit: Some("Fixture".into()),
            ..FooterOptions::default()
        },
        card,
        options: DesignOptions {
            show_flavor: true,
            original_name: if c.ribbon {
                OriginalName::Ribbon
            } else {
                OriginalName::Auto
            },
            fine_tuning: c.box_height.map(|h| FineTuning {
                rules_box_height: Some(h),
                rules_box_opacity: 0.5,
                art_radius: Some(5.0),
                ..FineTuning::default()
            }),
            ..DesignOptions::default()
        },
        emblem: EmblemChoice::None,
        thumb_key: None,
    }
}

fn paint(engine: &mut Engine, pack: &Pack, c: &Case) -> (RgbaImage, Vec<DesignWarning>) {
    let symbols = symbols();
    let symbols = match &pack.symbols {
        Some(own) => symbols.with_custom(own.clone()),
        None => symbols,
    };
    let arts = Arts(HashMap::from([("art".to_string(), Arc::new(art(3)))]));
    let rec = Resources {
        pack,
        symbols: &symbols,
        images: &arts,
    };
    let r = render(
        engine,
        &effective(&design(c), None),
        0,
        DesignLang::En,
        &rec,
        CardSize::MTG,
        SIDE,
        RenderTarget::Print,
    )
    .unwrap();
    (r.image, r.warnings)
}

/// Compares with the golden painted by the old engine.
fn golden(engine: &mut Engine, folder: &str, cases: &[Case]) {
    let p = pack(&format!("compat-4.1/packs/{folder}"));
    let dir = tests_dir().join("compat-4.1/packs/golden");
    let write = std::env::var("TAPETE_WRITE_PACK_GOLDENS").is_ok();
    let mut failures = Vec::new();
    for c in cases {
        let (image, warnings) = paint(engine, &p, c);
        let name = format!("{folder}-{}.png", c.name);
        assert!(
            !warnings
                .iter()
                .any(|w| matches!(w, DesignWarning::StyleNotInPack { .. })),
            "{name}: {warnings:?}"
        );
        let path = dir.join(&name);
        if write {
            std::fs::create_dir_all(&dir).unwrap();
            image.save(&path).unwrap();
            continue;
        }
        let want = image::open(&path)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .to_rgba8();
        let diff = difference(&image, &want);
        if diff >= 0.5 {
            image
                .save(std::env::temp_dir().join(format!("new-{name}")))
                .unwrap();
            failures.push(format!("{name}: {diff:.2} %"));
        }
    }
    assert!(failures.is_empty(), "differ from 4.1: {failures:?}");
}

fn third_cases() -> Vec<Case> {
    use DesignStyle::{Borderless, Classic};
    vec![
        Case {
            ribbon: true,
            ..case("stock", Card::Legend, Borderless, None)
        },
        // Chosen by a rule of the pack: a layout of its own, with no meaning outside it.
        case("own-land", Card::Land, Classic, Some("tierra")),
        case("own-token", Card::Token, Classic, Some("tierra")),
        // A variant with the id of a layout the engine knows.
        Case {
            variant: Some("alto"),
            ..case("variant-tall", Card::Legend, Classic, Some("tierra"))
        },
        Case {
            variant: Some("otra"),
            ..case("variant-other", Card::Long, Classic, Some("tierra"))
        },
        // A third party's own style with an id Tapete's packs renamed.
        case("own-same-id", Card::Legend, Classic, Some("ficha")),
        Case {
            box_height: Some(4.0),
            rules_box: RulesBox::Dark,
            ..case("tuned", Card::Long, Borderless, None)
        },
        case("planeswalker", Card::Planeswalker, Borderless, None),
        case("saga", Card::Saga, Borderless, None),
        case("textless-token", Card::TextlessToken, Borderless, None),
        // A built-in style the pack lacks: one of its own paints it.
        case("substitute", Card::Legend, DesignStyle::Extended, None),
    ]
}

/// The cards of a deck with each style id Tapete's packs renamed, as `(old id, new id, card)`.
fn renamed() -> Vec<(&'static str, &'static str, &'static str, Card)> {
    vec![
        ("balatro", "tierra", "land", Card::Land),
        ("balatro", "planeta", "planet", Card::Legend),
        ("balatro", "espectral", "spectral", Card::Long),
        ("balatro", "vale", "voucher", Card::Token),
        ("original", "ficha", "token", Card::Token),
        ("original", "ficha", "token", Card::TextlessToken),
    ]
}

fn renamed_case(name: &'static str, id: &'static str, card: Card) -> Case {
    case(name, card, DesignStyle::Classic, Some(id))
}

#[test]
fn third_party_packs_of_versions_2_and_3_paint_as_before() {
    let mut engine = Engine::factory_default().unwrap();
    golden(&mut engine, "third-party-v2", &third_cases());
    golden(&mut engine, "third-party-v3", &third_cases());
}

#[test]
fn packs_with_the_renamed_ids_paint_as_before() {
    let mut engine = Engine::factory_default().unwrap();
    golden(
        &mut engine,
        "balatro-v2",
        &[
            renamed_case("tierra", "tierra", Card::Land),
            renamed_case("planeta", "planeta", Card::Legend),
            renamed_case("espectral", "espectral", Card::Long),
            renamed_case("vale", "vale", Card::Token),
        ],
    );
    golden(
        &mut engine,
        "original-v3",
        &[
            renamed_case("ficha", "ficha", Card::Token),
            renamed_case("ficha-textless", "ficha", Card::TextlessToken),
        ],
    );
}

/// A deck saved with either id, painted with the pack of 4.1 or the version 4 one, comes out the
/// same, pixel by pixel.
#[test]
fn a_deck_with_either_id_paints_the_same_with_either_pack() {
    let mut engine = Engine::factory_default().unwrap();
    let packs = [
        (
            "balatro",
            pack("compat-4.1/packs/balatro-v2"),
            pack("packs-v4/balatro-v4"),
        ),
        (
            "original",
            pack("compat-4.1/packs/original-v3"),
            pack("packs-v4/original-v4"),
        ),
    ];
    for (id, old_id, new_id, card) in renamed() {
        let (_, old_pack, new_pack) = packs.iter().find(|p| p.0 == id).unwrap();
        // Each pack brings only its own ids.
        assert!(old_pack.def.styles.contains_key(old_id));
        assert!(!old_pack.def.styles.contains_key(new_id));
        assert!(new_pack.def.styles.contains_key(new_id));
        assert!(!new_pack.def.styles.contains_key(old_id));
        let (want, _) = paint(&mut engine, old_pack, &renamed_case(old_id, old_id, card));
        for (pack_name, p) in [("4.1", old_pack), ("version 4", new_pack)] {
            for style in [old_id, new_id] {
                let (image, warnings) = paint(&mut engine, p, &renamed_case(old_id, style, card));
                let name = format!("{id} {pack_name}, style {style}");
                assert!(
                    !warnings
                        .iter()
                        .any(|w| matches!(w, DesignWarning::StyleNotInPack { .. })),
                    "{name}: {warnings:?}"
                );
                assert!(image == want, "{name} paints differently");
            }
        }
    }
}

/// The same third-party pack written in version 3 and in version 4 paints the same.
#[test]
fn version_4_names_say_what_the_old_ones_said() {
    let mut engine = Engine::factory_default().unwrap();
    let old_pack = pack("compat-4.1/packs/third-party-v3");
    let new_pack = pack("packs-v4/third-party-v4");
    for mut c in third_cases() {
        let (want, want_warnings) = paint(&mut engine, &old_pack, &c);
        // Its variant with the id of a layout is called like the version 4 layout.
        if c.variant == Some("alto") {
            c.variant = Some("tall");
        }
        let (image, warnings) = paint(&mut engine, &new_pack, &c);
        assert!(image == want, "{} paints differently", c.name);
        // Only the names inside the warnings change.
        assert_eq!(warnings.len(), want_warnings.len(), "{}", c.name);
    }
}

/// A third party's own style keeps its id, even one Tapete's packs renamed.
#[test]
fn only_the_ids_of_tapetes_packs_are_renamed() {
    let mut engine = Engine::factory_default().unwrap();
    let p = pack("compat-4.1/packs/third-party-v2");
    assert!(p.def.styles.contains_key("tierra") && p.def.styles.contains_key("ficha"));
    assert_eq!(p.style_id("land"), "land");
    assert!(p.other_style_id("tierra").is_none());
    let (_, warnings) = paint(
        &mut engine,
        &p,
        &case("new-id", Card::Land, DesignStyle::Classic, Some("land")),
    );
    assert!(warnings.contains(&DesignWarning::StyleNotInPack {
        style: "land".into()
    }));
}

/// A pack of an older version is told what is missing with its own names, and a version 4 one
/// does not take them.
#[test]
fn errors_use_the_names_of_the_pack() {
    let p = pack("compat-4.1/packs/third-party-v2");
    let mut files = p.files.clone();
    let mut json: serde_json::Value = serde_json::from_str(&files["pack.json"]).unwrap();
    json["estilos"]["borderless"]["huecos"]
        .as_object_mut()
        .unwrap()
        .remove("titulo");
    files.insert("pack.json".into(), json.to_string());
    assert_eq!(
        Pack::load_with_images(files.clone(), p.images.clone()).unwrap_err(),
        PackError::MissingSlot {
            style: "borderless".into(),
            slot: "titulo".into()
        }
    );
    // Said to be version 4, its Spanish slots mean nothing (this one has a `title`, not a `type`).
    let mut files = p.files.clone();
    let mut json: serde_json::Value = serde_json::from_str(&files["pack.json"]).unwrap();
    json["version"] = 4.into();
    files.insert("pack.json".into(), json.to_string());
    assert!(matches!(
        Pack::load_with_images(files, p.images.clone()),
        Err(PackError::MissingSlot { slot, .. }) if slot == "type"
    ));
}
