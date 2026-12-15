//! **How much a card threatens**: the weight with which the ghost wants to remove it.
//! Playgroup measures it in real games (how many times each card is removed on
//! arrival); here there is no such data and it is estimated from what the app knows
//! about it (`CardInfo`): the cost, whether it is the commander and its roles
//! (`tapete_core::stats::roles`). Mana rocks and creatures that give mana weigh somewhat
//! less than the others (Playgroup does not remove them; at Pablo's tables, they do).
//! Among lands, only the very strong ones: the legendary ones (Gaea's Cradle, Serra's
//! Sanctum…) and a few more (`STRONG_LANDS`); basic and ordinary ones, never.

use crate::model::{Card, CardInfo};

/// The types of a card's front face.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Types {
    pub creature: bool,
    pub artifact: bool,
    pub enchantment: bool,
    pub planeswalker: bool,
    pub battle: bool,
    pub instant: bool,
    pub sorcery: bool,
    pub land: bool,
    pub basic: bool,
}

pub fn types(info: &CardInfo) -> Types {
    let t = info.kind.as_deref().unwrap_or_default().to_lowercase();
    let front = t.split(" // ").next().unwrap_or_default();
    let has = |p: &str| front.contains(p);
    Types {
        creature: info.is_creature || has("creature"),
        artifact: has("artifact"),
        enchantment: has("enchantment"),
        planeswalker: has("planeswalker"),
        battle: has("battle"),
        instant: has("instant"),
        sorcery: has("sorcery"),
        land: info.is_land || has("land"),
        basic: has("basic"),
    }
}

fn has_keyword(info: &CardInfo, card: Option<&Card>, keyword: &str) -> bool {
    info.keywords
        .iter()
        .any(|k| k.eq_ignore_ascii_case(keyword))
        || card.is_some_and(|c| c.keywords.iter().any(|k| k.eq_ignore_ascii_case(keyword)))
}

/// Hexproof or shroud: it cannot be targeted.
pub fn protected(info: &CardInfo, card: Option<&Card>) -> bool {
    has_keyword(info, card, "Hexproof") || has_keyword(info, card, "Shroud")
}

pub fn indestructible(info: &CardInfo, card: Option<&Card>) -> bool {
    has_keyword(info, card, "Indestructible")
}

/// Lands that are not legendary but get removed anyway (the ones that weigh most in
/// Commander), by their English name.
const STRONG_LANDS: [&str; 14] = [
    "Cabal Coffers",
    "Cabal Stronghold",
    "Field of the Dead",
    "Maze of Ith",
    "Glacial Chasm",
    "Kor Haven",
    "Volrath's Stronghold",
    "Thespian's Stage",
    "Ancient Tomb",
    "Mishra's Workshop",
    "Gemstone Caverns",
    "Homeward Path",
    "Yavimaya, Cradle of Growth",
    "Dark Depths",
];

/// Whether a land is one of those the ghost removes.
pub fn strong_land(info: &CardInfo, name: &str) -> bool {
    let n = name.split(" // ").next().unwrap_or(name).trim();
    info.is_legendary
        || info
            .kind
            .as_deref()
            .is_some_and(|t| t.to_lowercase().contains("legendary"))
        || STRONG_LANDS.iter().any(|t| t.eq_ignore_ascii_case(n))
}

/// A mana rock or a small creature that gives mana: weighs less.
fn only_makes_mana(info: &CardInfo, t: &Types) -> bool {
    info.roles.iter().any(|f| f == "ramp") && (!t.creature || info.cmc() <= 2)
}

/// How much each role multiplies a card's weight.
const BY_ROLE: [(&str, f64); 9] = [
    ("extraTurn", 1.4),
    ("tutor", 1.3),
    ("draw", 1.2),
    ("wipe", 1.2),
    ("anthem", 1.15),
    ("protection", 1.15),
    ("removal", 1.1),
    ("tokens", 1.1),
    ("recursion", 1.1),
];

/// What a strong land weighs.
const LAND_WEIGHT: f64 = 1.5;
/// How much what only gives mana weighs compared with another equal card.
const BY_MANA: f64 = 0.7;

/// A card's weight as a threat: ~0.4 (a cheap rock) to 2.5 (the expensive commander
/// that draws and searches). 0 = never removed (lands that are not strong).
pub fn weight(info: &CardInfo, name: &str, is_token: bool) -> f64 {
    let t = types(info);
    if t.land && !t.creature && !t.artifact {
        return if !t.basic && strong_land(info, name) {
            LAND_WEIGHT
        } else {
            0.0
        };
    }
    let mana_value = f64::from(info.cmc().min(7));
    let mut p = 0.55 + 0.15 * mana_value;
    if info.is_commander {
        p *= 1.7;
    }
    if t.planeswalker {
        p *= 1.2;
    }
    for (f, k) in BY_ROLE {
        if info.roles.iter().any(|x| x == f) {
            p *= k;
        }
    }
    if only_makes_mana(info, &t) {
        p *= BY_MANA;
    }
    if is_token {
        p *= 0.6;
    }
    p.min(2.5)
}

/// A battlefield card's toughness now: the printed one (a number; `*` or `1+*` are not
/// known), with the `+X/+Y`/`-X/-Y` counters and the P/T changes; the fixed one
/// overrides everything. Face down, 2/2. `None` if not known.
pub fn toughness(c: &Card) -> Option<i32> {
    if let Some((_, r)) = c.pt.fixed {
        return Some(r);
    }
    let base = if c.face_down {
        2
    } else {
        c.origin
            .info
            .toughness
            .as_deref()?
            .trim()
            .parse::<i32>()
            .ok()?
    };
    let counters: i32 = c
        .counters
        .iter()
        .filter_map(|(kind, n)| {
            let t = kind.strip_prefix('~').unwrap_or(kind);
            let (_, r) = t.split_once('/')?;
            let sign = match r.chars().next()? {
                '+' => 1,
                '-' => -1,
                _ => return None,
            };
            let v: i32 = r.get(1..)?.parse().ok()?;
            t.starts_with(['+', '-']).then_some(sign * v * n)
        })
        .sum();
    Some(base + counters + c.pt.others.1 + c.pt.until_end_of_turn.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(kind: &str, cmc: u16) -> CardInfo {
        CardInfo {
            kind: Some(kind.into()),
            cmc_tenths: Some(cmc * 10),
            is_creature: kind.contains("Creature"),
            is_land: kind.contains("Land"),
            ..CardInfo::default()
        }
    }

    #[test]
    fn only_strong_lands_among_lands() {
        assert_eq!(
            weight(&info("Basic Land — Forest", 0), "Forest", false),
            0.0
        );
        assert_eq!(weight(&info("Land", 0), "Command Tower", false), 0.0);
        let cradle = CardInfo {
            is_legendary: true,
            ..info("Legendary Land", 0)
        };
        assert!(weight(&cradle, "Gaea's Cradle", false) > 1.0);
        assert!(weight(&info("Land", 0), "Cabal Coffers", false) > 1.0);
        // A basic legendary one (Snow-Covered…) no: only the strong ones.
        let basic = CardInfo {
            is_legendary: true,
            ..info("Legendary Basic Land — Forest", 0)
        };
        assert_eq!(weight(&basic, "Forest", false), 0.0);
    }

    #[test]
    fn mana_rocks_and_elves_weigh_less_but_get_removed() {
        let mana_rock = CardInfo {
            roles: vec!["ramp".into()],
            ..info("Artifact", 2)
        };
        let elf = CardInfo {
            roles: vec!["ramp".into()],
            ..info("Creature — Elf Druid", 1)
        };
        let artifact = weight(&info("Artifact", 2), "Otro", false);
        assert!(weight(&mana_rock, "Sol Ring", false) > 0.0);
        assert!(weight(&mana_rock, "Sol Ring", false) < artifact);
        assert!(weight(&elf, "Llanowar Elves", false) > 0.0);
    }

    #[test]
    fn commander_and_roles_weigh_more() {
        let bear = weight(&info("Creature — Bear", 2), "Oso", false);
        let boss = CardInfo {
            is_commander: true,
            roles: vec!["draw".into(), "tutor".into()],
            ..info("Legendary Creature — Human", 4)
        };
        assert!(weight(&boss, "Jefe", false) > 2.0 * bear);
        assert!(weight(&info("Creature — Bear", 2), "Oso", true) < bear);
        assert!(weight(&boss, "Jefe", false) <= 2.5);
    }

    #[test]
    fn types_come_from_the_front_face() {
        let mdfc = CardInfo {
            is_land: false,
            ..info("Creature — Human // Land", 2)
        };
        let t = types(&mdfc);
        assert!(t.creature && !t.land);
        assert!(types(&info("Artifact Creature — Golem", 3)).artifact);
    }
}
