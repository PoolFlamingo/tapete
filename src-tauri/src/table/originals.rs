//! **Originals in my language** (E9): in each player's table settings
//! one can choose to see one's cards with the Scryfall printing in the
//! interface language (with the English one as fallback) instead of one's proxies.
//! It is only for the screen of whoever asks: nothing is sent to anyone.
//!
//! Each card with a Scryfall link (`CardOrigin.scryfall_id`) is searched by
//! its set and number (`CardApi::card_lang`, one request per card at the
//! limiter's pace) and its faces are downloaded to `app_cache_dir/mesa/s/`, where
//! `tapimg://…/m/s/<id>/<cara>/<ancho>` already serves them. Unlinked custom ones and
//! playmats do not go through here.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use table_engine::model::ImageRef;
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::scryfall::client::CardApi;
use crate::scryfall::image as card_image;
use crate::scryfall::models::ScryCard;

use super::images::{is_scryfall_id, save_scryfall_in, scryfall_path_in};

/// What the screen receives (`table://originals`) when a card already has
/// its printing in the requested language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableOriginal {
    /// The table card (its Scryfall printing).
    pub scryfall_id: String,
    /// The requested language (Scryfall code).
    pub language: String,
    /// Its faces in the requested language or, if it does not exist, in English. Empty: there is
    /// no other printing and the card stays as it is.
    pub faces: Vec<ImageRef>,
}

/// The Scryfall code each interface language is requested with: those that
/// have no printed cards (Romanian, Polish, Dutch, Ukrainian) request
/// English. `None`: a code that is not the app's.
pub fn card_language_for(code: &str) -> Option<&'static str> {
    Some(match code {
        "es" => "es",
        "en" => "en",
        "fr" => "fr",
        "de" => "de",
        "it" => "it",
        "pt" => "pt",
        "ru" => "ru",
        "ja" => "ja",
        "ko" => "ko",
        "zhs" => "zhs",
        "zht" => "zht",
        "ro" | "pl" | "nl" | "uk" => "en",
        _ => return None,
    })
}

/// The printing of `card` in `language` or, if it does not exist, in English; with its
/// faces already downloaded. `None` if there is neither of the two (or it is the same
/// card and there is nothing to change).
pub async fn localize<A: CardApi>(
    api: &A,
    folder: &Path,
    card: &ScryCard,
    language: &str,
) -> AppResult<Option<Vec<ImageRef>>> {
    let mut target = None;
    for lang in [language, "en"] {
        if card.lang == lang {
            target = Some(card.clone());
            break;
        }
        if let Some(c) = api
            .card_lang(&card.set, &card.collector_number, lang)
            .await?
        {
            target = Some(c);
            break;
        }
    }
    let Some(target) = target else {
        return Ok(None);
    };
    if !is_scryfall_id(&target.id) {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    let n = if target.is_dfc() { 2 } else { 1 };
    let mut faces = Vec::new();
    for i in 0..n {
        let Some((url, _)) = target.print_url(i) else {
            continue;
        };
        let face = i as u8;
        // One in low resolution may be there from before, as blurry as Scryfall has it: it is looked
        // at again (once per session, `MEMORY`).
        if !scryfall_path_in(folder, &target.id, face).exists() || card_image::is_lowres(&target) {
            let Some(best) = card_image::of(api, &target, i).await? else {
                continue;
            };
            let img = tapete_core::imaging::decode::decode(&best.bytes)?;
            save_scryfall_in(folder, &target.id, face, &img)?;
        }
        faces.push(ImageRef::Scryfall {
            id: target.id.clone(),
            face,
            url,
        });
    }
    Ok((!faces.is_empty()).then_some(faces))
}

/// What was already resolved (or is being resolved) in this app session,
/// per card and language: asking for the same twice does not repeat requests.
#[derive(Debug, Clone)]
enum EntryState {
    InProgress,
    Done(Vec<ImageRef>),
}

static MEMORY: OnceLock<Mutex<BTreeMap<(String, String), EntryState>>> = OnceLock::new();

fn memory() -> std::sync::MutexGuard<'static, BTreeMap<(String, String), EntryState>> {
    match MEMORY.get_or_init(Mutex::default).lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    }
}

/// What to do with a requested card: it is there (sent again), it is being
/// done (its notice is awaited) or it is time to resolve it (and it is marked in progress).
pub enum Claim {
    Resend(TableOriginal),
    Resolve,
    Wait,
}

pub fn claim(scryfall_id: &str, language: &str) -> Claim {
    let mut m = memory();
    let key = (scryfall_id.to_string(), language.to_string());
    match m.get(&key) {
        Some(EntryState::Done(c)) => Claim::Resend(TableOriginal {
            scryfall_id: key.0,
            language: key.1,
            faces: c.clone(),
        }),
        Some(EntryState::InProgress) => Claim::Wait,
        None => {
            m.insert(key, EntryState::InProgress);
            Claim::Resolve
        }
    }
}

/// Records the result; if it failed, the mark is removed so it can be retried.
pub fn finish(scryfall_id: &str, language: &str, faces: Option<Vec<ImageRef>>) {
    let mut m = memory();
    let key = (scryfall_id.to_string(), language.to_string());
    match faces {
        Some(c) => {
            m.insert(key, EntryState::Done(c));
        }
        None => {
            m.remove(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scryfall::models::{Collection, Identifier};
    use serde_json::json;
    use std::sync::Mutex;

    const EN: &str = "11111111-1111-1111-1111-111111111111";
    const ES: &str = "22222222-2222-2222-2222-222222222222";
    const DFC_EN: &str = "33333333-3333-3333-3333-333333333333";

    fn card(v: serde_json::Value) -> ScryCard {
        serde_json::from_value(v).unwrap()
    }

    /// A fake Scryfall: the English and Spanish printings of a
    /// card, and a two-faced one that only exists in English.
    struct Fake {
        cards: Vec<ScryCard>,
        downloads: Mutex<Vec<String>>,
        queries: Mutex<Vec<String>>,
    }

    fn fake() -> Fake {
        let img = |id: &str| json!({"png": format!("https://cards.scryfall.io/{id}.png")});
        Fake {
            cards: vec![
                card(
                    json!({"id":EN,"name":"Sol Ring","lang":"en","set":"cmm","collector_number":"410","layout":"normal","image_uris":img("en")}),
                ),
                card(
                    json!({"id":ES,"name":"Sol Ring","lang":"es","set":"cmm","collector_number":"410","layout":"normal","image_uris":img("es")}),
                ),
                card(
                    json!({"id":DFC_EN,"name":"Delver of Secrets // Insectile Aberration","lang":"en","set":"isd","collector_number":"51","layout":"transform",
                    "card_faces":[{"name":"Delver of Secrets","image_uris":img("d0")},{"name":"Insectile Aberration","image_uris":img("d1")}]}),
                ),
            ],
            downloads: Mutex::default(),
            queries: Mutex::default(),
        }
    }

    impl CardApi for Fake {
        async fn collection(&self, _: &[Identifier]) -> AppResult<Collection> {
            Ok(Collection {
                data: vec![],
                not_found: vec![],
            })
        }
        async fn card(&self, id: &str) -> AppResult<Option<ScryCard>> {
            Ok(self.cards.iter().find(|c| c.id == id).cloned())
        }
        async fn card_lang(&self, set: &str, n: &str, lang: &str) -> AppResult<Option<ScryCard>> {
            self.queries.lock().unwrap().push(lang.to_string());
            Ok(self
                .cards
                .iter()
                .find(|c| c.set == set && c.collector_number == n && c.lang == lang)
                .cloned())
        }
        async fn search(&self, _: &str, _: bool, _: usize) -> AppResult<Vec<ScryCard>> {
            Ok(vec![])
        }
        async fn download(&self, url: &str) -> AppResult<Vec<u8>> {
            self.downloads.lock().unwrap().push(url.to_string());
            let mut png = std::io::Cursor::new(Vec::new());
            image::RgbaImage::from_pixel(8, 11, image::Rgba([200, 30, 30, 255]))
                .write_to(&mut png, image::ImageFormat::Png)
                .unwrap();
            Ok(png.into_inner())
        }
    }

    fn temporary(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("tapete-orig-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn id_of(r: &ImageRef) -> &str {
        match r {
            ImageRef::Scryfall { id, .. } => id,
            _ => "",
        }
    }

    #[tokio::test]
    async fn spanish_gets_spanish_printing_downloaded_once() {
        let api = fake();
        let dir = temporary("es");
        let en = api.cards[0].clone();
        let faces = localize(&api, &dir, &en, "es").await.unwrap().unwrap();
        assert_eq!(faces.len(), 1);
        assert_eq!(id_of(&faces[0]), ES);
        assert!(scryfall_path_in(&dir, ES, 0).exists());
        // Again: the image is already there, it is not downloaded again.
        localize(&api, &dir, &en, "es").await.unwrap();
        assert_eq!(api.downloads.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn missing_language_falls_back_to_english() {
        let api = fake();
        let dir = temporary("de");
        // German does not exist: the English one, which is the card itself (it is not asked for).
        let en = api.cards[0].clone();
        let faces = localize(&api, &dir, &en, "de").await.unwrap().unwrap();
        assert_eq!(id_of(&faces[0]), EN);
        assert_eq!(*api.queries.lock().unwrap(), vec!["de".to_string()]);
    }

    #[tokio::test]
    async fn double_faced_card_downloads_both() {
        let api = fake();
        let dir = temporary("dfc");
        let d = api.cards[2].clone();
        let faces = localize(&api, &dir, &d, "en").await.unwrap().unwrap();
        assert_eq!(faces.len(), 2);
        assert!(scryfall_path_in(&dir, DFC_EN, 1).exists());
    }

    #[tokio::test]
    async fn with_neither_printing_card_stays_as_is() {
        let api = fake();
        let dir = temporary("nada");
        // A card in Spanish that has no English or Japanese printing.
        let lone_card = card(
            json!({"id":ES,"name":"X","lang":"es","set":"zzz","collector_number":"1","layout":"normal"}),
        );
        assert_eq!(localize(&api, &dir, &lone_card, "ja").await.unwrap(), None);
    }

    #[test]
    fn languages_without_cards_use_english_and_odd_codes_fail() {
        assert_eq!(card_language_for("ro"), Some("en"));
        assert_eq!(card_language_for("zhs"), Some("zhs"));
        assert_eq!(card_language_for("../x"), None);
    }

    #[test]
    fn a_double_request_resolves_once() {
        let id = "44444444-4444-4444-4444-444444444444";
        assert!(matches!(claim(id, "es"), Claim::Resolve));
        assert!(matches!(claim(id, "es"), Claim::Wait));
        // Another language is another thing.
        assert!(matches!(claim(id, "fr"), Claim::Resolve));
        finish(id, "es", Some(vec![ImageRef::Generic]));
        assert!(matches!(claim(id, "es"), Claim::Resend(_)));
        // If it failed, it can be retried.
        finish(id, "fr", None);
        assert!(matches!(claim(id, "fr"), Claim::Resolve));
    }
}
