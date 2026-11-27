//! **Pasar un deck a otro equipo con o sin proxies** (puro, sin red ni disco).
//!
//! «Sin proxies» (solo cartas originales) deja un deck que pesa una fracción:
//!
//! - las de Scryfall y las fichas, igual;
//! - las propias **vinculadas** (y las diseñadas con vínculo) pasan a su carta
//!   de Scryfall, sin imagen ni diseño: quien recibe las baja;
//! - las de **otra fuente** (las fichas de Cockatrice) conservan su referencia
//!   y van sin imagen: quien recibe las baja de allí;
//! - las propias **sin vínculo** pasan a un hueco con su nombre (`meta.name`),
//!   para que quien recibe sepa qué carta era;
//! - ni colecciones ni imágenes propias (tampoco el reverso propio del deck:
//!   queda el de la app, el que genera ella misma).
//!
//! 🛑 **Cada carta conserva su id**: las listas para jugar (que apuntan a ids
//! de carta, también el comandante), la portada y las marcas siguen valiendo.

use crate::model::{
    BackSpec, CardEdits, CardSource, Deck, DeckCard, ExternalRef, FaceImage, ImageOrigin,
};

/// De dónde se baja la imagen de una carta que llegó sin ella.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// Una impresión de Scryfall (`card_fetch`).
    Scryfall(String),
    /// Una ficha de Scryfall.
    Token(String),
    /// Una carta de otra fuente (`card_fetch_externa`).
    External(ExternalRef),
}

/// Una carta del deck a la que le falta la imagen y de dónde sacarla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingImage {
    /// El id de la carta en el deck (se conserva al completarla).
    pub card: String,
    pub origin: Origin,
}

/// Lo que el deck tiene de «proxy» (hecho por quien lo hizo, no de Scryfall).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProxySummary {
    /// Cartas propias con su imagen (subida o de otra fuente), vinculadas o no.
    pub custom_ones: u32,
    /// Cartas con un diseño del editor de cartas.
    pub designed: u32,
    /// Cartas con un reverso propio.
    pub backs_list: u32,
    /// El deck lleva un reverso propio por defecto.
    pub deck_back_flag: bool,
}

impl ProxySummary {
    pub fn has(&self) -> bool {
        self.custom_ones > 0 || self.designed > 0 || self.backs_list > 0 || self.deck_back_flag
    }
}

/// Lo que lleva el deck que no es de Scryfall.
pub fn proxy_summary(deck: &Deck) -> ProxySummary {
    let mut r = ProxySummary {
        deck_back_flag: deck.default_back.as_ref().is_some_and(is_custom),
        ..Default::default()
    };
    for c in &deck.cards {
        if matches!(c.source, CardSource::Custom { .. }) && c.front.is_some() {
            r.custom_ones += 1;
        }
        if c.design.is_some() {
            r.designed += 1;
        }
        if matches!(c.back, BackSpec::Custom { .. }) {
            r.backs_list += 1;
        }
    }
    r
}

/// La imagen no la puso la app ni la bajó de Scryfall.
fn is_custom(i: &FaceImage) -> bool {
    !matches!(
        i.origin,
        ImageOrigin::Generated | ImageOrigin::ScryfallPng | ImageOrigin::ScryfallLarge
    )
}

/// El mismo deck sin proxies (ver el módulo). Es idempotente.
pub fn without_proxies(deck: &Deck) -> Deck {
    let mut d = deck.clone();
    d.cards = deck.cards.iter().map(card_without_proxy).collect();
    if d.default_back.as_ref().is_some_and(is_custom) {
        d.default_back = None;
    }
    d
}

fn link(c: &DeckCard) -> Option<&str> {
    match &c.source {
        CardSource::Custom {
            scryfall_id: Some(id),
            ..
        } if !id.trim().is_empty() => Some(id),
        _ => None,
    }
}

/// La carta sin su imagen, su diseño ni sus retoques, con esta fuente.
fn slot_of(c: &DeckCard, source: CardSource) -> DeckCard {
    let mut meta = c.meta.clone();
    meta.image_lang = None;
    meta.image_status = None;
    meta.highres = false;
    if matches!(source, CardSource::Blank) {
        meta.is_dfc = false;
    }
    DeckCard {
        id: c.id.clone(),
        source,
        front: None,
        back: BackSpec::DeckDefault,
        edits: CardEdits::default(),
        locked: c.locked,
        meta,
        design: None,
        mark: c.mark,
    }
}

fn card_without_proxy(c: &DeckCard) -> DeckCard {
    match &c.source {
        CardSource::Custom {
            external: externa, ..
        } => {
            if let Some(id) = link(c) {
                slot_of(
                    c,
                    CardSource::Scryfall {
                        scryfall_id: id.to_string(),
                    },
                )
            } else if let Some(e) = externa {
                slot_of(
                    c,
                    CardSource::Custom {
                        scryfall_id: None,
                        external: Some(e.clone()),
                    },
                )
            } else {
                slot_of(c, CardSource::Blank)
            }
        }
        // Una de Scryfall con diseño (no pasa, pero por si acaso): sin él.
        CardSource::Scryfall { .. } | CardSource::Token { .. } if c.design.is_some() => {
            slot_of(c, c.source.clone())
        }
        CardSource::Scryfall { .. } | CardSource::Token { .. } => {
            let mut c = c.clone();
            // Un reverso elegido a mano es una imagen propia.
            if matches!(c.back, BackSpec::Custom { .. }) {
                c.back = BackSpec::DeckDefault;
            }
            c
        }
        CardSource::Blank => {
            let mut c = c.clone();
            c.front = None;
            c.design = None;
            c.back = BackSpec::DeckDefault;
            c
        }
    }
}

/// Las cartas que se pueden completar bajando su imagen: sin frente y con una
/// fuente de la que bajarla.
pub fn pending(deck: &Deck) -> Vec<PendingImage> {
    deck.cards
        .iter()
        .filter(|c| c.front.is_none())
        .filter_map(|c| {
            let origen = match &c.source {
                CardSource::Scryfall { scryfall_id } => Origin::Scryfall(scryfall_id.clone()),
                CardSource::Token { scryfall_id } => Origin::Token(scryfall_id.clone()),
                CardSource::Custom {
                    external: Some(e), ..
                } => Origin::External(e.clone()),
                CardSource::Custom {
                    scryfall_id: Some(id),
                    ..
                } if !id.trim().is_empty() => Origin::Scryfall(id.clone()),
                _ => return None,
            };
            Some(PendingImage {
                card: c.id.clone(),
                origin: origen,
            })
        })
        .collect()
}

/// Pone en `carta` lo que trae la bajada (fuente, imágenes, datos de la
/// carta) y conserva lo suyo: el id, la marca, si está fijada y su sitio en
/// el deck.
pub fn complete(carta: &mut DeckCard, traida: DeckCard) {
    carta.source = traida.source;
    carta.front = traida.front;
    carta.back = traida.back;
    carta.meta = traida.meta;
    carta.edits = CardEdits::default();
    carta.design = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diseno::modelo::tests::diseno_de_prueba;
    use crate::diseno::modelo::{CardData, CardDesign};
    use crate::model::{CardMarker, CardMeta, PrintSettings, DECK_SCHEMA_VERSION};

    fn img(n: u8, origen: ImageOrigin) -> FaceImage {
        FaceImage {
            blob: format!("{n:064x}"),
            width: 745,
            height: 1040,
            origin: origen,
        }
    }

    fn card(id: &str, nombre: &str, source: CardSource, front: Option<FaceImage>) -> DeckCard {
        DeckCard {
            id: id.into(),
            source,
            front,
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta {
                name: nombre.into(),
                ..CardMeta::default()
            },
            design: None,
            mark: None,
        }
    }

    fn deck_with_everything() -> Deck {
        let mut cartas = vec![
            // 0: Scryfall tal cual.
            card(
                "c0",
                "Sol Ring",
                CardSource::Scryfall {
                    scryfall_id: "sol".into(),
                },
                Some(img(1, ImageOrigin::ScryfallPng)),
            ),
            // 1: ficha.
            card(
                "c1",
                "Treasure",
                CardSource::Token {
                    scryfall_id: "tes".into(),
                },
                Some(img(2, ImageOrigin::ScryfallLarge)),
            ),
            // 2: propia vinculada.
            card(
                "c2",
                "Lightning Bolt",
                CardSource::Custom {
                    scryfall_id: Some("bolt".into()),
                    external: None,
                },
                Some(img(3, ImageOrigin::Upload)),
            ),
            // 3: propia de otra fuente.
            card(
                "c3",
                "Kelp",
                CardSource::Custom {
                    scryfall_id: None,
                    external: Some(ExternalRef {
                        source: crate::model::CardSourceKind::Cockatrice,
                        id: "kelp".into(),
                    }),
                },
                Some(img(4, ImageOrigin::Upload)),
            ),
            // 4: propia sin vínculo.
            card(
                "c4",
                "Mi carta rara",
                CardSource::Custom {
                    scryfall_id: None,
                    external: None,
                },
                Some(img(5, ImageOrigin::Upload)),
            ),
            // 5: hueco.
            card("c5", "", CardSource::Blank, None),
            // 6: diseñada con vínculo, con arte propio.
            card(
                "c6",
                "Diseñada",
                CardSource::Custom {
                    scryfall_id: Some("dis".into()),
                    external: None,
                },
                Some(img(6, ImageOrigin::Designed)),
            ),
            // 7: diseñada desde cero (vínculo vacío).
            card(
                "c7",
                "Desde cero",
                CardSource::Custom {
                    scryfall_id: Some(String::new()),
                    external: None,
                },
                Some(img(7, ImageOrigin::Designed)),
            ),
        ];
        let diseno = |scryfall: &str| CardDesign {
            card: CardData {
                scryfall_id: scryfall.into(),
                ..CardData::default()
            },
            ..diseno_de_prueba()
        };
        cartas[6].design = Some(diseno("dis"));
        cartas[7].design = Some(diseno(""));
        cartas[2].back = BackSpec::Custom {
            image: img(8, ImageOrigin::Upload),
        };
        cartas[0].back = BackSpec::Dfc {
            image: img(9, ImageOrigin::ScryfallPng),
        };
        cartas[1].mark = Some(CardMarker::Copies);
        cartas[2].mark = Some(CardMarker::Sideboard);
        cartas[2].locked = true;
        Deck {
            id: "d".into(),
            name: "Todo".into(),
            decklist_text: String::new(),
            cards: cartas,
            settings: PrintSettings::default(),
            default_back: Some(img(10, ImageOrigin::Upload)),
            schema_version: DECK_SCHEMA_VERSION,
        }
    }

    #[test]
    fn each_card_kind_maps_correctly() {
        let d = without_proxies(&deck_with_everything());
        let c = &d.cards;
        // Scryfall y ficha, igual (y la cara trasera de Scryfall se queda).
        assert_eq!(c[0], deck_with_everything().cards[0]);
        assert_eq!(c[1], deck_with_everything().cards[1]);
        // Propia vinculada: su carta de Scryfall, sin imagen, sin reverso propio.
        assert_eq!(
            c[2].source,
            CardSource::Scryfall {
                scryfall_id: "bolt".into()
            }
        );
        assert!(c[2].front.is_none());
        assert_eq!(c[2].back, BackSpec::DeckDefault);
        assert_eq!(c[2].meta.name, "Lightning Bolt");
        // De otra fuente: su referencia y sin imagen.
        assert!(matches!(
            &c[3].source,
            CardSource::Custom {
                scryfall_id: None,
                external: Some(e)
            } if e.id == "kelp"
        ));
        assert!(c[3].front.is_none());
        // Sin vínculo: un hueco con su nombre.
        assert_eq!(c[4].source, CardSource::Blank);
        assert_eq!(c[4].meta.name, "Mi carta rara");
        assert!(c[4].front.is_none());
        // El hueco sigue igual.
        assert_eq!(c[5].source, CardSource::Blank);
        // Diseñada con vínculo: Scryfall sin diseño; desde cero: hueco.
        assert_eq!(
            c[6].source,
            CardSource::Scryfall {
                scryfall_id: "dis".into()
            }
        );
        assert!(c[6].design.is_none() && c[6].front.is_none());
        assert_eq!(c[7].source, CardSource::Blank);
        assert!(c[7].design.is_none());
        // El reverso propio del deck se va.
        assert!(d.default_back.is_none());
        assert!(!proxy_summary(&d).has());
    }

    #[test]
    fn ids_marks_and_pins_do_not_change() {
        let antes = deck_with_everything();
        let despues = without_proxies(&antes);
        let ids = |d: &Deck| d.cards.iter().map(|c| c.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&antes), ids(&despues));
        for (a, b) in antes.cards.iter().zip(&despues.cards) {
            assert_eq!(a.mark, b.mark, "{}", a.id);
            assert_eq!(a.locked, b.locked, "{}", a.id);
        }
        assert_eq!(antes.id, despues.id);
        assert_eq!(antes.name, despues.name);
        assert_eq!(antes.settings, despues.settings);
    }

    #[test]
    fn idempotent_and_generated_back_stays() {
        let mut d = deck_with_everything();
        d.default_back = Some(img(11, ImageOrigin::Generated));
        let una = without_proxies(&d);
        assert_eq!(una.default_back, d.default_back);
        assert_eq!(without_proxies(&una), una);
    }

    #[test]
    fn summary_counts_proxies() {
        let r = proxy_summary(&deck_with_everything());
        assert_eq!(r.custom_ones, 5);
        assert_eq!(r.designed, 2);
        assert_eq!(r.backs_list, 1);
        assert!(r.deck_back_flag && r.has());
        let limpio = Deck {
            cards: vec![deck_with_everything().cards.remove(0)],
            default_back: None,
            ..deck_with_everything()
        };
        assert!(!proxy_summary(&limpio).has());
    }

    #[test]
    fn pending_ones_are_downloadable() {
        let p = pending(&without_proxies(&deck_with_everything()));
        let por_id = |id: &str| p.iter().find(|x| x.card == id).map(|x| x.origin.clone());
        // Scryfall y ficha traían imagen: no faltan.
        assert_eq!(por_id("c0"), None);
        assert_eq!(por_id("c1"), None);
        assert_eq!(por_id("c2"), Some(Origin::Scryfall("bolt".into())));
        assert!(matches!(por_id("c3"), Some(Origin::External(_))));
        // Un hueco no se puede completar.
        assert_eq!(por_id("c4"), None);
        assert_eq!(por_id("c5"), None);
        assert_eq!(por_id("c6"), Some(Origin::Scryfall("dis".into())));
        assert_eq!(p.len(), 3);
    }

    #[test]
    fn complete_keeps_id_mark_and_pin() {
        let d = without_proxies(&deck_with_everything());
        let mut c = d.cards[2].clone();
        let traida = card(
            "otro-id",
            "Lightning Bolt",
            CardSource::Scryfall {
                scryfall_id: "bolt".into(),
            },
            Some(img(20, ImageOrigin::ScryfallPng)),
        );
        complete(&mut c, traida);
        assert_eq!(c.id, "c2");
        assert_eq!(c.mark, Some(CardMarker::Sideboard));
        assert!(c.locked);
        assert_eq!(c.front, Some(img(20, ImageOrigin::ScryfallPng)));
    }
}
