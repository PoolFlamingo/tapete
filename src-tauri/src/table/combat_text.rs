//! **What a card's rules text says about combat**, for the combat assistance
//! (`table_engine::combat`): what it has of its own (`CardInfo.combat_traits`), what it gives to
//! the creature it is attached to (`CardInfo.grants`) and whether it is in the catalogue of
//! global effects (`CardInfo.combat_effect`).
//!
//! Only whole lines are trusted. A line that is nothing but keywords ("Flying, trample") or one
//! where the card speaks of itself ("Arcades can't be blocked.") is its own; "Creatures you
//! control have flying" is not (it gives it to others: the catalogue or a mark by hand). So
//! what fails is "it is not detected", never a strange trait that the card does not have.

use table_engine::combat::effects::effect_key;
use table_engine::combat::traits::Trait;

/// What a card of the table says about combat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CombatText {
    /// One list per face, in canonical form; empty if no face says anything.
    pub traits: Vec<Vec<String>>,
    pub grants: Vec<String>,
    pub effect: Option<String>,
}

/// Without the reminder text in brackets.
pub(super) fn without_reminder(line: &str) -> String {
    let mut out = String::new();
    let mut depth = 0u32;
    for c in line.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.trim().trim_end_matches('.').trim().to_string()
}

/// The marks of a line where the card speaks of itself (after its name).
const OF_ITSELF: [(&str, &str); 8] = [
    ("can't be blocked", "Can't be blocked"),
    ("can't block", "Can't block"),
    ("can block any number of creatures", "Blocks any number"),
    (
        "can block an additional creature each combat",
        "Blocks an additional creature",
    ),
    ("can block only creatures with flying", "Blocks only flyers"),
    (
        "assigns combat damage equal to its toughness rather than its power",
        "Damage by toughness",
    ),
    (
        "can attack as though it didn't have defender",
        "Attacks despite defender",
    ),
    (
        "can't be blocked by more than one creature",
        "Blocked by one at most",
    ),
];

/// Whether a piece of a keyword line is a keyword (ours or one Scryfall lists for the card,
/// "Ward {2}" included).
fn is_keyword(part: &str, scryfall: &[String]) -> bool {
    let lower = part.to_lowercase();
    Trait::parse(part).is_some()
        || scryfall
            .iter()
            .any(|k| !k.is_empty() && lower.starts_with(&k.to_lowercase()))
}

/// The traits a face has of its own: from its keyword lines and from the lines where it speaks
/// of itself (by its name, the short name of a legendary one before the comma, or "this
/// creature").
fn of_a_face(name: &str, text: &str, scryfall: &[String]) -> Vec<String> {
    let mut names: Vec<String> = vec!["this creature".into()];
    let name = name.trim();
    if !name.is_empty() {
        names.push(name.to_lowercase());
        if let Some((short, _)) = name.split_once(',') {
            names.push(short.trim().to_lowercase());
        }
    }
    let mut out: Vec<String> = Vec::new();
    let mut add = |t: Trait| {
        let s = t.canonical();
        if !out.contains(&s) {
            out.push(s);
        }
    };
    for raw in text.lines() {
        let line = without_reminder(raw);
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        if parts.iter().all(|p| is_keyword(p, scryfall)) {
            for p in parts {
                if let Some(t) = Trait::parse(p) {
                    add(t);
                }
            }
            continue;
        }
        let lower = line.to_lowercase();
        for who in &names {
            let Some(rest) = lower.strip_prefix(who.as_str()) else {
                continue;
            };
            let rest = rest.trim();
            if let Some((_, mark)) = OF_ITSELF.iter().find(|(phrase, _)| rest == *phrase) {
                if let Some(t) = Trait::parse(mark) {
                    add(t);
                }
                break;
            }
        }
    }
    out
}

/// What an Aura or Equipment gives to the creature it is attached to: "Equipped creature gets
/// +2/+2 and has trample", "Enchanted creature can't block". Not what depends on something ("as
/// long as", "for each") nor what lasts a turn.
pub fn grants(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |t: Trait| {
        let s = t.canonical();
        if !out.contains(&s) {
            out.push(s);
        }
    };
    for sentence in text.split(['.', '\n']) {
        let s = without_reminder(sentence).to_lowercase();
        if !(s.starts_with("equipped creature") || s.starts_with("enchanted creature")) {
            continue;
        }
        if ["for each", "as long as", "until end of turn", " if "]
            .iter()
            .any(|x| s.contains(x))
        {
            continue;
        }
        if s.contains(" can't block") || s.contains(" can't attack or block") {
            add(Trait::CantBlock);
        }
        if s.contains("must be blocked by all creatures able to block it") {
            add(Trait::MustBeBlocked);
        }
        if s.contains(" can't be blocked") && !s.contains(" except ") {
            add(Trait::CantBeBlocked);
        }
        let list = s
            .split_once(" has ")
            .or_else(|| s.split_once(" gains "))
            .map(|(_, l)| l);
        if let Some(list) = list {
            for piece in list.split([',']).flat_map(|p| p.split(" and ")) {
                let piece = piece.trim().trim_start_matches("and ").trim();
                if let Some(t) = Trait::parse(piece) {
                    add(t);
                }
            }
        }
    }
    out
}

/// What a card says about combat: its faces as `(English name, rules text)`, its whole text
/// (for what it gives when attached), Scryfall's keywords and its English name (for the
/// catalogue).
pub fn combat_text(
    faces: &[(String, String)],
    whole: &str,
    scryfall: &[String],
    english_name: &str,
) -> CombatText {
    let traits: Vec<Vec<String>> = faces
        .iter()
        .map(|(name, text)| of_a_face(name, text, scryfall))
        .collect();
    let traits = if traits.iter().all(Vec::is_empty) {
        Vec::new()
    } else {
        traits
    };
    let effect =
        effect_key(english_name).or_else(|| faces.iter().find_map(|(name, _)| effect_key(name)));
    CombatText {
        traits,
        grants: grants(whole),
        effect,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(name: &str, text: &str, scryfall: &[&str]) -> Vec<String> {
        let k: Vec<String> = scryfall.iter().map(|s| (*s).to_string()).collect();
        of_a_face(name, text, &k)
    }

    // Texts copied from Scryfall's `oracle_text`.

    #[test]
    fn keyword_lines_are_its_own() {
        assert_eq!(
            one(
                "Arcades, the Strategist",
                "Flying, vigilance\nWhenever a creature you control with defender enters, draw a card.\nEach creature you control with defender assigns combat damage equal to its toughness rather than its power and can attack as though it didn't have defender.",
                &["Flying", "Vigilance"],
            ),
            vec!["Flying", "Vigilance"]
        );
        assert_eq!(
            one("Glistener Elf", "Infect (This creature deals damage to creatures in the form of -1/-1 counters and to players in the form of poison counters.)", &["Infect"]),
            vec!["Infect"]
        );
        assert_eq!(
            one("Venerated Rotpriest", "Toxic 1 (Players dealt combat damage by this creature also get a poison counter.)\nWhenever a creature you control becomes the target of a spell, target opponent gets a poison counter.", &["Toxic"]),
            vec!["Toxic 1"]
        );
        // Ward is a keyword (Scryfall lists it) even if combat does not use it.
        assert_eq!(
            one("Someone", "Flying, ward {2}", &["Flying", "Ward"]),
            vec!["Flying"]
        );
    }

    #[test]
    fn what_it_gives_to_others_is_not_its_own() {
        assert!(one("Garruk's Uprising", "When Garruk's Uprising enters, if you control a creature with power 4 or greater, draw a card.\nCreatures you control have trample. (Each of those creatures can deal excess combat damage to the player or planeswalker it's attacking.)\n{1}{G}: Create a 1/1 green Saproling creature token.", &["Trample"]).is_empty());
        assert!(one("Levitation", "Creatures you control have flying.", &[]).is_empty());
        assert!(one(
            "Vampire Nighthawk",
            "{T}: Vampire Nighthawk gains lifelink until end of turn.",
            &[]
        )
        .is_empty());
    }

    #[test]
    fn what_it_says_of_itself() {
        assert_eq!(
            one("Phantom Warrior", "Phantom Warrior can't be blocked.", &[]),
            vec!["Can't be blocked"]
        );
        assert_eq!(
            one("Rakdos, the Showstopper", "Rakdos can't block.", &[]),
            vec!["Can't block"]
        );
        assert_eq!(
            one(
                "Someone",
                "This creature can block an additional creature each combat.",
                &[]
            ),
            vec!["Blocks an additional creature"]
        );
        // With an "except", it is not simply unblockable.
        assert!(one("Someone", "Someone can't be blocked except by Walls.", &[]).is_empty());
    }

    #[test]
    fn each_face_on_its_own() {
        let faces = vec![
            ("Front".to_string(), "Flying".to_string()),
            ("Back".to_string(), "Trample, haste".to_string()),
        ];
        let c = combat_text(
            &faces,
            "Flying\nTrample, haste",
            &["Flying".into(), "Trample".into(), "Haste".into()],
            "Front // Back",
        );
        assert_eq!(
            c.traits,
            vec![vec!["Flying".to_string()], vec!["Trample".to_string()]]
        );
    }

    #[test]
    fn what_auras_and_equipment_give() {
        assert_eq!(
            grants("Equipped creature gets +2/+2 and has trample.\nEquip {2}"),
            vec!["Trample"]
        );
        assert_eq!(
            grants("Enchant creature\nEnchanted creature gets +1/+0 and has flying."),
            vec!["Flying"]
        );
        assert_eq!(
            grants("Enchant creature\nEnchanted creature can't attack or block."),
            vec!["Can't block"]
        );
        assert_eq!(
            grants("Equipped creature gets +1/+1 and has flying, first strike, and lifelink."),
            vec!["Flying", "First strike", "Lifelink"]
        );
        assert!(
            grants("Equipped creature has flying as long as you control an artifact.").is_empty()
        );
        assert!(grants("Creatures you control have flying.").is_empty());
    }

    #[test]
    fn the_catalogue_key_comes_from_the_english_name() {
        let c = combat_text(&[], "", &[], "Arcades, the Strategist");
        assert_eq!(c.effect.as_deref(), Some("Arcades, the Strategist"));
        assert_eq!(combat_text(&[], "", &[], "Grizzly Bears").effect, None);
    }
}
