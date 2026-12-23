//! **Transferring a deck to another device with or without proxies** (pure, no network or disk).
//!
//! "Without proxies" (original cards only) leaves a deck that weighs a fraction:
//!
//! - Scryfall ones and tokens, the same;
//! - **linked** custom ones (and designed ones with a link) become their Scryfall card,
//!   without image or design: the receiver downloads them;
//! - those from **another source** (Cockatrice tokens) keep their reference and go
//!   without an image: the receiver downloads them from there;
//! - custom ones **without a link** become a blank slot with their name (`meta.name`),
//!   so that the receiver knows which card it was;
//! - no collections and no custom images (nor the deck's custom back: the app's remains,
//!   the one it generates itself).
//!
//! 🛑 **Each card keeps its id**: the game lists (which point to card ids, the commander
//! too), the cover and the marks remain valid.

use crate::model::{
    BackSpec, CardEdits, CardSource, Deck, DeckCard, ExternalRef, FaceImage, ImageOrigin,
};

/// Where to download the image of a card that arrived without it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// A Scryfall printing (`card_fetch`).
    Scryfall(String),
    /// A Scryfall token.
    Token(String),
    /// A card from another source (`card_fetch_external`).
    External(ExternalRef),
}

/// A deck card that is missing its image and where to get it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingImage {
    /// The card's id in the deck (kept when completing it).
    pub card: String,
    pub origin: Origin,
}

/// What the deck has of "proxy" (made by whoever made it, not from Scryfall).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProxySummary {
    /// Custom cards with their image (uploaded or from another source), linked or not.
    pub custom_ones: u32,
    /// Cards with a card editor design.
    pub designed: u32,
    /// Cards with a custom back.
    pub backs_list: u32,
    /// The deck has a custom default back.
    pub deck_back_flag: bool,
}

impl ProxySummary {
    pub fn has(&self) -> bool {
        self.custom_ones > 0 || self.designed > 0 || self.backs_list > 0 || self.deck_back_flag
    }
}

/// What the deck carries that is not from Scryfall.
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

/// The image was neither set by the app nor downloaded from Scryfall.
fn is_custom(i: &FaceImage) -> bool {
    !matches!(
        i.origin,
        ImageOrigin::Generated | ImageOrigin::ScryfallPng | ImageOrigin::ScryfallLarge
    )
}

/// The same deck without proxies (see the module). It is idempotent.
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

/// The card without its image, its design or its adjustments, with this source.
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
        own_data: None,
    }
}

fn card_without_proxy(c: &DeckCard) -> DeckCard {
    match &c.source {
        CardSource::Custom { external, .. } => {
            if let Some(id) = link(c) {
                slot_of(
                    c,
                    CardSource::Scryfall {
                        scryfall_id: id.to_string(),
                    },
                )
            } else if let Some(e) = external {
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
        // A Scryfall one with a design (does not happen, but just in case): without it.
        CardSource::Scryfall { .. } | CardSource::Token { .. } if c.design.is_some() => {
            slot_of(c, c.source.clone())
        }
        CardSource::Scryfall { .. } | CardSource::Token { .. } => {
            let mut c = c.clone();
            // A back chosen by hand is a custom image.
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

/// The cards that can be completed by downloading their image: without a front and with a
/// source to download it from.
pub fn pending(deck: &Deck) -> Vec<PendingImage> {
    deck.cards
        .iter()
        .filter(|c| c.front.is_none())
        .filter_map(|c| {
            let origin = match &c.source {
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
                origin,
            })
        })
        .collect()
}

/// Puts into `card` what the download brings (source, images, card data) and keeps its
/// own: the id, the mark, whether it is pinned and its place in the deck.
pub fn complete(card: &mut DeckCard, brought: DeckCard) {
    card.source = brought.source;
    card.front = brought.front;
    card.back = brought.back;
    card.meta = brought.meta;
    card.edits = CardEdits::default();
    card.design = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::model::tests::test_design;
    use crate::design::model::{CardData, CardDesign};
    use crate::model::{CardMarker, CardMeta, PrintSettings, DECK_SCHEMA_VERSION};

    fn img(n: u8, origin: ImageOrigin) -> FaceImage {
        FaceImage {
            blob: format!("{n:064x}"),
            width: 745,
            height: 1040,
            origin,
        }
    }

    fn card(id: &str, name: &str, source: CardSource, front: Option<FaceImage>) -> DeckCard {
        DeckCard {
            id: id.into(),
            source,
            front,
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta {
                name: name.into(),
                ..CardMeta::default()
            },
            design: None,
            mark: None,
            own_data: None,
        }
    }

    fn deck_with_everything() -> Deck {
        let mut cards = vec![
            // 0: Scryfall as is.
            card(
                "c0",
                "Sol Ring",
                CardSource::Scryfall {
                    scryfall_id: "sol".into(),
                },
                Some(img(1, ImageOrigin::ScryfallPng)),
            ),
            // 1: token.
            card(
                "c1",
                "Treasure",
                CardSource::Token {
                    scryfall_id: "tes".into(),
                },
                Some(img(2, ImageOrigin::ScryfallLarge)),
            ),
            // 2: linked custom one.
            card(
                "c2",
                "Lightning Bolt",
                CardSource::Custom {
                    scryfall_id: Some("bolt".into()),
                    external: None,
                },
                Some(img(3, ImageOrigin::Upload)),
            ),
            // 3: custom one from another source.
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
            // 4: custom one without a link.
            card(
                "c4",
                "Mi carta rara",
                CardSource::Custom {
                    scryfall_id: None,
                    external: None,
                },
                Some(img(5, ImageOrigin::Upload)),
            ),
            // 5: blank slot.
            card("c5", "", CardSource::Blank, None),
            // 6: designed with a link, with custom art.
            card(
                "c6",
                "Diseñada",
                CardSource::Custom {
                    scryfall_id: Some("dis".into()),
                    external: None,
                },
                Some(img(6, ImageOrigin::Designed)),
            ),
            // 7: designed from scratch (empty link).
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
        let design = |scryfall: &str| CardDesign {
            card: CardData {
                scryfall_id: scryfall.into(),
                ..CardData::default()
            },
            ..test_design()
        };
        cards[6].design = Some(design("dis"));
        cards[7].design = Some(design(""));
        cards[2].back = BackSpec::Custom {
            image: img(8, ImageOrigin::Upload),
        };
        cards[0].back = BackSpec::Dfc {
            image: img(9, ImageOrigin::ScryfallPng),
        };
        cards[1].mark = Some(CardMarker::Copies);
        cards[2].mark = Some(CardMarker::Sideboard);
        cards[2].locked = true;
        Deck {
            id: "d".into(),
            name: "Todo".into(),
            decklist_text: String::new(),
            cards,
            settings: PrintSettings::default(),
            default_back: Some(img(10, ImageOrigin::Upload)),
            schema_version: DECK_SCHEMA_VERSION,
        }
    }

    #[test]
    fn each_card_kind_maps_correctly() {
        let d = without_proxies(&deck_with_everything());
        let c = &d.cards;
        // Scryfall and token, the same (and Scryfall's back face stays).
        assert_eq!(c[0], deck_with_everything().cards[0]);
        assert_eq!(c[1], deck_with_everything().cards[1]);
        // Linked custom one: its Scryfall card, without image, without custom back.
        assert_eq!(
            c[2].source,
            CardSource::Scryfall {
                scryfall_id: "bolt".into()
            }
        );
        assert!(c[2].front.is_none());
        assert_eq!(c[2].back, BackSpec::DeckDefault);
        assert_eq!(c[2].meta.name, "Lightning Bolt");
        // From another source: its reference and without image.
        assert!(matches!(
            &c[3].source,
            CardSource::Custom {
                scryfall_id: None,
                external: Some(e)
            } if e.id == "kelp"
        ));
        assert!(c[3].front.is_none());
        // Without a link: a blank slot with its name.
        assert_eq!(c[4].source, CardSource::Blank);
        assert_eq!(c[4].meta.name, "Mi carta rara");
        assert!(c[4].front.is_none());
        // The blank slot stays the same.
        assert_eq!(c[5].source, CardSource::Blank);
        // Designed with a link: Scryfall without design; from scratch: blank slot.
        assert_eq!(
            c[6].source,
            CardSource::Scryfall {
                scryfall_id: "dis".into()
            }
        );
        assert!(c[6].design.is_none() && c[6].front.is_none());
        assert_eq!(c[7].source, CardSource::Blank);
        assert!(c[7].design.is_none());
        // The deck's custom back goes.
        assert!(d.default_back.is_none());
        assert!(!proxy_summary(&d).has());
    }

    #[test]
    fn ids_marks_and_pins_do_not_change() {
        let before = deck_with_everything();
        let after = without_proxies(&before);
        let ids = |d: &Deck| d.cards.iter().map(|c| c.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&before), ids(&after));
        for (a, b) in before.cards.iter().zip(&after.cards) {
            assert_eq!(a.mark, b.mark, "{}", a.id);
            assert_eq!(a.locked, b.locked, "{}", a.id);
        }
        assert_eq!(before.id, after.id);
        assert_eq!(before.name, after.name);
        assert_eq!(before.settings, after.settings);
    }

    #[test]
    fn idempotent_and_generated_back_stays() {
        let mut d = deck_with_everything();
        d.default_back = Some(img(11, ImageOrigin::Generated));
        let one = without_proxies(&d);
        assert_eq!(one.default_back, d.default_back);
        assert_eq!(without_proxies(&one), one);
    }

    #[test]
    fn summary_counts_proxies() {
        let r = proxy_summary(&deck_with_everything());
        assert_eq!(r.custom_ones, 5);
        assert_eq!(r.designed, 2);
        assert_eq!(r.backs_list, 1);
        assert!(r.deck_back_flag && r.has());
        let clean = Deck {
            cards: vec![deck_with_everything().cards.remove(0)],
            default_back: None,
            ..deck_with_everything()
        };
        assert!(!proxy_summary(&clean).has());
    }

    #[test]
    fn pending_ones_are_downloadable() {
        let p = pending(&without_proxies(&deck_with_everything()));
        let by_id = |id: &str| p.iter().find(|x| x.card == id).map(|x| x.origin.clone());
        // Scryfall and token came with an image: they are not missing.
        assert_eq!(by_id("c0"), None);
        assert_eq!(by_id("c1"), None);
        assert_eq!(by_id("c2"), Some(Origin::Scryfall("bolt".into())));
        assert!(matches!(by_id("c3"), Some(Origin::External(_))));
        // A blank slot cannot be completed.
        assert_eq!(by_id("c4"), None);
        assert_eq!(by_id("c5"), None);
        assert_eq!(by_id("c6"), Some(Origin::Scryfall("dis".into())));
        assert_eq!(p.len(), 3);
    }

    #[test]
    fn complete_keeps_id_mark_and_pin() {
        let d = without_proxies(&deck_with_everything());
        let mut c = d.cards[2].clone();
        let brought = card(
            "otro-id",
            "Lightning Bolt",
            CardSource::Scryfall {
                scryfall_id: "bolt".into(),
            },
            Some(img(20, ImageOrigin::ScryfallPng)),
        );
        complete(&mut c, brought);
        assert_eq!(c.id, "c2");
        assert_eq!(c.mark, Some(CardMarker::Sideboard));
        assert!(c.locked);
        assert_eq!(c.front, Some(img(20, ImageOrigin::ScryfallPng)));
    }
}
