//! **A sample deck for the table**, without a network: cards designed with the
//! editor (frame, name, type and rules painted by the engine). It serves to
//! try the table and take screenshots on a machine without Scryfall:
//!
//! `TAPETE_DATOS=~/.local/share/com.estigio.proxybuilder TAPETE_CACHE=~/.cache/com.estigio.proxybuilder cargo test --lib sample_deck -- --ignored`
//!
//! `big_sample_deck` makes another one of 110 cards (two variants of the
//! commander, alternatives, basics) to try the game lists.

#[cfg(test)]
mod tests {
    use tapete_core::design::model::{ByLang, CardData, FaceData};
    use tapete_core::model::{
        BackSpec, CardEdits, CardMeta, CardSource, Deck, DeckCard, PrintSettings,
        DECK_SCHEMA_VERSION,
    };

    use crate::state::{AppState, Paths};

    fn card(
        i: usize,
        name: &str,
        cost: &str,
        kind: (&str, &str),
        rules: &str,
        pt: Option<(&str, &str)>,
    ) -> DeckCard {
        let mut c = DeckCard {
            id: format!("ejemplo-{i}"),
            source: CardSource::Custom {
                scryfall_id: None,
                external: None,
            },
            front: None,
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta {
                name: name.into(),
                type_line: Some(kind.1.into()),
                ..CardMeta::default()
            },
            design: None,
            mark: None,
            own_data: None,
        };
        let data = CardData {
            scryfall_id: String::new(),
            layout: "normal".into(),
            rarity: "common".into(),
            set: "pb".into(),
            collector_number: format!("{i}"),
            faces: vec![FaceData {
                name: name.into(),
                mana_cost: cost.into(),
                type_line: ByLang {
                    es: kind.0.into(),
                    en: kind.1.into(),
                    others: Default::default(),
                },
                rules: ByLang {
                    es: rules.into(),
                    en: rules.into(),
                    others: Default::default(),
                },
                power: pt.map(|p| p.0.into()),
                toughness: pt.map(|p| p.1.into()),
                ..FaceData::default()
            }],
            ..CardData::default()
        };
        c.design = Some(crate::design::draft::assemble_draft(&c, data, None, &[]).design);
        c
    }

    #[test]
    #[ignore]
    fn sample_deck() {
        let data = std::env::var("TAPETE_DATOS").expect("TAPETE_DATOS");
        let cache = std::env::var("TAPETE_CACHE").expect("TAPETE_CACHE");
        let s = AppState::open(Paths {
            data: data.into(),
            cache: cache.into(),
        })
        .unwrap();
        let mut cards = Vec::new();
        let mut i = 0;
        let add = |c: DeckCard, cards: &mut Vec<DeckCard>| {
            cards.push(c);
        };
        for k in 0..14 {
            i += 1;
            let (n, t) = if k % 2 == 0 {
                ("Bosque", "Forest")
            } else {
                ("Isla", "Island")
            };
            let es = format!("Tierra básica — {n}");
            let en = format!("Basic Land — {t}");
            add(card(i, n, "", (&es, &en), "", None), &mut cards);
        }
        let creatures = [
            ("Oso pardo", "{1}{G}", "2", "2"),
            ("Elfo de Llanowar", "{G}", "1", "1"),
            ("Tritón vigía", "{1}{U}", "1", "3"),
            ("Bestia del bosque", "{3}{G}{G}", "5", "5"),
            ("Draco de las nubes", "{3}{U}", "2", "3"),
            ("Lobo gris", "{1}{G}", "2", "1"),
            ("Mago aprendiz", "{U}", "1", "1"),
            ("Ent anciano", "{4}{G}{G}", "6", "7"),
        ];
        for (n, cost, f, r) in creatures {
            for _ in 0..2 {
                i += 1;
                add(
                    card(
                        i,
                        n,
                        cost,
                        ("Criatura — Bestia", "Creature — Beast"),
                        "",
                        Some((f, r)),
                    ),
                    &mut cards,
                );
            }
        }
        for (n, cost, rules) in [
            ("Contrahechizo", "{U}{U}", "Counter target spell."),
            (
                "Crecimiento gigante",
                "{G}",
                "Target creature gets +3/+3 until end of turn.",
            ),
            ("Pensar dos veces", "{1}{U}", "Draw a card."),
        ] {
            for _ in 0..2 {
                i += 1;
                add(
                    card(i, n, cost, ("Instantáneo", "Instant"), rules, None),
                    &mut cards,
                );
            }
        }
        i += 1;
        add(
            card(
                i,
                "Anillo solar",
                "{1}",
                ("Artefacto", "Artifact"),
                "{T}: Add {C}{C}.",
                None,
            ),
            &mut cards,
        );
        i += 1;
        add(
            card(
                i,
                "Espada del bosque",
                "{2}",
                ("Artefacto — Equipo", "Artifact — Equipment"),
                "Equipped creature gets +2/+2.\nEquip {2}",
                None,
            ),
            &mut cards,
        );
        i += 1;
        let mut pw = card(
            i,
            "Nissa, la que escucha",
            "{2}{G}{G}",
            (
                "Planeswalker legendario — Nissa",
                "Legendary Planeswalker — Nissa",
            ),
            "+1: Untap target land.",
            None,
        );
        if let Some(d) = pw.design.as_mut() {
            if let Some(f) = d.card.faces.first_mut() {
                f.loyalty = Some("4".into());
            }
        }
        add(pw, &mut cards);
        i += 1;
        add(
            card(
                i,
                "Kruphix, dios del horizonte",
                "{3}{G}{U}",
                ("Criatura legendaria — Dios", "Legendary Creature — God"),
                "You have no maximum hand size.",
                Some(("4", "7")),
            ),
            &mut cards,
        );
        // Planes (Planechase) and schemes (Archenemy): they go apart from the deck.
        for (n, kind, layout) in [
            ("Arboria", "Plane — Dominaria", "planar"),
            ("Mercadia", "Plane — Mercadia", "planar"),
            ("Ravnica", "Plane — Ravnica", "planar"),
            ("Inundación", "Scheme", "scheme"),
            ("Tormenta de espinas", "Scheme", "scheme"),
        ] {
            i += 1;
            let mut c = card(i, n, "", (kind, kind), "", None);
            if let Some(d) = c.design.as_mut() {
                d.card.layout = layout.into();
            }
            add(c, &mut cards);
        }
        // The sideboard (for best-of-several matches).
        for (n, cost, kind, rules) in [
            (
                "Hongo de reserva",
                "{G}",
                (("Criatura — Hongo", "Creature — Fungus"), Some(("1", "1"))),
                "",
            ),
            (
                "Cancelación",
                "{1}{U}",
                (("Instantáneo", "Instant"), None),
                "Counter target spell.",
            ),
        ] {
            for _ in 0..2 {
                i += 1;
                let mut c = card(i, n, cost, kind.0, rules, kind.1);
                c.mark = Some(tapete_core::model::CardMarker::Sideboard);
                add(c, &mut cards);
            }
        }
        let mut deck = crate::store::decks::create(&s.db, "Mesa de prueba", None).unwrap();
        deck.decklist_text = "Commander\n1 Kruphix, dios del horizonte\n".into();
        deck.cards = cards;
        deck.settings = PrintSettings::default();
        deck.schema_version = DECK_SCHEMA_VERSION;
        let _: &Deck = &deck;
        crate::store::decks::save(&s.db, &deck).unwrap();
        println!("deck {} with {} cards", deck.id, deck.cards.len());
    }

    #[test]
    #[ignore]
    fn big_sample_deck() {
        let data = std::env::var("TAPETE_DATOS").expect("TAPETE_DATOS");
        let cache = std::env::var("TAPETE_CACHE").expect("TAPETE_CACHE");
        let s = AppState::open(Paths {
            data: data.into(),
            cache: cache.into(),
        })
        .unwrap();
        let mut cards = Vec::new();
        let mut i = 0;
        // The commander, in two design variants (the second one, marked).
        for k in 0..2 {
            i += 1;
            let mut c = card(
                i,
                "Kruphix, dios del horizonte",
                "{3}{G}{U}",
                ("Criatura legendaria — Dios", "Legendary Creature — God"),
                if k == 0 {
                    "You have no maximum hand size."
                } else {
                    "You have no maximum hand size. (Variante)"
                },
                Some(("4", "7")),
            );
            if let Some(d) = c.design.as_mut() {
                d.card.color_identity = vec!["G".into(), "U".into()];
            }
            if k == 1 {
                c.mark = Some(tapete_core::model::CardMarker::Variant);
            }
            cards.push(c);
        }
        // 30 basics.
        for k in 0..30 {
            i += 1;
            let (n, t) = if k % 2 == 0 {
                ("Bosque", "Forest")
            } else {
                ("Isla", "Island")
            };
            let es = format!("Tierra básica — {n}");
            let en = format!("Basic Land — {t}");
            cards.push(card(i, n, "", (&es, &en), "", None));
        }
        // 78 distinct creatures (9 of them, extra): 110 in total.
        for k in 0..78 {
            i += 1;
            let mut c = card(
                i,
                &format!("Criatura {k:02}"),
                "{1}{G}",
                ("Criatura — Bestia", "Creature — Beast"),
                "",
                Some(("2", "2")),
            );
            if let Some(d) = c.design.as_mut() {
                d.card.color_identity = vec![if k % 3 == 0 { "U" } else { "G" }.into()];
            }
            cards.push(c);
        }
        let mut deck = crate::store::decks::create(&s.db, "Mesa grande", None).unwrap();
        deck.decklist_text = "Commander\n1 Kruphix, dios del horizonte\n".into();
        deck.cards = cards;
        deck.settings = PrintSettings::default();
        deck.schema_version = DECK_SCHEMA_VERSION;
        crate::store::decks::save(&s.db, &deck).unwrap();
        println!("deck {} with {} cards", deck.id, deck.cards.len());
    }
}
