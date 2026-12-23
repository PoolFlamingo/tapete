//! **Auto arrange** (fabricard's "Auto Arrange").
//!
//! - Removes the blank slots that are not pinned.
//! - Groups the copies of the same card, in the order each one first appears.
//! - Keeps double-faced cards together, after the single-faced ones.
//! - 🛑 **Pinned cards do not move** from their position (if the deck ends up shorter
//!   than their position, they go at the end, in their order).

use std::collections::HashMap;

use crate::model::{CardSource, DeckCard};

/// What makes two copies "the same card".
fn key(c: &DeckCard) -> String {
    match &c.source {
        CardSource::Scryfall { .. } | CardSource::Token { .. } => {
            format!("s:{}", c.meta.name.to_lowercase())
        }
        // Custom ones are grouped by image: the name is the file's.
        CardSource::Custom { .. } => match &c.front {
            Some(img) => format!("u:{}", img.blob),
            None => format!("u:{}", c.id),
        },
        CardSource::Blank => format!("b:{}", c.id),
    }
}

/// The new order, as a list of ids. Unpinned blank slots disappear.
pub fn arrange(cards: &[DeckCard]) -> Vec<String> {
    let remaining: Vec<(usize, &DeckCard)> = cards
        .iter()
        .enumerate()
        .filter(|(_, c)| c.locked || !matches!(c.source, CardSource::Blank))
        .collect();
    let n = remaining.len();

    // Groups in order of first appearance; DFCs, afterwards.
    let mut group_order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<&DeckCard>> = HashMap::new();
    for (_, c) in remaining.iter().filter(|(_, c)| !c.locked) {
        let k = key(c);
        if !groups.contains_key(&k) {
            group_order.push(k.clone());
        }
        groups.entry(k).or_default().push(c);
    }
    let is_double_faced = |k: &String| {
        groups
            .get(k)
            .and_then(|g| g.first())
            .is_some_and(|c| c.meta.is_dfc)
    };
    let (dfc, simple_ones): (Vec<String>, Vec<String>) =
        group_order.into_iter().partition(is_double_faced);
    let mut free_ones = simple_ones
        .iter()
        .chain(dfc.iter())
        .flat_map(|k| groups.get(k).into_iter().flatten())
        .map(|c| c.id.clone());

    // Pinned ones, in their place if it fits; if not, at the end.
    let mut empty_slots: Vec<Option<String>> = vec![None; n];
    let mut no_spot = Vec::new();
    for (i, c) in remaining.iter().filter(|(_, c)| c.locked) {
        if *i < n && empty_slots[*i].is_none() {
            empty_slots[*i] = Some(c.id.clone());
        } else {
            no_spot.push(c.id.clone());
        }
    }
    let mut no_spot = no_spot.into_iter();
    empty_slots
        .into_iter()
        .filter_map(|h| h.or_else(|| free_ones.next()).or_else(|| no_spot.next()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn card(id: &str, name: &str) -> DeckCard {
        DeckCard {
            id: id.into(),
            source: CardSource::Scryfall {
                scryfall_id: format!("sf-{name}"),
            },
            front: None,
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

    fn blank_slot(id: &str) -> DeckCard {
        DeckCard {
            source: CardSource::Blank,
            ..card(id, "")
        }
    }

    #[test]
    fn merge_copies_and_drop_gaps() {
        let cs = vec![
            card("1", "Sol Ring"),
            card("2", "Forest"),
            blank_slot("h"),
            card("3", "sol ring"),
            card("4", "Forest"),
        ];
        assert_eq!(arrange(&cs), ["1", "3", "2", "4"]);
    }

    #[test]
    fn dfcs_group_at_the_end() {
        let mut d = card("d1", "Delver");
        d.meta.is_dfc = true;
        let mut d2 = d.clone();
        d2.id = "d2".into();
        let cs = vec![d, card("a", "A"), d2, card("b", "B")];
        assert_eq!(arrange(&cs), ["a", "b", "d1", "d2"]);
    }

    #[test]
    fn pinned_ones_do_not_move() {
        let mut cs: Vec<DeckCard> = (0..8)
            .map(|i| card(&format!("c{i}"), if i % 2 == 0 { "X" } else { "Y" }))
            .collect();
        cs[0].locked = true;
        cs[5].locked = true;
        let r = arrange(&cs);
        assert_eq!(r.len(), 8);
        assert_eq!(r[0], "c0");
        assert_eq!(r[5], "c5");
        // The rest, grouped in order of first appearance: Y (c1 is the first free one) and then
        // X.
        let rest: Vec<&str> = r
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != 0 && *i != 5)
            .map(|(_, s)| s.as_str())
            .collect();
        assert_eq!(rest, ["c1", "c3", "c7", "c2", "c4", "c6"]);
    }

    #[test]
    fn a_pinned_card_that_no_longer_fits_goes_last() {
        let mut cs = vec![
            blank_slot("h1"),
            blank_slot("h2"),
            card("a", "A"),
            card("b", "B"),
        ];
        cs[3].locked = true;
        // 2 remain: "a" and the pinned "b", which was at 3.
        assert_eq!(arrange(&cs), ["a", "b"]);
    }

    #[test]
    fn pinned_blank_slot_stays() {
        let mut cs = vec![card("a", "A"), blank_slot("h"), card("b", "A")];
        cs[1].locked = true;
        assert_eq!(arrange(&cs), ["a", "h", "b"]);
    }
}
