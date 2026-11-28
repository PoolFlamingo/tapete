//! **Translation without AI** (Phase 7, experimental): when a card has no printing in a language
//! (any with printed cards), its text is proposed from **identical** sentences of other cards that
//! do have it. The resulting text is official; what is not found stays in English and marked. It is
//! always a suggestion: it is never applied by itself.
//!
//! How: the Oracle text is split into sentences; each one is searched in Scryfall (`o:"sentence"
//! lang:<code>`, with `~` for the card name); in the card found, its Oracle text and its printed
//! text are split the same way, and the sentence in the same position is taken. The type line is
//! searched whole. Japanese and Chinese end sentences with "。".

use std::collections::HashMap;

use proxy_core::design::draft::short_name;
use serde::Serialize;
use ts_rs::TS;

use crate::error::{AppResult, ErrorCode};
use crate::scryfall::client::CardApi;
use crate::scryfall::models::ScryCard;

/// A sentence and its translation, if it was found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SuggestedSentence {
    pub en: String,
    /// The sentence in the requested language, if it was found.
    #[serde(rename = "traducida")]
    pub translated: Option<String>,
}

/// The proposal for a face.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Suggestion {
    /// The type line in the requested language, if some card has it identical.
    #[serde(rename = "tipo")]
    pub kind: Option<String>,
    /// The rules with what was found in that language and the rest in English.
    #[serde(rename = "reglas")]
    pub rules: String,
    #[serde(rename = "frases")]
    pub sentences: Vec<SuggestedSentence>,
    #[serde(rename = "traducidas")]
    pub translated: u32,
    pub total: u32,
}

/// Splits a line into sentences: at the period followed by a space, outside parentheses and quotes.
fn line_sentences(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut in_quotes = false;
    let cs: Vec<char> = line.chars().collect();
    for (i, &c) in cs.iter().enumerate() {
        current.push(c);
        match c {
            '(' | '（' => depth += 1,
            '）' => depth -= 1,
            '。' if depth == 0 && !in_quotes => {
                out.push(current.trim().to_string());
                current.clear();
            }
            ')' => {
                depth -= 1;
                // A whole reminder text is one sentence.
                if depth == 0 && cs.get(i + 1) == Some(&' ') {
                    out.push(current.trim().to_string());
                    current.clear();
                }
            }
            '"' | '“' | '”' | '«' | '»' => in_quotes = !in_quotes,
            '.' if depth == 0 && !in_quotes && cs.get(i + 1) == Some(&' ') => {
                out.push(current.trim().to_string());
                current.clear();
            }
            _ => {}
        }
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

/// The sentences of a text, line by line.
pub fn sentences(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(line_sentences)
        .collect()
}

/// Replaces the name (and the short one of legendaries) with `~`.
fn with_tilde(text: &str, name: &str) -> String {
    let mut t = text.to_string();
    if !name.is_empty() {
        t = t.replace(name, "~");
        if let Some(short) = short_name(name).filter(|c| *c != name && c.len() > 2) {
            t = t.replace(short, "~");
        }
    }
    t
}

fn flatten_all(v: Vec<Vec<String>>) -> Vec<String> {
    v.into_iter().flatten().collect()
}

/// In a card found, the sentence that takes the place of `sentence` in its Oracle text. Its texts
/// are split the same way; if they do not match up, it is no good.
fn align(c: &ScryCard, sentence: &str) -> Option<String> {
    let oracle = c.oracle_text.as_deref()?;
    let printed = c.printed_text.as_deref()?;
    let en = flatten_all(sentences(&with_tilde(oracle, &c.name)));
    let spanish_name = c.printed_name.clone().unwrap_or_default();
    let es = flatten_all(sentences(&with_tilde(printed, &spanish_name)));
    if en.len() != es.len() {
        return None;
    }
    let i = en.iter().position(|f| f == sentence)?;
    Some(es[i].clone())
}

/// What is searched for a sentence: without the final period and with the quotes escaped.
fn query(sentence: &str, code: &str) -> String {
    let f = sentence.trim_end_matches('.').replace('"', "\\\"");
    format!("o:\"{f}\" lang:{code} order:released")
}

/// Scryfall did not understand the search (a 4xx): that sentence stays in English.
fn is_rejected(e: &crate::error::AppError) -> bool {
    e.code == ErrorCode::Network
        && e.params
            .get("estado")
            .and_then(|x| x.parse::<u16>().ok())
            .is_some_and(|x| (400..500).contains(&x))
}

/// Looks for the official translation of a sentence in other cards.
async fn translate_sentence<A: CardApi>(
    api: &A,
    sentence: &str,
    code: &str,
) -> AppResult<Option<String>> {
    // A very short sentence ("Flying.") is in thousands of cards: any of them will do.
    let r = match api.search(&query(sentence, code), true, 30).await {
        Ok(r) => r,
        Err(e) if e.code == ErrorCode::NotFound || is_rejected(&e) => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut candidates: Vec<&ScryCard> = r
        .iter()
        .filter(|c| c.lang == code && c.printed_text.is_some())
        .collect();
    // The most recent first: the current text.
    candidates.sort_by(|a, b| b.released_at.cmp(&a.released_at));
    Ok(candidates.into_iter().find_map(|c| align(c, sentence)))
}

/// The type line in language `code` from a card with the same line in English.
pub async fn translate_type_line<A: CardApi>(
    api: &A,
    kind: &str,
    code: &str,
) -> AppResult<Option<String>> {
    let q = format!(
        "t:\"{}\" lang:{code} order:released",
        kind.replace('"', "\\\"")
    );
    let r = match api.search(&q, true, 40).await {
        Ok(r) => r,
        Err(e) if e.code == ErrorCode::NotFound || is_rejected(&e) => return Ok(None),
        Err(e) => return Err(e),
    };
    Ok(r.into_iter()
        .filter(|c| c.lang == code && c.type_line.as_deref() == Some(kind))
        .find_map(|c| c.printed_type_line))
}

/// A line of standalone keywords ("Vigilance, reach")?
fn keywords(line: &str) -> Option<Vec<String>> {
    let t = line.trim().trim_end_matches('.');
    if t.contains(['(', '{', ':', '—']) || !t.contains(", ") {
        return None;
    }
    let parts: Vec<String> = t.split(", ").map(|p| p.trim().to_string()).collect();
    let all_short = parts
        .iter()
        .all(|p| !p.is_empty() && p.split_whitespace().count() <= 3);
    all_short.then_some(parts)
}

/// Capitalize the first letter; the other keywords go in lowercase.
fn capitalize(s: &str, upper: bool) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(p) if upper => p.to_uppercase().chain(c).collect(),
        Some(p) => p.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

/// Translates a sentence with what has already been searched.
async fn with_cache<A: CardApi>(
    api: &A,
    completed: &mut HashMap<String, Option<String>>,
    f: &str,
    code: &str,
) -> AppResult<Option<String>> {
    if let Some(x) = completed.get(f) {
        return Ok(x.clone());
    }
    let mut x = translate_sentence(api, f, code).await?;
    // A keyword list is translated word by word.
    if x.is_none() {
        if let Some(ps) = keywords(f) {
            let mut es = Vec::new();
            for (i, p) in ps.iter().enumerate() {
                let lone = capitalize(p, true);
                match translate_sentence(api, &lone, code).await? {
                    Some(t) => es.push(capitalize(t.trim_end_matches('.'), i == 0)),
                    None => {
                        es.clear();
                        break;
                    }
                }
            }
            if !es.is_empty() {
                x = Some(format!("{}.", es.join(", ")));
            }
        }
    }
    completed.insert(f.to_string(), x.clone());
    Ok(x)
}

/// The suggestion for a face: its type line and its rules in English.
pub async fn suggest<A: CardApi>(
    api: &A,
    name: &str,
    kind: &str,
    rules: &str,
    code: &str,
) -> AppResult<Suggestion> {
    let translated_type = if kind.trim().is_empty() {
        None
    } else {
        translate_type_line(api, kind, code).await?
    };
    // Japanese and Chinese do not separate sentences with spaces.
    let joiner = if matches!(code, "ja" | "zhs" | "zht") {
        ""
    } else {
        " "
    };
    let mut completed: HashMap<String, Option<String>> = HashMap::new();
    let mut lines = Vec::new();
    let mut list = Vec::new();
    let (mut ok, mut total) = (0u32, 0u32);
    for line in sentences(&with_tilde(rules, name)) {
        let mut parts = Vec::new();
        for f in line {
            total += 1;
            let t = with_cache(api, &mut completed, &f, code).await?;
            if t.is_some() {
                ok += 1;
            }
            // The `~` becomes the original name again: `effective_rules` replaces it with the
            // custom one in hand-written rules too.
            let piece = t.clone().unwrap_or_else(|| f.clone()).replace('~', name);
            parts.push(piece);
            list.push(SuggestedSentence {
                en: f.replace('~', name),
                translated: t.map(|e| e.replace('~', name)),
            });
        }
        lines.push(parts.join(joiner));
    }
    Ok(Suggestion {
        kind: translated_type,
        rules: lines.join("\n"),
        sentences: list,
        translated: ok,
        total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_split_outside_parens_and_quotes() {
        let f = sentences(
            "Flying. (This creature can't be blocked except by creatures with flying or reach.)\n~ gets +1/+1. Draw a card.\nIt has \"Hexproof. Indestructible.\" until end of turn.",
        );
        assert_eq!(
            f[0],
            [
                "Flying.",
                "(This creature can't be blocked except by creatures with flying or reach.)"
            ]
        );
        assert_eq!(f[1], ["~ gets +1/+1.", "Draw a card."]);
        assert_eq!(f[2].len(), 1, "what is inside the quotes is not split");
    }

    #[test]
    fn keyword_lists() {
        assert_eq!(
            keywords("Vigilance, reach"),
            Some(vec!["Vigilance".to_string(), "reach".to_string()])
        );
        assert_eq!(keywords("Draw a card, then discard a card."), None);
        assert_eq!(capitalize("Alcance", false), "alcance");
    }

    #[test]
    fn name_becomes_tilde() {
        assert_eq!(
            with_tilde(
                "When Arcades, the Strategist enters, Arcades draws.",
                "Arcades, the Strategist"
            ),
            "When ~ enters, ~ draws."
        );
    }

    #[test]
    fn aligns_by_position() {
        let c = ScryCard {
            name: "Grizzly Bears".into(),
            lang: "es".into(),
            oracle_text: Some("Flying.\nWhen ~ enters, draw a card.".replace('~', "Grizzly Bears")),
            printed_name: Some("Osos grizzly".into()),
            printed_text: Some("Vuela.\nCuando los Osos grizzly entren, roba una carta.".into()),
            ..ScryCard::default()
        };
        assert_eq!(align(&c, "Flying.").as_deref(), Some("Vuela."));
        // The name of the other card does not match "~" in Spanish if it has an article: the
        // sentence comes out the same, with the name to be changed afterwards.
        assert!(align(&c, "When ~ enters, draw a card.").is_some());
    }

    #[test]
    fn french_searches_in_french() {
        assert_eq!(
            query("Flying.", "fr"),
            "o:\"Flying\" lang:fr order:released"
        );
        let c = ScryCard {
            name: "Grizzly Bears".into(),
            lang: "fr".into(),
            oracle_text: Some("Flying.\nDraw a card.".into()),
            printed_name: Some("Ours grizzly".into()),
            printed_text: Some("Vol.\nPiochez une carte.".into()),
            ..ScryCard::default()
        };
        assert_eq!(
            align(&c, "Draw a card.").as_deref(),
            Some("Piochez une carte.")
        );
    }

    #[test]
    fn japanese_ends_sentences_with_its_period() {
        let f = sentences("カードを１枚引く。あなたは３点のライフを得る。");
        assert_eq!(f[0], ["カードを１枚引く。", "あなたは３点のライフを得る。"]);
        // What is inside a reminder text is not split.
        let f = sentences("飛行（このクリーチャーは飛行を持つ。）");
        assert_eq!(f[0].len(), 1);
    }
}

/// Live measurement (network): `cargo test --lib translation::live_tests -- --ignored --nocapture`.
#[cfg(test)]
mod live_tests {
    use super::*;
    use crate::scryfall::client::Scryfall;

    #[tokio::test]
    #[ignore]
    async fn twenty_cards_without_spanish() {
        let api = Scryfall::new().unwrap();
        let cards = api
            .search(
                "-in:es game:paper -is:funny -set:sld year>=2023 (t:creature or t:instant or t:sorcery or t:enchantment) order:random",
                false,
                20,
            )
            .await
            .unwrap();
        let (mut ok, mut total) = (0, 0);
        for c in cards.iter().take(20) {
            let s = suggest(
                &api,
                &c.name,
                c.type_line.as_deref().unwrap_or(""),
                c.oracle_text.as_deref().unwrap_or(""),
                "es",
            )
            .await
            .unwrap();
            println!(
                "{} — {}/{} — type: {:?}\n{}\n",
                c.name, s.translated, s.total, s.kind, s.rules
            );
            ok += s.translated;
            total += s.total;
        }
        println!(
            "TOTAL {ok}/{total} = {:.0} %",
            ok as f64 * 100.0 / total.max(1) as f64
        );
    }
}
