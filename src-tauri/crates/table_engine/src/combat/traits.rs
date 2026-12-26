//! **The vocabulary of combat**: the keywords and marks a creature can have, and the
//! effects a player can have, as text.
//!
//! A single canonical form (in English, as everything the game stores) for what comes from
//! Scryfall or a design (`CardInfo.combat_traits`), from an Aura or Equipment
//! (`CardInfo.grants`), from the keyword counters put by hand (`Card.keywords`, temporary
//! ones with `~`), from the catalogue of global effects (`effects.rs`) and from the
//! effects of a player (`Player.combat_effects`). Whatever does not parse is ignored: the
//! keyword counters are free text.
//!
//! 🛑 Every canonical form fits in 29 characters: with the `~` of a temporary one it is the 30
//! of `apply::short_name`.

use std::collections::BTreeSet;

use crate::model::TEMP_PREFIX;

/// The longest a canonical form may be (one less than `short_name`, for the `~`).
pub const MAX_TRAIT_LENGTH: usize = 29;
/// The largest number a trait carries (Toxic 3, Annihilator 2…).
pub const MAX_TRAIT_NUMBER: u32 = 99;

/// What a creature has that matters in combat.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Trait {
    Flying,
    Reach,
    FirstStrike,
    DoubleStrike,
    Deathtouch,
    Trample,
    Lifelink,
    Menace,
    Vigilance,
    Indestructible,
    Defender,
    Shadow,
    Horsemanship,
    Fear,
    Intimidate,
    Skulk,
    Infect,
    Wither,
    Exalted,
    BattleCry,
    Flanking,
    /// It cannot block (and is sacrificed after attacking: done by hand).
    Decayed,
    Toxic(u32),
    Poisonous(u32),
    Afflict(u32),
    Bushido(u32),
    Rampage(u32),
    Annihilator(u32),
    Protection(Protection),
    /// The land subtype (`Island`, `Swamp`…).
    Landwalk(String),
    /// It assigns combat damage equal to its toughness rather than its power (Arcades, Doran).
    DamageByToughness,
    CantBeBlocked,
    CantBlock,
    /// It dived: it can't be blocked until it deals combat damage while attacking. 🛑 It is a
    /// state and not an ability (it is not lost with them) and it does not end with the turn: what
    /// ends it is `Change::Action::dealt_damage`.
    Diving,
    BlocksAnyNumber,
    BlocksAdditional,
    BlocksOnlyFlyers,
    AttacksDespiteDefender,
    /// Every creature able to block it does so (Lure): only a warning.
    MustBeBlocked,
    /// It cannot be blocked by more than one creature.
    BlockedByOneAtMost,
}

/// What a protection is from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Protection {
    /// `W`, `U`, `B`, `R` or `G`.
    Color(char),
    Creatures,
    Everything,
}

const SIMPLE: [(&str, Trait); 32] = [
    ("Flying", Trait::Flying),
    ("Reach", Trait::Reach),
    ("First strike", Trait::FirstStrike),
    ("Double strike", Trait::DoubleStrike),
    ("Deathtouch", Trait::Deathtouch),
    ("Trample", Trait::Trample),
    ("Lifelink", Trait::Lifelink),
    ("Menace", Trait::Menace),
    ("Vigilance", Trait::Vigilance),
    ("Indestructible", Trait::Indestructible),
    ("Defender", Trait::Defender),
    ("Shadow", Trait::Shadow),
    ("Horsemanship", Trait::Horsemanship),
    ("Fear", Trait::Fear),
    ("Intimidate", Trait::Intimidate),
    ("Skulk", Trait::Skulk),
    ("Infect", Trait::Infect),
    ("Wither", Trait::Wither),
    ("Exalted", Trait::Exalted),
    ("Battle cry", Trait::BattleCry),
    ("Flanking", Trait::Flanking),
    ("Decayed", Trait::Decayed),
    ("Damage by toughness", Trait::DamageByToughness),
    ("Can't be blocked", Trait::CantBeBlocked),
    ("Can't block", Trait::CantBlock),
    ("Diving", Trait::Diving),
    ("Blocks any number", Trait::BlocksAnyNumber),
    ("Blocks an additional creature", Trait::BlocksAdditional),
    ("Blocks only flyers", Trait::BlocksOnlyFlyers),
    ("Attacks despite defender", Trait::AttacksDespiteDefender),
    ("Must be blocked", Trait::MustBeBlocked),
    ("Blocked by one at most", Trait::BlockedByOneAtMost),
];

/// How a numbered trait is built from its number.
type MakeTrait = fn(u32) -> Trait;

/// The traits with a number: `Toxic 2`.
const NUMBERED: [(&str, MakeTrait); 6] = [
    ("Toxic", Trait::Toxic),
    ("Poisonous", Trait::Poisonous),
    ("Afflict", Trait::Afflict),
    ("Bushido", Trait::Bushido),
    ("Rampage", Trait::Rampage),
    ("Annihilator", Trait::Annihilator),
];

/// The land subtypes with a landwalk.
pub const LAND_TYPES: [&str; 6] = ["Plains", "Island", "Swamp", "Mountain", "Forest", "Desert"];

const COLORS: [(&str, char); 5] = [
    ("white", 'W'),
    ("blue", 'U'),
    ("black", 'B'),
    ("red", 'R'),
    ("green", 'G'),
];

/// Without the `~` of a temporary one and the spaces around it.
fn bare(s: &str) -> &str {
    s.trim().trim_start_matches(TEMP_PREFIX).trim()
}

/// `"Toxic 2"` → `Some(2)` when the text starts with `name` (any case) and a number.
fn number_after(s: &str, name: &str) -> Option<u32> {
    let head = s.get(..name.len())?;
    if !head.eq_ignore_ascii_case(name) {
        return None;
    }
    let n: u32 = s.get(name.len()..)?.trim().parse().ok()?;
    (1..=MAX_TRAIT_NUMBER).contains(&n).then_some(n)
}

impl Trait {
    /// The trait a text names, in any case and with or without the `~` of a temporary one.
    pub fn parse(s: &str) -> Option<Trait> {
        let s = bare(s);
        if let Some((_, t)) = SIMPLE.iter().find(|(n, _)| n.eq_ignore_ascii_case(s)) {
            return Some(t.clone());
        }
        for (name, make) in NUMBERED {
            if let Some(n) = number_after(s, name) {
                return Some(make(n));
            }
        }
        let lower = s.to_lowercase();
        if let Some(what) = lower.strip_prefix("protection from ") {
            return match what.trim() {
                "creatures" => Some(Trait::Protection(Protection::Creatures)),
                "everything" => Some(Trait::Protection(Protection::Everything)),
                color => COLORS
                    .iter()
                    .find(|(n, _)| *n == color)
                    .map(|(_, c)| Trait::Protection(Protection::Color(*c))),
            };
        }
        if let Some(land) = lower.strip_suffix("walk") {
            return LAND_TYPES
                .iter()
                .find(|t| t.to_lowercase() == land)
                .map(|t| Trait::Landwalk((*t).to_string()));
        }
        None
    }

    /// How the game writes it (and the screen translates it).
    pub fn canonical(&self) -> String {
        if let Some((n, _)) = SIMPLE.iter().find(|(_, t)| t == self) {
            return (*n).to_string();
        }
        match self {
            Trait::Toxic(n) => format!("Toxic {n}"),
            Trait::Poisonous(n) => format!("Poisonous {n}"),
            Trait::Afflict(n) => format!("Afflict {n}"),
            Trait::Bushido(n) => format!("Bushido {n}"),
            Trait::Rampage(n) => format!("Rampage {n}"),
            Trait::Annihilator(n) => format!("Annihilator {n}"),
            Trait::Protection(Protection::Creatures) => "Protection from creatures".into(),
            Trait::Protection(Protection::Everything) => "Protection from everything".into(),
            Trait::Protection(Protection::Color(c)) => {
                let name = COLORS
                    .iter()
                    .find(|(_, x)| x == c)
                    .map_or("colorless", |(n, _)| *n);
                format!("Protection from {name}")
            }
            Trait::Landwalk(t) => format!("{t}walk"),
            // The simple ones went out above.
            other => format!("{other:?}"),
        }
    }
}

/// The traits that a list of texts names (what does not parse is left out).
pub fn traits_of_strings<'a>(it: impl IntoIterator<Item = &'a str>) -> BTreeSet<Trait> {
    it.into_iter().filter_map(Trait::parse).collect()
}

/// An effect that a player has on combat: from a permanent of the catalogue (`effects.rs`)
/// or marked by hand on the player (`Player.combat_effects`, `~` = only this turn).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlayerEffect {
    /// All combat damage is prevented (Fog, Holy Day): it matters on whoever has it.
    PreventCombatDamage,
    /// The combat damage that would be dealt to this player.
    PreventCombatDamageToMe,
    /// The damage that would be dealt to this player's creatures.
    NoDamageToMyCreatures,
    /// The damage that would be dealt to this player's attacking creatures (Iroas).
    NoDamageToMyAttackers,
    MyCreaturesCantBlock,
    /// No creature can block (Falter-like, whoever has it).
    CreaturesCantBlock,
    /// Creatures can't attack this player (Blazing Archon): a warning.
    CantBeAttacked,
    /// Attacking this player costs N per creature (Propaganda): a warning.
    AttackTax(u32),
    /// The damage of this player's sources is doubled.
    DoubleDamage,
    TripleDamage,
    /// This player's sources deal N more to an opponent or their permanents (Torbran).
    DamageBonus(u32),
}

const PLAYER_SIMPLE: [(&str, PlayerEffect); 9] = [
    ("Prevent combat damage", PlayerEffect::PreventCombatDamage),
    (
        "Prevent combat damage to me",
        PlayerEffect::PreventCombatDamageToMe,
    ),
    (
        "No damage to my creatures",
        PlayerEffect::NoDamageToMyCreatures,
    ),
    (
        "No damage to my attackers",
        PlayerEffect::NoDamageToMyAttackers,
    ),
    (
        "My creatures can't block",
        PlayerEffect::MyCreaturesCantBlock,
    ),
    ("Creatures can't block", PlayerEffect::CreaturesCantBlock),
    ("Can't be attacked", PlayerEffect::CantBeAttacked),
    ("Double damage", PlayerEffect::DoubleDamage),
    ("Triple damage", PlayerEffect::TripleDamage),
];

impl PlayerEffect {
    pub fn parse(s: &str) -> Option<PlayerEffect> {
        let s = bare(s);
        if let Some((_, e)) = PLAYER_SIMPLE
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(s))
        {
            return Some(e.clone());
        }
        if let Some(n) = number_after(s, "Attack tax") {
            return Some(PlayerEffect::AttackTax(n));
        }
        // "Damage +2 to opponents".
        let lower = s.to_lowercase();
        let n = lower
            .strip_prefix("damage +")?
            .strip_suffix(" to opponents")?
            .trim()
            .parse::<u32>()
            .ok()?;
        (1..=MAX_TRAIT_NUMBER)
            .contains(&n)
            .then_some(PlayerEffect::DamageBonus(n))
    }

    pub fn canonical(&self) -> String {
        if let Some((n, _)) = PLAYER_SIMPLE.iter().find(|(_, e)| e == self) {
            return (*n).to_string();
        }
        match self {
            PlayerEffect::AttackTax(n) => format!("Attack tax {n}"),
            PlayerEffect::DamageBonus(n) => format!("Damage +{n} to opponents"),
            other => format!("{other:?}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_trait() -> Vec<Trait> {
        let mut v: Vec<Trait> = SIMPLE.iter().map(|(_, t)| t.clone()).collect();
        v.extend(NUMBERED.iter().map(|(_, make)| make(MAX_TRAIT_NUMBER)));
        v.extend(
            COLORS
                .iter()
                .map(|(_, c)| Trait::Protection(Protection::Color(*c))),
        );
        v.push(Trait::Protection(Protection::Creatures));
        v.push(Trait::Protection(Protection::Everything));
        v.extend(LAND_TYPES.iter().map(|t| Trait::Landwalk((*t).into())));
        v
    }

    fn every_effect() -> Vec<PlayerEffect> {
        let mut v: Vec<PlayerEffect> = PLAYER_SIMPLE.iter().map(|(_, e)| e.clone()).collect();
        v.push(PlayerEffect::AttackTax(MAX_TRAIT_NUMBER));
        v.push(PlayerEffect::DamageBonus(MAX_TRAIT_NUMBER));
        v
    }

    #[test]
    fn every_canonical_form_reads_back() {
        for t in every_trait() {
            assert_eq!(Trait::parse(&t.canonical()), Some(t.clone()), "{t:?}");
        }
        for e in every_effect() {
            assert_eq!(
                PlayerEffect::parse(&e.canonical()),
                Some(e.clone()),
                "{e:?}"
            );
        }
    }

    #[test]
    fn every_canonical_form_fits_a_temporary_keyword_counter() {
        for t in every_trait() {
            let s = t.canonical();
            assert!(s.chars().count() <= MAX_TRAIT_LENGTH, "{s}");
        }
        for e in every_effect() {
            let s = e.canonical();
            assert!(s.chars().count() <= MAX_TRAIT_LENGTH, "{s}");
        }
    }

    #[test]
    fn reads_what_people_and_scryfall_write() {
        assert_eq!(Trait::parse("~Flying"), Some(Trait::Flying));
        assert_eq!(Trait::parse(" first STRIKE "), Some(Trait::FirstStrike));
        assert_eq!(Trait::parse("toxic 2"), Some(Trait::Toxic(2)));
        assert_eq!(Trait::parse("Toxic"), None);
        assert_eq!(Trait::parse("Toxic 0"), None);
        assert_eq!(
            Trait::parse("Islandwalk"),
            Some(Trait::Landwalk("Island".into()))
        );
        assert_eq!(
            Trait::parse("Protection from red"),
            Some(Trait::Protection(Protection::Color('R')))
        );
        assert_eq!(Trait::parse("Protection from Goblins"), None);
        assert_eq!(Trait::parse("Haste"), None);
        assert_eq!(
            PlayerEffect::parse("~Prevent combat damage"),
            Some(PlayerEffect::PreventCombatDamage)
        );
        assert_eq!(
            PlayerEffect::parse("Damage +2 to opponents"),
            Some(PlayerEffect::DamageBonus(2))
        );
        assert_eq!(
            PlayerEffect::parse("attack tax 2"),
            Some(PlayerEffect::AttackTax(2))
        );
    }
}
