//! **From Scryfall data to the card text**: replacing the original name with
//! the themed one in the rules, the effective text of each face and the
//! automatic footer numbering. All pure.

use super::model::{CardData, CardDesign, DesignLang};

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

/// How many times `wanted` is in `text` as a whole word.
fn count_word(text: &str, wanted: &str) -> usize {
    word_positions(text, wanted).count()
}

/// Where `wanted` starts in `text`, only as a whole word.
fn word_positions<'a>(text: &'a str, wanted: &'a str) -> impl Iterator<Item = usize> + 'a {
    text.match_indices(wanted)
        .filter(move |(i, _)| {
            !wanted.is_empty()
                && !text[..*i].chars().next_back().is_some_and(is_word_char)
                && !text[i + wanted.len()..]
                    .chars()
                    .next()
                    .is_some_and(is_word_char)
        })
        .map(|(i, _)| i)
}

/// An original name in the text and what takes its place.
struct Rename<'a> {
    original: &'a str,
    /// The themed name of the face it names (never empty).
    own: &'a str,
    /// Which face it names.
    face: usize,
}

/// Replaces each original name in `text` with the themed one of **its** face: first the
/// full ones and then their short forms (with the short form of the themed one,
/// if it has one). It is what Pablo does: "Si Veldanava, Dragón de la Creación
/// fuera a ir a un cementerio…". `known` are all the original names of the card with
/// their face, also those of faces without a themed name; if two faces share a name, the
/// first of `renames` wins.
fn substitute_names(
    text: &str,
    renames: &[Rename],
    known: &[(usize, &str)],
    spanish: bool,
) -> String {
    // Intermediate markers so that a name already placed is not touched again.
    const MARK: char = '\u{E000}';
    let full_mark = |i: usize| format!("{MARK}{i}f{MARK}");
    let short_mark = |i: usize| format!("{MARK}{i}s{MARK}");
    // The longest first, so as not to split "Arcades, the Strategist" when
    // changing "Arcades".
    let mut order: Vec<usize> = (0..renames.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(renames[i].original.len()));
    let mut t = text.to_string();
    for &i in &order {
        t = replace_word(&t, renames[i].original, &full_mark(i));
    }
    if spanish {
        for i in 0..renames.len() {
            t = drop_articles(&t, &full_mark(i));
        }
    }
    for (i, r) in renames.iter().enumerate() {
        let Some(short) = short_name(r.original) else {
            continue;
        };
        // "Itlimoc" (from "Itlimoc, Cradle of the Sun") is also a piece of the name of the
        // other face, "Growing Rites of Itlimoc": changing it would leave half a name.
        let piece_of_another = known.iter().any(|(face, name)| {
            *face != r.face && short_name(name) != Some(short) && count_word(name, short) > 0
        });
        if !piece_of_another {
            t = replace_word(&t, short, &short_mark(i));
        }
    }
    for (i, r) in renames.iter().enumerate() {
        t = t
            .replace(&full_mark(i), r.own)
            .replace(&short_mark(i), short_name(r.own).unwrap_or(r.own));
    }
    t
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

/// The words before `at` in its sentence, from the nearest to the farthest.
fn words_before(line: &str, at: usize) -> Vec<&str> {
    line[..at]
        .split_whitespace()
        .rev()
        .take_while(|w| !w.ends_with(['.', ':', '!', '?', '•', '—']))
        .collect()
}

/// The name a face has in the rules in `lang` when the printed one does not say it: Scryfall
/// gives some printings the English name with the rules translated ("Growing Rites of Itlimoc"
/// and "transforma los Ritos de crecimiento de Itlimoc"). It is deduced from the text only if
/// there is no doubt: a proper word of the name appears as many times as the whole name in
/// English, and comparing those times shows where the name starts and ends. Otherwise, `None`.
fn deduced_name(card: &CardData, face: usize, lang: DesignLang) -> Option<String> {
    let f = card.faces.get(face)?;
    let name = f.name.as_str();
    if lang == DesignLang::En || f.printed_name(lang).is_some_and(|n| n != name) {
        return None;
    }
    let lines: Vec<&str> = card
        .faces
        .iter()
        .flat_map(|f| f.rules.get(lang).lines())
        .collect();
    let times: usize = card
        .faces
        .iter()
        .map(|f| count_word(&f.rules.en, name))
        .sum();
    if times < 2 || lines.iter().any(|l| count_word(l, name) > 0) {
        return None;
    }
    let (anchor, places) = name
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| w.chars().count() >= 4 && w.chars().next().is_some_and(char::is_uppercase))
        .find_map(|w| {
            let places: Vec<(&str, usize)> = lines
                .iter()
                .flat_map(|l| word_positions(l, w).map(move |i| (*l, i)))
                .collect();
            (places.len() == times).then_some((w, places))
        })?;
    // It ends at that word: something other than a space follows it, or different words.
    let after: Vec<&str> = places.iter().map(|(l, i)| &l[i + anchor.len()..]).collect();
    let next = |s: &str| s.split_whitespace().next().map(str::to_string);
    let ends = after.iter().any(|a| !a.starts_with(' '))
        || after.iter().any(|a| next(a) != next(after[0]));
    // And it starts within what is the same every time.
    let before: Vec<Vec<&str>> = places.iter().map(|(l, i)| words_before(l, *i)).collect();
    let common = (0..)
        .take_while(|&k| {
            before[0].get(k).is_some() && before.iter().all(|b| b.get(k) == before[0].get(k))
        })
        .count();
    if !ends || before.iter().all(|b| b.len() == common) {
        return None;
    }
    let mut words: Vec<&str> = before[0][..common]
        .iter()
        .rev()
        .copied()
        .skip_while(|w| !w.chars().next().is_some_and(char::is_uppercase))
        .collect();
    if words.is_empty() {
        return None;
    }
    words.push(anchor);
    Some(words.join(" "))
}

/// The original names of the card in a language, each with its face: the English one, the one
/// printed in that language and, if that one is wrong, the one deduced from the rules.
/// Those of `face` go first.
fn original_names(card: &CardData, face: usize, lang: DesignLang) -> Vec<(usize, String)> {
    let mut v: Vec<(usize, String)> = Vec::new();
    let others = (0..card.faces.len()).filter(|i| *i != face);
    for i in std::iter::once(face).chain(others) {
        let Some(f) = card.faces.get(i) else {
            continue;
        };
        let names = [
            Some(f.name.clone()),
            f.printed_name(lang).map(str::to_string),
            deduced_name(card, i, lang),
        ];
        for n in names.into_iter().flatten() {
            let n = n.trim();
            if !n.is_empty() && !v.iter().any(|(_, x)| x == n) {
                v.push((i, n.to_string()));
            }
        }
    }
    v
}

/// The rules of a face before changing the names: the handwritten ones or Scryfall's.
fn base_rules(d: &CardDesign, face: usize, lang: DesignLang) -> &str {
    d.faces
        .get(face)
        .and_then(|f| f.texts(lang).rules_override.as_deref())
        .or_else(|| d.card.faces.get(face).map(|f| f.rules.get(lang).as_str()))
        .unwrap_or("")
}

/// Whether the rules of some face name another one, or have a deduced name. Until 4.2.13
/// those came out with the wrong name: only they are repainted (see `effective::fingerprint`).
pub fn names_depend_on_face(d: &CardDesign, lang: DesignLang) -> bool {
    (0..d.card.faces.len()).any(|face| {
        let rules = base_rules(d, face, lang);
        deduced_name(&d.card, face, lang).is_some()
            || original_names(&d.card, face, lang)
                .iter()
                .filter(|(i, _)| *i != face)
                .any(|(_, n)| {
                    count_word(rules, n) > 0
                        || short_name(n).is_some_and(|s| count_word(rules, s) > 0)
                })
    })
}

/// The rules text that gets painted: the handwritten one if there is one; if not,
/// Scryfall's with the themed names substituted, each face's with its own.
pub fn effective_rules(d: &CardDesign, face: usize, lang: DesignLang) -> String {
    if d.card.faces.get(face).is_none() {
        return String::new();
    }
    // Manual rules take precedence, but the original name is still changed to
    // the custom one (the suggested translation leaves it with the original).
    let base = base_rules(d, face, lang);
    let names = original_names(&d.card, face, lang);
    let known: Vec<(usize, &str)> = names.iter().map(|(i, n)| (*i, n.as_str())).collect();
    // A face without a themed name keeps the original one.
    let renames: Vec<Rename> = known
        .iter()
        .filter_map(|&(i, original)| {
            let own = d.faces.get(i)?.texts(lang).name.trim();
            (!own.is_empty()).then_some(Rename {
                original,
                own,
                face: i,
            })
        })
        .collect();
    substitute_names(base, &renames, &known, lang == DesignLang::Es)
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
    use crate::design::model::{ByLang, FaceData, FaceTexts};

    /// A single face with several original names.
    fn substitute_name(text: &str, originals: &[&str], own: &str, spanish: bool) -> String {
        let known: Vec<(usize, &str)> = originals.iter().map(|o| (0, *o)).collect();
        let renames: Vec<Rename> = originals
            .iter()
            .filter(|_| !own.trim().is_empty())
            .map(|original| Rename {
                original,
                own,
                face: 0,
            })
            .collect();
        substitute_names(text, &renames, &known, spanish)
    }

    /// A double-faced design with its rules in Spanish and English and its themed names.
    fn two_faces(
        names: [(&str, &str); 2],
        es: [&str; 2],
        en: [&str; 2],
        own: [&str; 2],
    ) -> CardDesign {
        let mut d = crate::design::model::tests::test_design();
        d.card.faces = (0..2)
            .map(|i| FaceData {
                name: names[i].0.into(),
                printed_name_es: Some(names[i].1.into()),
                rules: ByLang {
                    es: es[i].into(),
                    en: en[i].into(),
                    others: Default::default(),
                },
                ..FaceData::default()
            })
            .collect();
        for (f, own) in d.faces.iter_mut().zip(own) {
            f.texts.es = FaceTexts {
                name: own.into(),
                ..FaceTexts::default()
            };
            f.texts.en = f.texts.es.clone();
        }
        d
    }

    const ITLIMOC_ES: [&str; 2] = [
        "Cuando los Ritos de crecimiento de Itlimoc entren al campo de batalla, mira las cuatro primeras cartas de tu biblioteca.\nAl comienzo de tu paso final, si controlas cuatro o más criaturas, transforma los Ritos de crecimiento de Itlimoc.",
        "(Se transforma de los Ritos de crecimiento de Itlimoc.)\n{T}: Agrega {G}.",
    ];
    const ITLIMOC_EN: [&str; 2] = [
        "When Growing Rites of Itlimoc enters, look at the top four cards of your library.\nAt the beginning of your end step, if you control four or more creatures, transform Growing Rites of Itlimoc.",
        "(Transforms from Growing Rites of Itlimoc.)\n{T}: Add {G}.",
    ];

    /// LCI 188 in Spanish: Scryfall gives the English names with the rules translated.
    fn itlimoc(own: [&str; 2]) -> CardDesign {
        two_faces(
            [
                ("Growing Rites of Itlimoc", "Growing Rites of Itlimoc"),
                ("Itlimoc, Cradle of the Sun", "Itlimoc, Cradle of the Sun"),
            ],
            ITLIMOC_ES,
            ITLIMOC_EN,
            own,
        )
    }

    #[test]
    fn printed_name_left_in_english_is_deduced_from_the_rules() {
        let d = itlimoc(["Rito de las Dríades", "Árbol Sagrado"]);
        assert_eq!(
            deduced_name(&d.card, 0, DesignLang::Es).as_deref(),
            Some("Ritos de crecimiento de Itlimoc")
        );
        assert_eq!(deduced_name(&d.card, 1, DesignLang::Es), None);
        assert_eq!(deduced_name(&d.card, 0, DesignLang::En), None);
        assert_eq!(
            effective_rules(&d, 0, DesignLang::Es),
            "Cuando Rito de las Dríades entren al campo de batalla, mira las cuatro primeras cartas de tu biblioteca.\nAl comienzo de tu paso final, si controlas cuatro o más criaturas, transforma Rito de las Dríades."
        );
        assert!(names_depend_on_face(&d, DesignLang::Es));
    }

    #[test]
    fn each_name_takes_the_themed_one_of_its_face() {
        let d = itlimoc(["Rito de las Dríades", "Árbol Sagrado"]);
        assert!(effective_rules(&d, 1, DesignLang::Es)
            .starts_with("(Se transforma de Rito de las Dríades.)"));
        assert!(effective_rules(&d, 1, DesignLang::En)
            .starts_with("(Transforms from Rito de las Dríades.)"));
        // The other face without a themed name keeps the original, not this one's.
        let d = itlimoc(["", "Árbol Sagrado"]);
        assert_eq!(effective_rules(&d, 1, DesignLang::Es), ITLIMOC_ES[1]);
        assert_eq!(effective_rules(&d, 1, DesignLang::En), ITLIMOC_EN[1]);
    }

    #[test]
    fn name_that_cannot_be_deduced_is_left_whole() {
        // Named only once: there is nothing to compare, and half a name is never changed.
        let mut d = itlimoc(["Rito de las Dríades", "Árbol Sagrado"]);
        d.card.faces[0].rules.es = "Transforma los Ritos de crecimiento de Itlimoc.".into();
        d.card.faces[0].rules.en = "Transform Growing Rites of Itlimoc.".into();
        d.card.faces[1].rules = ByLang::default();
        assert_eq!(deduced_name(&d.card, 0, DesignLang::Es), None);
        assert_eq!(
            effective_rules(&d, 0, DesignLang::Es),
            "Transforma los Ritos de crecimiento de Itlimoc."
        );
        // The same sentence start every time: it is not known where the name starts.
        d.card.faces[0].rules.es =
            "Siempre que Ritos de Itlimoc ataquen, roba.\nSiempre que Ritos de Itlimoc mueran, roba.".into();
        d.card.faces[0].rules.en =
            "Whenever Growing Rites of Itlimoc attacks, draw.\nWhenever Growing Rites of Itlimoc dies, draw.".into();
        assert_eq!(deduced_name(&d.card, 0, DesignLang::Es), None);
    }

    #[test]
    fn faces_with_the_same_short_name_use_their_own() {
        let d = two_faces(
            [
                ("Nicol Bolas, the Ravager", "Nicol Bolas, el devastador"),
                ("Nicol Bolas, the Arisen", "Nicol Bolas, el resurgido"),
            ],
            [
                "Exilia a Nicol Bolas, el devastador. Nicol Bolas vuela.",
                "Nicol Bolas gana.",
            ],
            ["", ""],
            ["Milim, la Destructora", "Rimuru, el Slime"],
        );
        assert_eq!(
            effective_rules(&d, 0, DesignLang::Es),
            "Exilia a Milim, la Destructora. Milim vuela."
        );
        assert_eq!(effective_rules(&d, 1, DesignLang::Es), "Rimuru gana.");
    }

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
