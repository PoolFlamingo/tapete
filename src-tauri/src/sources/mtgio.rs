//! **magicthegathering.io**: the Gatherer data, with the printed name of each card in other
//! languages (`foreignNames`). Only for **names**: from a name in Spanish (or another language) it
//! gets the English one, which is then requested from Scryfall. It has no tokens and its images are
//! low resolution, so it is not used for anything else. It is slow and sometimes does not respond:
//! it is used as a last resort and, if it fails, things go on without it.

use std::collections::HashMap;
use std::sync::Mutex;

use serde::Deserialize;

use super::ExternalFetcher;
use crate::commands::identify::normalize;
use crate::error::AppResult;

const API: &str = "https://api.magicthegathering.io/v1/cards";
/// Cap of a response.
const MAX_RESPONSE: usize = 2 * 1024 * 1024;

/// The language as the API calls it, from the Scryfall code.
pub fn api_language(code: &str) -> Option<&'static str> {
    Some(match code {
        "es" => "spanish",
        "fr" => "french",
        "de" => "german",
        "it" => "italian",
        "pt" => "portuguese (brazil)",
        "ja" => "japanese",
        "ko" => "korean",
        "ru" => "russian",
        "zhs" => "chinese simplified",
        "zht" => "chinese traditional",
        _ => return None,
    })
}

#[derive(Debug, Deserialize)]
struct ApiResponse {
    #[serde(default)]
    cards: Vec<ApiCard>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiCard {
    name: String,
    #[serde(default)]
    foreign_names: Vec<ForeignName>,
}

#[derive(Debug, Deserialize)]
struct ForeignName {
    name: String,
}

/// The English names in the response: first those of the cards whose name in that language is
/// exactly the one searched.
fn names_of(json: &[u8], wanted: &str) -> Vec<String> {
    let Ok(r) = serde_json::from_slice::<ApiResponse>(json) else {
        return Vec::new();
    };
    let b = normalize(wanted);
    let mut exact: Vec<String> = Vec::new();
    let mut rest: Vec<String> = Vec::new();
    for c in r.cards {
        let exact_one = c.foreign_names.iter().any(|f| normalize(&f.name) == b);
        let list = if exact_one { &mut exact } else { &mut rest };
        if !list.contains(&c.name) {
            list.push(c.name);
        }
    }
    rest.retain(|n| !exact.contains(n));
    exact.extend(rest);
    exact
}

static RECENT: Mutex<Option<HashMap<String, Vec<String>>>> = Mutex::new(None);

/// The English names of a card written in `language` (Scryfall code). Remembers those of the
/// session. Without network or without a response, empty.
pub async fn english_names(external: &ExternalFetcher, name: &str, language: &str) -> Vec<String> {
    let Some(api_lang) = api_language(language) else {
        return Vec::new();
    };
    let key = format!("{language}\n{}", normalize(name));
    if let Some(v) = RECENT
        .lock()
        .ok()
        .and_then(|m| m.as_ref().and_then(|m| m.get(&key).cloned()))
    {
        return v;
    }
    let v = match request(external, name, api_lang).await {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!(codigo = ?e.code, "magicthegathering.io does not respond");
            return Vec::new();
        }
    };
    if let Ok(mut m) = RECENT.lock() {
        let m = m.get_or_insert_with(HashMap::new);
        if m.len() > 2_000 {
            m.clear();
        }
        m.insert(key, v.clone());
    }
    v
}

async fn request(external: &ExternalFetcher, name: &str, api_lang: &str) -> AppResult<Vec<String>> {
    let mut url = reqwest::Url::parse(API).map_err(|e| {
        crate::error::AppError::new(crate::error::ErrorCode::Internal).with("detalle", e)
    })?;
    url.query_pairs_mut()
        .append_pair("name", name)
        .append_pair("language", api_lang)
        .append_pair("pageSize", "10");
    let json = external.download(url.as_str(), MAX_RESPONSE).await?;
    Ok(names_of(&json, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_english_name_first() {
        let json = include_bytes!("../fixtures/mtgio-muro-de-algas.json");
        assert_eq!(
            names_of(json, "Muro de algas"),
            vec!["Wall of Kelp", "Kelpie Guide"]
        );
        assert!(names_of(b"no es json", "x").is_empty());
        assert_eq!(api_language("es"), Some("spanish"));
        assert_eq!(api_language("en"), None);
    }
}

/// Live test: `cargo test --lib mtgio::live_tests -- --ignored --nocapture`.
#[cfg(test)]
mod live_tests {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn wall_of_kelp() {
        let e = ExternalFetcher::new().unwrap();
        let v = english_names(&e, "Muro de algas", "es").await;
        println!("{v:?}");
        assert_eq!(v.first().map(String::as_str), Some("Wall of Kelp"));
    }
}
