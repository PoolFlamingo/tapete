//! **Traducción sin IA** (Fase 7, experimental): cuando una carta no tiene
//! impresión en un idioma (cualquiera con cartas impresas), se propone su
//! texto a partir de frases **idénticas** de otras cartas que sí la tienen. El texto que sale es oficial; lo que no
//! se encuentra se queda en inglés y marcado. Siempre es una sugerencia: nunca
//! se aplica sola.
//!
//! Cómo: el Oracle se parte en frases; cada una se busca en Scryfall
//! (`o:"frase" lang:<código>`, con `~` para el nombre de la carta); en la
//! carta encontrada se parten igual su Oracle y su texto impreso, y se toma
//! la frase que ocupa el mismo sitio. La línea de tipo se busca entera. El
//! japonés y el chino acaban las frases en «。».

use std::collections::HashMap;

use proxy_core::design::draft::short_name;
use serde::Serialize;
use ts_rs::TS;

use crate::error::{AppResult, ErrorCode};
use crate::scryfall::client::CardApi;
use crate::scryfall::models::ScryCard;

/// Una frase y su traducción, si se encontró.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SuggestedSentence {
    pub en: String,
    /// La frase en el idioma pedido, si se encontró.
    #[serde(rename = "traducida")]
    pub translated: Option<String>,
}

/// La propuesta para una cara.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Suggestion {
    /// La línea de tipo en el idioma pedido, si alguna carta la tiene igual.
    #[serde(rename = "tipo")]
    pub kind: Option<String>,
    /// Las reglas con lo encontrado en ese idioma y lo demás en inglés.
    #[serde(rename = "reglas")]
    pub rules: String,
    #[serde(rename = "frases")]
    pub sentences: Vec<SuggestedSentence>,
    #[serde(rename = "traducidas")]
    pub translated: u32,
    pub total: u32,
}

/// Parte una línea en frases: por el punto que va seguido de espacio,
/// fuera de paréntesis y comillas.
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
                // Un recordatorio entero es una frase.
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

/// Las frases de un texto, línea a línea.
pub fn sentences(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(line_sentences)
        .collect()
}

/// Cambia el nombre (y el corto de las legendarias) por `~`.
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

/// En una carta encontrada, la frase que ocupa el sitio de `frase` en su
/// Oracle. Sus textos se parten igual; si no cuadran, no vale.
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

/// Lo que se busca de una frase: sin el punto final y con las comillas
/// escapadas.
fn query(sentence: &str, code: &str) -> String {
    let f = sentence.trim_end_matches('.').replace('"', "\\\"");
    format!("o:\"{f}\" lang:{code} order:released")
}

/// Scryfall no entendió la búsqueda (un 4xx): esa frase se queda en inglés.
fn is_rejected(e: &crate::error::AppError) -> bool {
    e.code == ErrorCode::Network
        && e.params
            .get("estado")
            .and_then(|x| x.parse::<u16>().ok())
            .is_some_and(|x| (400..500).contains(&x))
}

/// Busca la traducción oficial de una frase en otras cartas.
async fn translate_sentence<A: CardApi>(
    api: &A,
    sentence: &str,
    code: &str,
) -> AppResult<Option<String>> {
    // Una frase muy corta («Vuela.») está en miles de cartas: igual vale.
    let r = match api.search(&query(sentence, code), true, 30).await {
        Ok(r) => r,
        Err(e) if e.code == ErrorCode::NotFound || is_rejected(&e) => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut candidates: Vec<&ScryCard> = r
        .iter()
        .filter(|c| c.lang == code && c.printed_text.is_some())
        .collect();
    // Las más recientes primero: el texto vigente.
    candidates.sort_by(|a, b| b.released_at.cmp(&a.released_at));
    Ok(candidates.into_iter().find_map(|c| align(c, sentence)))
}

/// La línea de tipo en el idioma `codigo` de una carta con la misma línea en
/// inglés.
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

/// ¿Una línea de palabras clave sueltas («Vigilance, reach»)?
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

/// Mayúscula la primera letra; las demás palabras clave van en minúscula.
fn capitalize(s: &str, upper: bool) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(p) if upper => p.to_uppercase().chain(c).collect(),
        Some(p) => p.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

/// Traduce una frase con lo que ya se buscó.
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
    // Una lista de palabras clave se traduce palabra a palabra.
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

/// La sugerencia para una cara: su línea de tipo y sus reglas en inglés.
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
    // El japonés y el chino no separan las frases con espacios.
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
            // El `~` vuelve a ser el nombre original: `reglas_efectivas` lo
            // cambia por el propio también en las reglas a mano.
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
        assert_eq!(f[2].len(), 1, "lo de dentro de las comillas no se parte");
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
        // El nombre de la otra carta no casa con «~» en español si lleva
        // artículo: la frase sale igual, con el nombre a cambiar después.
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
        // Lo de dentro de un recordatorio no se parte.
        let f = sentences("飛行（このクリーチャーは飛行を持つ。）");
        assert_eq!(f[0].len(), 1);
    }
}

/// Medida en vivo (red): `cargo test --lib traduccion::en_vivo -- --ignored --nocapture`.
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
                "{} — {}/{} — tipo: {:?}\n{}\n",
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
