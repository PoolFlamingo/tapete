//! **From Scryfall data to the card text**: replacing the original name with
//! the themed one in the rules, the effective text of each face and the
//! automatic footer numbering. All pure.

use super::model::{CardData, CardDesign, DesignLang, FaceData};

/// The short form of a name: what comes before the comma ("Arcades" in
/// "Arcades, the Strategist"). `None` if it has no comma or ends up too short.
pub fn short_name(name: &str) -> Option<&str> {
    let (short, _) = name.split_once(',')?;
    let short = short.trim();
    (short.chars().count() >= 3).then_some(short)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\'' || c == '’'
}

/// Changes `wanted` to `replacement` only as a whole word (not inside another).
fn replace_word(text: &str, wanted: &str, replacement: &str) -> String {
    if wanted.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(wanted) {
        let before = rest[..i].chars().next_back();
        let after = rest[i + wanted.len()..].chars().next();
        let whole = !before.is_some_and(is_word_char) && !after.is_some_and(is_word_char);
        out.push_str(&rest[..i]);
        out.push_str(if whole { replacement } else { wanted });
        rest = &rest[i + wanted.len()..];
    }
    out.push_str(rest);
    out
}

/// Replaces the original names in `text` with the themed one: first the
/// full ones and then their short forms (with the short form of the themed one,
/// if it has one). It is what Pablo does: "Si Veldanava, Dragón de la Creación
/// fuera a ir a un cementerio…".
pub fn substitute_name(text: &str, originals: &[&str], own: &str, spanish: bool) -> String {
    let own = own.trim();
    if own.is_empty() {
        return text.to_string();
    }
    // The longest first, so as not to split "Arcades, the Strategist" when
    // changing "Arcades".
    let mut full_names: Vec<&str> = originals
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    full_names.sort_by_key(|s| std::cmp::Reverse(s.len()));
    full_names.dedup();
    // Intermediate markers so that a name already placed is not touched again.
    const MARK: char = '\u{E000}';
    let mut t = text.to_string();
    for o in &full_names {
        t = replace_word(&t, o, &format!("{MARK}0{MARK}"));
    }
    if spanish {
        t = drop_articles(&t, &format!("{MARK}0{MARK}"));
    }
    let own_short = short_name(own).unwrap_or(own);
    for o in &full_names {
        if let Some(c) = short_name(o) {
            t = replace_word(&t, c, &format!("{MARK}1{MARK}"));
        }
    }
    t.replace(&format!("{MARK}0{MARK}"), own)
        .replace(&format!("{MARK}1{MARK}"), own_short)
}

/// In Spanish, the printed text puts an article before names that are not
/// a person's ("sacrificar la Llave de plata lunar"). With a themed
/// name (almost always a character's) it is superfluous: "del" becomes "de", "al"
/// becomes "a" and "el/la/los/las" are removed. As Pablo does: "sacrificar a Zegion".
fn drop_articles(text: &str, mark: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(mark) {
        let before = &rest[..i];
        let trimmed = before.trim_end_matches(' ');
        let word_start = trimmed.rfind(|c: char| !c.is_alphabetic()).map_or(0, |p| {
            p + trimmed[p..].chars().next().map_or(1, char::len_utf8)
        });
        let word = &trimmed[word_start..];
        let has_space = trimmed.len() < before.len();
        let change = if has_space {
            match word.to_lowercase().as_str() {
                "del" => Some("de "),
                "al" => Some("a "),
                "el" | "la" | "los" | "las" => Some(""),
                _ => None,
            }
        } else {
            None
        };
        match change {
            Some(replacement) => {
                out.push_str(&trimmed[..word_start]);
                // Capitalized if the article started a sentence.
                let upper = word.chars().next().is_some_and(char::is_uppercase);
                if upper && !replacement.is_empty() {
                    let mut c = replacement.chars();
                    if let Some(p) = c.next() {
                        out.extend(p.to_uppercase());
                        out.push_str(c.as_str());
                    }
                } else {
                    out.push_str(replacement);
                }
            }
            None => out.push_str(before),
        }
        out.push_str(mark);
        rest = &rest[i + mark.len()..];
    }
    out.push_str(rest);
    out
}

/// The original names of a face in a language: the face's, the whole
/// card's ("Dusk // Dawn") and the one printed in that language.
fn original_names<'a>(card: &'a CardData, face: &'a FaceData, lang: DesignLang) -> Vec<&'a str> {
    let mut v = vec![face.name.as_str()];
    for f in &card.faces {
        v.push(f.name.as_str());
        if let Some(n) = f.printed_name(lang) {
            v.push(n);
        }
    }
    v
}

/// The rules text that gets painted: the handwritten one if there is one; if not,
/// Scryfall's with the themed name substituted.
pub fn effective_rules(d: &CardDesign, face: usize, lang: DesignLang) -> String {
    let Some(data) = d.card.faces.get(face) else {
        return String::new();
    };
    let texts = d.faces.get(face).map(|f| f.texts(lang));
    // Manual rules take precedence, but the original name is still changed to
    // the custom one (the suggested translation leaves it with the original).
    let base = texts
        .and_then(|t| t.rules_override.as_ref())
        .unwrap_or_else(|| data.rules.get(lang));
    let own = texts.map(|t| t.name.as_str()).unwrap_or("");
    substitute_name(
        base,
        &original_names(&d.card, data, lang),
        own,
        lang == DesignLang::Es,
    )
}

/// The name that gets painted: the themed one, or the original if there is none yet.
pub fn effective_name(d: &CardDesign, face: usize, lang: DesignLang) -> String {
    let own = d
        .faces
        .get(face)
        .map(|f| f.texts(lang).name.trim())
        .unwrap_or("");
    if !own.is_empty() {
        return own.to_string();
    }
    let Some(data) = d.card.faces.get(face) else {
        return String::new();
    };
    data.printed_name(lang)
        .map_or_else(|| data.name.clone(), str::to_string)
}

/// The original name that goes in the ribbon or in the footer: the English one of
/// the whole card ("Arcades, the Strategist", "Dusk // Dawn").
pub fn original_name_of(card: &CardData) -> String {
    card.faces
        .iter()
        .map(|f| f.name.as_str())
        .collect::<Vec<_>>()
        .join(" // ")
}

/// The next free footer number: `0001…` for cards and `T001…` for
/// tokens, above the highest one already in the deck.
pub fn next_number<'a>(used: impl IntoIterator<Item = &'a str>, token: bool) -> String {
    let max = used
        .into_iter()
        .filter_map(|n| {
            let n = n.trim();
            let (is_token, digits) = match n.strip_prefix('T') {
                Some(r) => (true, r),
                None => (false, n),
            };
            (is_token == token)
                .then(|| digits.parse::<u32>().ok())
                .flatten()
        })
        .max()
        .unwrap_or(0);
    number(max + 1, token)
}

/// A footer number with its format.
pub fn number(n: u32, token: bool) -> String {
    if token {
        format!("T{n:03}")
    } else {
        format!("{n:04}")
    }
}

/// (type in English, Spanish, feminine?)
const TYPES: [(&str, &str, bool); 11] = [
    ("Land", "Tierra", true),
    ("Creature", "Criatura", true),
    ("Artifact", "Artefacto", false),
    ("Enchantment", "Encantamiento", false),
    ("Instant", "Instantáneo", false),
    ("Sorcery", "Conjuro", false),
    ("Planeswalker", "Planeswalker", false),
    ("Battle", "Batalla", true),
    ("Plane", "Plano", false),
    ("Phenomenon", "Fenómeno", false),
    ("Scheme", "Maquinación", true),
];

/// The subtypes known without network (the ones Scryfall does not usually leave
/// blank are not needed: creature ones are too many).
const SUBTYPES: [(&str, &str); 19] = [
    ("Plains", "Llanura"),
    ("Island", "Isla"),
    ("Swamp", "Pantano"),
    ("Mountain", "Montaña"),
    ("Forest", "Bosque"),
    ("Equipment", "Equipo"),
    ("Vehicle", "Vehículo"),
    ("Treasure", "Tesoro"),
    ("Clue", "Pista"),
    ("Food", "Comida"),
    ("Blood", "Sangre"),
    ("Gold", "Oro"),
    ("Aura", "Aura"),
    ("Saga", "Saga"),
    ("Class", "Clase"),
    ("Curse", "Maldición"),
    ("Shrine", "Santuario"),
    ("Lesson", "Lección"),
    ("Trap", "Trampa"),
];

/// The Spanish type line of an English one, without network: a single card
/// type (with "Basic" or "Legendary"); unknown subtypes (creature
/// ones) are left in English. `None` if the types are unknown (tokens,
/// mixed types): there what Scryfall printed prevails. It avoids "Land"
/// showing up on a card in Spanish.
pub fn spanish_type_line(en: &str) -> Option<String> {
    let (types, subtypes) = match en.split_once('—') {
        Some((a, b)) => (a.trim(), Some(b.trim())),
        None => (en.trim(), None),
    };
    let mut basic = false;
    let mut legendary = false;
    let mut card_type = None;
    for p in types.split_whitespace() {
        match p {
            "Basic" => basic = true,
            "Legendary" => legendary = true,
            _ => {
                let t = TYPES.iter().find(|t| t.0 == p)?;
                if card_type.replace(t).is_some() {
                    return None;
                }
            }
        }
    }
    let (_, name, feminine) = card_type?;
    if basic && *name != "Tierra" {
        return None;
    }
    let mut r = name.to_string();
    if basic {
        r.push_str(" básica");
    }
    if legendary {
        r.push_str(if *feminine {
            " legendaria"
        } else {
            " legendario"
        });
    }
    if let Some(sub) = subtypes {
        let words: Vec<&str> = sub.split_whitespace().collect();
        if words.is_empty() {
            return None;
        }
        // An unknown subtype (almost all creature ones) stays as it
        // comes: better "Criatura — Eldrazi" than the whole line in English.
        let es: Vec<&str> = words
            .iter()
            .map(|p| SUBTYPES.iter().find(|s| s.0 == *p).map_or(*p, |s| s.1))
            .collect();
        r.push_str(" — ");
        r.push_str(&es.join(" "));
    }
    Some(r)
}

/// The type line in `lang` of an English one, without network (`None` if it is
/// not known, and in English). Spanish with its grammar; the others, with the
/// phrases of `language_types`.
pub fn translated_type_line(en: &str, lang: DesignLang) -> Option<String> {
    match lang {
        DesignLang::Es => super::language_types::type_line_in(en, DesignLang::Es)
            .or_else(|| spanish_type_line(en)),
        DesignLang::En => None,
        l => super::language_types::type_line_in(en, l),
    }
}

/// Fills in the type in `lang` of the faces that have it in English (designs
/// saved before knowing how to translate it). Returns whether anything changed.
pub fn fix_types(card: &mut CardData, lang: DesignLang) -> bool {
    let mut change = false;
    for f in &mut card.faces {
        if !f.type_line.has(lang) {
            continue;
        }
        let current = f.type_line.get(lang);
        if current.is_empty() || *current != f.type_line.en {
            continue;
        }
        if let Some(t) =
            translated_type_line(&f.type_line.en, lang).filter(|t| *t != f.type_line.en)
        {
            *f.type_line.get_mut(lang) = t;
            change = true;
        }
    }
    change
}

/// `fix_types` in Spanish.
pub fn fix_spanish_types(card: &mut CardData) -> bool {
    fix_types(card, DesignLang::Es)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::model::{ByLang, FaceTexts};

    #[test]
    fn types_without_network() {
        let t = |s| spanish_type_line(s).unwrap();
        assert_eq!(t("Land"), "Tierra");
        assert_eq!(t("Legendary Land"), "Tierra legendaria");
        assert_eq!(t("Basic Land — Island"), "Tierra básica — Isla");
        assert_eq!(
            t("Legendary Artifact — Equipment"),
            "Artefacto legendario — Equipo"
        );
        assert_eq!(t("Instant"), "Instantáneo");
        assert_eq!(t("Creature — Eldrazi"), "Criatura — Eldrazi");
        assert_eq!(
            t("Legendary Creature — Elf Druid"),
            "Criatura legendaria — Elf Druid"
        );
        assert_eq!(spanish_type_line("Artifact Creature"), None);
        assert_eq!(spanish_type_line("Token Creature — Bird"), None);
    }

    #[test]
    fn mixed_and_creature_types_come_from_printed() {
        let t = |s| translated_type_line(s, DesignLang::Es).unwrap();
        assert_eq!(t("Creature — Eldrazi"), "Criatura — Eldrazi");
        assert_eq!(
            t("Legendary Artifact Creature — Golem"),
            "Criatura artefacto legendaria — Gólem"
        );
        assert_eq!(t("Kindred Instant"), "Instantáneo tribal");
        assert_eq!(t("Creature — Elf Druid"), "Criatura — Elfo Druida");
        assert_eq!(t("Basic Land — Forest"), "Tierra básica — Bosque");
        // A subtype that no card has on its own stays in English.
        assert_eq!(t("Creature — Xyzzy"), "Criatura — Xyzzy");
    }

    #[test]
    fn fixes_types_saved_in_english() {
        let mut c = crate::design::model::tests::test_design().card;
        c.faces[0].type_line = ByLang {
            es: "Land".into(),
            en: "Land".into(),
            others: Default::default(),
        };
        assert!(fix_spanish_types(&mut c));
        assert_eq!(c.faces[0].type_line.es, "Tierra");
        assert!(!fix_spanish_types(&mut c));
    }

    #[test]
    fn progenitus_in_spanish_is_replaced_twice() {
        let t = "Protección contra todo.\nSi Progenitus fuera a ir a un cementerio desde cualquier lugar, revela a Progenitus y barájalo en la biblioteca de su propietario en su lugar.";
        let r = substitute_name(t, &["Progenitus"], "Veldanava, Dragón de la Creación", true);
        assert_eq!(r.matches("Veldanava, Dragón de la Creación").count(), 2);
        assert!(!r.contains("Progenitus"));
    }

    #[test]
    fn lone_arcades_uses_the_short_form() {
        let t = "Arcades, the Strategist enters. Whenever Arcades attacks, draw.";
        let r = substitute_name(
            t,
            &["Arcades, the Strategist"],
            "Milim, Señora Demonio Dragonoide",
            false,
        );
        assert_eq!(
            r,
            "Milim, Señora Demonio Dragonoide enters. Whenever Milim attacks, draw."
        );
        // Without a comma in the custom one, the short form is the whole name.
        let r = substitute_name(
            "Whenever Arcades attacks",
            &["Arcades, the Strategist"],
            "Milim",
            false,
        );
        assert_eq!(r, "Whenever Milim attacks");
    }

    #[test]
    fn only_whole_words_and_no_name_changes_nothing() {
        let r = substitute_name("Ira de Ira", &["Ira"], "Furia", false);
        assert_eq!(r, "Furia de Furia");
        assert_eq!(
            substitute_name("Iracundo", &["Ira"], "Furia", false),
            "Iracundo"
        );
        assert_eq!(substitute_name("Ira", &["Ira"], "  ", false), "Ira");
    }

    #[test]
    fn spanish_drops_the_articles() {
        let n = ["Llave de plata lunar"];
        let z = "Zegion, General Insecto";
        assert_eq!(
            substitute_name(
                "{1}, {T}, sacrificar la Llave de plata lunar: Busca.",
                &n,
                z,
                true
            ),
            "{1}, {T}, sacrificar Zegion, General Insecto: Busca."
        );
        assert_eq!(
            substitute_name("La Llave de plata lunar entra. Gira del Llave de plata lunar al Llave de plata lunar.", &n, "Zegion", true),
            "Zegion entra. Gira de Zegion a Zegion."
        );
        // "dela" is not an article; and in English nothing is touched.
        assert_eq!(
            substitute_name("sacrificar the Llave de plata lunar", &n, "Zegion", false),
            "sacrificar the Zegion"
        );
    }

    #[test]
    fn dusk_dawn_each_face_keeps_its_text() {
        let face = |n: &str, es: &str, rules: &str| FaceData {
            name: n.into(),
            printed_name_es: Some(es.into()),
            rules: ByLang {
                es: rules.into(),
                en: String::new(),
                others: Default::default(),
            },
            ..FaceData::default()
        };
        let mut d = crate::design::model::tests::test_design();
        d.card.faces = vec![
            face("Dusk", "Ocaso", "Destruye todas las criaturas con fuerza de 3 o más."),
            face(
                "Dawn",
                "Alba",
                "Secuela. (Lanza este hechizo solo desde tu cementerio. Luego exílialo.)\nRegresa a Alba a tu mano.",
            ),
        ];
        d.faces[1].texts.es = FaceTexts {
            name: "Amanecer de Ciel".into(),
            ..FaceTexts::default()
        };
        let r = effective_rules(&d, 1, DesignLang::Es);
        assert!(r.starts_with("Secuela."));
        assert!(r.contains("Regresa a Amanecer de Ciel a tu mano."));
        assert_eq!(original_name_of(&d.card), "Dusk // Dawn");
        // Manual rules take precedence.
        d.faces[1].texts.es.rules_override = Some("A mano.".into());
        assert_eq!(effective_rules(&d, 1, DesignLang::Es), "A mano.");
        // ...but the original name is also changed in them.
        d.faces[1].texts.es.rules_override = Some("Regresa a Alba a tu mano.".into());
        assert_eq!(
            effective_rules(&d, 1, DesignLang::Es),
            "Regresa a Amanecer de Ciel a tu mano."
        );
        // Without a themed name, the printed one.
        d.faces[0].texts.es.name.clear();
        assert_eq!(effective_name(&d, 0, DesignLang::Es), "Ocaso");
        assert_eq!(effective_name(&d, 0, DesignLang::En), "Dusk");
    }

    #[test]
    fn footer_numbering() {
        assert_eq!(next_number([], false), "0001");
        assert_eq!(next_number(["0001", "0003", "T001"], false), "0004");
        assert_eq!(next_number(["0001", "T001", "T002"], true), "T003");
        assert_eq!(next_number(["raro", "0002"], false), "0003");
    }
}
