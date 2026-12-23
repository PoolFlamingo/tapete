//! **Cards written by hand in a deck** (`DeckCard::own_data`): what the person says a card is, for one
//! that nobody has yet. The data comes from the sheet (`tapete_core::design::own_card`); here it is
//! put on the deck's card, whose image is either the one it had (a leaked photo) or a proxy painted
//! from that data.

use tapete_core::design::model::{CardData, Collection, DesignLang};
use tapete_core::design::own_card::{self, OwnSheet};
use tapete_core::model::{BackSpec, CardEdits, CardMeta, CardSource, DeckCard};

use super::{draft, preview};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;

/// The most copies made at once.
pub const MAX_COPIES: u32 = 100;

/// With what a proxy is painted for a card that has no design yet.
#[derive(Debug, Clone, Default)]
pub struct OwnDraft {
    pub collection: Option<Collection>,
    /// The footer numbers already in the deck.
    pub used: Vec<String>,
    pub lang: DesignLang,
}

/// A new card of the deck, linked to nothing and still without an image.
fn new_card(data: &CardData) -> DeckCard {
    let mut card = DeckCard {
        id: uuid::Uuid::new_v4().to_string(),
        source: CardSource::Custom {
            scryfall_id: None,
            external: None,
        },
        front: None,
        back: BackSpec::DeckDefault,
        edits: CardEdits::default(),
        locked: false,
        meta: CardMeta::default(),
        design: None,
        mark: None,
        own_data: None,
    };
    put(&mut card, data.clone());
    card
}

/// Says which card this one is. What the rest of the app reads of any card (its name, for the
/// written list; its type and layout) goes along.
fn put(card: &mut DeckCard, data: CardData) {
    card.meta.name = data.name();
    card.meta.type_line = data.type_line();
    card.meta.layout = Some(data.layout.clone());
    card.own_data = Some(data);
}

/// The card with a proxy painted from its data, as a draft design.
pub fn painted(state: &AppState, card: &DeckCard, how: &OwnDraft) -> AppResult<DeckCard> {
    let mut data = card
        .own()
        .cloned()
        .ok_or_else(|| AppError::new(ErrorCode::InvalidInput).with("reason", "unlinked"))?;
    own_card::add_language(&mut data, how.lang);
    let mut d = draft::assemble_draft(card, data, how.collection.as_ref(), &how.used).design;
    draft::fill_texts(&mut d, how.lang);
    preview::apply(state, card, &d, how.lang)
}

/// `copies` new cards with this data and their painted proxy (the same image and number: they are
/// copies of one card).
pub fn create(
    state: &AppState,
    sheet: &OwnSheet,
    copies: u32,
    how: &OwnDraft,
) -> AppResult<Vec<DeckCard>> {
    let data = own_card::build(sheet, crate::store::now_ms());
    if data.name().trim().is_empty() {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "empty_name"));
    }
    let first = painted(state, &new_card(&data), how)?;
    Ok((0..copies.clamp(1, MAX_COPIES))
        .map(|i| {
            let mut c = first.clone();
            if i > 0 {
                c.id = uuid::Uuid::new_v4().to_string();
            }
            c
        })
        .collect())
}

/// Puts what the sheet says on some cards of the deck (the copies of one). The design of each one
/// follows it, with its art and its texts; a card with an image of its own keeps it, and one without
/// any gets a painted proxy.
pub fn write(
    state: &AppState,
    cards: &[DeckCard],
    sheet: &OwnSheet,
    how: &OwnDraft,
) -> AppResult<Vec<DeckCard>> {
    let mut data = own_card::build(sheet, crate::store::now_ms());
    if data.name().trim().is_empty() {
        return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "empty_name"));
    }
    own_card::add_language(&mut data, how.lang);
    cards
        .iter()
        .map(|c| {
            if !is_unlinked(c) {
                return Err(AppError::new(ErrorCode::InvalidInput).with("reason", "linked"));
            }
            let mut fresh = c.clone();
            put(&mut fresh, data.clone());
            match fresh.design.take() {
                Some(mut d) => {
                    own_card::replace_data(&mut d, data.clone());
                    draft::fill_texts(&mut d, how.lang);
                    preview::apply(state, &fresh, &d, how.lang)
                }
                None if fresh.front.is_none() => painted(state, &fresh, how),
                None => Ok(fresh),
            }
        })
        .collect()
}

/// The card came out: it is linked to its Scryfall one (`official`, with its data) keeping the
/// image or the design it had.
pub fn release(
    state: &AppState,
    card: &DeckCard,
    official: &CardData,
    lang: DesignLang,
) -> AppResult<DeckCard> {
    let source = CardSource::Custom {
        scryfall_id: Some(official.scryfall_id.clone()),
        external: None,
    };
    let mut fresh = card.clone();
    fresh.own_data = None;
    fresh.meta.name = official.name();
    fresh.meta.type_line = official.type_line();
    fresh.meta.layout = Some(official.layout.clone());
    fresh.meta.set = Some(official.set.clone());
    fresh.meta.collector_number = Some(official.collector_number.clone());
    match fresh.design.take() {
        Some(mut d) => {
            own_card::replace_data(&mut d, official.clone());
            draft::fill_texts(&mut d, lang);
            // Without the design it is the same linked card.
            d.before.source = source;
            preview::apply(state, &fresh, &d, lang)
        }
        None => {
            fresh.source = source;
            Ok(fresh)
        }
    }
}

/// Whether the card is linked to nothing: only then can it be written by hand.
pub fn is_unlinked(c: &DeckCard) -> bool {
    matches!(
        c.source,
        CardSource::Custom {
            scryfall_id: None,
            external: None
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Paths;
    use crate::store::blobs::tests::png;
    use tapete_core::model::ImageOrigin;

    fn state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        (dir, s)
    }

    fn sheet(text: &str) -> OwnSheet {
        own_card::parse(text)
    }

    const HANNO: &str =
        "Captain Hanno {1}{G}{W}{U}\nLegendary Creature — Merfolk Pirate\nVigilance\n3/4";

    #[test]
    fn a_new_card_comes_painted_and_its_copies_are_the_same() {
        let (_dir, s) = state();
        let how = OwnDraft {
            used: vec!["0007".into()],
            ..OwnDraft::default()
        };
        let v = create(&s, &sheet(HANNO), 3, &how).unwrap();
        assert_eq!(v.len(), 3);
        assert!(v.iter().all(|c| is_unlinked(c) && c.front.is_some()));
        assert_eq!(v[0].front, v[2].front);
        assert_ne!(v[0].id, v[1].id);
        assert_eq!(v[0].meta.name, "Captain Hanno");
        assert_eq!(v[0].own().unwrap().cmc, 4.0);
        let d = v[0].design.as_ref().unwrap();
        assert_eq!(d.footer.number, "0008");
        assert!(d.card.is_own());
        assert_eq!(
            create(&s, &sheet(""), 1, &how).unwrap_err().params["reason"],
            "empty_name"
        );
    }

    #[test]
    fn a_photo_keeps_its_image_and_a_design_follows_the_sheet() {
        let (_dir, s) = state();
        let how = OwnDraft::default();
        let photo = s
            .blobs
            .put_bytes(&s.db, &png(63, 88, 1), ImageOrigin::Upload)
            .unwrap();
        let mut c = new_card(&own_card::build(&own_card::only_name("IMG_1"), 0));
        c.own_data = None;
        c.front = Some(photo.clone());
        let written = write(&s, &[c], &sheet(HANNO), &how).unwrap().remove(0);
        assert_eq!(written.front.as_ref(), Some(&photo));
        assert!(written.design.is_none());
        assert_eq!(
            written.meta.type_line.as_deref(),
            Some("Legendary Creature — Merfolk Pirate")
        );

        // Designed: the name follows the sheet, a text written in the design stays, and without
        // the design the photo and what the card is are still there.
        let mut designed = painted(&s, &written, &how).unwrap();
        assert_ne!(designed.front.as_ref(), Some(&photo));
        let d = designed.design.as_mut().unwrap();
        d.faces[0].texts.es.flavor = "Al abordaje.".into();
        let again = write(&s, &[designed], &sheet("Hanno 2G\nCreature\n5/5"), &how)
            .unwrap()
            .remove(0);
        let d = again.design.as_ref().unwrap();
        assert_eq!(d.faces[0].texts.es.name, "Hanno");
        assert_eq!(d.faces[0].texts.es.flavor, "Al abordaje.");
        assert_eq!(again.own(), Some(&d.card));
        let bare = preview::remove(&again);
        assert_eq!(bare.front.as_ref(), Some(&photo));
        assert_eq!(bare.own().unwrap().cmc, 3.0);
    }

    #[test]
    fn once_released_it_is_linked_and_keeps_the_design() {
        let (_dir, s) = state();
        let c = create(&s, &sheet(HANNO), 1, &OwnDraft::default())
            .unwrap()
            .remove(0);
        let mut official = own_card::build(&sheet(HANNO), 0);
        official.scryfall_id = "abc".into();
        official.faces[0].rules.en = "Vigilance, trample".into();
        let linked = release(&s, &c, &official, DesignLang::Es).unwrap();
        assert_eq!(draft::linked_scryfall_id(&linked), Some("abc"));
        assert!(linked.own_data.is_none());
        let d = linked.design.as_ref().unwrap();
        assert_eq!(d.card.scryfall_id, "abc");
        assert_eq!(d.footer.number, c.design.as_ref().unwrap().footer.number);
        assert_eq!(
            draft::linked_scryfall_id(&preview::remove(&linked)),
            Some("abc")
        );
        // A linked card is not written by hand.
        let e = write(&s, &[linked], &sheet(HANNO), &OwnDraft::default()).unwrap_err();
        assert_eq!(e.params["reason"], "linked");
    }
}
