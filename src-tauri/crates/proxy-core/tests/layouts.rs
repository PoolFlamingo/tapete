//! **Dorados de los layouts especiales** (Fase 5 del plan de la 2.0): una
//! imagen por layout de la tabla del sub-plan, con los datos reales de la
//! carta de prueba (`dorados/layouts/datos/*.json`, bajados de Scryfall con
//! `borrador::en_vivo::datos_de_layouts`) y arte y símbolos de prueba.
//!
//! `PB_ACTUALIZAR_DORADOS=1 cargo test -p proxy-core --test layouts` los
//! reescribe (solo con el visto bueno de Pablo).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use proxy_core::design::effective::effective;
use proxy_core::design::layout_engine::{card_layout, CardLayout};
use proxy_core::design::model::*;
use proxy_core::design::pack::Pack;
use proxy_core::design::render::{render, Engine, RenderTarget, Resources};
use proxy_core::model::{BackSpec, CardEdits, CardSize, CardSource};

use common::*;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/dorados/layouts")
}

/// Los casos: el fichero de datos y el estilo.
const CASES: &[(&str, DesignStyle)] = &[
    ("pw-3", DesignStyle::Borderless),
    ("pw-4", DesignStyle::Extended),
    ("saga-urza", DesignStyle::Borderless),
    ("saga", DesignStyle::Borderless),
    ("clase", DesignStyle::Borderless),
    ("caso", DesignStyle::Classic),
    ("partida", DesignStyle::Borderless),
    ("fusionar", DesignStyle::Borderless),
    ("secuela", DesignStyle::Borderless),
    ("habitacion", DesignStyle::Borderless),
    ("aventura", DesignStyle::Borderless),
    ("presagio", DesignStyle::Extended),
    ("flip", DesignStyle::Borderless),
    ("transform", DesignStyle::Borderless),
    ("mdfc", DesignStyle::Borderless),
    ("batalla", DesignStyle::Borderless),
    ("meld", DesignStyle::Borderless),
    ("reversible", DesignStyle::Borderless),
    ("ficha2", DesignStyle::Borderless),
    ("leveler", DesignStyle::Borderless),
    ("prototipo", DesignStyle::Borderless),
    ("mutar", DesignStyle::Borderless),
    ("estacion", DesignStyle::Borderless),
    ("emblema", DesignStyle::Borderless),
    ("mazmorra", DesignStyle::Borderless),
    ("plano", DesignStyle::Borderless),
    ("plan", DesignStyle::Borderless),
    ("vanguard", DesignStyle::Borderless),
];

fn data(file: &str) -> CardData {
    let path = dir().join("datos").join(format!("{file}.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn design_of(card: CardData, style: DesignStyle) -> CardDesign {
    let faces = card
        .faces
        .iter()
        .enumerate()
        .map(|(i, f)| FaceDesign {
            art: Some(ArtRef {
                image: img(&format!("arte{}", i % 8 + 1)),
                source: ArtSource::Upload,
                framing: ArtFraming::default(),
            }),
            texts: ByLang {
                es: FaceTexts {
                    name: f.printed_name_es.clone().unwrap_or_else(|| f.name.clone()),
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
        style,
        pack_style: None,
        pack_variant: None,
        frame: None,
        faces,
        before: BeforeDesign {
            source: CardSource::Blank,
            front: None,
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
        },
        footer: FooterOptions {
            number: if card.is_token() { "T001" } else { "0042" }.into(),
            ..FooterOptions::default()
        },
        card,
        options: DesignOptions {
            show_flavor: true,
            ..DesignOptions::default()
        },
        emblem: EmblemChoice::None,
        thumb_key: None,
    }
}

fn environment() -> (Pack, proxy_core::design::symbols::Symbols, Arts) {
    let mut m = HashMap::new();
    for i in 1..=8 {
        m.insert(format!("arte{i}"), Arc::new(art(i)));
    }
    (Pack::factory_default().unwrap(), symbols(), Arts(m))
}

#[test]
fn goldens_of_layouts() {
    let (pack, symbols, arts) = environment();
    let rec = Resources {
        pack: &pack,
        symbols: &symbols,
        images: &arts,
    };
    let mut engine = Engine::factory_default().unwrap();
    let update = std::env::var("PB_ACTUALIZAR_DORADOS").is_ok();
    std::fs::create_dir_all(dir()).unwrap();
    let mut failures = Vec::new();
    for (file, style) in CASES {
        let d = design_of(data(file), *style);
        let (layout_kind, unknown) = card_layout(&d.card);
        assert!(!unknown, "{file}");
        let e = effective(&d, None);
        for face in 0..layout_kind.printed_faces() {
            let r = render(
                &mut engine,
                &e,
                face,
                DesignLang::Es,
                &rec,
                CardSize::MTG,
                WIDTH,
                RenderTarget::Print,
            )
            .unwrap();
            let name = if layout_kind.printed_faces() == 1 {
                format!("{file}.png")
            } else {
                format!("{file}-{}.png", if face == 0 { "a" } else { "b" })
            };
            assert!(
                !r.warnings.iter().any(|a| matches!(
                    a,
                    DesignWarning::PackWithoutLayout { .. } | DesignWarning::UnknownLayout { .. }
                )),
                "{name}: {:?}",
                r.warnings
            );
            let path = dir().join(&name);
            if update || !path.exists() {
                r.image.save(&path).unwrap();
                continue;
            }
            let golden = image::open(&path).unwrap().to_rgba8();
            let diff = difference(&r.image, &golden);
            if diff >= 0.5 {
                r.image
                    .save(std::env::temp_dir().join(format!("nuevo-{name}")))
                    .unwrap();
                failures.push(format!("{name}: {diff:.2} %"));
            }
        }
    }
    assert!(failures.is_empty(), "dorados distintos: {failures:?}");
}

#[test]
fn large_cards_come_out_at_their_size() {
    let (pack, symbols, arts) = environment();
    let rec = Resources {
        pack: &pack,
        symbols: &symbols,
        images: &arts,
    };
    let mut engine = Engine::factory_default().unwrap();
    for file in ["plano", "plan", "vanguard"] {
        let d = design_of(data(file), DesignStyle::Borderless);
        assert!(card_layout(&d.card).0.is_large());
        let e = effective(&d, None);
        let r = render(
            &mut engine,
            &e,
            0,
            DesignLang::Es,
            &rec,
            CardSize::MTG,
            889,
            RenderTarget::Print,
        )
        .unwrap();
        // 88,9 × 127 mm: a 889 px de ancho, 1270 de alto.
        assert_eq!(r.image.dimensions(), (889, 1270), "{file}");
    }
    assert_eq!(
        card_layout(&data("partida")).0,
        CardLayout::Split,
        "Fire // Ice"
    );
}

/// **Matriz de compatibilidad del pack Balatro** (Fase D): cada layout de
/// arriba con cada estilo propio del pack y cada una de sus variantes, en
/// español y en inglés. Falla si algo no se pinta o le falta marco
/// (`PackSinLayout`, `LayoutDesconocido`, `EstiloNoEnElPack`); los textos que
/// no caben solo se cuentan. Deja una hoja de contactos por estilo en
/// `PB_SALIDA` (o la carpeta temporal) para revisarla a ojo.
/// `PB_BALATRO=<carpeta del pack> cargo test -p proxy-core --test layouts
/// balatro_matriz -- --ignored --nocapture`.
#[test]
#[ignore]
fn balatro_matrix() {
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
    let own_ones: Vec<(String, Vec<Option<String>>)> = pack
        .def
        .styles
        .iter()
        .filter(|(k, _)| !proxy_core::design::pack::STOCK_STYLES.contains(&k.as_str()))
        .map(|(k, e)| {
            let variants = std::iter::once(None)
                .chain(e.variants.keys().cloned().map(Some))
                .collect();
            (k.clone(), variants)
        })
        .collect();
    assert!(!own_ones.is_empty(), "el pack no tiene estilos propios");
    const SIDE: u32 = 186;
    let mut failures = Vec::new();
    let mut not_fitting = 0;
    for (style, variants) in &own_ones {
        let mut thumbnails = Vec::new();
        for variant in variants {
            for (file, _) in CASES {
                let mut d = design_of(data(file), DesignStyle::Classic);
                d.pack_style = Some(style.clone());
                d.pack_variant = variant.clone();
                let (layout_kind, _) = card_layout(&d.card);
                let e = effective(&d, None);
                for face in 0..layout_kind.printed_faces() {
                    for lang in [DesignLang::Es, DesignLang::En] {
                        let case_name = format!("{style}/{variant:?}/{file}/{face}/{lang:?}");
                        let r = match render(
                            &mut engine,
                            &e,
                            face,
                            lang,
                            &rec,
                            CardSize::MTG,
                            WIDTH,
                            RenderTarget::Screen,
                        ) {
                            Ok(r) => r,
                            Err(e) => {
                                failures.push(format!("{case_name}: {e:?}"));
                                continue;
                            }
                        };
                        for a in &r.warnings {
                            match a {
                                DesignWarning::PackWithoutLayout { .. }
                                | DesignWarning::UnknownLayout { .. }
                                | DesignWarning::StyleNotInPack { .. } => {
                                    failures.push(format!("{case_name}: {a:?}"))
                                }
                                DesignWarning::TextDoesNotFit { .. } => not_fitting += 1,
                                _ => {}
                            }
                        }
                        if lang == DesignLang::Es {
                            thumbnails.push(image::imageops::thumbnail(
                                &r.image,
                                SIDE * r.image.width() / r.image.height().max(1),
                                SIDE,
                            ));
                        }
                    }
                }
            }
        }
        // La hoja: las miniaturas en filas de 10.
        let cell_width = thumbnails.iter().map(|m| m.width()).max().unwrap_or(SIDE);
        let rows = thumbnails.len().div_ceil(10) as u32;
        let mut sheet = image::RgbaImage::from_pixel(
            cell_width * 10,
            SIDE * rows.max(1),
            image::Rgba([40, 40, 40, 255]),
        );
        for (i, m) in thumbnails.iter().enumerate() {
            let (x, y) = ((i % 10) as u32 * cell_width, (i / 10) as u32 * SIDE);
            image::imageops::overlay(&mut sheet, m, x.into(), y.into());
        }
        sheet
            .save(output.join(format!("matriz-{style}.png")))
            .unwrap();
    }
    println!("{not_fitting} textos que no caben (ver las hojas)");
    assert!(
        failures.is_empty(),
        "{} fallos:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
