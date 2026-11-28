//! **The Cockatrice token database** (`Cockatrice/Magic-Token`, `tokens.xml`, Unlicense license):
//! about 1000 tokens, and about 80 that Scryfall does not have ("Kelp", the 0/1 Plant Wall of *Wall
//! of Kelp*), with their type, text, P/T, image and the cards that create them (`reverse-related`).
//!
//! Only those that have **no** image in Scryfall are saved: Scryfall already provides the others,
//! and they would show up twice. It is downloaded to `app_cache_dir` and refreshed every week, like
//! the Scryfall name catalog.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use proxy_core::model::CardSourceKind;
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;

use super::ExternalFetcher;
use crate::commands::identify::normalize;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::store::blobs::write_atomic;

const URL: &str = "https://raw.githubusercontent.com/Cockatrice/Magic-Token/master/tokens.xml";
const FILE_NAME: &str = "cockatrice-tokens.xml";
const EXPIRES_AFTER: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Cap of the catalog (today it weighs 1.3 MB).
const MAX_CATALOG: usize = 8 * 1024 * 1024;

/// A Cockatrice token Scryfall does not have.
#[derive(Debug, Clone, PartialEq)]
pub struct CockatriceToken {
    /// Stable between downloads (the XML brings no ids): hash of name, type, text and P/T.
    pub id: String,
    pub name: String,
    pub kind: String,
    pub text: String,
    pub pt: Option<String>,
    /// Color letters ("U", "WB").
    pub colors: String,
    /// The set and URL of each image (there may be none).
    pub images: Vec<(String, String)>,
    /// The cards that create it.
    pub creators: Vec<String>,
}

impl CockatriceToken {
    pub const SOURCE: CardSourceKind = CardSourceKind::Cockatrice;

    /// The type line with "Token" in front if it does not have it (like Scryfall).
    pub fn type_line(&self) -> String {
        if self.kind.to_lowercase().contains("token") {
            self.kind.clone()
        } else {
            format!("Token {}", self.kind)
        }
    }
}

/// The tokens and their indexes.
#[derive(Debug, Default)]
pub struct CockatriceCatalog {
    tokens: Vec<CockatriceToken>,
    by_name: HashMap<String, Vec<usize>>,
    by_creator: HashMap<String, Vec<usize>>,
}

fn fingerprint(parts: &[&str]) -> String {
    let h = Sha256::digest(parts.join("\u{1f}").as_bytes());
    h.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

impl CockatriceCatalog {
    /// Reads `tokens.xml`. Tolerant: whatever is missing in a token stays empty.
    pub fn read(xml: &str) -> AppResult<CockatriceCatalog> {
        let doc = roxmltree::Document::parse(xml).map_err(|e| {
            AppError::new(ErrorCode::InvalidInput)
                .with("motivo", "cockatrice")
                .with("detalle", e)
        })?;
        let child = |n: roxmltree::Node, name: &str| -> String {
            n.children()
                .find(|c| c.has_tag_name(name))
                .and_then(|c| c.text())
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let mut c = CockatriceCatalog::default();
        for card in doc.descendants().filter(|n| n.has_tag_name("card")) {
            let name = child(card, "name");
            if name.is_empty() {
                continue;
            }
            let images: Vec<(String, String)> = card
                .children()
                .filter(|n| n.has_tag_name("set"))
                .filter_map(|n| {
                    let url = n.attribute("picURL")?.trim().to_string();
                    (!url.is_empty()).then(|| (n.text().unwrap_or("").trim().to_string(), url))
                })
                .collect();
            // If Scryfall has any image of it, the token is already in Scryfall.
            if images.iter().any(|(_, u)| u.contains("scryfall.io")) {
                continue;
            }
            let prop = card.children().find(|n| n.has_tag_name("prop"));
            let (kind, colors, pt) = match prop {
                Some(p) => (child(p, "type"), child(p, "colors"), child(p, "pt")),
                None => (String::new(), String::new(), String::new()),
            };
            let text = child(card, "text");
            let pt = (!pt.is_empty()).then_some(pt);
            let id = fingerprint(&[&name, &kind, &text, pt.as_deref().unwrap_or("")]);
            let creators: Vec<String> = card
                .children()
                .filter(|n| n.has_tag_name("reverse-related"))
                .filter_map(|n| n.text())
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect();
            let i = c.tokens.len();
            c.by_name.entry(normalize(&name)).or_default().push(i);
            for cr in &creators {
                c.by_creator.entry(normalize(cr)).or_default().push(i);
            }
            c.tokens.push(CockatriceToken {
                id,
                name,
                kind,
                text,
                pt,
                colors,
                images,
                creators,
            });
        }
        Ok(c)
    }

    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    pub fn by_id(&self, id: &str) -> Option<&CockatriceToken> {
        self.tokens.iter().find(|f| f.id == id)
    }

    /// The tokens with exactly that name (ignoring accents and case).
    pub fn exact_matches(&self, name: &str) -> Vec<&CockatriceToken> {
        self.by_name
            .get(&normalize(name))
            .map(|v| v.iter().map(|&i| &self.tokens[i]).collect())
            .unwrap_or_default()
    }

    /// Those with the text in the name: first the exact ones, then those that start that way and
    /// then the rest.
    pub fn search(&self, text: &str) -> Vec<&CockatriceToken> {
        let t = normalize(text);
        if t.chars().count() < 3 {
            return Vec::new();
        }
        let mut v: Vec<(u8, &CockatriceToken)> = self
            .tokens
            .iter()
            .filter_map(|f| {
                let n = normalize(&f.name);
                let rank = if n == t {
                    0
                } else if n.starts_with(&t) {
                    1
                } else if n.split(' ').any(|p| p.starts_with(&t)) {
                    2
                } else if n.contains(&t) {
                    3
                } else {
                    return None;
                };
                Some((rank, f))
            })
            .collect();
        v.sort_by_key(|(r, f)| (*r, f.name.clone()));
        v.into_iter().map(|(_, f)| f).collect()
    }

    /// The tokens a card creates (by its English name).
    pub fn created_by(&self, card: &str) -> Vec<&CockatriceToken> {
        let mut v: Vec<&CockatriceToken> = Vec::new();
        let faces = std::iter::once(card).chain(card.split(" // "));
        for face in faces {
            for &i in self.by_creator.get(&normalize(face)).into_iter().flatten() {
                if !v.iter().any(|f| f.id == self.tokens[i].id) {
                    v.push(&self.tokens[i]);
                }
            }
        }
        v
    }
}

/// The catalog of the session (loaded once; if it fails, it is retried).
static CATALOG: Mutex<Option<Arc<CockatriceCatalog>>> = Mutex::const_new(None);

/// The catalog: that on disk if it is less than a week old; otherwise, it is downloaded (and
/// without network the old one will do).
pub async fn catalog(
    external: &ExternalFetcher,
    cache: &Path,
) -> AppResult<Arc<CockatriceCatalog>> {
    let mut stored = CATALOG.lock().await;
    if let Some(c) = stored.as_ref() {
        return Ok(c.clone());
    }
    let path = cache.join(FILE_NAME);
    let fresh = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < EXPIRES_AFTER);
    let read = || std::fs::read_to_string(&path).ok();
    let xml = match (fresh, read()) {
        (true, Some(x)) => x,
        (_, old) => match external.download(URL, MAX_CATALOG).await {
            Ok(b) => {
                let x = String::from_utf8(b).map_err(|_| {
                    AppError::new(ErrorCode::InvalidInput).with("motivo", "cockatrice")
                })?;
                // It is only saved if it can be understood.
                CockatriceCatalog::read(&x)?;
                write_atomic(&path, x.as_bytes())?;
                x
            }
            Err(e) => old.ok_or(e)?,
        },
    };
    let c = Arc::new(CockatriceCatalog::read(&xml)?);
    *stored = Some(c.clone());
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const XML: &str = include_str!("../fixtures/cockatrice-tokens.xml");

    #[test]
    fn only_ones_scryfall_lacks() {
        let c = CockatriceCatalog::read(XML).unwrap();
        // Goblin has a Scryfall image: out. Kelp and the token without an image, in.
        assert_eq!(c.len(), 2);
        let kelp = &c.exact_matches("kelp")[0];
        assert_eq!(kelp.kind, "Token Creature — Plant Wall");
        assert_eq!(kelp.pt.as_deref(), Some("0/1"));
        assert_eq!(kelp.text, "Defender");
        assert_eq!(kelp.colors, "U");
        assert_eq!(kelp.creators, vec!["Wall of Kelp"]);
        assert!(kelp.images[0].1.ends_with("Kelp.jpeg"));
        assert!(c.exact_matches("Goblin").is_empty());
        // The id does not change between readings.
        assert_eq!(
            CockatriceCatalog::read(XML).unwrap().exact_matches("Kelp")[0].id,
            kelp.id
        );
        assert_eq!(c.by_id(&kelp.id).map(|f| f.name.as_str()), Some("Kelp"));
    }

    #[test]
    fn search_and_created_by() {
        let c = CockatriceCatalog::read(XML).unwrap();
        assert_eq!(c.search("Kel")[0].name, "Kelp");
        assert!(c.search("ke").is_empty());
        assert_eq!(c.created_by("Wall of Kelp")[0].name, "Kelp");
        assert!(c.created_by("Dragon Fodder").is_empty());
        let without = &c.exact_matches("Hechizo de prueba")[0];
        assert!(without.images.is_empty());
        assert_eq!(without.type_line(), "Token Sorcery");
    }

    #[test]
    fn broken_xml_is_rejected() {
        assert!(CockatriceCatalog::read("<cards><card>").is_err());
    }
}

/// Live test: `cargo test --lib cockatrice::live_tests -- --ignored --nocapture`.
#[cfg(test)]
mod live_tests {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn downloads_catalog_and_kelp_image() {
        let dir = tempfile::tempdir().unwrap();
        let e = ExternalFetcher::new().unwrap();
        let c = catalog(&e, dir.path()).await.unwrap();
        println!("{} tokens Scryfall does not have", c.len());
        let kelp = c.exact_matches("Kelp")[0].clone();
        println!("{kelp:?}");
        let b = e
            .download(&kelp.images[0].1, super::super::MAX_IMAGE)
            .await
            .unwrap();
        let cleaned = super::super::sanitize_image(&b).unwrap();
        println!("image: {} bytes → {} bytes", b.len(), cleaned.len());
    }
}
