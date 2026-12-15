//! **All Scryfall card names** (`/catalog/card-names`, ~30,000 names in English), to recognize
//! locally any line the OCR reads on a custom card: the title, the footer (where many put the
//! original name) or any other one.
//!
//! It is downloaded the first time it is needed to `app_cache_dir` (it can be deleted without
//! losing anything) and refreshed if it is more than a week old.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use tokio::sync::OnceCell;

use crate::commands::identify::{normalize, similarity};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::client::Scryfall;
use crate::store::blobs::write_atomic;

const FILE_NAME: &str = "scryfall-card-names.json";
const SETS_FILE_NAME: &str = "scryfall-set-codes.json";
const EXPIRES_AFTER: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// From what similarity a misread line counts as that name.
const THRESHOLD: f64 = 0.85;

static INDEX: OnceCell<Arc<NameIndex>> = OnceCell::const_new();

/// The names, by their normalized form. Double-faced cards go in whole ("A // B") and by each face.
#[derive(Debug, Default)]
pub struct NameIndex {
    exact_names: HashMap<String, String>,
    /// The same ones, with the letters OCR confuses made equal (`fold`).
    folded_names: HashMap<String, String>,
}

/// Makes equal what OCR confuses: `l`, `1` and `|` with `i` ("lsland"), and `0` with `o`.
pub fn fold(normalized: &str) -> String {
    normalized
        .chars()
        .map(|c| match c {
            'l' | '1' | '|' => 'i',
            '0' => 'o',
            c => c,
        })
        .collect()
}

/// How a name has been found in a line.
#[derive(Debug, Clone, PartialEq)]
pub struct NameMatch {
    pub name: String,
    pub similarity: f64,
}

impl NameIndex {
    pub fn new(names: &[String]) -> NameIndex {
        let mut exact_names = HashMap::new();
        for n in names {
            exact_names.insert(normalize(n), n.clone());
            if n.contains("//") {
                for face in n.split("//") {
                    exact_names
                        .entry(normalize(face))
                        .or_insert_with(|| n.clone());
                }
            }
        }
        let folded_names = exact_names
            .iter()
            .map(|(k, v)| (fold(k), v.clone()))
            .collect();
        NameIndex {
            exact_names,
            folded_names,
        }
    }

    pub fn len(&self) -> usize {
        self.exact_names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.exact_names.is_empty()
    }

    /// The name that is exactly this line (without accents or punctuation).
    pub fn exact_name(&self, text_line: &str) -> Option<String> {
        let n = normalize(text_line);
        self.exact_names
            .get(&n)
            .or_else(|| self.folded_names.get(&fold(&n)))
            .cloned()
    }

    /// The name the line starts with, the longest one ("Jodah, Archmage Eternal S J" → "Jodah,
    /// Archmage Eternal"). Only names of two words or more, so as not to confuse "Island" with the
    /// start of a sentence.
    pub fn at_start(&self, text_line: &str) -> Option<String> {
        let n = normalize(text_line);
        let words: Vec<&str> = n.split(' ').collect();
        (2..=words.len())
            .rev()
            .find_map(|k| self.exact_names.get(&words[..k].join(" ")).cloned())
    }

    /// The most similar name, if it is similar enough (a misread letter, a missing one…). It walks
    /// the whole catalog: only for a few lines.
    pub fn similarity(&self, text_line: &str) -> Option<NameMatch> {
        let n = normalize(text_line);
        let length = n.chars().count();
        if length < 4 {
            return None;
        }
        let mut best: Option<(&str, f64)> = None;
        for (key, name) in &self.exact_names {
            let other = key.chars().count();
            // With more than 15 % length difference it cannot reach the threshold.
            if (other as f64 - length as f64).abs() > length.max(other) as f64 * (1.0 - THRESHOLD) {
                continue;
            }
            let p = similarity(&n, key);
            if p >= THRESHOLD && best.is_none_or(|(_, m)| p > m) {
                best = Some((name, p));
            }
        }
        best.map(|(name, similarity)| NameMatch {
            name: name.to_string(),
            similarity,
        })
    }
}

/// The index, loaded once per session (from disk or from Scryfall). If it fails (no network and no
/// copy), the failure is not kept: it is retried next time.
pub async fn name_index(scryfall: &Scryfall, cache: &Path) -> AppResult<Arc<NameIndex>> {
    INDEX
        .get_or_try_init(|| async {
            let names = catalog(&cache.join(FILE_NAME), || scryfall.card_names()).await?;
            Ok(Arc::new(NameIndex::new(&names)))
        })
        .await
        .cloned()
}

static SETS: OnceCell<Arc<HashSet<String>>> = OnceCell::const_new();

/// The codes of all Scryfall sets, in lowercase: to recognize the set in the footer of a custom
/// card ("NEO • SP"). Like the name catalog: in `app_cache_dir`, refreshed every week.
pub async fn set_codes(scryfall: &Scryfall, cache: &Path) -> AppResult<Arc<HashSet<String>>> {
    SETS.get_or_try_init(|| async {
        let codes = catalog(&cache.join(SETS_FILE_NAME), || async {
            Ok(scryfall
                .sets()
                .await?
                .into_iter()
                .map(|s| s.code.to_lowercase())
                .collect())
        })
        .await?;
        Ok(Arc::new(codes.into_iter().collect()))
    })
    .await
    .cloned()
}

/// A list saved at `path`: that on disk if it is less than a week old; otherwise, that of
/// `download` (and it is saved); without network, the old one if there is one.
async fn catalog<F, Fut>(path: &Path, download: F) -> AppResult<Vec<String>>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = AppResult<Vec<String>>>,
{
    let read = || {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok())
    };
    let fresh = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < EXPIRES_AFTER);
    if fresh {
        if let Some(n) = read() {
            return Ok(n);
        }
    }
    match download().await {
        Ok(n) if !n.is_empty() => {
            let json = serde_json::to_vec(&n)
                .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
            write_atomic(path, &json)?;
            Ok(n)
        }
        // Without network, the old copy will do.
        other => read().ok_or_else(|| {
            other
                .err()
                .unwrap_or_else(|| AppError::new(ErrorCode::Network))
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name_index() -> NameIndex {
        NameIndex::new(&[
            "Jodah, Archmage Eternal".into(),
            "Sol Ring".into(),
            "Island".into(),
            "Delver of Secrets // Insectile Aberration".into(),
        ])
    }

    #[test]
    fn exact_ignoring_signs_and_case() {
        let i = name_index();
        assert_eq!(i.len(), 6);
        assert_eq!(
            i.exact_name("jodah archmage eternal").as_deref(),
            Some("Jodah, Archmage Eternal")
        );
        assert_eq!(
            i.exact_name("Insectile Aberration").as_deref(),
            Some("Delver of Secrets // Insectile Aberration")
        );
        assert_eq!(i.exact_name("Rimuru, Rey Demonio"), None);
        // What OCR confuses.
        assert_eq!(i.exact_name("lsland").as_deref(), Some("Island"));
        assert_eq!(i.exact_name("S0l Ring").as_deref(), Some("Sol Ring"));
    }

    #[test]
    fn at_start_of_a_line() {
        let i = name_index();
        assert_eq!(
            i.at_start("Jodah, Archmage Eternal S J").as_deref(),
            Some("Jodah, Archmage Eternal")
        );
        // A single word is not enough.
        assert_eq!(i.at_start("Island of the dead"), None);
    }

    #[test]
    fn one_misread_letter() {
        let i = name_index();
        let h = i.similarity("Jodah, Archmage Eterna").unwrap();
        assert_eq!(h.name, "Jodah, Archmage Eternal");
        assert!(h.similarity > 0.9);
        assert_eq!(i.similarity("Criatura legendaria"), None);
    }
}

/// Live test (network): `cargo test --lib names::live_tests -- --ignored --nocapture`.
#[cfg(test)]
mod live_tests {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn downloads_and_searches() {
        let dir = std::env::temp_dir().join("tapete-nombres");
        std::fs::create_dir_all(&dir).unwrap();
        let s = Scryfall::new().unwrap();
        let i = name_index(&s, &dir).await.unwrap();
        println!("{} names", i.len());
        assert_eq!(
            i.exact_name("Jodah, Archmage Eternal").as_deref(),
            Some("Jodah, Archmage Eternal")
        );
        let t = std::time::Instant::now();
        let h = i.similarity("Jodah, Archmage Eterna").unwrap();
        println!("{h:?} en {:?}", t.elapsed());
        assert_eq!(h.name, "Jodah, Archmage Eternal");
    }
}
