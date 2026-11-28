//! **The original name of a custom card, wherever it is.** Each author puts it their own way: under
//! the title, in the footer on the left or on the right, after the artist ("NEO • SP ➤ NESTOR
//! OSSANDON LEAL | Mirror Box"), in parentheses in the type line, in small caps, split into two
//! lines… So nothing is assumed: **every segment** of **every line** the OCR reads is tried against
//! the local catalog of Scryfall names (without network) and each hit is scored by where it is and
//! what it is like, so that a loose word of the rules text ("Fog", "Shock") does not sneak in.
//!
//! The set, number and language of the footer are also read ("250/302 R" + "NEO • SP"), which give
//! the exact card.

use std::collections::HashSet;

use crate::commands::identify::normalize;
use crate::ocr::{is_type_line, looks_like_footer, OcrLine, FOOTER_BAND, TITLE_BAND};
use crate::scryfall::names::NameIndex;

/// What separates segments in a line (a name never crosses them).
const SEPARATORS: &[char] = &[
    '|', '•', '·', '—', '–', '/', '(', ')', '[', ']', '{', '}', '«', '»', '"', '“', '”', ':', ';',
    '✎', '★', '©', '™', '®', '➤', '►', '▶', '→', '~', '*', '@',
];
/// How many words a searched name has at most.
const MAX_WORDS: usize = 6;
/// How many segments are tried at most with the fuzzy search (it walks the whole catalog: it is
/// slow).
const MAX_FUZZY: usize = 6;
/// From how many points a hit is trustworthy.
pub const SURE_SCORE: f32 = 3.0;

/// Where a line is on the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zone {
    Title,
    Footer,
    TypeLine,
    Rules,
}

/// A real name found on the card.
#[derive(Debug, Clone, PartialEq)]
pub struct NameHit {
    pub name: String,
    pub score: f32,
    /// Found by similarity (a misread letter), not exact.
    pub fuzzy: bool,
}

fn zone(l: &OcrLine) -> Zone {
    if l.y < TITLE_BAND {
        Zone::Title
    } else if l.y > FOOTER_BAND || looks_like_footer(&l.text) {
        Zone::Footer
    } else if is_type_line(&l.text) {
        Zone::TypeLine
    } else {
        Zone::Rules
    }
}

/// The segments of a line, each with its words. The copyright, out.
fn segments(text: &str) -> Vec<Vec<String>> {
    text.split(SEPARATORS)
        .flat_map(|t| t.split("   "))
        .map(|t| t.split_whitespace().map(str::to_string).collect::<Vec<_>>())
        .filter(|p| !p.is_empty())
        .filter(|p| !normalize(&p.join(" ")).contains("wizards"))
        .collect()
}

/// Records a hit; if the name was already there, it keeps the best score.
fn record_hit(hits: &mut Vec<NameHit>, name: String, score: f32, fuzzy: bool) {
    match hits.iter_mut().find(|a| a.name == name) {
        Some(a) if a.score >= score => {}
        Some(a) => {
            a.score = score;
            a.fuzzy = fuzzy;
        }
        None => hits.push(NameHit { name, score, fuzzy }),
    }
}

/// Searches for names in all lines. The best first; each name once.
pub fn search(lines: &[OcrLine], index: &NameIndex) -> Vec<NameHit> {
    let title_height = lines
        .iter()
        .filter(|l| l.y < TITLE_BAND)
        .map(|l| l.height)
        .fold(0.0_f32, f32::max);
    let mut hits: Vec<NameHit> = Vec::new();

    // The lines and also each one joined with the next if they look like the same split sentence
    // (same zone, letters of the same size, very close).
    let mut texts: Vec<(String, Zone, f32)> = lines
        .iter()
        .map(|l| (l.text.clone(), zone(l), l.height))
        .collect();
    for pair in lines.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let (za, zb) = (zone(a), zone(b));
        let height = a.height.max(b.height);
        if za == zb
            && za != Zone::Rules
            && (a.height - b.height).abs() <= 0.25 * height
            && b.y - a.y <= 1.8 * height
        {
            texts.push((format!("{} {}", a.text, b.text), za, height));
        }
    }

    for (text, z, height) in &texts {
        let small = title_height > 0.0 && *height < title_height * 0.7;
        for words in segments(text) {
            let n = words.len();
            for k in (1..=MAX_WORDS.min(n)).rev() {
                for i in 0..=n - k {
                    let is_whole = k == n;
                    // A loose word only counts if it is the whole segment and is not in the rules
                    // text: "Fog" in a sentence is not the card name.
                    if k == 1 && (!is_whole || *z == Zone::Rules) {
                        continue;
                    }
                    let Some(name) = index.exact_name(&words[i..i + k].join(" ")) else {
                        continue;
                    };
                    let mut score = if k >= 2 { 3.0 + 0.5 * k as f32 } else { 1.0 };
                    if is_whole {
                        score += 1.0;
                    }
                    score += match z {
                        Zone::Title | Zone::Footer => 2.0,
                        Zone::TypeLine => 1.0,
                        Zone::Rules => -2.0,
                    };
                    if small {
                        score += 0.5;
                    }
                    if score >= SURE_SCORE {
                        record_hit(&mut hits, name, score, false);
                    }
                }
            }
        }
    }

    // Nothing of two words or more: the closest match (a misread letter) of a few whole segments of
    // the title and the footer.
    if !hits.iter().any(|a| a.name.contains(' ')) {
        let mut attempts = 0;
        for (text, z, _) in &texts {
            if !matches!(z, Zone::Title | Zone::Footer) {
                continue;
            }
            for words in segments(text) {
                if words.len() < 2 || attempts >= MAX_FUZZY {
                    continue;
                }
                attempts += 1;
                if let Some(h) = index.similarity(&words.join(" ")) {
                    record_hit(&mut hits, h.name, SURE_SCORE, true);
                }
            }
        }
    }

    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    hits
}

/// The set, number and language read in the footer.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FooterReading {
    /// Set code, in lowercase ("neo").
    pub set: String,
    /// Collector number without leading zeros ("250").
    #[serde(rename = "numero")]
    pub number: String,
    /// Language with the Scryfall code ("es"), if present.
    #[serde(rename = "idioma")]
    pub language: Option<String>,
}

/// The language of a footer ("SP", "ES", "JP"…) with the Scryfall code.
pub fn footer_language(code: &str) -> Option<&'static str> {
    Some(match code.to_uppercase().as_str() {
        "EN" => "en",
        "ES" | "SP" => "es",
        "FR" => "fr",
        "DE" => "de",
        "IT" => "it",
        "PT" => "pt",
        "JP" | "JA" => "ja",
        "KO" | "KR" => "ko",
        "RU" => "ru",
        "CS" => "zhs",
        "CT" => "zht",
        "PH" => "ph",
        _ => return None,
    })
}

/// The collector number of a word ("250/302" → "250", "0057" → "57").
fn number(word: &str) -> Option<String> {
    let n = word.split('/').next()?;
    if n.is_empty() || n.len() > 4 || !n.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let total = word.split('/').nth(1);
    if total.is_some_and(|t| t.is_empty() || !t.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let without_zeros = n.trim_start_matches('0');
    Some(
        if without_zeros.is_empty() {
            "0"
        } else {
            without_zeros
        }
        .to_string(),
    )
}

/// Reads the set, number and language in the bottom lines (or in those that look like a footer even
/// if they are higher up). `sets`: the Scryfall codes in lowercase. Without set or without number,
/// nothing: one alone does not say which card it is.
pub fn read_footer(lines: &[OcrLine], sets: &HashSet<String>) -> Option<FooterReading> {
    let mut num: Option<String> = None;
    let mut set: Option<String> = None;
    let mut language: Option<String> = None;
    for l in lines
        .iter()
        .filter(|l| l.y > 0.85 || looks_like_footer(&l.text))
    {
        let words: Vec<String> = l
            .text
            .split(|c: char| c.is_whitespace() || (SEPARATORS.contains(&c) && c != '/'))
            .map(|p| p.trim_matches(|c: char| !c.is_alphanumeric() && c != '/'))
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect();
        for (i, p) in words.iter().enumerate() {
            if num.is_none() {
                if let Some(n) = number(p) {
                    num = Some(n);
                    continue;
                }
            }
            if set.is_some() {
                continue;
            }
            let is_code = p.len() >= 2
                && p.len() <= 7
                && p.chars().all(|c| c.is_ascii_alphanumeric())
                && p.chars().any(|c| c.is_ascii_alphabetic())
                && p.chars().all(|c| !c.is_ascii_lowercase());
            if !is_code {
                continue;
            }
            let lower = p.to_lowercase();
            if sets.contains(&lower) {
                set = Some(lower);
                language = words
                    .get(i + 1)
                    .and_then(|s| footer_language(s))
                    .map(str::to_string);
                continue;
            }
            // The set stuck to the language ("NEOSP": the OCR swallowed the "•").
            for cut in 2..p.len() {
                let (a, b) = p.split_at(cut);
                if let (true, Some(l)) = (sets.contains(&a.to_lowercase()), footer_language(b)) {
                    set = Some(a.to_lowercase());
                    language = Some(l.to_string());
                    break;
                }
            }
        }
    }
    Some(FooterReading {
        set: set?,
        number: num?,
        language,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> NameIndex {
        NameIndex::new(
            &[
                "Mirror Box",
                "Fog",
                "Shock",
                "Opt",
                "Island",
                "Jodah, Archmage Eternal",
                "Lathliss, Dragon Queen",
                "Lightning Bolt",
            ]
            .map(String::from),
        )
    }

    fn l(text: &str, y: f32, height: f32) -> OcrLine {
        OcrLine {
            text: text.into(),
            y,
            height,
        }
    }

    fn best(lines: &[OcrLine]) -> Option<String> {
        search(lines, &index()).first().map(|a| a.name.clone())
    }

    /// The real case of "Espejos de Izis" (what the OCR read on 2026-10-19).
    fn mirror_box() -> Vec<OcrLine> {
        vec![
            l("Espejos de Izis", 0.05, 0.03),
            l("Artefacto", 0.585, 0.022),
            l("La xregla de leyendas no Se aplica a los", 0.67, 0.02),
            l("Cada criatura legendaria que controlas", 0.74, 0.02),
            l("Cada criatura que nO sea ficha que controlas", 0.8, 0.02),
            l("250/302 R TM & © 2022 Wizards of the Coast", 0.946, 0.012),
            l("NEOSP NESTOR OSSANDON LEAI Mirror BoX", 0.963, 0.012),
        ]
    }

    #[test]
    fn original_name_after_the_artist() {
        let a = search(&mirror_box(), &index());
        assert_eq!(a[0].name, "Mirror Box");
        assert!(a[0].score >= SURE_SCORE);
        assert!(!a[0].fuzzy);
    }

    #[test]
    fn original_name_in_any_layout() {
        // Classic footer: number, rarity and name.
        assert_eq!(
            best(&[
                l("Rimuru, Rey Demonio", 0.05, 0.03),
                l("0001 S Jodah, Archmage Eternal", 0.96, 0.012)
            ])
            .as_deref(),
            Some("Jodah, Archmage Eternal")
        );
        // In small print under the title.
        assert_eq!(
            best(&[
                l("Rimuru, Rey Demonio", 0.05, 0.03),
                l("Jodah, Archmage Eternal", 0.1, 0.014)
            ])
            .as_deref(),
            Some("Jodah, Archmage Eternal")
        );
        // In parentheses in the type line.
        assert_eq!(
            best(&[
                l("Lathliss, la Reina Dragón", 0.05, 0.03),
                l(
                    "Criatura legendaria — Dragón (Lathliss, Dragon Queen)",
                    0.56,
                    0.02
                )
            ])
            .as_deref(),
            Some("Lathliss, Dragon Queen")
        );
        // On the left of the footer, in small caps.
        assert_eq!(
            best(&[
                l("Espejos de Izis", 0.05, 0.03),
                l("MIRROR BOX 250/302 R", 0.96, 0.012)
            ])
            .as_deref(),
            Some("Mirror Box")
        );
        // Split into two lines.
        assert_eq!(
            best(&[
                l("Rimuru", 0.05, 0.03),
                l("Jodah, Archmage", 0.955, 0.012),
                l("Eternal", 0.968, 0.012)
            ])
            .as_deref(),
            Some("Jodah, Archmage Eternal")
        );
        // A misread letter.
        assert_eq!(
            best(&[
                l("Rimuru", 0.05, 0.03),
                l("Jodah, Archmage Eterna", 0.96, 0.012)
            ])
            .as_deref(),
            Some("Jodah, Archmage Eternal")
        );
        // The real title rules (a card that is not custom).
        assert_eq!(
            best(&[
                l("Lightning Bolt", 0.05, 0.03),
                l("Lightning Bolt deals 3 damage to any target.", 0.7, 0.02)
            ])
            .as_deref(),
            Some("Lightning Bolt")
        );
    }

    #[test]
    fn word_in_rules_is_not_the_name() {
        let a = search(
            &[
                l("Niebla de Izis", 0.05, 0.03),
                l("Instant", 0.57, 0.02),
                l("Cast Fog and Shock this turn.", 0.7, 0.02),
                l("Fog", 0.75, 0.02),
                l("Island", 0.8, 0.02),
            ],
            &index(),
        );
        assert!(a.is_empty(), "{a:?}");
        // In the footer, a single word does count ("| Opt").
        assert_eq!(
            best(&[
                l("Destello", 0.05, 0.03),
                l("JOSE PEREZ | Opt", 0.96, 0.012)
            ])
            .as_deref(),
            Some("Opt")
        );
    }

    #[test]
    fn footer_gives_set_number_and_language() {
        let sets: HashSet<String> = ["neo", "dmu", "m21", "jok"].map(String::from).into();
        assert_eq!(
            read_footer(&mirror_box(), &sets),
            Some(FooterReading {
                set: "neo".into(),
                number: "250".into(),
                language: Some("es".into()),
            })
        );
        assert_eq!(
            read_footer(
                &[
                    l("0001 M", 0.95, 0.01),
                    l("DMU • EN ✎ Chris Rahn", 0.965, 0.01)
                ],
                &sets
            ),
            Some(FooterReading {
                set: "dmu".into(),
                number: "1".into(),
                language: Some("en".into()),
            })
        );
        // Without a known set or without a number, nothing.
        assert_eq!(
            read_footer(&[l("XYZ • SP 012/100", 0.96, 0.01)], &sets),
            None
        );
        assert_eq!(read_footer(&[l("NEO • SP", 0.96, 0.01)], &sets), None);
    }

    #[test]
    fn fast_with_many_lines() {
        let names: Vec<String> = (0..30_000).map(|i| format!("Carta numero {i}")).collect();
        let i = NameIndex::new(&names);
        let lines: Vec<OcrLine> = (0..40)
            .map(|n| {
                l(
                    "Cada criatura que controlas obtiene más uno barra más uno hasta el final",
                    0.2 + n as f32 * 0.018,
                    0.02,
                )
            })
            .collect();
        let t = std::time::Instant::now();
        let _ = search(&lines, &i);
        assert!(
            t.elapsed() < std::time::Duration::from_millis(500),
            "{:?}",
            t.elapsed()
        );
    }
}

/// Live test with an image: `PB_OCR_DATOS=<app_data_dir> PB_OCR_IMG=<png> cargo test --lib
/// originals::live_tests -- --ignored --nocapture`. Downloads the name catalog and the set list to
/// a temporary folder.
#[cfg(test)]
mod live_tests {
    use super::*;
    use crate::scryfall::client::{CardApi, Scryfall};
    use crate::scryfall::names;

    #[tokio::test]
    #[ignore]
    async fn original_name_of_an_image() {
        let data = std::path::PathBuf::from(std::env::var("PB_OCR_DATOS").unwrap());
        let bytes = std::fs::read(std::env::var("PB_OCR_IMG").unwrap()).unwrap();
        let img = proxy_core::imaging::decode::decode(&bytes).unwrap();
        let reading = crate::ocr::read_card(&data, &img).unwrap();
        for l in &reading.lines {
            println!("{:.3} {:.3}  {}", l.y, l.height, l.text);
        }
        let cache = std::env::temp_dir().join("pb-originales");
        std::fs::create_dir_all(&cache).unwrap();
        let s = Scryfall::new().unwrap();
        let index = names::name_index(&s, &cache).await.unwrap();
        let t = std::time::Instant::now();
        let a = search(&reading.lines, &index);
        println!("hits {a:?} in {:?}", t.elapsed());
        let sets = names::set_codes(&s, &cache).await.unwrap();
        let footer = read_footer(&reading.lines, &sets);
        println!("footer {footer:?}, token {}", reading.token);
        if let Some(p) = &footer {
            let c = s.card_lang(&p.set, &p.number, "en").await.unwrap();
            println!("footer card: {:?}", c.map(|c| c.name));
        }
    }
}
