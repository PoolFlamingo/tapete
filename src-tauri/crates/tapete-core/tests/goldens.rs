//! **Goldens of the design engine** (Step 2.9 of the 2.0 plan): a reference
//! image per base case and style, so as not to break the approved look
//! by accident. Sample art and symbols made here (nothing
//! copyrighted), house fonts and pack.
//!
//! `TAPETE_ACTUALIZAR_DORADOS=1 cargo test -p tapete-core --test goldens`
//! rewrites them (only with Pablo's approval).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use tapete_core::design::effective::effective;
use tapete_core::design::model::*;
use tapete_core::design::pack::Pack;
use tapete_core::design::render::{render, Engine, RenderTarget, Resources};
use tapete_core::design::symbols::Symbols;
use tapete_core::model::{BackSpec, CardEdits, CardSize, CardSource};

use common::*;

struct Case {
    file: &'static str,
    style: DesignStyle,
    name: &'static str,
    original: &'static str,
    cost: &'static str,
    card_type: &'static str,
    card_type_en: &'static str,
    rules: &'static str,
    flavor: &'static str,
    colors: &'static [&'static str],
    pt: Option<(&'static str, &'static str)>,
    legendary: bool,
    layout: &'static str,
    art: u32,
    /// The original name in the ribbon instead of in the footer.
    ribbon: bool,
}

fn design_of(c: &Case) -> CardDesign {
    let face = FaceData {
        name: c.original.into(),
        mana_cost: c.cost.into(),
        type_line: ByLang {
            es: c.card_type.into(),
            en: c.card_type_en.into(),
            others: Default::default(),
        },
        rules: ByLang {
            es: c.rules.into(),
            en: c.rules.into(),
            others: Default::default(),
        },
        printed_name_es: Some(c.original.into()),
        printed_names: Default::default(),
        colors: c.colors.iter().map(|x| x.to_string()).collect(),
        power: c.pt.map(|f| f.0.into()),
        toughness: c.pt.map(|f| f.1.into()),
        loyalty: None,
        defense: None,
    };
    let basic = c.card_type_en.starts_with("Basic Land");
    CardDesign {
        version: DESIGN_VERSION,
        status: DesignStatus::Ready,
        collection: Some("col".into()),
        style: c.style,
        pack_style: None,
        pack_variant: None,
        frame: None,
        faces: vec![FaceDesign {
            art: Some(ArtRef {
                image: img(&format!("arte{}", c.art)),
                source: ArtSource::Upload,
                framing: ArtFraming::default(),
            }),
            texts: ByLang {
                es: FaceTexts {
                    name: c.name.into(),
                    flavor: c.flavor.into(),
                    rules_override: None,
                },
                en: FaceTexts::default(),
                others: Default::default(),
            },
            settings: None,
        }],
        before: BeforeDesign {
            source: CardSource::Blank,
            front: None,
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
        },
        card: CardData {
            scryfall_id: "x".into(),
            layout: c.layout.into(),
            rarity: "rare".into(),
            frame_effects: if c.legendary {
                vec!["legendary".into()]
            } else {
                vec![]
            },
            colors: face.colors.clone(),
            color_identity: if basic {
                vec!["W".into()]
            } else {
                face.colors.clone()
            },
            set: "tst".into(),
            collector_number: "1".into(),
            artist: Some("Prueba".into()),
            faces: vec![face],
            ..CardData::default()
        },
        footer: FooterOptions {
            number: if c.layout == "token" { "T001" } else { "0007" }.into(),
            ..FooterOptions::default()
        },
        options: DesignOptions {
            show_flavor: true,
            original_name: if c.ribbon {
                OriginalName::Ribbon
            } else {
                OriginalName::Auto
            },
            ..DesignOptions::default()
        },
        emblem: EmblemChoice::Inherit,
        thumb_key: None,
    }
}

fn collection() -> Collection {
    Collection {
        id: "col".into(),
        name: "Prueba".into(),
        default_style: DesignStyle::Borderless,
        default_pack_style: None,
        frame: FrameOptions::default(),
        emblem: Some(img("emblema")),
        set_code: "TST".into(),
        rarity_letter: Some("S".into()),
        year: Some("2024".into()),
        artist: Some("P.B.".into()),
        credit: None,
        universe: None,
        original_name: OriginalName::Footer,
        footer_template: ByLang::default(),
        font_title: None,
        font_rules: None,
        title_squeeze_min: DEFAULT_SQUEEZE_MIN,
        title_squeeze_base: DEFAULT_SQUEEZE_BASE,
        weight_title: None,
        weight_type: None,
        weight_rules: None,
        fine_tuning: None,
    }
}

const LEGENDARY: &str = "Vuela, vigilancia.\nSiempre que una criatura con defensor entre al campo de batalla bajo tu control, roba una carta.";
const SORCERY: &str = "Busca en tu biblioteca una carta y pon esa carta en tu mano. Luego baraja.";
const ARTIFACT: &str = "{1}, {T}, sacrificar el Talismán: Busca en tu biblioteca una carta de tierra básica, muéstrala y ponla en tu mano.";
const WALL: &str =
    "Defensor. (Esta criatura no puede atacar.)\n{G}, sacrificar un Muro: Roba una carta.";
const LAND: &str = "{T}: Agrega {C}.\n{T}: Agrega {G} o {U}. La Cueva te hace 1 punto de daño.";

fn cases() -> Vec<Case> {
    let base = |file, style| Case {
        file,
        style,
        name: "Señora de Prueba, Dragón Antiguo",
        original: "Arcades, the Strategist",
        cost: "{1}{G}{W}{U}",
        card_type: "Criatura legendaria — Dragón anciano",
        card_type_en: "Legendary Creature — Elder Dragon",
        rules: LEGENDARY,
        flavor: "«Las alas de un dragón no conocen el miedo.»",
        colors: &["G", "W", "U"],
        pt: Some(("3", "5")),
        legendary: true,
        layout: "normal",
        art: 1,
        ribbon: false,
    };
    vec![
        base("borderless-legendary", DesignStyle::Borderless),
        Case {
            ribbon: true,
            ..base("borderless-ribbon", DesignStyle::Borderless)
        },
        base("extended-legendary", DesignStyle::Extended),
        Case {
            colors: &["G", "U"],
            cost: "{1}{G}{U}",
            legendary: false,
            card_type: "Criatura — Muro",
            card_type_en: "Creature — Wall",
            rules: WALL,
            flavor: "",
            pt: Some(("0", "4")),
            name: "Muro de Prueba",
            original: "Wall of Mulch",
            ..base("borderless-two-color", DesignStyle::Borderless)
        },
        Case {
            name: "Guardián Eterno del Bosque Profundo de las Brumas",
            cost: "{2}{G}{G}{W}{W}{U}{U}",
            ..base("borderless-long-title", DesignStyle::Borderless)
        },
        Case {
            colors: &["B"],
            cost: "{2}{B}",
            legendary: false,
            card_type: "Conjuro",
            card_type_en: "Sorcery",
            rules: SORCERY,
            flavor: "«Deseo servir como tu más humilde sirviente.»\n—Diablo",
            pt: None,
            name: "Pacto de Prueba",
            original: "Diabolic Tutor",
            art: 2,
            ..base("borderless-sorcery", DesignStyle::Borderless)
        },
        Case {
            colors: &["U"],
            cost: "{3}{U}{U}",
            legendary: false,
            card_type: "Criatura — Cambiaformas",
            card_type_en: "Creature — Shapeshifter",
            rules: "{2}{U}{U}, sacrificar a Prueba: Elige un tipo de criatura. Revela cartas de la parte superior de tu biblioteca hasta que reveles una carta de criatura de ese tipo.",
            name: "Prueba, el Gran Maestro",
            original: "Riptide Shapeshifter",
            pt: Some(("3", "3")),
            art: 3,
            ..base("classic-creature", DesignStyle::Classic)
        },
        Case {
            colors: &[],
            cost: "{2}",
            legendary: false,
            card_type: "Artefacto",
            card_type_en: "Artifact",
            rules: ARTIFACT,
            flavor: "",
            pt: None,
            name: "Talismán de Prueba",
            original: "Moonsilver Key",
            art: 4,
            ..base("borderless-artifact", DesignStyle::Borderless)
        },
        Case {
            colors: &[],
            cost: "{3}",
            legendary: false,
            card_type: "Artefacto",
            card_type_en: "Artifact",
            rules: ARTIFACT,
            flavor: "",
            pt: None,
            name: "Reunión de Prueba",
            original: "Chromatic Orrery",
            art: 4,
            ..base("classic-artifact", DesignStyle::Classic)
        },
        Case {
            colors: &[],
            cost: "",
            legendary: false,
            card_type: "Tierra",
            card_type_en: "Land",
            rules: LAND,
            flavor: "",
            pt: None,
            name: "Cueva de Prueba",
            original: "Yavimaya Coast",
            art: 5,
            ..base("extended-land", DesignStyle::Extended)
        },
        Case {
            colors: &[],
            cost: "",
            legendary: false,
            card_type: "Tierra básica — Llanura",
            card_type_en: "Basic Land — Plains",
            rules: "",
            flavor: "",
            pt: None,
            name: "Reino de Prueba",
            original: "Plains",
            art: 6,
            ..base("full-art-basic", DesignStyle::FullArt)
        },
        Case {
            colors: &["W"],
            cost: "",
            legendary: false,
            card_type: "Criatura ficha — Muro",
            card_type_en: "Token Creature — Wall",
            rules: "Defensor.",
            flavor: "",
            pt: Some(("0", "3")),
            name: "Cruzado (Prueba)",
            original: "Wall",
            layout: "token",
            art: 7,
            ..base("extended-token", DesignStyle::Extended)
        },
        Case {
            colors: &["R"],
            cost: "",
            legendary: false,
            card_type: "Criatura ficha — Trasgo",
            card_type_en: "Token Creature — Goblin",
            rules: "",
            flavor: "",
            pt: Some(("1", "1")),
            name: "Trasgo de Prueba",
            original: "Goblin",
            layout: "token",
            art: 8,
            ..base("classic-token", DesignStyle::Classic)
        },
    ]
}

/// Long-text cards for packs with fixed boxes (Balatro).
fn long_cases() -> Vec<Case> {
    vec![Case {
        file: "largo-yusri",
        style: DesignStyle::Classic,
        name: "Yusri, Llama de la Fortuna",
        original: "Yusri, Fortune's Flame",
        cost: "{1}{U}{R}",
        card_type: "Criatura legendaria — Efrit",
        card_type_en: "Legendary Creature — Efreet",
        rules: "Vuela.\nSiempre que Yusri, Llama de la Fortuna ataque, elige un número entre el 1 y el 5. Lanza esa cantidad de monedas a cara o cruz. Por cada lanzamiento que ganes, roba una carta. Por cada lanzamiento que pierdas, Yusri te hace 2 puntos de daño. Si ganaste cinco lanzamientos de esta manera, puedes lanzar hechizos desde tu mano este turno sin pagar sus costes de maná.",
        flavor: "",
        colors: &["U", "R"],
        pt: Some(("2", "3")),
        legendary: true,
        layout: "normal",
        art: 3,
        ribbon: false,
    }]
}

fn environment() -> (Pack, Symbols, Arts) {
    let mut m = HashMap::new();
    for i in 1..=8 {
        m.insert(format!("arte{i}"), Arc::new(art(i)));
    }
    m.insert("emblema".into(), Arc::new(emblem()));
    (Pack::factory_default().unwrap(), symbols(), Arts(m))
}

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/goldens")
}

#[test]
fn goldens_of_base_cases() {
    let (pack, symbols, arts) = environment();
    let rec = Resources {
        pack: &pack,
        symbols: &symbols,
        images: &arts,
    };
    let mut engine = Engine::factory_default().unwrap();
    let col = collection();
    let update = std::env::var("TAPETE_ACTUALIZAR_DORADOS").is_ok();
    std::fs::create_dir_all(dir()).unwrap();
    let mut failures = Vec::new();
    for c in cases() {
        let e = effective(&design_of(&c), Some(&col));
        let r = render(
            &mut engine,
            &e,
            0,
            DesignLang::Es,
            &rec,
            CardSize::MTG,
            WIDTH,
            RenderTarget::Print,
        )
        .unwrap();
        assert!(
            !r.warnings
                .iter()
                .any(|a| matches!(a, DesignWarning::MissingSymbols { .. })),
            "{}: {:?}",
            c.file,
            r.warnings
        );
        let path = dir().join(format!("{}.png", c.file));
        if update || !path.exists() {
            r.image.save(&path).unwrap();
            continue;
        }
        let golden = image::open(&path).unwrap().to_rgba8();
        let d = difference(&r.image, &golden);
        if d >= 0.5 {
            r.image
                .save(std::env::temp_dir().join(format!("{}-new.png", c.file)))
                .unwrap();
            failures.push(format!("{}: {d:.2} %", c.file));
        }
    }
    assert!(failures.is_empty(), "goldens differ: {failures:?}");
}

/// The legendary of the base cases in another language: its name, type and rules
/// (if `rules` is `None`, without a printing: the English ones).
fn in_language(
    lang: DesignLang,
    name: &str,
    card_type: &str,
    rules: Option<&str>,
    flavor: &str,
) -> CardDesign {
    let c = cases().into_iter().next().unwrap();
    let mut d = design_of(&c);
    let f = &mut d.card.faces[0];
    *f.type_line.get_mut(lang) = card_type.into();
    match rules {
        Some(r) => *f.rules.get_mut(lang) = r.into(),
        None => f.rules.en = LEGENDARY_EN.into(),
    }
    d.card.set_textless(lang, rules.is_none());
    d.faces[0].texts.others.insert(
        lang,
        FaceTexts {
            name: name.into(),
            flavor: flavor.into(),
            rules_override: None,
        },
    );
    d
}

const LEGENDARY_EN: &str = "Flying, vigilance\nWhenever Arcades, the Strategist or another creature you control with defender enters, draw a card.";

/// The new languages (Phase E): Latin with accents, Cyrillic and one without
/// printed cards (type from the tables, rules in English and footer "RO").
fn language_cases() -> Vec<(&'static str, DesignLang, CardDesign)> {
    vec![
        (
            "language-fr",
            DesignLang::Fr,
            in_language(
                DesignLang::Fr,
                "Dame d'Épreuve, dragon ancien",
                "Créature légendaire — dragon ancien",
                Some("Vol, vigilance\nÀ chaque fois qu'Arcades, le Stratège ou une autre créature avec le défenseur que vous contrôlez arrive sur le champ de bataille, piochez une carte."),
                "« Les ailes d'un dragon ne connaissent pas la peur. »",
            ),
        ),
        (
            "language-ru",
            DesignLang::Ru,
            in_language(
                DesignLang::Ru,
                "Госпожа Испытаний, Древний Дракон",
                "Легендарное Существо — Древний Дракон",
                Some("Полет, бдительность\nКаждый раз, когда Аркадес, Стратег или другое существо под вашим контролем с защитником выходит на поле битвы, возьмите карту."),
                "«Крылья дракона не знают страха».",
            ),
        ),
        (
            "language-ro",
            DesignLang::Ro,
            in_language(
                DesignLang::Ro,
                "Doamna Încercării, dragon străvechi",
                &tapete_core::design::draft::translated_type_line("Legendary Creature", DesignLang::Ro)
                    .unwrap(),
                None,
                "„Aripile unui dragon nu știu ce-i frica.”",
            ),
        ),
    ]
}

/// Compares with its golden (or writes it if missing or asked for).
fn compare(file: &str, image: &image::RgbaImage, failures: &mut Vec<String>) {
    let path = dir().join(format!("{file}.png"));
    if std::env::var("TAPETE_ACTUALIZAR_DORADOS").is_ok() || !path.exists() {
        image.save(&path).unwrap();
        return;
    }
    let golden = image::open(&path).unwrap().to_rgba8();
    let d = difference(image, &golden);
    if d >= 0.5 {
        image
            .save(std::env::temp_dir().join(format!("{file}-new.png")))
            .unwrap();
        failures.push(format!("{file}: {d:.2} %"));
    }
}

#[test]
fn goldens_in_other_languages() {
    let (pack, symbols, arts) = environment();
    let rec = Resources {
        pack: &pack,
        symbols: &symbols,
        images: &arts,
    };
    let mut engine = Engine::factory_default().unwrap();
    let col = collection();
    let mut failures = Vec::new();
    for (file, lang, d) in language_cases() {
        let e = effective(&d, Some(&col));
        let r = render(
            &mut engine,
            &e,
            0,
            lang,
            &rec,
            CardSize::MTG,
            WIDTH,
            RenderTarget::Print,
        )
        .unwrap();
        assert!(
            !r.warnings
                .iter()
                .any(|a| matches!(a, DesignWarning::MissingFonts { .. })),
            "{file}: {:?}",
            r.warnings
        );
        // No printing in Romanian: the English rules warning.
        assert_eq!(
            r.warnings.contains(&DesignWarning::NoOfficialText),
            lang == DesignLang::Ro,
            "{file}: {:?}",
            r.warnings
        );
        compare(file, &r.image, &mut failures);
    }
    assert!(failures.is_empty(), "goldens differ: {failures:?}");
}

/// Japanese, with the font the app downloads separately: `TAPETE_CJK=<NotoSansJP[wght].ttf>
/// cargo test -p tapete-core --test goldens -- --ignored golden_in_japanese`.
/// Without the font, the `MissingFonts` warning comes out.
#[test]
#[ignore]
fn golden_in_japanese() {
    let (pack, symbols, arts) = environment();
    let rec = Resources {
        pack: &pack,
        symbols: &symbols,
        images: &arts,
    };
    let d = in_language(
        DesignLang::Ja,
        "試練の淑女、古の竜",
        "伝説のクリーチャー — エルダー・ドラゴン",
        Some("飛行、警戒\n策略家、アルカデスかあなたがコントロールしていて防衛を持つ他のクリーチャーが１体戦場に出るたび、カード１枚を引く。"),
        "「竜の翼は恐れを知らない。」",
    );
    let e = effective(&d, Some(&collection()));
    let mut engine = Engine::factory_default().unwrap();
    let without = render(
        &mut engine,
        &e,
        0,
        DesignLang::Ja,
        &rec,
        CardSize::MTG,
        WIDTH,
        RenderTarget::Print,
    )
    .unwrap();
    assert!(without.warnings.contains(&DesignWarning::MissingFonts {
        lang: DesignLang::Ja
    }));
    let font = std::fs::read(std::env::var("TAPETE_CJK").expect("TAPETE_CJK")).unwrap();
    engine
        .fonts
        .load_cjk(font, WritingSystem::Japanese)
        .unwrap();
    let r = render(
        &mut engine,
        &e,
        0,
        DesignLang::Ja,
        &rec,
        CardSize::MTG,
        WIDTH,
        RenderTarget::Print,
    )
    .unwrap();
    assert!(!r
        .warnings
        .iter()
        .any(|a| matches!(a, DesignWarning::MissingFonts { .. })));
    let mut failures = Vec::new();
    compare("language-ja", &r.image, &mut failures);
    assert!(failures.is_empty(), "goldens differ: {failures:?}");
}

#[test]
fn same_renders_give_same_bytes() {
    let (pack, symbols, arts) = environment();
    let rec = Resources {
        pack: &pack,
        symbols: &symbols,
        images: &arts,
    };
    let mut engine = Engine::factory_default().unwrap();
    let c = &cases()[0];
    let e = effective(&design_of(c), Some(&collection()));
    let a = render(
        &mut engine,
        &e,
        0,
        DesignLang::Es,
        &rec,
        CardSize::MTG,
        300,
        RenderTarget::Print,
    )
    .unwrap();
    let b = render(
        &mut engine,
        &e,
        0,
        DesignLang::Es,
        &rec,
        CardSize::MTG,
        300,
        RenderTarget::Print,
    )
    .unwrap();
    assert_eq!(a.image.as_raw(), b.image.as_raw());
    // For printing, opaque: the corners are not transparent.
    assert_eq!(a.image.get_pixel(0, 0).0[3], 255);
    let p = render(
        &mut engine,
        &e,
        0,
        DesignLang::Es,
        &rec,
        CardSize::MTG,
        300,
        RenderTarget::Screen,
    )
    .unwrap();
    assert_eq!(p.image.get_pixel(0, 0).0[3], 0);
    // Poker size: the image comes out with its proportion.
    let k = render(
        &mut engine,
        &e,
        0,
        DesignLang::Es,
        &rec,
        CardSize::POKER,
        635,
        RenderTarget::Print,
    )
    .unwrap();
    assert_eq!(k.image.dimensions(), (635, 889));
}

#[test]
fn changing_a_pack_color_changes_the_golden() {
    let (pack, symbols, arts) = environment();
    let mut files = pack.files.clone();
    let mut v: serde_json::Value = serde_json::from_str(&files["pack.json"]).unwrap();
    v["palettes"]["gold"]["mid"] = "#ff00ff".into();
    files.insert("pack.json".into(), serde_json::to_string(&v).unwrap());
    let other = Pack::load(files).unwrap();
    assert_ne!(other.fingerprint, pack.fingerprint);
    let mut engine = Engine::factory_default().unwrap();
    let c = &cases()[0];
    let e = effective(&design_of(c), Some(&collection()));
    let r = |p: &Pack, m: &mut Engine| {
        let rec = Resources {
            pack: p,
            symbols: &symbols,
            images: &arts,
        };
        render(
            m,
            &e,
            0,
            DesignLang::Es,
            &rec,
            CardSize::MTG,
            WIDTH,
            RenderTarget::Print,
        )
        .unwrap()
        .image
    };
    let a = r(&pack, &mut engine);
    let b = r(&other, &mut engine);
    assert!(difference(&a, &b) > 0.5);
}

/// The plan's timings: `cargo test --release -p tapete-core --test goldens -- --ignored --nocapture`.
#[test]
#[ignore]
fn timings() {
    let (pack, symbols, arts) = environment();
    let rec = Resources {
        pack: &pack,
        symbols: &symbols,
        images: &arts,
    };
    let mut engine = Engine::factory_default().unwrap();
    let c = &cases()[0];
    let e = effective(&design_of(c), Some(&collection()));
    for width in [600u32, 2232] {
        let n = 5;
        let t = std::time::Instant::now();
        for _ in 0..n {
            render(
                &mut engine,
                &e,
                0,
                DesignLang::Es,
                &rec,
                CardSize::MTG,
                width,
                RenderTarget::Print,
            )
            .unwrap();
        }
        println!("{width} px: {:?} per card", t.elapsed() / n);
    }
}

/// Visual check of the "Original" pack with its real images:
/// `TAPETE_ORIGINAL=<Card Conjurer img/frames folder> cargo test -p tapete-core
/// --test goldens original -- --ignored`. It leaves the cards in the temp folder.
#[test]
#[ignore]
fn original_with_its_images() {
    use tapete_core::design::pack::{ORIGINAL, ORIGINAL_IMAGES};
    let base = PathBuf::from(std::env::var("TAPETE_ORIGINAL").expect("TAPETE_ORIGINAL"));
    let list: serde_json::Value = serde_json::from_str(ORIGINAL_IMAGES).unwrap();
    let images = list["images"]
        .as_object()
        .unwrap()
        .keys()
        .map(|r| (r.clone(), Arc::new(std::fs::read(base.join(r)).unwrap())))
        .collect();
    let files = ORIGINAL
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
    let pack = Pack::load_with_images(files, images).unwrap();
    let (_, symbols, arts) = environment();
    let rec = Resources {
        pack: &pack,
        symbols: &symbols,
        images: &arts,
    };
    let mut engine = Engine::factory_default().unwrap();
    let col = collection();
    for c in cases() {
        for style in [
            DesignStyle::Classic,
            DesignStyle::Extended,
            DesignStyle::Borderless,
        ] {
            let mut d = design_of(&c);
            d.style = style;
            let e = effective(&d, Some(&col));
            let t = std::time::Instant::now();
            let r = render(
                &mut engine,
                &e,
                0,
                DesignLang::Es,
                &rec,
                CardSize::MTG,
                745,
                RenderTarget::Screen,
            )
            .unwrap();
            println!("{} {style:?}: {:?} {:?}", c.file, t.elapsed(), r.warnings);
            r.image
                .save(std::env::temp_dir().join(format!("original-{}-{style:?}.png", c.file)))
                .unwrap();
        }
    }
    // With fine tuning: radii and a more opaque box.
    for radius in [0.0, 4.0, 12.0] {
        let c = &cases()[0];
        let mut d = design_of(c);
        d.style = DesignStyle::Borderless;
        d.options.fine_tuning = Some(tapete_core::design::model::FineTuning {
            art_radius: Some(radius),
            card_radius: Some(0.0),
            rules_box_opacity: 0.5,
            ..Default::default()
        });
        let e = effective(&d, Some(&col));
        let r = render(
            &mut engine,
            &e,
            0,
            DesignLang::Es,
            &rec,
            CardSize::MTG,
            745,
            RenderTarget::Screen,
        )
        .unwrap();
        r.image
            .save(std::env::temp_dir().join(format!("original-radius-{radius}.png")))
            .unwrap();
    }
}

/// Visual check of the free fonts of the app catalog: `TAPETE_GF=<copy
/// of google/fonts/ofl> cargo test -p tapete-core --test goldens free_fonts
/// -- --ignored`. It leaves one card per font in the temp folder.
#[test]
#[ignore]
fn free_fonts_by_eye() {
    let base = PathBuf::from(std::env::var("TAPETE_GF").expect("TAPETE_GF"));
    let catalog: serde_json::Value =
        serde_json::from_str(include_str!("../../../assets/free-fonts.json")).unwrap();
    let (pack, symbols, arts) = environment();
    let rec = Resources {
        pack: &pack,
        symbols: &symbols,
        images: &arts,
    };
    let mut engine = Engine::factory_default().unwrap();
    for f in catalog["families"].as_array().unwrap() {
        for x in f["files"].as_array().unwrap() {
            let path = x["path"].as_str().unwrap();
            engine
                .fonts
                .load(std::fs::read(base.join(path)).unwrap())
                .unwrap();
        }
    }
    let c = &cases()[0];
    for f in catalog["families"].as_array().unwrap() {
        let family = f["familia"].as_str().unwrap();
        let mut col = collection();
        col.font_title = Some(family.into());
        // Title ones go only in the title; the others, in both.
        if f["uso"] != "titulo" {
            col.font_rules = Some(family.into());
        }
        let e = effective(&design_of(c), Some(&col));
        let r = render(
            &mut engine,
            &e,
            0,
            DesignLang::Es,
            &rec,
            CardSize::MTG,
            600,
            RenderTarget::Screen,
        )
        .unwrap();
        println!("{family}: {:?}", r.warnings);
        r.image
            .save(std::env::temp_dir().join(format!("font-{}.png", f["id"].as_str().unwrap())))
            .unwrap();
    }
}

/// The Balatro pack with its images (Phase D): each case with each own
/// style, in Spanish and English, to `TAPETE_SALIDA` (or the temp folder).
/// `TAPETE_BALATRO=<pack folder> cargo test -p tapete-core --test goldens
/// balatro -- --ignored --nocapture`.
#[test]
#[ignore]
fn balatro_with_its_images() {
    let (base, output, pack) = pack_balatro();
    let (_, symbols, arts) = environment();
    let symbols = match &pack.symbols {
        Some(p) => symbols.with_custom(p.clone()),
        None => symbols,
    };
    let rec = Resources {
        pack: &pack,
        symbols: &symbols,
        images: &arts,
    };
    let mut engine = balatro_engine(&base);
    let col = collection();
    let styles: Vec<String> = pack
        .def
        .styles
        .keys()
        .filter(|k| !tapete_core::design::pack::STOCK_STYLES.contains(&k.as_str()))
        .cloned()
        .collect();
    for c in cases().into_iter().chain(long_cases()) {
        for style in &styles {
            for lang in [DesignLang::Es, DesignLang::En] {
                let mut d = design_of(&c);
                d.pack_style = Some(style.clone());
                let e = effective(&d, Some(&col));
                let r = render(
                    &mut engine,
                    &e,
                    0,
                    lang,
                    &rec,
                    CardSize::MTG,
                    745,
                    RenderTarget::Screen,
                )
                .unwrap();
                let warnings: Vec<_> = r
                    .warnings
                    .iter()
                    .filter(|a| {
                        !matches!(
                            a,
                            DesignWarning::NoOfficialText | DesignWarning::MissingName { .. }
                        )
                    })
                    .collect();
                if !warnings.is_empty() {
                    println!("{} {style} {lang:?}: {warnings:?}", c.file);
                }
                r.image
                    .save(output.join(format!("{style}-{}-{lang:?}.png", c.file)))
                    .unwrap();
            }
        }
    }
}

/// The cards of the template author, painted with the pack with their
/// own art (cropped from their card) and their same data, to
/// put them next to the original. `TAPETE_AUTOR=<Drive folder>`.
#[test]
#[ignore]
fn balatro_against_the_author() {
    let (base, output, pack) = pack_balatro();
    let author = PathBuf::from(std::env::var("TAPETE_AUTOR").expect("TAPETE_AUTOR"));
    let refs: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(base.join("source/references.json")).unwrap(),
    )
    .unwrap();
    let mut arts = HashMap::new();
    let mut cases = Vec::new();
    for (i, r) in refs.as_array().unwrap().iter().enumerate() {
        let s = |k: &str| r[k].as_str().unwrap_or("").to_string();
        let list = |k: &str| -> Vec<String> {
            r[k].as_array()
                .map(|v| {
                    v.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        };
        let style = s("style");
        // The art: the author's card cropped to the art window.
        let card = image::open(author.join(s("file"))).unwrap().to_rgba8();
        let card = if card.width() == 1365 {
            image::imageops::crop_imm(&card, 62, 62, 1240, 1730).to_image()
        } else {
            card
        };
        let def = pack.style(&style).unwrap();
        let basic_layout = r["type"].as_str().unwrap_or("").starts_with("Basic");
        let art = if basic_layout {
            def.layouts
                .get("basic")
                .and_then(|l| l.art.clone())
                .unwrap_or(def.art.clone())
        } else {
            def.art.clone()
        };
        let num = |v: &tapete_core::design::pack::NumExpr| match v {
            tapete_core::design::pack::NumExpr::Num(n) => *n,
            tapete_core::design::pack::NumExpr::Expr(_) => 0.0,
        };
        let (kx, ky) = (card.width() as f32 / 63.0, card.height() as f32 / 88.0);
        let crop = image::imageops::crop_imm(
            &card,
            (num(&art.x) * kx) as u32,
            (num(&art.y) * ky) as u32,
            (num(&art.w) * kx) as u32,
            (num(&art.h) * ky) as u32,
        )
        .to_image();
        let blob = format!("ref{i}");
        arts.insert(blob.clone(), Arc::new(crop));
        let pt: Vec<String> = list("pt");
        let face = FaceData {
            name: s("name"),
            mana_cost: s("cost"),
            type_line: ByLang {
                es: s("type"),
                en: s("type"),
                others: Default::default(),
            },
            rules: ByLang {
                es: s("rules"),
                en: s("rules"),
                others: Default::default(),
            },
            printed_name_es: None,
            printed_names: Default::default(),
            colors: list("colors"),
            power: pt.first().cloned(),
            toughness: pt.get(1).cloned(),
            loyalty: r["loyalty"].as_str().map(String::from),
            defense: None,
        };
        let color_identity = {
            let i = list("identity");
            if i.is_empty() {
                face.colors.clone()
            } else {
                i
            }
        };
        let mut d = CardDesign {
            version: DESIGN_VERSION,
            status: DesignStatus::Ready,
            collection: Some("col".into()),
            style: DesignStyle::Classic,
            pack_style: Some(style.clone()),
            pack_variant: r["variant"].as_str().map(String::from),
            frame: None,
            faces: vec![FaceDesign {
                art: Some(ArtRef {
                    image: img(&blob),
                    source: ArtSource::Upload,
                    framing: ArtFraming::default(),
                }),
                texts: ByLang {
                    es: FaceTexts {
                        name: s("name"),
                        flavor: String::new(),
                        rules_override: None,
                    },
                    en: FaceTexts {
                        name: s("name"),
                        flavor: String::new(),
                        rules_override: None,
                    },
                    others: Default::default(),
                },
                settings: None,
            }],
            before: BeforeDesign {
                source: CardSource::Blank,
                front: None,
                back: BackSpec::DeckDefault,
                edits: CardEdits::default(),
            },
            card: CardData {
                scryfall_id: "x".into(),
                layout: r["layout"].as_str().unwrap_or("normal").into(),
                rarity: s("rarity"),
                frame_effects: if r["legendary"].as_bool().unwrap_or(false) {
                    vec!["legendary".into()]
                } else {
                    vec![]
                },
                colors: face.colors.clone(),
                color_identity,
                set: "jok".into(),
                collector_number: "1".into(),
                artist: None,
                faces: vec![face],
                ..CardData::default()
            },
            footer: FooterOptions::default(),
            options: DesignOptions::default(),
            emblem: EmblemChoice::Inherit,
            thumb_key: None,
        };
        d.options.show_flavor = false;
        cases.push((s("file"), d));
    }
    let (_, symbols, _) = environment();
    let symbols = match &pack.symbols {
        Some(p) => symbols.with_custom(p.clone()),
        None => symbols,
    };
    let arts = Arts(arts);
    let rec = Resources {
        pack: &pack,
        symbols: &symbols,
        images: &arts,
    };
    let mut engine = balatro_engine(&base);
    let col = collection();
    for (file, d) in cases {
        let e = effective(&d, Some(&col));
        let r = render(
            &mut engine,
            &e,
            0,
            DesignLang::En,
            &rec,
            CardSize::MTG,
            745,
            RenderTarget::Screen,
        )
        .unwrap();
        println!("{file}: {:?}", r.warnings);
        let name = file.replace('/', "_");
        r.image.save(output.join(format!("ref-{name}"))).unwrap();
    }
}

/// The "Original" pack with the colors and boxes asked for by hand (gradient,
/// custom color, dark, light and tinted box), in classic and borderless:
/// `TAPETE_ORIGINAL=<folder> TAPETE_SALIDA=<folder> cargo test -p tapete-core --test
/// goldens original_colors -- --ignored`.
#[test]
#[ignore]
fn original_colors() {
    use tapete_core::design::pack::{ORIGINAL, ORIGINAL_IMAGES};
    let base = PathBuf::from(std::env::var("TAPETE_ORIGINAL").expect("TAPETE_ORIGINAL"));
    let output = std::env::var("TAPETE_SALIDA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let list: serde_json::Value = serde_json::from_str(ORIGINAL_IMAGES).unwrap();
    let images = list["images"]
        .as_object()
        .unwrap()
        .keys()
        .map(|r| (r.clone(), Arc::new(std::fs::read(base.join(r)).unwrap())))
        .collect();
    let files = ORIGINAL
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
    let pack = Pack::load_with_images(files, images).unwrap();
    let (_, symbols, arts) = environment();
    let rec = Resources {
        pack: &pack,
        symbols: &symbols,
        images: &arts,
    };
    let mut engine = Engine::factory_default().unwrap();
    let col = collection();
    let colors = [
        ("auto", FrameColor::Auto),
        (
            "degradado",
            FrameColor::Gradient {
                a: Palette::R,
                b: Palette::U,
            },
        ),
        (
            "propio",
            FrameColor::Custom {
                hex: "#20e0c0".into(),
            },
        ),
    ];
    let boxes = [
        ("caja-auto", RulesBox::Auto),
        ("caja-oscura", RulesBox::Dark),
        ("caja-clara", RulesBox::Light),
        (
            "caja-tinte",
            RulesBox::Tint {
                hex: "#c060d0".into(),
            },
        ),
    ];
    let c = &long_cases()[0];
    for style in [
        DesignStyle::Classic,
        DesignStyle::Extended,
        DesignStyle::Borderless,
    ] {
        for (nc, color) in &colors {
            for (nb, text_box) in &boxes {
                let mut d = design_of(c);
                d.style = style;
                let mut frame = FrameOptions {
                    pack: "original".into(),
                    ..FrameOptions::default()
                };
                frame.color = color.clone();
                frame.rules_box = text_box.clone();
                d.frame = Some(frame);
                let e = effective(&d, Some(&col));
                let r = render(
                    &mut engine,
                    &e,
                    0,
                    DesignLang::Es,
                    &rec,
                    CardSize::MTG,
                    745,
                    RenderTarget::Screen,
                )
                .unwrap();
                r.image
                    .save(output.join(format!("original-{style:?}-{nc}-{nb}.png")))
                    .unwrap();
            }
        }
    }
}
