//! **The ghost's cards**: about 120 real Commander interaction cards
//! (`assets/sparring/cards.json`), each with what it does, which card types it can
//! respond to and what it costs. They go by name: the app looks up the image on Scryfall
//! when showing it.

use std::sync::OnceLock;

use serde::Deserialize;

use super::threat::{types, Types};
use super::ReactionKind;
use crate::model::CardInfo;

/// What a ghost card responds to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    #[serde(alias = "criatura")]
    Creature,
    #[serde(alias = "artefacto")]
    Artifact,
    #[serde(alias = "encantamiento")]
    Enchantment,
    Planeswalker,
    #[serde(alias = "batalla")]
    Battle,
    #[serde(alias = "instantaneo")]
    Instant,
    #[serde(alias = "conjuro")]
    Sorcery,
    /// Any nonland permanent.
    #[serde(alias = "permanente")]
    Permanent,
    /// Any noncreature spell.
    #[serde(alias = "noCriatura")]
    NonCreature,
    /// Any spell.
    #[serde(alias = "todo")]
    Everything,
    /// Any land (those that get removed: the strong ones).
    #[serde(alias = "tierra")]
    Land,
    /// A nonbasic land.
    #[serde(alias = "tierraNoBasica")]
    NonBasicLand,
}

impl Category {
    fn includes(self, t: &Types) -> bool {
        match self {
            Category::Creature => t.creature,
            Category::Artifact => t.artifact,
            Category::Enchantment => t.enchantment,
            Category::Planeswalker => t.planeswalker,
            Category::Battle => t.battle,
            Category::Instant => t.instant,
            Category::Sorcery => t.sorcery,
            Category::Permanent => !t.land && !t.instant && !t.sorcery,
            Category::NonCreature => !t.creature,
            Category::Everything => true,
            Category::Land => t.land,
            Category::NonBasicLand => t.land && !t.basic,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GhostCard {
    #[serde(alias = "nombre")]
    pub name: String,
    #[serde(alias = "coste")]
    pub cost: String,
    /// The mana value.
    #[serde(alias = "mv")]
    pub mana_value: u16,
    #[serde(alias = "tipo")]
    pub kind: ReactionKind,
    #[serde(alias = "responde")]
    pub responds: Vec<Category>,
    /// What it removes goes to exile (otherwise, to the graveyard).
    #[serde(default)]
    #[serde(alias = "exilia")]
    pub exiles: bool,
    /// Can be cast without paying its cost (Force of Will, Deadly Rollick).
    #[serde(default)]
    #[serde(alias = "gratis")]
    pub free: bool,
    /// Does not target (sacrifices, Council's Judgment): hexproof does not stop it.
    #[serde(default)]
    #[serde(alias = "noApunta")]
    pub non_targeting: bool,
    /// Only cards of one color (Vanishing Verse).
    #[serde(default)]
    #[serde(alias = "monocolor")]
    pub monocolored: bool,
    /// Minimum or maximum mana value of what it can remove (Despark, Abrupt Decay).
    #[serde(default)]
    #[serde(alias = "mvMin")]
    pub min_mana_value: Option<u16>,
    #[serde(default)]
    #[serde(alias = "mvMax")]
    pub max_mana_value: Option<u16>,
    /// What it really pays if it makes itself cheaper (Blasphemous Act).
    #[serde(default)]
    #[serde(alias = "paga")]
    pub pays: Option<u16>,
    /// A damage wipe (Anger of the Gods, Blasphemous Act): how much it deals to each
    /// creature. Only those with known toughness that cannot withstand it fall; the others
    /// (toughness `*`) are resolved by the player.
    #[serde(default)]
    #[serde(alias = "dano")]
    pub damage: Option<i32>,
}

impl GhostCard {
    /// In round N the ghost has N mana (the free ones, always).
    pub fn can_pay(&self, round: u32) -> bool {
        u32::from(self.costs()) <= round
    }

    /// The mana it takes.
    pub fn costs(&self) -> u16 {
        if self.free {
            0
        } else {
            self.pays.unwrap_or(self.mana_value)
        }
    }

    /// Whether it can respond to this card (by its types, its cost and its colors).
    pub fn valid_for(&self, info: &CardInfo) -> bool {
        let t = types(info);
        let mana_value = info.cmc();
        self.responds.iter().any(|c| c.includes(&t))
            && self.min_mana_value.is_none_or(|m| mana_value >= m)
            && self.max_mana_value.is_none_or(|m| mana_value <= m)
            && (!self.monocolored || info.colors.len() == 1)
    }
}

/// All the ghost's cards. If the JSON could not be read, none (and the ghost stays
/// quiet): never a panic over a piece of data.
pub fn all() -> &'static [GhostCard] {
    static CARDS: OnceLock<Vec<GhostCard>> = OnceLock::new();
    CARDS.get_or_init(|| {
        serde_json::from_str(include_str!("../../assets/sparring/cards.json")).unwrap_or_default()
    })
}

pub fn by_name(name: &str) -> Option<&'static GhostCard> {
    all().iter().find(|c| c.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_reads_fully_without_duplicates() {
        let v = all();
        assert!(v.len() >= 110, "{} cartas", v.len());
        let mut names: Vec<&str> = v.iter().map(|c| c.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), v.len());
        for kind in [
            ReactionKind::Eliminate,
            ReactionKind::CounterSpell,
            ReactionKind::Wipe,
            ReactionKind::Bounce,
            ReactionKind::Sacrifice,
        ] {
            assert!(v.iter().any(|c| c.kind == kind), "{kind:?}");
        }
        // Sacrifices never target.
        assert!(v
            .iter()
            .filter(|c| c.kind == ReactionKind::Sacrifice)
            .all(|c| c.non_targeting));
    }
}
