//! **The combos of a deck**, as Commander Spellbook describes them, and which ones count for its
//! bracket.
//!
//! The official rules bar «two-card combos» from brackets 1 to 3 without saying what one is, and
//! say that it is the ones the player means. So there are two kinds: the clear ones raise the deck
//! to bracket 4, and the doubtful ones (an infinite loop that does nothing by itself, a partial
//! lock…) are only told, for the person to judge. Those of three cards or more have no limit.
//!
//! The same rule serves whoever gives the combos (our server or Commander Spellbook itself), so
//! their own estimate of the deck is never used.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{CardCount, StatInput};

/// A combo the deck has whole, as it travels and is saved.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckCombo {
    /// Commander Spellbook's id (`4896-5168`).
    pub id: String,
    /// The oracle ids of its cards.
    pub cards: Vec<String>,
    /// Which of `cards` have to be the commander (positions).
    #[serde(default)]
    pub commander: Vec<u32>,
    /// How many cards it takes, with its needs and the copies.
    pub pieces: u32,
    /// What it needs that is not one given card («a sacrifice outlet»), in English.
    #[serde(default)]
    pub needs: Vec<String>,
    /// The mana value it needs to go off.
    #[serde(default)]
    pub mana: u32,
    /// It asks for something else to be so («you control a black permanent»).
    #[serde(default)]
    pub conditional: bool,
    #[serde(default)]
    pub popularity: u32,
    #[serde(default)]
    pub results: Vec<ComboResult>,
}

/// What a combo gives.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ComboResult {
    /// In English («Infinite red mana»).
    pub name: String,
    /// `S` is enough by itself, `C` depends on the context and `H` only helps something else.
    #[serde(default)]
    pub status: String,
}

/// How up to date what is known of the deck's combos is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CombosState {
    Fresh,
    /// Those of some days ago, or asked for before: they count until the new ones arrive.
    Old,
    /// Nobody has been asked yet (or nobody answered): there may be some.
    #[default]
    Unchecked,
}

/// What is known of the combos of a deck.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeckCombos {
    pub state: CombosState,
    pub list: Vec<DeckCombo>,
    /// The ids of those the person said they do not mean: they do not count.
    pub dismissed: HashSet<String>,
}

/// What a combo achieves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ComboOutcome {
    /// Ends the game.
    Win,
    /// Repeats without end.
    Loop,
    /// Keeps someone from playing.
    Lock,
    Other,
}

/// What a combo means for the bracket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ComboWeight {
    /// A clear two-card combo: the deck is bracket 4 at least.
    Counts,
    /// It may be one: it is told, without raising the bracket.
    Doubtful,
    /// Of three cards or more: the rules say nothing of them.
    Larger,
}

/// A combo, to show it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BracketCombo {
    pub id: String,
    /// Its cards, with the deck's copies (to select them).
    pub cards: Vec<CardCount>,
    pub outcome: ComboOutcome,
    pub weight: ComboWeight,
    /// The person said it is not meant.
    pub dismissed: bool,
    pub needs: Vec<String>,
    pub mana: u32,
    pub conditional: bool,
    /// What it gives, in English (Commander Spellbook's names).
    pub results: Vec<String>,
    /// It denies lands en masse, which only bracket 5 admits.
    pub land_denial: bool,
}

impl DeckCombo {
    fn names(&self) -> impl Iterator<Item = String> + '_ {
        self.results.iter().map(|r| r.name.to_lowercase())
    }

    pub fn outcome(&self) -> ComboOutcome {
        const ENDS: [&str; 4] = [
            "win the game",
            "loses the game",
            "lose the game",
            "draw the game",
        ];
        if self.names().any(|n| n == "lock" || n.ends_with(" lock")) {
            ComboOutcome::Lock
        } else if self.names().any(|n| ENDS.iter().any(|e| n.contains(e))) {
            ComboOutcome::Win
        } else if self.names().any(|n| n.contains("infinite")) {
            ComboOutcome::Loop
        } else {
            ComboOutcome::Other
        }
    }

    fn denies_lands(&self) -> bool {
        self.names().any(|n| n.contains("mass land"))
    }

    /// It leaves an opponent without a library (Helm of Obedience and Rest in Peace).
    fn empties_a_library(&self) -> bool {
        self.results.iter().filter(|r| r.status == "S").any(|r| {
            let n = r.name.to_lowercase();
            n.starts_with("exile ") && n.ends_with("opponent's library")
        })
    }

    /// The rule, as if it took two cards. 🛑 It only looks at what the combo does: Commander
    /// Spellbook's own estimate follows the official brackets and changes with them (on 30
    /// December 2026 it went from a letter to a number). The Tapete server says the same for the
    /// earlier apps (`lib/combos/strength.ts`).
    fn is_clear(&self) -> bool {
        let stands_alone = self.results.iter().any(|r| r.status == "S");
        self.needs.is_empty()
            && (self.denies_lands()
                || self.empties_a_library()
                || (stands_alone && self.outcome() != ComboOutcome::Other))
    }

    /// What it means for the bracket of a deck led by `commanders` (oracle ids; empty if the deck
    /// does not say).
    pub fn weight(&self, commanders: &HashSet<&str>) -> ComboWeight {
        match self.pieces {
            0..=2 => {
                // It asks for a given commander and nobody knows who leads the deck.
                let unsure = !self.commander.is_empty() && commanders.is_empty();
                if self.is_clear() && !unsure {
                    ComboWeight::Counts
                } else {
                    ComboWeight::Doubtful
                }
            }
            // The commander is always at hand: with two more cards, the table should know.
            3 if self.is_clear() && self.cards.iter().any(|c| commanders.contains(c.as_str())) => {
                ComboWeight::Doubtful
            }
            _ => ComboWeight::Larger,
        }
    }
}

/// The oracle ids of those that lead the deck.
pub fn commanders(input: &[StatInput]) -> HashSet<&str> {
    input
        .iter()
        .filter(|c| c.is_commander)
        .filter_map(|c| c.oracle_id.as_deref())
        .collect()
}

/// The combos of the deck, to show them: those that count first. One with a card the deck does not
/// have any more (the saved ones may be of a moment ago) is left out.
pub fn describe(input: &[StatInput], combos: &DeckCombos) -> Vec<BracketCombo> {
    let mut by_oracle: HashMap<&str, CardCount> = HashMap::new();
    for c in input.iter().filter(|c| !c.is_token) {
        let Some(o) = c.oracle_id.as_deref() else {
            continue;
        };
        let e = by_oracle.entry(o).or_insert_with(|| CardCount {
            name: c.name.clone(),
            count: 0,
            ids: Vec::new(),
        });
        e.count += 1;
        if !c.id.is_empty() {
            e.ids.push(c.id.clone());
        }
    }
    let leaders = commanders(input);
    let mut out: Vec<BracketCombo> = combos
        .list
        .iter()
        .filter_map(|c| {
            let cards = c
                .cards
                .iter()
                .map(|o| by_oracle.get(o.as_str()).cloned())
                .collect::<Option<Vec<CardCount>>>()?;
            Some(BracketCombo {
                id: c.id.clone(),
                cards,
                outcome: c.outcome(),
                weight: c.weight(&leaders),
                dismissed: combos.dismissed.contains(&c.id),
                needs: c.needs.clone(),
                mana: c.mana,
                conditional: c.conditional,
                results: c.results.iter().map(|r| r.name.clone()).collect(),
                land_denial: c.denies_lands(),
            })
        })
        .collect();
    out.sort_by_key(|c| match c.weight {
        ComboWeight::Counts => 0,
        ComboWeight::Doubtful => 1,
        ComboWeight::Larger => 2,
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real combos, as the server gave them on 16 December 2026.
    fn real() -> HashMap<String, DeckCombo> {
        let list: Vec<DeckCombo> =
            serde_json::from_str(include_str!("../../tests/data/combos.json")).unwrap();
        list.into_iter().map(|c| (c.id.clone(), c)).collect()
    }

    #[test]
    fn the_clear_ones_count_and_the_doubtful_are_only_told() {
        let real = real();
        let nobody = HashSet::new();
        for (id, weight, outcome) in [
            // Bloom Tender + High Alert, Demonic Consultation + Thassa's Oracle, Exquisite Blood +
            // Sanguine Bond.
            ("4896-5168", ComboWeight::Counts, ComboOutcome::Loop),
            ("742-1295", ComboWeight::Counts, ComboOutcome::Win),
            ("690-3966", ComboWeight::Counts, ComboOutcome::Loop),
            // Karn + Mycosynth Lattice and Helm of Obedience + Rest in Peace: by what they take.
            ("3263-5089", ComboWeight::Counts, ComboOutcome::Lock),
            ("3002-5065", ComboWeight::Counts, ComboOutcome::Other),
            // Restoration Angel + Felidar Guardian, Gravecrawler + Phyrexian Altar, Glacial Chasm +
            // Icetill Explorer, The World Tree + Maskwood Nexus.
            ("1090-2781", ComboWeight::Doubtful, ComboOutcome::Loop),
            ("2577-4050", ComboWeight::Doubtful, ComboOutcome::Loop),
            ("3946-6850", ComboWeight::Doubtful, ComboOutcome::Lock),
            ("643-4218", ComboWeight::Doubtful, ComboOutcome::Other),
        ] {
            let c = &real[id];
            assert_eq!((c.weight(&nobody), c.outcome()), (weight, outcome), "{id}");
        }
        assert!(real["3263-5089"].denies_lands());
        assert!(!real["742-1295"].denies_lands());
    }

    #[test]
    fn needs_and_commanders() {
        let mut c = real()["742-1295"].clone();
        let (nobody, leads) = (HashSet::new(), HashSet::from(["x"]));
        // It takes something else that is not one given card.
        c.needs = vec!["a sacrifice outlet".into()];
        assert_eq!(c.weight(&nobody), ComboWeight::Doubtful);
        c.needs.clear();
        // It asks for a commander: if the deck does not say who leads it, it is not sure.
        c.commander = vec![0];
        assert_eq!(c.weight(&nobody), ComboWeight::Doubtful);
        assert_eq!(c.weight(&leads), ComboWeight::Counts);
        // Three cards: only told if one of them leads the deck.
        c.commander.clear();
        c.pieces = 3;
        c.cards.push("x".into());
        assert_eq!(c.weight(&nobody), ComboWeight::Larger);
        assert_eq!(c.weight(&leads), ComboWeight::Doubtful);
        c.pieces = 4;
        assert_eq!(c.weight(&leads), ComboWeight::Larger);
    }
}
