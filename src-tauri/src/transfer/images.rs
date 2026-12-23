//! **Downloading the missing images** after receiving "original cards only":
//! the linked custom ones became their Scryfall card without an image
//! (`tapete_core::share`), and tokens from another source keep their
//! reference. A job with progress and cancellable (`runJob` on the
//! screen) downloads them with `fetch_card` and `card_fetch_external`.
//!
//! The deck card is completed with what arrives (`share::complete`) and
//! **keeps its id**, so the game lists, the cover and the marks
//! remain valid. What was already downloaded is saved every few cards: if
//! cancelled, it is not lost.

use std::sync::atomic::{AtomicBool, Ordering};

use tapete_core::share::{self, Origin, PendingImage};

use crate::commands::cards::fetch_card;
use crate::error::{AppResult, ErrorCode};
use crate::scryfall::client::CardApi;
use crate::state::AppState;
use crate::store::decks;

/// Every how many cards the deck is saved.
const SAVE_EVERY: usize = 10;

/// What was done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImageDownloads {
    pub downloaded: u32,
    pub failed: u32,
    pub cancelled: bool,
}

/// Where to get a card from.
async fn fetch<A: CardApi>(
    api: &A,
    st: &AppState,
    origin: &Origin,
) -> AppResult<tapete_core::model::DeckCard> {
    match origin {
        Origin::Scryfall(id) | Origin::Token(id) => fetch_card(api, st, id).await,
        Origin::External(r) => match r.source {
            tapete_core::model::CardSourceKind::Cockatrice => {
                crate::sources::cockatrice_card(st, &r.id).await
            }
        },
    }
}

/// Saves the fetched cards in the deck as it is now in the database.
fn save(
    st: &AppState,
    deck_id: &str,
    fetched: &mut Vec<(String, tapete_core::model::DeckCard)>,
) -> AppResult<()> {
    if fetched.is_empty() {
        return Ok(());
    }
    let mut deck = decks::open(&st.db, deck_id)?;
    for (id, card) in fetched.drain(..) {
        if let Some(c) = deck.cards.iter_mut().find(|c| c.id == id) {
            share::complete(c, card);
        }
    }
    decks::save(&st.db, &deck)?;
    Ok(())
}

/// Downloads the images the deck lacks. `advance(done, total)` is called
/// after each card.
pub async fn complete<A: CardApi>(
    api: &A,
    st: &AppState,
    deck_id: &str,
    cancelled: &AtomicBool,
    advance: impl Fn(u32, u32),
) -> AppResult<ImageDownloads> {
    let deck = decks::open(&st.db, deck_id)?;
    let pending: Vec<PendingImage> = share::pending(&deck);
    let total = pending.len() as u32;
    let mut r = ImageDownloads::default();
    let mut fetched = Vec::new();
    advance(0, total);
    for (i, p) in pending.iter().enumerate() {
        if cancelled.load(Ordering::SeqCst) {
            r.cancelled = true;
            break;
        }
        match fetch(api, st, &p.origin).await {
            Ok(c) if c.front.is_some() => {
                fetched.push((p.card.clone(), c));
                r.downloaded += 1;
            }
            Ok(_) => r.failed += 1,
            Err(e) if e.code == ErrorCode::Cancelled => {
                r.cancelled = true;
                break;
            }
            Err(e) => {
                tracing::warn!(code = ?e.code, "transfer: could not download an image");
                r.failed += 1;
            }
        }
        if fetched.len() >= SAVE_EVERY {
            save(st, deck_id, &mut fetched)?;
        }
        advance(i as u32 + 1, total);
    }
    save(st, deck_id, &mut fetched)?;
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scryfall::client::CardApi;
    use crate::scryfall::models::{Collection, ScryCard};
    use crate::state::{AppState, Paths};
    use crate::store::blobs::tests::png;
    use serde_json::json;
    use std::sync::atomic::AtomicBool;
    use std::sync::Mutex;
    use tapete_core::model::{
        BackSpec, CardEdits, CardMarker, CardMeta, CardSource, Deck, DeckCard, ImageOrigin,
    };

    /// A fake Scryfall: gives the cards it has and downloads real PNGs.
    struct Api {
        cards: Vec<ScryCard>,
        downloads: Mutex<Vec<String>>,
    }

    impl CardApi for Api {
        async fn collection(
            &self,
            _: &[crate::scryfall::models::Identifier],
        ) -> AppResult<Collection> {
            Ok(Collection::default())
        }
        async fn card(&self, id: &str) -> AppResult<Option<ScryCard>> {
            Ok(self.cards.iter().find(|c| c.id == id).cloned())
        }
        async fn card_lang(&self, _: &str, _: &str, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn search(&self, _: &str, _: bool, _: usize) -> AppResult<Vec<ScryCard>> {
            Ok(Vec::new())
        }
        async fn download(&self, url: &str) -> AppResult<Vec<u8>> {
            self.downloads.lock().unwrap().push(url.to_string());
            let seed = url.bytes().fold(0u8, |a, b| a.wrapping_add(b));
            Ok(png(6, 8, seed))
        }
    }

    fn scry(id: &str) -> ScryCard {
        serde_json::from_value(json!({
            "id": id, "name": format!("Carta {id}"), "lang": "en", "set": "cmm",
            "collector_number": "1", "layout": "normal", "highres_image": true,
            "image_status": "highres_scan",
            "image_uris": {"png": format!("https://img/{id}.png")}
        }))
        .unwrap()
    }

    fn state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        (dir, s)
    }

    /// A freshly received "originals only" deck with `n` linked custom ones
    /// (plus one unlinked, which stays as a blank slot).
    fn received_deck(st: &AppState, n: usize) -> Deck {
        let origin = {
            let dir = tempfile::tempdir().unwrap();
            let s = AppState::open(Paths {
                data: dir.path().join("d"),
                cache: dir.path().join("c"),
            })
            .unwrap();
            let back_image = s.blobs.generic_back(&s.db).unwrap();
            let mut d =
                crate::store::decks::create(&s.db, "Con propias", Some(back_image)).unwrap();
            for i in 0..n {
                let img = s
                    .blobs
                    .put_bytes(&s.db, &png(20, 28, i as u8 + 1), ImageOrigin::Upload)
                    .unwrap();
                d.cards.push(DeckCard {
                    id: format!("c{i}"),
                    source: CardSource::Custom {
                        scryfall_id: Some(format!("s{i}")),
                        external: None,
                    },
                    front: Some(img),
                    back: BackSpec::DeckDefault,
                    edits: CardEdits::default(),
                    locked: false,
                    meta: CardMeta {
                        name: format!("Carta s{i}"),
                        ..CardMeta::default()
                    },
                    design: None,
                    mark: (i == 0).then_some(CardMarker::Sideboard),
                    own_data: None,
                });
            }
            crate::store::decks::save(&s.db, &d).unwrap();
            let path = dir.path().join("x.tapdeck");
            crate::package::export(&d, &path, &s.blobs, &s.db).unwrap();
            let f = std::fs::File::open(&path).unwrap();
            crate::package::import_with(
                std::io::BufReader::new(f),
                &st.blobs,
                &st.db,
                &crate::package::ImportOptions {
                    only_originals: true,
                    ..Default::default()
                },
            )
            .unwrap()
        };
        origin
    }

    #[tokio::test]
    async fn ten_linked_customs_become_ten_scryfall_cards() {
        let (_dir, st) = state();
        let deck = received_deck(&st, 10);
        assert_eq!(share::pending(&deck).len(), 10);
        assert!(deck.cards.iter().all(|c| c.front.is_none()));
        let api = Api {
            cards: (0..10).map(|i| scry(&format!("s{i}"))).collect(),
            downloads: Mutex::new(Vec::new()),
        };
        let advances = Mutex::new(Vec::new());
        let r = complete(&api, &st, &deck.id, &AtomicBool::new(false), |h, t| {
            advances.lock().unwrap().push((h, t));
        })
        .await
        .unwrap();
        assert_eq!(
            r,
            ImageDownloads {
                downloaded: 10,
                failed: 0,
                cancelled: false
            }
        );
        // Progress goes from 0 to 10.
        let a = advances.lock().unwrap();
        assert_eq!(a.first(), Some(&(0, 10)));
        assert_eq!(a.last(), Some(&(10, 10)));
        // The database deck: 10 Scryfall cards with their image, with their ids.
        let now = crate::store::decks::open(&st.db, &deck.id).unwrap();
        for (before, c) in deck.cards.iter().zip(&now.cards) {
            assert_eq!(c.id, before.id, "the card keeps its id");
            assert!(matches!(c.source, CardSource::Scryfall { .. }));
            let f = c.front.as_ref().expect("with its image");
            assert!(st.blobs.locate(&st.db, &f.blob).unwrap().is_some());
            assert_eq!(f.origin, ImageOrigin::ScryfallPng);
            assert_eq!(c.mark, before.mark, "and its mark");
        }
        assert!(share::pending(&now).is_empty());
    }

    #[tokio::test]
    async fn failed_downloads_are_counted_and_cancellable() {
        let (_dir, st) = state();
        let deck = received_deck(&st, 5);
        // Scryfall only knows three.
        let api = Api {
            cards: (0..3).map(|i| scry(&format!("s{i}"))).collect(),
            downloads: Mutex::new(Vec::new()),
        };
        let r = complete(&api, &st, &deck.id, &AtomicBool::new(false), |_, _| {})
            .await
            .unwrap();
        assert_eq!((r.downloaded, r.failed, r.cancelled), (3, 2, false));
        let now = crate::store::decks::open(&st.db, &deck.id).unwrap();
        assert_eq!(share::pending(&now).len(), 2);

        // Cancel: it stops and what was already downloaded stays.
        let (_d2, st2) = state();
        let deck2 = received_deck(&st2, 6);
        let api2 = Api {
            cards: (0..6).map(|i| scry(&format!("s{i}"))).collect(),
            downloads: Mutex::new(Vec::new()),
        };
        let cancelled = AtomicBool::new(false);
        let r = complete(&api2, &st2, &deck2.id, &cancelled, |done_count, _| {
            if done_count == 2 {
                cancelled.store(true, Ordering::SeqCst);
            }
        })
        .await
        .unwrap();
        assert!(r.cancelled);
        assert_eq!(r.downloaded, 2);
        let now = crate::store::decks::open(&st2.db, &deck2.id).unwrap();
        assert_eq!(share::pending(&now).len(), 4);
        // A deck that does not exist.
        assert!(
            complete(&api2, &st2, "no-existe", &AtomicBool::new(false), |_, _| {})
                .await
                .is_err()
        );
    }
}
