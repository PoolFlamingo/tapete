//! **Painting designs in the app**: the effective design (with its collection), its fingerprint and
//! the render with the app resources (symbols, fonts, packs and images from the store).

use std::collections::HashMap;

use tapete_core::design::effective::{effective, fingerprint, EffectiveDesign};
use tapete_core::design::model::{CardDesign, Collection, DesignLang};
use tapete_core::design::render::{
    render, render_overlay, OverlayLayer, Render, RenderTarget, Resources,
};
use tapete_core::imaging::pipeline::DesignRef;
use tapete_core::layout::{Slot, SlotFace};
use tapete_core::model::{BackSpec, CardSize, Deck, DeckCard};

use super::resources::StoreImages;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::collections;

/// The collections, by id (read once per job).
pub fn collections_by_id(state: &AppState) -> AppResult<HashMap<String, Collection>> {
    Ok(collections::list(&state.db)?
        .into_iter()
        .map(|c| (c.id.clone(), c))
        .collect())
}

pub fn effective_of(d: &CardDesign, cols: &HashMap<String, Collection>) -> EffectiveDesign {
    let c = d.collection.as_ref().and_then(|id| cols.get(id));
    effective(d, c)
}

/// The fingerprint of a render (effective design + resources + face + language).
pub fn fingerprint_of(
    state: &AppState,
    e: &EffectiveDesign,
    face: u32,
    lang: DesignLang,
) -> AppResult<String> {
    // The pack is that of the face, which may carry its own frame.
    let inst = state
        .design
        .snapshot(&e.for_face(face as usize).frame.pack)?;
    Ok(fingerprint(
        e,
        lang,
        face as usize,
        &inst.fingerprint_for(lang),
    ))
}

/// Paints a face of a design.
pub fn paint(
    state: &AppState,
    e: &EffectiveDesign,
    face: u32,
    lang: DesignLang,
    card: CardSize,
    width: u32,
    output: RenderTarget,
) -> AppResult<Render> {
    let inst = state
        .design
        .snapshot(&e.for_face(face as usize).frame.pack)?;
    let images = StoreImages {
        db: &state.db,
        blobs: &state.blobs,
        cache: &state.images,
    };
    let assets = Resources {
        pack: &inst.pack,
        symbols: &inst.symbols,
        images: &images,
    };
    state
        .design
        .with_engine(|m| render(m, e, face as usize, lang, &assets, card, width, output))?
        .map_err(|e| AppError::new(ErrorCode::Image).with("detail", e))
}

/// The card without the art and where it goes (see [`render_overlay`]); `None` for composite and
/// oversized ones.
pub fn paint_layer(
    state: &AppState,
    e: &EffectiveDesign,
    face: u32,
    lang: DesignLang,
    width: u32,
) -> AppResult<Option<OverlayLayer>> {
    let inst = state
        .design
        .snapshot(&e.for_face(face as usize).frame.pack)?;
    let images = StoreImages {
        db: &state.db,
        blobs: &state.blobs,
        cache: &state.images,
    };
    let assets = Resources {
        pack: &inst.pack,
        symbols: &inst.symbols,
        images: &images,
    };
    state
        .design
        .with_engine(|m| render_overlay(m, e, face as usize, lang, &assets, CardSize::MTG, width))?
        .map_err(|e| AppError::new(ErrorCode::Image).with("detail", e))
}

/// Which face of the design goes in a slot of the plan, if any: the front of the card, or the other
/// face for designed DFCs (as a back or as a separate card).
pub fn face_for_slot(card: &DeckCard, slot: &Slot) -> Option<u32> {
    let d = card.design.as_ref()?;
    match slot.face {
        SlotFace::Front => Some(0),
        SlotFace::DfcFace | SlotFace::Back => match &card.back {
            BackSpec::Dfc { .. } if d.faces.len() >= 2 => Some(1),
            _ => None,
        },
    }
}

/// The designs of a deck ready to export: by card id, its effective design; and by fingerprint,
/// what has to be painted.
pub struct DeckDesigns {
    pub effective: HashMap<String, EffectiveDesign>,
    pub lang: DesignLang,
}

impl DeckDesigns {
    pub fn load(state: &AppState, deck: &Deck) -> AppResult<DeckDesigns> {
        let cols = if deck.cards.iter().any(|c| c.design.is_some()) {
            collections_by_id(state)?
        } else {
            HashMap::new()
        };
        Ok(DeckDesigns {
            effective: deck
                .cards
                .iter()
                .filter_map(|c| {
                    c.design
                        .as_ref()
                        .map(|d| (c.id.clone(), effective_of(d, &cols)))
                })
                .collect(),
            lang: deck.settings.design_lang,
        })
    }

    /// The design reference of a slot, if it belongs to a designed card.
    pub fn reference(
        &self,
        state: &AppState,
        card: &DeckCard,
        slot: &Slot,
    ) -> AppResult<Option<DesignRef>> {
        let Some(face) = face_for_slot(card, slot) else {
            return Ok(None);
        };
        let Some(e) = self.effective.get(&card.id) else {
            return Ok(None);
        };
        Ok(Some(DesignRef {
            fingerprint: fingerprint_of(state, e, face, self.lang)?,
            face,
            lang: self.lang,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Paths;
    use crate::store::blobs::tests::png;
    use crate::store::collections::tests::new_collection;
    use tapete_core::design::model::{ByLang, CardData, FaceData};
    use tapete_core::layout::RectMm;
    use tapete_core::model::{
        CardEdits, CardMeta, CardSource, FaceImage, ImageOrigin, PrintSettings, DECK_SCHEMA_VERSION,
    };

    fn test_state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        (dir, s)
    }

    fn image(s: &AppState, seed: u8) -> FaceImage {
        s.blobs
            .put_bytes(&s.db, &png(63, 88, seed), ImageOrigin::Upload)
            .unwrap()
    }

    fn face(name: &str) -> FaceData {
        FaceData {
            name: name.into(),
            mana_cost: "{1}".into(),
            type_line: ByLang {
                es: "Artefacto".into(),
                en: "Artifact".into(),
                others: Default::default(),
            },
            ..FaceData::default()
        }
    }

    /// A deck card; with `dfc`, double-faced and with its own back.
    fn card(s: &AppState, id: &str, dfc: bool, designed: bool) -> DeckCard {
        let mut c = DeckCard {
            id: id.into(),
            source: CardSource::Scryfall {
                scryfall_id: "x".into(),
            },
            front: Some(image(s, 1)),
            back: if dfc {
                BackSpec::Dfc { image: image(s, 2) }
            } else {
                BackSpec::DeckDefault
            },
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta::default(),
            design: None,
            mark: None,
            own_data: None,
        };
        if designed {
            let data = CardData {
                scryfall_id: "x".into(),
                layout: if dfc { "transform" } else { "normal" }.into(),
                rarity: "common".into(),
                set: "tst".into(),
                collector_number: "1".into(),
                faces: if dfc {
                    vec![face("Delante"), face("Detrás")]
                } else {
                    vec![face("Sola")]
                },
                ..CardData::default()
            };
            c.design = Some(crate::design::draft::assemble_draft(&c, data, None, &[]).design);
        }
        c
    }

    fn slot(face: SlotFace) -> Slot {
        let r = RectMm {
            x: 0.0,
            y: 0.0,
            w: 63.0,
            h: 88.0,
        };
        Slot {
            index: 0,
            row: 0,
            col: 0,
            card_id: "c".into(),
            face,
            image: None,
            apply_edits: true,
            trim: r,
            bleed: r,
            bleed_full_mm: 0.0,
            seal: DesignLang::Es,
        }
    }

    fn deck(cards: Vec<DeckCard>, lang: DesignLang) -> Deck {
        Deck {
            id: "d".into(),
            name: "Prueba".into(),
            decklist_text: String::new(),
            cards,
            settings: PrintSettings {
                design_lang: lang,
                ..PrintSettings::default()
            },
            default_back: None,
            schema_version: DECK_SCHEMA_VERSION,
        }
    }

    // ── Which face goes in each slot ──

    #[test]
    fn card_without_design_has_no_design_face() {
        let (_dir, s) = test_state();
        let c = card(&s, "c", true, false);
        for f in [SlotFace::Front, SlotFace::DfcFace, SlotFace::Back] {
            assert_eq!(face_for_slot(&c, &slot(f)), None);
        }
    }

    #[test]
    fn front_is_face_zero_and_back_is_the_other_for_dfc() {
        let (_dir, s) = test_state();
        let c = card(&s, "c", true, true);
        assert_eq!(face_for_slot(&c, &slot(SlotFace::Front)), Some(0));
        assert_eq!(face_for_slot(&c, &slot(SlotFace::Back)), Some(1));
        assert_eq!(face_for_slot(&c, &slot(SlotFace::DfcFace)), Some(1));
    }

    #[test]
    fn deck_back_is_not_part_of_the_design() {
        let (_dir, s) = test_state();
        let c = card(&s, "c", false, true);
        assert_eq!(face_for_slot(&c, &slot(SlotFace::Front)), Some(0));
        assert_eq!(face_for_slot(&c, &slot(SlotFace::Back)), None);
    }

    #[test]
    fn dfc_back_of_one_face_design_is_not_painted() {
        let (_dir, s) = test_state();
        let mut c = card(&s, "c", false, true);
        c.back = BackSpec::Dfc {
            image: image(&s, 3),
        };
        assert_eq!(face_for_slot(&c, &slot(SlotFace::Back)), None);
    }

    // ── Effective design and fingerprint ──

    #[test]
    fn effective_design_finds_its_collection_by_id() {
        let (_dir, s) = test_state();
        let col = crate::store::collections::save(&s.db, &new_collection("Tensura")).unwrap();
        let cols = collections_by_id(&s).unwrap();
        assert_eq!(cols.len(), 1);
        let mut d = card(&s, "c", false, true).design.unwrap();
        d.collection = Some(col.id.clone());
        let e = effective_of(&d, &cols);
        assert!(!e.collection_lost);
        assert_eq!(e.footer.set_code, "RTS");
        // A deleted collection: factory values and a notice.
        d.collection = Some("borrada".into());
        let e = effective_of(&d, &cols);
        assert!(e.collection_lost);
        assert_eq!(e.footer.set_code, "TST");
    }

    #[test]
    fn fingerprint_changes_with_face_and_language() {
        let (_dir, s) = test_state();
        let d = card(&s, "c", true, true).design.unwrap();
        let e = effective_of(&d, &HashMap::new());
        let h = |face, lang| fingerprint_of(&s, &e, face, lang).unwrap();
        assert_eq!(h(0, DesignLang::Es), h(0, DesignLang::Es));
        assert_ne!(h(0, DesignLang::Es), h(1, DesignLang::Es));
        assert_ne!(h(0, DesignLang::Es), h(0, DesignLang::En));
    }

    #[test]
    fn deck_designs_are_only_of_designed_cards() {
        let (_dir, s) = test_state();
        let d = deck(
            vec![
                card(&s, "a", false, true),
                card(&s, "b", false, false),
                card(&s, "c", true, true),
            ],
            DesignLang::En,
        );
        let dd = DeckDesigns::load(&s, &d).unwrap();
        let mut ids: Vec<_> = dd.effective.keys().cloned().collect();
        ids.sort();
        assert_eq!(ids, ["a", "c"]);
        assert_eq!(dd.lang, DesignLang::En);
        // Without designed cards, nothing.
        let empty = DeckDesigns::load(&s, &deck(vec![card(&s, "b", false, false)], DesignLang::Es))
            .unwrap();
        assert!(empty.effective.is_empty());
    }

    #[test]
    fn slot_reference_has_face_language_and_fingerprint() {
        let (_dir, s) = test_state();
        let dfc = card(&s, "c", true, true);
        let without = card(&s, "b", false, false);
        let d = deck(vec![dfc.clone(), without.clone()], DesignLang::En);
        let dd = DeckDesigns::load(&s, &d).unwrap();
        let r = dd
            .reference(&s, &dfc, &slot(SlotFace::Back))
            .unwrap()
            .unwrap();
        assert_eq!(r.face, 1);
        assert_eq!(r.lang, DesignLang::En);
        assert_eq!(
            r.fingerprint,
            fingerprint_of(&s, &dd.effective["c"], 1, DesignLang::En).unwrap()
        );
        assert!(dd
            .reference(&s, &without, &slot(SlotFace::Front))
            .unwrap()
            .is_none());
        // A designed card that was not in the deck when preparing: no reference.
        let mut foreign = dfc.clone();
        foreign.id = "otra".into();
        assert!(dd
            .reference(&s, &foreign, &slot(SlotFace::Front))
            .unwrap()
            .is_none());
    }

    #[test]
    fn painting_a_face_gives_requested_width() {
        let (_dir, s) = test_state();
        let d = card(&s, "c", true, true).design.unwrap();
        let e = effective_of(&d, &HashMap::new());
        for face in [0, 1] {
            let r = paint(
                &s,
                &e,
                face,
                DesignLang::Es,
                CardSize::MTG,
                80,
                RenderTarget::Screen,
            )
            .unwrap();
            assert_eq!(r.image.dimensions(), (80, 112));
            assert_eq!(r.image.get_pixel(0, 0).0[3], 0, "rounded corner");
        }
        let r = paint(
            &s,
            &e,
            0,
            DesignLang::Es,
            CardSize::MTG,
            80,
            RenderTarget::Print,
        )
        .unwrap();
        assert_eq!(r.image.get_pixel(0, 0).0[3], 255);
    }
}
