//! **El nombre original de una carta propia, esté donde esté.** Cada autor lo
//! pone a su manera: bajo el título, en el pie a la izquierda o a la derecha,
//! detrás del artista («NEO • SP ➤ NESTOR OSSANDON LEAL | Mirror Box»), entre
//! paréntesis en la línea de tipo, en versalitas, partido en dos líneas… Así
//! que no se supone nada: se prueban **todos los trozos** de **todas las
//! líneas** que lee el OCR contra el catálogo local de nombres de Scryfall
//! (sin red) y se puntúa cada acierto por dónde está y cómo es, para que una
//! palabra suelta del texto de reglas («Fog», «Shock») no se cuele.
//!
//! También se lee la colección, el número y el idioma del pie («250/302 R» +
//! «NEO • SP»), que dan la carta exacta.

use std::collections::HashSet;

use crate::commands::identify::normalize;
use crate::ocr::{is_type_line, looks_like_footer, OcrLine, FOOTER_BAND, TITLE_BAND};
use crate::scryfall::names::NameIndex;

/// Lo que separa trozos en una línea (un nombre nunca los cruza).
const SEPARATORS: &[char] = &[
    '|', '•', '·', '—', '–', '/', '(', ')', '[', ']', '{', '}', '«', '»', '"', '“', '”', ':', ';',
    '✎', '★', '©', '™', '®', '➤', '►', '▶', '→', '~', '*', '@',
];
/// Cuántas palabras tiene como mucho un nombre que se busca.
const MAX_WORDS: usize = 6;
/// Cuántos trozos se prueban como mucho con la búsqueda aproximada (recorre
/// todo el catálogo: es lenta).
const MAX_FUZZY: usize = 6;
/// Desde cuántos puntos un acierto es de fiar.
pub const SURE_SCORE: f32 = 3.0;

/// Dónde está una línea en la carta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zone {
    Title,
    Footer,
    TypeLine,
    Rules,
}

/// Un nombre real encontrado en la carta.
#[derive(Debug, Clone, PartialEq)]
pub struct NameHit {
    pub name: String,
    pub score: f32,
    /// Encontrado por parecido (una letra mal leída), no exacto.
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

/// Los trozos de una línea, cada uno con sus palabras. El copyright fuera.
fn segments(text: &str) -> Vec<Vec<String>> {
    text.split(SEPARATORS)
        .flat_map(|t| t.split("   "))
        .map(|t| t.split_whitespace().map(str::to_string).collect::<Vec<_>>())
        .filter(|p| !p.is_empty())
        .filter(|p| !normalize(&p.join(" ")).contains("wizards"))
        .collect()
}

/// Apunta un acierto; si el nombre ya estaba, se queda con los mejores puntos.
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

/// Busca nombres en todas las líneas. El mejor primero; cada nombre una vez.
pub fn search(lines: &[OcrLine], index: &NameIndex) -> Vec<NameHit> {
    let title_height = lines
        .iter()
        .filter(|l| l.y < TITLE_BAND)
        .map(|l| l.height)
        .fold(0.0_f32, f32::max);
    let mut hits: Vec<NameHit> = Vec::new();

    // Las líneas y, además, cada una unida a la siguiente si parecen la misma
    // frase partida (misma zona, letra del mismo tamaño, muy juntas).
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
                    // Una palabra suelta solo cuenta si es el trozo entero y
                    // no está en el texto de reglas: «Fog» en una frase no es
                    // el nombre de la carta.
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

    // Nada de dos palabras o más: lo más parecido (una letra mal leída) de
    // unos pocos trozos enteros del título y del pie.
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

/// La colección, el número y el idioma leídos en el pie.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FooterReading {
    /// Código del set, en minúsculas («neo»).
    pub set: String,
    /// Número de colección sin ceros delante («250»).
    #[serde(rename = "numero")]
    pub number: String,
    /// Idioma con el código de Scryfall («es»), si viene.
    #[serde(rename = "idioma")]
    pub language: Option<String>,
}

/// El idioma de un pie («SP», «ES», «JP»…) con el código de Scryfall.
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

/// El número de colección de una palabra («250/302» → «250», «0057» → «57»).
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

/// Lee el set, el número y el idioma en las líneas de abajo (o en las que
/// parecen un pie aunque estén más arriba). `sets`: los códigos de Scryfall en
/// minúsculas. Sin set o sin número, nada: uno solo no dice qué carta es.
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
            // El set pegado al idioma («NEOSP»: el OCR se comió el «•»).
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

    /// El caso real de «Espejos de Izis» (lo que leyó el OCR el 19/10/2026).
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
        // Pie clásico: número, rareza y nombre.
        assert_eq!(
            best(&[
                l("Rimuru, Rey Demonio", 0.05, 0.03),
                l("0001 S Jodah, Archmage Eternal", 0.96, 0.012)
            ])
            .as_deref(),
            Some("Jodah, Archmage Eternal")
        );
        // En letra pequeña bajo el título.
        assert_eq!(
            best(&[
                l("Rimuru, Rey Demonio", 0.05, 0.03),
                l("Jodah, Archmage Eternal", 0.1, 0.014)
            ])
            .as_deref(),
            Some("Jodah, Archmage Eternal")
        );
        // Entre paréntesis en la línea de tipo.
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
        // A la izquierda del pie, en versalitas.
        assert_eq!(
            best(&[
                l("Espejos de Izis", 0.05, 0.03),
                l("MIRROR BOX 250/302 R", 0.96, 0.012)
            ])
            .as_deref(),
            Some("Mirror Box")
        );
        // Partido en dos líneas.
        assert_eq!(
            best(&[
                l("Rimuru", 0.05, 0.03),
                l("Jodah, Archmage", 0.955, 0.012),
                l("Eternal", 0.968, 0.012)
            ])
            .as_deref(),
            Some("Jodah, Archmage Eternal")
        );
        // Una letra mal leída.
        assert_eq!(
            best(&[
                l("Rimuru", 0.05, 0.03),
                l("Jodah, Archmage Eterna", 0.96, 0.012)
            ])
            .as_deref(),
            Some("Jodah, Archmage Eternal")
        );
        // El título real manda (una carta que no es propia).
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
        // En el pie, una palabra sola sí vale («| Opt»).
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
        // Sin set conocido o sin número, nada.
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

/// Prueba en vivo con una imagen: `PB_OCR_DATOS=<app_data_dir> PB_OCR_IMG=<png>
/// cargo test --lib originales::en_vivo -- --ignored --nocapture`. Descarga el
/// catálogo de nombres y la lista de sets a una carpeta temporal.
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
        println!("aciertos {a:?} en {:?}", t.elapsed());
        let sets = names::set_codes(&s, &cache).await.unwrap();
        let footer = read_footer(&reading.lines, &sets);
        println!("pie {footer:?}, ficha {}", reading.token);
        if let Some(p) = &footer {
            let c = s.card_lang(&p.set, &p.number, "en").await.unwrap();
            println!("carta del pie: {:?}", c.map(|c| c.name));
        }
    }
}
