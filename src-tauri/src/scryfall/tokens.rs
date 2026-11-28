//! **Tokens in Spanish → their name in Scryfall.** Scryfall has almost no tokens in other
//! languages, and tokens are named after their type ("Warrior", "Treasure"). A custom token card in
//! Spanish ("Ficha de criatura — Guerrero") is looked up by the translation of its type.

use crate::commands::identify::normalize;

/// The most common token types (without accents, in lowercase → English).
const TYPES: &[(&str, &str)] = &[
    ("angel", "Angel"),
    ("ardilla", "Squirrel"),
    ("ave", "Bird"),
    ("avatar", "Avatar"),
    ("bestia", "Beast"),
    ("caballero", "Knight"),
    ("caballo", "Horse"),
    ("centauro", "Centaur"),
    ("ciudadano", "Citizen"),
    ("clerigo", "Cleric"),
    ("comida", "Food"),
    ("conejo", "Rabbit"),
    ("constructo", "Construct"),
    ("construccion", "Construct"),
    ("demonio", "Demon"),
    ("dinosaurio", "Dinosaur"),
    ("dragon", "Dragon"),
    ("elefante", "Elephant"),
    ("elemental", "Elemental"),
    ("elfo", "Elf"),
    ("esfinge", "Sphinx"),
    ("espiritu", "Spirit"),
    ("esqueleto", "Skeleton"),
    ("explorador", "Scout"),
    ("fenix", "Phoenix"),
    ("gato", "Cat"),
    ("germen", "Germ"),
    ("gigante", "Giant"),
    ("golem", "Golem"),
    ("goblin", "Goblin"),
    ("grifo", "Griffin"),
    ("guerrero", "Warrior"),
    ("hada", "Faerie"),
    ("hidra", "Hydra"),
    ("hongo", "Fungus"),
    ("humano", "Human"),
    ("ilusion", "Illusion"),
    ("insecto", "Insect"),
    ("lobo", "Wolf"),
    ("mago", "Wizard"),
    ("mapa", "Map"),
    ("minotauro", "Minotaur"),
    ("monje", "Monk"),
    ("murcielago", "Bat"),
    ("ogro", "Ogre"),
    ("oso", "Bear"),
    ("pajaro", "Bird"),
    ("pegaso", "Pegasus"),
    ("perro", "Dog"),
    ("pez", "Fish"),
    ("pirata", "Pirate"),
    ("pista", "Clue"),
    ("planta", "Plant"),
    ("rana", "Frog"),
    ("rata", "Rat"),
    ("rinoceronte", "Rhino"),
    ("sabueso", "Hound"),
    ("sangre", "Blood"),
    ("saprolin", "Saproling"),
    ("serpiente", "Snake"),
    ("servo", "Servo"),
    ("simio", "Ape"),
    ("soldado", "Soldier"),
    ("tesoro", "Treasure"),
    ("tiburon", "Shark"),
    ("toptero", "Thopter"),
    ("trasgo", "Goblin"),
    ("triton", "Merfolk"),
    ("vampiro", "Vampire"),
    ("zombi", "Zombie"),
];

/// The Scryfall name of a token from a word (its type, in Spanish or already in English).
pub fn english_token_name(word: &str) -> Option<String> {
    let n = normalize(word);
    if n.len() < 3 || n.contains(' ') {
        return None;
    }
    if let Some((_, english)) = TYPES.iter().find(|(spanish, _)| *spanish == n) {
        return Some((*english).to_string());
    }
    // Already in English ("Token Creature — Warrior").
    TYPES
        .iter()
        .find(|(_, english)| normalize(english) == n)
        .map(|(_, english)| (*english).to_string())
}

/// The token names deduced from what was read: the last word of the type line ("Ficha de criatura
/// Guerrero" → `Warrior`) and the title.
pub fn candidates<'a>(text_lines: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for l in text_lines {
        let words: Vec<&str> = l
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        let attempt = if words.len() == 1 {
            words.first().copied()
        } else if crate::ocr::mentions_token(l) {
            words.last().copied()
        } else {
            None
        };
        if let Some(english) = attempt.and_then(english_token_name) {
            if !v.contains(&english) {
                v.push(english);
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_token_type() {
        assert_eq!(english_token_name("Guerrero").as_deref(), Some("Warrior"));
        assert_eq!(english_token_name("TESORO").as_deref(), Some("Treasure"));
        assert_eq!(english_token_name("Dragón").as_deref(), Some("Dragon"));
        assert_eq!(english_token_name("Warrior").as_deref(), Some("Warrior"));
        assert_eq!(english_token_name("Copia"), None);
    }

    #[test]
    fn from_read_text() {
        let l: Vec<String> = [
            "GUERRERO",
            "Ficha de criatura Guerrero",
            "Ficha de artefacto -Tesoro",
            "Defendemos Con honor lo que juramos",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
        assert_eq!(candidates(&l), vec!["Warrior", "Treasure"]);
    }
}
