//! **Playing with unidentified cards** (`TableConfig::unidentified`, off by default): the ones the
//! list names and Scryfall did not have when it was loaded (`store::missing_cards`) go into the
//! game with only their name, painted by the design engine, and nothing is assumed of what is not
//! known (they and the custom images without a link): any of them can be a commander and, when it
//! resolves, it stays on the battlefield.
//!
//! The same option decides on the **experimental cards** (`DeckCard::own_data`, written by hand):
//! what they are is known, so they play like any other card, but only at a table that allows them.
//!
//! The table decides, not each deck: over the network a guest prepares its deck without knowing
//! what the host chose, so it always brings them, marked (`CardInfo::unidentified`,
//! `CardInfo::experimental`), and
//! `settle` takes them out (or not) when the game is created, whoever's deck it is.

use table_engine::list::GameList;
use table_engine::model::CardInfo;
use table_engine::setup::{TableDeck, TableSection};
use tapete_core::decklist::Section;
use tapete_core::design::model::{ByLang, CardData, FaceData};
use tapete_core::design::own_card::is_blank;
use tapete_core::model::{BackSpec, CardEdits, CardMeta, CardSource, Deck, DeckCard};

use crate::design::draft::assemble_draft;
use crate::error::AppResult;
use crate::state::AppState;
use crate::store::missing_cards::{self, is_missing_id, MissingCard};

/// Whether a deck is prepared with its unidentified cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unidentified {
    /// The table does not play them: everything as if they did not exist.
    No,
    /// The table plays them.
    Yes,
    /// A guest does not know yet: they go in, marked, and the host settles it.
    IfAllowed,
}

impl Unidentified {
    pub fn of(played: bool) -> Self {
        if played {
            Unidentified::Yes
        } else {
            Unidentified::No
        }
    }

    pub fn included(self) -> bool {
        self != Unidentified::No
    }
}

/// Nothing is known of the card but its name: one that was not found or a custom image that is
/// neither linked nor designed.
pub fn is_unidentified(c: &DeckCard) -> bool {
    is_missing_id(&c.id)
        || (matches!(
            c.source,
            CardSource::Custom {
                scryfall_id: None,
                external: None
            }
        ) && c.design.is_none()
            && c.meta.type_line.is_none())
        || c.own().is_some_and(is_blank)
}

/// Whether only a table that allows it plays the card: an experimental one or one not found.
pub fn only_if_allowed(c: &DeckCard) -> bool {
    is_missing_id(&c.id) || c.own().is_some()
}

/// Whether the editor of a deck's game lists offers those cards: always in an experimental deck or
/// with experimental cards (🛑 making the list is not playing: the game's option is off by default,
/// and without them the list could not even be finished); in the others, what the option says.
pub fn in_the_editor(state: &AppState, deck: &Deck, option: bool) -> AppResult<bool> {
    Ok(option
        || deck.cards.iter().any(|c| c.own().is_some())
        || crate::store::decks::experimental_of(&state.db, &deck.id)?)
}

/// Whether a game list has any of those cards.
pub fn asks_for_them(deck: &Deck, list: &GameList) -> bool {
    list.commanders
        .iter()
        .chain(&list.cards)
        .any(|id| is_missing_id(id) || deck.cards.iter().any(|c| c.id == *id && c.own().is_some()))
}

/// What the engine knows of an unidentified card.
pub fn info() -> CardInfo {
    CardInfo {
        unidentified: true,
        ..CardInfo::default()
    }
}

/// A missing card as one of the deck, with a design that only has its name: that way its face is
/// painted, shrunk and sent to the others like any designed card's.
fn as_card(m: &MissingCard) -> DeckCard {
    let mut card = DeckCard {
        id: m.id.clone(),
        source: CardSource::Custom {
            scryfall_id: None,
            external: None,
        },
        front: None,
        back: BackSpec::DeckDefault,
        edits: CardEdits::default(),
        locked: false,
        meta: CardMeta {
            name: m.name.clone(),
            ..CardMeta::default()
        },
        design: None,
        mark: None,
        own_data: None,
    };
    let data = CardData {
        layout: "normal".into(),
        rarity: "common".into(),
        faces: vec![FaceData {
            name: m.name.clone(),
            type_line: ByLang::default(),
            ..FaceData::default()
        }],
        ..CardData::default()
    };
    let mut design = assemble_draft(&card, data, None, &[]).design;
    design.footer.number = String::new();
    card.design = Some(design);
    card
}

/// The deck's missing cards, with the section of the list they were in.
pub fn missing_of(state: &AppState, deck: &Deck) -> AppResult<Vec<(DeckCard, Section)>> {
    Ok(missing_cards::of_deck(&state.db, deck)?
        .iter()
        .map(|m| (as_card(m), m.section))
        .collect())
}

/// Where a missing card goes at the table: with a game list, only the chosen ones (`None`: out).
pub fn section_at_table(
    id: &str,
    written: Section,
    list: Option<&GameList>,
) -> Option<TableSection> {
    let has = |v: &[String]| v.iter().any(|x| x == id);
    let own = match written {
        Section::Commander => TableSection::Commander,
        Section::Companion => TableSection::Companion,
        _ => TableSection::Deck,
    };
    match list {
        None => Some(own),
        Some(l) if has(&l.commanders) => Some(TableSection::Commander),
        // The commander of the written list that this one does not lead with is one more card.
        Some(l) if has(&l.cards) => Some(match own {
            TableSection::Companion => own,
            _ => TableSection::Deck,
        }),
        Some(_) => None,
    }
}

/// The deck as the table plays it: without the option, the cards that were not found and the
/// experimental ones go out, and the unlinked images are ordinary cards.
pub fn settle(deck: &mut TableDeck, played: bool) {
    if played {
        return;
    }
    deck.cards
        .retain(|c| !is_missing_id(&c.deck_card) && !c.origin.info.experimental);
    for c in &mut deck.cards {
        c.origin.info.unidentified = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_card_goes_where_the_list_says() {
        let id = "missing:a";
        let list = |commanders: &[&str], cards: &[&str]| GameList {
            id: "l".into(),
            name: "L".into(),
            commanders: commanders.iter().map(|s| s.to_string()).collect(),
            cards: cards.iter().map(|s| s.to_string()).collect(),
        };
        let at = |s, l: Option<&GameList>| section_at_table(id, s, l);
        assert_eq!(at(Section::Main, None), Some(TableSection::Deck));
        assert_eq!(at(Section::Commander, None), Some(TableSection::Commander));
        assert_eq!(at(Section::Main, Some(&list(&["x"], &["y"]))), None);
        assert_eq!(
            at(Section::Main, Some(&list(&[id], &["y"]))),
            Some(TableSection::Commander)
        );
        assert_eq!(
            at(Section::Commander, Some(&list(&["x"], &[id]))),
            Some(TableSection::Deck)
        );
        assert_eq!(
            at(Section::Companion, Some(&list(&["x"], &[id]))),
            Some(TableSection::Companion)
        );
    }
}
