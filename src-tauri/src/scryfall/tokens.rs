//! **Fichas en español → su nombre en Scryfall.** Scryfall casi no tiene
//! fichas en otros idiomas, y las fichas se llaman por su tipo («Warrior»,
//! «Treasure»). Una carta propia de ficha en español («Ficha de criatura —
//! Guerrero») se busca por la traducción de su tipo.

use crate::commands::identify::normalize;

/// Los tipos de ficha más comunes (sin tildes, en minúsculas → inglés).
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

/// El nombre en Scryfall de una ficha a partir de una palabra (su tipo, en
/// español o ya en inglés).
pub fn english_token_name(word: &str) -> Option<String> {
    let n = normalize(word);
    if n.len() < 3 || n.contains(' ') {
        return None;
    }
    if let Some((_, english)) = TYPES.iter().find(|(spanish, _)| *spanish == n) {
        return Some((*english).to_string());
    }
    // Ya en inglés («Token Creature — Warrior»).
    TYPES
        .iter()
        .find(|(_, english)| normalize(english) == n)
        .map(|(_, english)| (*english).to_string())
}

/// Los nombres de ficha que se deducen de lo leído: la última palabra de la
/// línea de tipo («Ficha de criatura Guerrero» → `Warrior`) y el título.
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
