//! **The creatures of the ghosts**: simple bodies by cost, with one keyword at most
//! (`assets/ghosts/creatures.json`). Each one is called like its creature type, which already has
//! a name in every language.

use std::sync::OnceLock;

use super::GhostCreature;
use crate::model::{CardInfo, CardOrigin, ImageRef};
use crate::random::Rng;

pub fn catalogue() -> &'static [GhostCreature] {
    static READ: OnceLock<Vec<GhostCreature>> = OnceLock::new();
    READ.get_or_init(|| {
        serde_json::from_str(include_str!("../../assets/ghosts/creatures.json")).unwrap_or_default()
    })
}

/// One at random that costs exactly that (or 7 or more, which is the last kind).
pub fn of_cost(cost: u8, random: &mut Rng) -> Option<&'static GhostCreature> {
    pick(random, |c| !c.mana && c.cost == cost)
}

/// A mana creature that can be paid with that.
pub fn that_makes_mana(at_most: u8, random: &mut Rng) -> Option<&'static GhostCreature> {
    pick(random, |c| c.mana && c.cost <= at_most)
}

fn pick(random: &mut Rng, f: impl Fn(&GhostCreature) -> bool) -> Option<&'static GhostCreature> {
    let which: Vec<&'static GhostCreature> = catalogue().iter().filter(|c| f(c)).collect();
    let i = random.below(which.len() as u64) as usize;
    which.get(i).copied()
}

/// The card it is on the table.
pub fn origin(c: &GhostCreature) -> CardOrigin {
    CardOrigin {
        deck_card: String::new(),
        name: c.name.clone(),
        faces: vec![ImageRef::Generic],
        back: ImageRef::Generic,
        scryfall_id: None,
        info: CardInfo {
            kind: Some(format!(
                "{} — {}",
                if c.color.is_none() {
                    "Artifact Creature"
                } else {
                    "Creature"
                },
                c.name
            )),
            cmc_tenths: Some(u16::from(c.cost) * 10),
            colors: c.color.into_iter().collect(),
            is_creature: true,
            power: Some(c.power.to_string()),
            toughness: Some(c.toughness.to_string()),
            combat_traits: c.keyword.iter().map(|k| vec![k.clone()]).collect(),
            mana: if c.mana {
                vec![c.color.unwrap_or('C')]
            } else {
                Vec::new()
            },
            ..CardInfo::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::traits::Trait;

    #[test]
    fn every_creature_is_one_the_table_understands() {
        let all = catalogue();
        assert!(all.len() >= 30, "the catalogue did not read");
        let types = tapete_core::design::language_types::subtypes();
        let mut names = std::collections::BTreeSet::new();
        for c in all {
            assert!(types.contains(&c.name), "{} is not a creature type", c.name);
            assert!(names.insert(&c.name), "{} is twice", c.name);
            assert!((1..=7).contains(&c.cost) && c.toughness > 0, "{}", c.name);
            if let Some(k) = &c.keyword {
                assert!(Trait::parse(k).is_some(), "{}: {k}", c.name);
            }
        }
        for cost in 1..=7 {
            assert!(all.iter().filter(|c| !c.mana && c.cost == cost).count() >= 3);
        }
        assert_eq!(all.iter().filter(|c| c.mana).count(), 3);
    }
}
