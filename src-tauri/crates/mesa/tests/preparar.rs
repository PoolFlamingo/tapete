//! Del deck de la app a la mesa (A2, A3).

mod common;

use common::*;
use mesa::list::GameList;
use mesa::model::{ImageRef, Zone, ZoneRef};
use mesa::setup::{list_candidates, table_sections, TableCard, TableSection};
use mesa::PlayerId;
use proxy_core::diseno::modelo::CardDesign;
use proxy_core::model::{
    BackSpec, CardEdits, CardMarker, CardMeta, CardSource, Deck, DeckCard, PrintSettings,
};

fn card(name: &str) -> DeckCard {
    DeckCard {
        id: format!("{name}-{}", name.len()),
        source: CardSource::Scryfall {
            scryfall_id: "x".into(),
        },
        front: None,
        back: BackSpec::DeckDefault,
        edits: CardEdits::default(),
        locked: false,
        meta: CardMeta {
            name: name.into(),
            type_line: Some("Creature".into()),
            ..CardMeta::default()
        },
        design: None,
        mark: None,
    }
}

/// El deck de los tests de `exportar.rs` de proxy-core.
fn yusri() -> Deck {
    let mut token = card("Treasure");
    token.source = CardSource::Token {
        scryfall_id: "t".into(),
    };
    let mut sol2 = card("Sol Ring");
    sol2.id = "sol2".into();
    Deck {
        id: "d".into(),
        name: "Yusri".into(),
        decklist_text: "Commander\n1 Yusri, Fortune's Flame\n\nDeck\n2 Sol Ring\n1 Delver of Secrets\n\nSideboard\n1 Pyroblast\n".into(),
        cards: vec![
            card("Yusri, Fortune's Flame"),
            card("Sol Ring"),
            sol2,
            card("Delver of Secrets // Insectile Aberration"),
            card("Pyroblast"),
            token,
            DeckCard {
                source: CardSource::Blank,
                ..card("")
            },
        ],
        settings: PrintSettings::default(),
        default_back: None,
        schema_version: 1,
    }
}

fn from(deck: &Deck, s: TableSection) -> Vec<String> {
    table_sections(deck, None)
        .into_iter()
        .filter(|(_, x)| *x == s)
        .map(|(c, _)| c.meta.name.clone())
        .collect()
}

#[test]
fn sections_come_from_the_list() {
    let d = yusri();
    assert_eq!(
        from(&d, TableSection::Commander),
        vec!["Yusri, Fortune's Flame"]
    );
    assert_eq!(from(&d, TableSection::Sideboard), vec!["Pyroblast"]);
    assert_eq!(from(&d, TableSection::Token), vec!["Treasure"]);
    assert_eq!(from(&d, TableSection::Deck).len(), 3);
    assert_eq!(
        table_sections(&d, None).len(),
        6,
        "el hueco en blanco, fuera"
    );
}

#[test]
fn marks_count_as_they_should() {
    let mut d = yusri();
    let mut v1 = card("Brainstorm");
    v1.mark = Some(CardMarker::Variant);
    let mut v2 = card("Brainstorm");
    v2.id = "b2".into();
    v2.mark = Some(CardMarker::Variant);
    let mut op = card("Opt");
    op.mark = Some(CardMarker::Optional);
    let mut sb = card("Lightning Bolt");
    sb.mark = Some(CardMarker::Sideboard);
    d.cards.extend([v1, v2, op, sb]);
    assert_eq!(
        from(&d, TableSection::Deck)
            .iter()
            .filter(|n| *n == "Brainstorm")
            .count(),
        1
    );
    assert!(!from(&d, TableSection::Deck).contains(&"Opt".to_string()));
    assert!(from(&d, TableSection::Sideboard).contains(&"Lightning Bolt".to_string()));
}

#[test]
fn marked_copies_are_tokens_not_list_candidates() {
    use mesa::setup::list_candidates;
    let mut d = yusri();
    // Una carta de verdad que hace de ficha de un Clone, ocho veces.
    for i in 0..8 {
        let mut v = card("Veyron");
        v.id = format!("veyron-{i}");
        v.mark = Some(CardMarker::Copies);
        d.cards.push(v);
    }
    assert_eq!(
        from(&d, TableSection::Token)
            .iter()
            .filter(|n| *n == "Veyron")
            .count(),
        8,
        "salen entre las fichas"
    );
    assert!(!from(&d, TableSection::Deck).contains(&"Veyron".to_string()));
    assert!(
        list_candidates(&d).iter().all(|c| c.meta.name != "Veyron"),
        "no se eligen para la lista, no cuentan ni se repiten"
    );
}

#[test]
fn with_a_list_only_chosen_cards_go() {
    let mut d = yusri();
    // Otra variante de diseño de Yusri y una alternativa que no se juega.
    let mut yusri2 = card("Yusri, Fortune's Flame");
    yusri2.id = "yusri-2".into();
    yusri2.mark = Some(CardMarker::Variant);
    let mut sb = card("Lightning Bolt");
    sb.mark = Some(CardMarker::Sideboard);
    d.cards.extend([yusri2, card("Opt"), sb]);
    let list = GameList {
        id: "l".into(),
        name: "Torneo".into(),
        commanders: vec!["yusri-2".into()],
        cards: vec!["sol2".into(), "Opt-3".into()],
    };
    let from_list = |s: TableSection| -> Vec<String> {
        table_sections(&d, Some(&list))
            .into_iter()
            .filter(|(_, x)| *x == s)
            .map(|(c, _)| c.id.clone())
            .collect()
    };
    assert_eq!(from_list(TableSection::Commander), vec!["yusri-2"]);
    assert_eq!(from_list(TableSection::Deck), vec!["sol2", "Opt-3"]);
    // Fichas y banquillo marcado siguen; el Pyroblast de la sección
    // Sideboard de la lista escrita no estaba elegido ni marcado: fuera.
    assert_eq!(from_list(TableSection::Token).len(), 1);
    assert_eq!(
        from_list(TableSection::Sideboard),
        vec!["Lightning Bolt-14"]
    );

    // Un compañero elegido sigue yendo aparte.
    let mut d2 = yusri();
    d2.decklist_text
        .push_str("\nCompanion\n1 Lurrus of the Dream-Den\n");
    d2.cards.push(card("Lurrus of the Dream-Den"));
    let with_lurrus = GameList {
        cards: vec!["Lurrus of the Dream-Den-23".into()],
        ..list.clone()
    };
    assert_eq!(
        table_sections(&d2, Some(&with_lurrus))
            .into_iter()
            .filter(|(_, x)| *x == TableSection::Companion)
            .count(),
        1
    );
}

#[test]
fn designed_plane_goes_to_planes() {
    let mut design: CardDesign = serde_json::from_str(include_str!(
        "../../proxy-core/tests/compatibilidad/diseno-2.5.9.json"
    ))
    .unwrap();
    design.card.layout = "planar".into();
    let mut d = yusri();
    let mut plano = card("Tazeem");
    plano.design = Some(design);
    let mut plan = card("Behold the Power of Destruction");
    plan.meta.layout = Some("scheme".into());
    d.cards.extend([plano, plan]);
    assert_eq!(from(&d, TableSection::Plane), vec!["Tazeem"]);
    assert_eq!(
        from(&d, TableSection::Scheme),
        vec!["Behold the Power of Destruction"]
    );
}

#[test]
fn initialize_deals_the_table() {
    let p = game(2);
    let me = PlayerId(0);
    assert_eq!(p.zone(&ZoneRef::from(me, Zone::Hand)).len(), 7);
    assert_eq!(p.zone(&ZoneRef::from(me, Zone::Library)).len(), 40 - 7);
    assert_eq!(p.zone(&ZoneRef::from(me, Zone::Command)).len(), 1);
    assert_eq!(p.zone(&ZoneRef::from(me, Zone::Sideboard)).len(), 1);
    assert_eq!(p.players[0].tokens.len(), 1);
    assert_eq!(p.players[0].life, 40);
    assert!(p.mulligan.is_some() && p.ghost.is_none());
    let yusri = p.zone(&ZoneRef::from(me, Zone::Command))[0];
    assert!(p.cards[&yusri].origin.info.is_commander);
    // Ida y vuelta en JSON.
    let j = serde_json::to_string(&p).unwrap();
    let q: mesa::Game = serde_json::from_str(&j).unwrap();
    assert_eq!(p, q);
    // Solitario: con fantasma; once jugadores: no.
    assert!(game(1).ghost.is_some());
    assert!(mesa::setup::initialize("x".into(), config(11), 1, 0).is_err());
    // La misma semilla, la misma partida.
    assert_eq!(mesa::fingerprint(&game(3)), mesa::fingerprint(&game(3)));
}

#[test]
fn dungeons_are_tokens_and_do_not_count() {
    let mut d = yusri();
    let before = from(&d, TableSection::Deck).len();
    let mut mine = card("Lost Mine of Phandelver");
    mine.meta.type_line = Some("Dungeon".into());
    let mut crazy = card("Dungeon of the Mad Mage");
    crazy.meta.type_line = Some("Dungeon".into());
    d.cards.extend([mine, crazy]);
    assert_eq!(from(&d, TableSection::Deck).len(), before);
    assert_eq!(
        from(&d, TableSection::Token),
        vec![
            "Treasure",
            "Lost Mine of Phandelver",
            "Dungeon of the Mad Mage"
        ]
    );
    // Ni se pueden elegir para una lista para jugar: no son del mazo.
    let candidates: Vec<&str> = list_candidates(&d)
        .iter()
        .map(|c| c.meta.name.as_str())
        .collect();
    assert!(!candidates
        .iter()
        .any(|n| n.contains("Mine") || n.contains("Dungeon")));
}

#[test]
fn designed_tokens_and_variants_go_to_tokens() {
    let mut design: CardDesign = serde_json::from_str(include_str!(
        "../../proxy-core/tests/compatibilidad/diseno-2.5.9.json"
    ))
    .unwrap();
    design.card.layout = "token".into();
    let mut d = yusri();
    let own = |id: &str, mark: Option<CardMarker>| {
        let mut c = card("Mi ficha");
        c.id = id.into();
        c.source = CardSource::Custom {
            scryfall_id: None,
            external: None,
        };
        c.design = Some(design.clone());
        c.mark = mark;
        c
    };
    d.cards.extend([
        own("a", None),
        own("b", Some(CardMarker::Variant)),
        own("c", Some(CardMarker::Variant)),
    ]);
    let tokens = from(&d, TableSection::Token);
    assert_eq!(tokens.iter().filter(|n| *n == "Mi ficha").count(), 3);
    assert_eq!(
        from(&d, TableSection::Deck).len(),
        3,
        "no entran en el mazo"
    );
    assert!(!list_candidates(&d)
        .iter()
        .any(|c| c.meta.name == "Mi ficha"));
}

#[test]
fn token_variants_appear_and_identical_copies_once() {
    let mut config = config(1);
    let library_zone = &mut config.players[0].library_zone;
    library_zone
        .cards
        .retain(|c| c.section != TableSection::Token);
    let token = |id: &str, image: &str| {
        let mut o = origin("Mi ficha", "Token Creature — Soldier", 0);
        o.deck_card = id.into();
        o.faces = vec![ImageRef::Custom {
            sha256: format!("{image:0>64}"),
            width: 745,
            height: 1040,
        }];
        TableCard {
            deck_card: id.into(),
            section: TableSection::Token,
            origin: o,
        }
    };
    // Dos copias iguales y dos variantes con otra imagen.
    library_zone.cards.extend([
        token("a", "1"),
        token("b", "1"),
        token("c", "2"),
        token("d", "3"),
    ]);
    let p = mesa::setup::initialize("p".into(), config, 1, 0).unwrap();
    let names: Vec<&str> = p.players[0]
        .tokens
        .iter()
        .map(|f| f.deck_card.as_str())
        .collect();
    assert_eq!(names, vec!["a", "c", "d"]);
}

#[test]
fn extra_ghosts_are_solo_only_and_capped() {
    let extras = |players: usize, requested: Option<u8>| {
        let mut cfg = config(players);
        cfg.extra_ghosts = requested;
        let p = mesa::setup::initialize("p".into(), cfg, 1, 0).unwrap();
        (p.ghost.is_some(), p.extra_ghosts)
    };
    let (first, others) = extras(1, Some(3));
    assert!(first);
    assert_eq!(others.len(), 3);
    assert!(others.iter().all(|f| f.life > 0 && f.visible));
    assert_eq!(extras(1, None).1.len(), 0);
    assert_eq!(extras(1, Some(200)).1.len(), mesa::model::MAX_GHOSTS - 1);
    assert_eq!(
        extras(2, Some(3)),
        (false, Vec::new()),
        "con más jugadores no hay"
    );
}
