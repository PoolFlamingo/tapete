//! Paints a few sample cards with the real engine (Phase 2), to look at them.
//!
//! `cargo run --release -p tapete-core --example design -- <symbols> <arts> <output> [width]`

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use image::RgbaImage;
use tapete_core::design::effective::effective;
use tapete_core::design::model::*;
use tapete_core::design::pack::Pack;
use tapete_core::design::render::{render, Engine, ImageSource, RenderTarget, Resources};
use tapete_core::design::symbols::Symbols;
use tapete_core::model::{BackSpec, CardEdits, CardSize, CardSource, FaceImage, ImageOrigin};

struct DiskImages(HashMap<String, Arc<RgbaImage>>);

impl ImageSource for DiskImages {
    fn image(&self, blob: &str) -> Option<Arc<RgbaImage>> {
        self.0.get(blob).cloned()
    }
}

fn img(blob: &str) -> FaceImage {
    FaceImage {
        blob: blob.into(),
        width: 1,
        height: 1,
        origin: ImageOrigin::Upload,
    }
}

fn face(
    name: &str,
    es_name: &str,
    cost: &str,
    card_type: (&str, &str),
    rules: (&str, &str),
    colors: &[&str],
    pt: Option<(&str, &str)>,
) -> FaceData {
    FaceData {
        name: name.into(),
        mana_cost: cost.into(),
        type_line: ByLang {
            es: card_type.0.into(),
            en: card_type.1.into(),
            others: Default::default(),
        },
        rules: ByLang {
            es: rules.0.into(),
            en: rules.1.into(),
            others: Default::default(),
        },
        printed_name_es: Some(es_name.into()),
        printed_names: Default::default(),
        colors: colors.iter().map(|c| c.to_string()).collect(),
        power: pt.map(|f| f.0.into()),
        toughness: pt.map(|f| f.1.into()),
        loyalty: None,
        defense: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn design_of(
    style: DesignStyle,
    data: FaceData,
    rarity: &str,
    legendary: bool,
    name: (&str, &str),
    flavor: &str,
    art: Option<&str>,
    number: &str,
    layout: &str,
) -> CardDesign {
    CardDesign {
        version: DESIGN_VERSION,
        status: DesignStatus::Draft,
        collection: Some("rts".into()),
        style,
        pack_style: None,
        pack_variant: None,
        frame: None,
        faces: vec![FaceDesign {
            art: art.map(|a| ArtRef {
                image: img(a),
                source: ArtSource::Upload,
                framing: ArtFraming::default(),
            }),
            texts: ByLang {
                es: FaceTexts {
                    name: name.0.into(),
                    flavor: flavor.into(),
                    rules_override: None,
                },
                en: FaceTexts {
                    name: name.1.into(),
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
            layout: layout.into(),
            rarity: rarity.into(),
            frame_effects: if legendary {
                vec!["legendary".into()]
            } else {
                vec![]
            },
            colors: data.colors.clone(),
            color_identity: data.colors.clone(),
            set: "con".into(),
            collector_number: "1".into(),
            artist: Some("Artista".into()),
            faces: vec![data],
            ..CardData::default()
        },
        footer: FooterOptions {
            number: number.into(),
            ..FooterOptions::default()
        },
        options: DesignOptions {
            show_flavor: true,
            ..DesignOptions::default()
        },
        emblem: EmblemChoice::Inherit,
        thumb_key: None,
    }
}

fn collection(original: OriginalName, footer: &str) -> Collection {
    Collection {
        id: "rts".into(),
        name: "Tensura 2".into(),
        default_style: DesignStyle::Borderless,
        default_pack_style: None,
        frame: FrameOptions::default(),
        emblem: Some(img("emblema")),
        set_code: "RTS".into(),
        rarity_letter: Some("S".into()),
        year: Some("2024".into()),
        artist: Some("S.J.".into()),
        credit: Some("Bandai Namco (Isekai Memories)".into()),
        universe: None,
        original_name: original,
        footer_template: ByLang {
            es: footer.into(),
            en: footer.into(),
            others: Default::default(),
        },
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

fn symbols(dir: &Path) -> Symbols {
    let mut s = Symbols::empty();
    for f in std::fs::read_dir(dir).unwrap().flatten() {
        let p = f.path();
        if p.extension().is_some_and(|e| e == "svg") {
            let n = p.file_stem().unwrap().to_string_lossy().replace('_', "/");
            let _ = s.load(&n, &std::fs::read(&p).unwrap());
        }
    }
    s
}

fn main() {
    let a: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let (symbols_path, arts, output) = (&a[0], &a[1], &a[2]);
    let width: u32 = a
        .get(3)
        .and_then(|s| s.to_str()?.parse().ok())
        .unwrap_or(1060);
    std::fs::create_dir_all(output).unwrap();
    let mut map = HashMap::new();
    for n in ["veldanava", "milim", "reino", "emblema"] {
        let i = image::open(arts.join(format!("{n}.png")))
            .unwrap()
            .to_rgba8();
        map.insert(n.to_string(), Arc::new(i));
    }
    let disk = DiskImages(map);
    let pack = Pack::factory_default().unwrap();
    let symbols = symbols(symbols_path);
    let rec = Resources {
        pack: &pack,
        symbols: &symbols,
        images: &disk,
    };
    let mut engine = Engine::factory_default().unwrap();

    let rts = collection(
        OriginalName::Footer,
        "{num}\t{rarity}\t{original}\n{set}★{lang}\t{brush} {artist}",
    );
    let isekai = collection(
        OriginalName::Ribbon,
        "{year} • MTG • {lang} • {brush} {credit}",
    );

    let veldanava = design_of(
        DesignStyle::Borderless,
        face(
            "Progenitus",
            "Progenitus",
            "{W}{W}{U}{U}{B}{B}{R}{R}{G}{G}",
            ("Criatura legendaria — Avatar Hidra", "Legendary Creature — Hydra Avatar"),
            (
                "Protección contra todo.\nSi Progenitus fuera a ir a un cementerio desde cualquier lugar, revela a Progenitus y barájalo en la biblioteca de su propietario en su lugar.",
                "Protection from everything\nIf Progenitus would be put into a graveyard from anywhere, reveal Progenitus and shuffle it into its owner's library instead.",
            ),
            &["W", "U", "B", "R", "G"],
            Some(("10", "10")),
        ),
        "mythic",
        true,
        ("Veldanava, Dragón de la Creación", "Veldanava, Dragon of Creation"),
        "“Te daré mi destrucción y la llamaré una bendición.”",
        Some("veldanava"),
        "0002",
        "normal",
    );
    let mut milim = design_of(
        DesignStyle::Extended,
        face(
            "Arcades, the Strategist",
            "Arcades, el Estratega",
            "{1}{G}{W}{U}",
            ("Criatura legendaria — Dragón anciano", "Legendary Creature — Elder Dragon"),
            (
                "Vuela, vigilancia.\nSiempre que una criatura con defensor entre al campo de batalla bajo tu control, roba una carta.\nCada criatura que controlas con defensor asigna una cantidad de daño de combate igual a su resistencia en vez de su fuerza, y puede atacar como si no tuviera defensor.",
                "Flying, vigilance\nWhenever a creature with defender enters the battlefield under your control, draw a card.\nEach creature you control with defender assigns combat damage equal to its toughness rather than its power and can attack as though it didn't have defender.",
            ),
            &["G", "W", "U"],
            Some(("3", "5")),
        ),
        "mythic",
        true,
        ("Milim, Señora Demonio Dragonoide", "Milim, Dragonoid Demon Lord"),
        "",
        Some("milim"),
        "0001",
        "normal",
    );
    milim.collection = Some("rts".into());
    let kingdom = design_of(
        DesignStyle::FullArt,
        face(
            "Plains",
            "Llanura",
            "",
            ("Tierra básica — Llanura", "Basic Land — Plains"),
            ("", ""),
            &[],
            None,
        ),
        "common",
        false,
        ("Reino Orco de Orbic", "Orc Kingdom of Orbic"),
        "",
        Some("reino"),
        "0076",
        "normal",
    );
    let mut kingdom = kingdom;
    kingdom.card.color_identity = vec!["W".into()];
    let zegion = design_of(
        DesignStyle::Borderless,
        face(
            "Moonsilver Key",
            "Llave de plata lunar",
            "{2}",
            ("Artefacto", "Artifact"),
            (
                "{1}, {T}, sacrificar la Llave de plata lunar: Busca en tu biblioteca una carta de artefacto con una habilidad de maná o una carta de tierra básica, muéstrala, ponla en tu mano y luego baraja.",
                "{1}, {T}, Sacrifice Moonsilver Key: Search your library for an artifact card with a mana ability or a basic land card, reveal it, put it into your hand, then shuffle.",
            ),
            &[],
            None,
        ),
        "uncommon",
        false,
        ("Zegion, General Insecto", "Zegion, Insect General"),
        "“Esta es mi poder, no olvides que soy el Señor de la Niebla. Puedo convertir la realidad en ilusiones y la ilusión en realidad”.",
        Some("milim"),
        "0058",
        "normal",
    );
    let mut two_color = design_of(
        DesignStyle::Classic,
        face(
            "Wall of Mulch",
            "Muro de mantillo",
            "{1}{G}{U}",
            ("Criatura — Muro", "Creature — Wall"),
            (
                "Defensor. (Esta criatura no puede atacar.)\n{G}, sacrificar un Muro: Roba una carta.",
                "Defender\n{G}, Sacrifice a Wall: Draw a card.",
            ),
            &["G", "U"],
            Some(("0", "4")),
        ),
        "uncommon",
        false,
        ("Direwolves en entrenamiento", "Direwolves in Training"),
        "",
        Some("reino"),
        "0003",
        "normal",
    );
    two_color.collection = Some("rts".into());
    let token = design_of(
        DesignStyle::Borderless,
        face(
            "Warrior",
            "Guerrero",
            "",
            ("Criatura ficha — Guerrero", "Token Creature — Warrior"),
            ("", ""),
            &["W"],
            Some(("1", "1")),
        ),
        "common",
        false,
        ("Cruzado (Fritz)", "Crusader (Fritz)"),
        "",
        Some("veldanava"),
        "T001",
        "token",
    );

    let cases: Vec<(&str, &CardDesign, &Collection)> = vec![
        ("veldanava", &veldanava, &rts),
        ("milim", &milim, &isekai),
        ("reino", &kingdom, &rts),
        ("zegion", &zegion, &rts),
        ("bicolor", &two_color, &isekai),
        ("ficha", &token, &rts),
    ];
    for (n, d, c) in cases {
        let e = effective(d, Some(c));
        for lang in [DesignLang::Es, DesignLang::En] {
            let t = Instant::now();
            let r = render(
                &mut engine,
                &e,
                0,
                lang,
                &rec,
                CardSize::MTG,
                width,
                RenderTarget::Screen,
            )
            .unwrap();
            let l = if lang == DesignLang::Es { "es" } else { "en" };
            println!("{n} {l}: {:?} {:?}", t.elapsed(), r.warnings);
            r.image.save(output.join(format!("{n}-{l}.png"))).unwrap();
        }
    }
}
