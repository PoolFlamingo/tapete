//! **Optimizing the library images** ("Free up space"): the PNGs without transparency of the chosen
//! decks become JPEGs with the same dimensions and the originals are deleted from this device. With
//! the same rules and qualities as the optimized `.pbdeck` (`package::qualities_for`).
//!
//! 🛑 It cannot be undone, so the order matters:
//!
//! 1. All the JPEGs are made and saved in the store. The decks have not changed yet: cancelling or
//!    a failure here touches nothing (what is left over is collected by the usual `gc`).
//! 2. Each deck is rewritten in a transaction. Neither its date nor that of its version changes
//!    (`save_images`): the content is the same.
//! 3. An original is deleted only if nobody uses it any more: an image shared by an unchosen deck,
//!    a collection or the table stays.
//!
//! What is not worth it (transparency, flat colors) is recorded and not offered again: finding out
//! requires reading the image.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

use proxy_core::imaging::compact;
use proxy_core::model::{Deck, ImageOrigin};
use rayon::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::package;
use crate::state::AppState;
use crate::store::{decks, settings};

/// The images where it was already seen that it is not worth it.
pub(crate) const DISCARDED: &str = "optimizar.descartadas";
/// How many images are held in memory at once, at most.
const MAX_BATCH: usize = 16;

/// A deck with images that can be optimized.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OptimizableDeck {
    pub id: String,
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(rename = "imagenes")]
    pub images: u32,
    /// What would be saved in this deck, as if it shared nothing.
    #[ts(type = "number")]
    #[serde(rename = "ahorro")]
    pub savings: u64,
}

/// What optimizing these decks would free, counting what is shared.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OptimizeEstimate {
    #[serde(rename = "imagenes")]
    pub images: u32,
    #[ts(type = "number")]
    #[serde(rename = "libera")]
    pub freed: u64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OptimizeProgress {
    pub job_id: u32,
    #[serde(rename = "hechas")]
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OptimizeDone {
    pub job_id: u32,
    /// Images that have become JPEG.
    #[serde(rename = "imagenes")]
    pub images: u32,
    #[ts(type = "number")]
    #[serde(rename = "libera")]
    pub freed: u64,
    #[serde(rename = "cancelado")]
    pub cancelled: bool,
    pub error: Option<AppError>,
}

/// What was done.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OptimizeOutcome {
    pub images: u32,
    pub freed: u64,
    pub cancelled: bool,
}

fn discarded(st: &AppState) -> AppResult<BTreeSet<String>> {
    Ok(settings::get(&st.db, DISCARDED)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

/// What can be optimized in a deck, with its quality.
fn pending(
    st: &AppState,
    deck: &Deck,
    excluded: &BTreeSet<String>,
) -> AppResult<BTreeMap<String, u8>> {
    let mut c = package::qualities_for(deck, &st.blobs, &st.db)?;
    c.retain(|h, _| !excluded.contains(h));
    Ok(c)
}

/// The decks that have something to optimize.
pub fn optimizable_decks(st: &AppState) -> AppResult<Vec<OptimizableDeck>> {
    let excluded = discarded(st)?;
    let mut out = Vec::new();
    for r in decks::list(&st.db)? {
        let deck = decks::open(&st.db, &r.id)?;
        let p = pending(st, &deck, &excluded)?;
        let mut savings = 0u64;
        for (h, q) in &p {
            if let Some(f) = st.blobs.blob_record(&st.db, h)? {
                savings += f.bytes - package::jpeg_weight(&f, *q);
            }
        }
        if savings > 0 {
            out.push(OptimizableDeck {
                id: deck.id,
                name: deck.name,
                images: p.len() as u32,
                savings,
            });
        }
    }
    Ok(out)
}

/// What would really be freed: an original used by another deck is not deleted and its JPEG takes
/// up space on top.
pub fn estimate(st: &AppState, ids: &[String]) -> AppResult<OptimizeEstimate> {
    let excluded = discarded(st)?;
    let chosen: BTreeSet<&str> = ids.iter().map(String::as_str).collect();
    let mut c: BTreeMap<String, u8> = BTreeMap::new();
    for id in ids {
        merge_qualities(&mut c, pending(st, &decks::open(&st.db, id)?, &excluded)?);
    }
    let mut freed = 0i64;
    for (h, q) in &c {
        let Some(f) = st.blobs.blob_record(&st.db, h)? else {
            continue;
        };
        freed -= package::jpeg_weight(&f, *q) as i64;
        let usages = st.blobs.uses(&st.db, h)?;
        if !usages.others && usages.decks.iter().all(|d| chosen.contains(d.as_str())) {
            freed += f.bytes as i64;
        }
    }
    Ok(OptimizeEstimate {
        images: c.len() as u32,
        freed: freed.max(0) as u64,
    })
}

/// An image in several decks keeps the best quality asked of it.
fn merge_qualities(c: &mut BTreeMap<String, u8>, another: BTreeMap<String, u8>) {
    for (h, q) in another {
        let v = c.entry(h).or_insert(q);
        *v = (*v).max(q);
    }
}

/// Replaces every hash in the deck with the new one.
fn with_new_hashes(deck: &Deck, changes: &BTreeMap<String, String>) -> AppResult<Deck> {
    let internal =
        |e: serde_json::Error| AppError::new(crate::error::ErrorCode::Internal).with("detalle", e);
    let mut v = serde_json::to_value(deck).map_err(internal)?;
    package::replace_fingerprints(&mut v, changes);
    serde_json::from_value(v).map_err(internal)
}

/// Optimizes the decks `ids`. `advance(done, total)` is called after each batch.
pub fn optimize(
    st: &AppState,
    ids: &[String],
    cancelled: &AtomicBool,
    on_progress: impl Fn(u32, u32),
) -> AppResult<OptimizeOutcome> {
    let mut excluded = discarded(st)?;
    let mut opened_decks = Vec::with_capacity(ids.len());
    let mut c: BTreeMap<String, u8> = BTreeMap::new();
    for id in ids {
        let deck = decks::open(&st.db, id)?;
        merge_qualities(&mut c, pending(st, &deck, &excluded)?);
        opened_decks.push(deck);
    }
    let mut paths = Vec::with_capacity(c.len());
    for (h, q) in &c {
        if let Some((path, _)) = st.blobs.locate(&st.db, h)? {
            paths.push((h.clone(), path, *q));
        }
    }

    // 1. The JPEGs. Until this finishes, the decks do not change.
    let total = paths.len() as u32;
    let batch_size = rayon::current_num_threads().clamp(1, MAX_BATCH);
    let mut changes = BTreeMap::new();
    let mut completed = 0u32;
    let mut new_size = 0u64;
    on_progress(0, total);
    for chunk in paths.chunks(batch_size) {
        if cancelled.load(Ordering::SeqCst) {
            return Ok(OptimizeOutcome {
                cancelled: true,
                ..OptimizeOutcome::default()
            });
        }
        let finished = chunk
            .par_iter()
            .map(|(h, path, q)| {
                let bytes = std::fs::read(path)?;
                Ok((h, compact::png_to_jpeg(&bytes, *q)))
            })
            .collect::<AppResult<Vec<_>>>()?;
        for (h, jpeg) in finished {
            match jpeg {
                Some(j) => {
                    let img = st.blobs.put_bytes(&st.db, &j, ImageOrigin::Upload)?;
                    new_size += j.len() as u64;
                    changes.insert(h.clone(), img.blob);
                }
                None => {
                    excluded.insert(h.clone());
                }
            }
        }
        completed += chunk.len() as u32;
        on_progress(completed, total);
    }
    settings::set(
        &st.db,
        DISCARDED,
        &serde_json::to_string(&excluded)
            .map_err(|e| AppError::new(crate::error::ErrorCode::Internal).with("detalle", e))?,
    )?;

    // 2. The decks, each one all at once.
    for deck in &opened_decks {
        let fresh = with_new_hashes(deck, &changes)?;
        if fresh != *deck {
            decks::save_images(&st.db, &fresh)?;
        }
    }

    // 3. The originals nobody uses any more.
    let old_ones: Vec<&str> = changes.keys().map(String::as_str).collect();
    let deleted = st.blobs.delete_unused(&st.db, &old_ones)?;
    Ok(OptimizeOutcome {
        images: changes.len() as u32,
        freed: deleted.freed_bytes.saturating_sub(new_size),
        cancelled: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Paths;
    use proxy_core::model::*;

    fn photo(seed: u32, alpha: u8) -> Vec<u8> {
        let mut x = seed;
        let img = image::RgbaImage::from_fn(400, 300, |i, j| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let r = (x >> 28) as u8;
            image::Rgba([
                (i / 2) as u8 + r,
                (j / 2) as u8 + r,
                ((i + j) / 4) as u8 + r,
                alpha,
            ])
        });
        proxy_core::imaging::encode::png(&img).unwrap()
    }

    fn test_state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let st = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        (dir, st)
    }

    fn card(id: &str, front: FaceImage) -> DeckCard {
        DeckCard {
            id: id.into(),
            source: CardSource::Custom {
                scryfall_id: None,
                external: None,
            },
            front: Some(front),
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta::default(),
            design: None,
            mark: None,
        }
    }

    fn put(st: &AppState, bytes: &[u8]) -> FaceImage {
        st.blobs
            .put_bytes(&st.db, bytes, ImageOrigin::Upload)
            .unwrap()
    }

    fn deck(st: &AppState, name: &str, cards: Vec<DeckCard>) -> Deck {
        let mut d = decks::create(&st.db, name, None).unwrap();
        d.cards = cards;
        decks::save(&st.db, &d).unwrap();
        decks::open(&st.db, &d.id).unwrap()
    }

    fn dates(st: &AppState, id: &str) -> (i64, i64) {
        let c = st.db.conn().unwrap();
        let u = c
            .query_row("SELECT updated_at FROM decks WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .unwrap();
        let l = c
            .query_row(
                "SELECT actualizado FROM deck_linaje WHERE deck_id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        (u, l)
    }

    #[test]
    fn optimizing_deletes_original_and_keeps_dates() {
        let (_d, st) = test_state();
        let opaque = put(&st, &photo(1, 255));
        let d = deck(&st, "A", vec![card("c", opaque.clone())]);
        // A recognizable date: if it were touched, it would show even if it runs fast.
        {
            let c = st.db.conn().unwrap();
            c.execute("UPDATE decks SET updated_at = 123 WHERE id = ?1", [&d.id])
                .unwrap();
            c.execute(
                "UPDATE deck_linaje SET actualizado = 456 WHERE deck_id = ?1",
                [&d.id],
            )
            .unwrap();
        }
        let estimate = estimate(&st, std::slice::from_ref(&d.id)).unwrap();
        assert_eq!(estimate.images, 1);
        assert!(estimate.freed > 0);

        let r = optimize(
            &st,
            std::slice::from_ref(&d.id),
            &AtomicBool::new(false),
            |_, _| {},
        )
        .unwrap();
        assert_eq!(r.images, 1);
        assert!(r.freed > 0);

        let n = decks::open(&st.db, &d.id).unwrap();
        let f = n.cards[0].front.as_ref().unwrap();
        assert_ne!(f.blob, opaque.blob);
        assert_eq!((f.width, f.height), (400, 300));
        assert_eq!(
            st.blobs.blob_record(&st.db, &f.blob).unwrap().unwrap().ext,
            "jpg"
        );
        // The original is gone, both from the database and from disk.
        assert!(st.blobs.locate(&st.db, &opaque.blob).unwrap().is_none());
        assert_eq!(dates(&st, &d.id), (123, 456));
        // There is nothing left to offer.
        assert!(optimizable_decks(&st).unwrap().is_empty());
    }

    #[test]
    fn shared_image_stays_until_unused() {
        let (_d, st) = test_state();
        let shared = put(&st, &photo(1, 255));
        let a = deck(&st, "A", vec![card("c", shared.clone())]);
        let b = deck(&st, "B", vec![card("c", shared.clone())]);
        // If only one is chosen, nothing is freed: the original is still needed.
        assert_eq!(estimate(&st, std::slice::from_ref(&a.id)).unwrap().freed, 0);

        optimize(
            &st,
            std::slice::from_ref(&a.id),
            &AtomicBool::new(false),
            |_, _| {},
        )
        .unwrap();
        assert!(st.blobs.locate(&st.db, &shared.blob).unwrap().is_some());
        assert_eq!(
            decks::open(&st.db, &b.id).unwrap().cards[0],
            b.cards[0],
            "the other deck does not change"
        );
        // The second one points to the same JPEG and then it is deleted.
        optimize(
            &st,
            std::slice::from_ref(&b.id),
            &AtomicBool::new(false),
            |_, _| {},
        )
        .unwrap();
        assert!(st.blobs.locate(&st.db, &shared.blob).unwrap().is_none());
        assert_eq!(
            decks::open(&st.db, &a.id).unwrap().cards[0].front,
            decks::open(&st.db, &b.id).unwrap().cards[0].front
        );
    }

    #[test]
    fn images_used_elsewhere_are_not_deleted() {
        let (_d, st) = test_state();
        let img = put(&st, &photo(1, 255));
        let a = deck(&st, "A", vec![card("c", img.clone())]);
        st.db
            .conn()
            .unwrap()
            .execute(
                "INSERT INTO blob_refs (owner_kind, owner_id, blob) VALUES ('mesa', 'tapete', ?1)",
                [&img.blob],
            )
            .unwrap();
        optimize(
            &st,
            std::slice::from_ref(&a.id),
            &AtomicBool::new(false),
            |_, _| {},
        )
        .unwrap();
        assert!(st.blobs.locate(&st.db, &img.blob).unwrap().is_some());
    }

    #[test]
    fn cancelling_changes_nothing() {
        let (_d, st) = test_state();
        let img = put(&st, &photo(1, 255));
        let a = deck(&st, "A", vec![card("c", img.clone())]);
        let r = optimize(
            &st,
            std::slice::from_ref(&a.id),
            &AtomicBool::new(true),
            |_, _| {},
        )
        .unwrap();
        assert!(r.cancelled);
        assert_eq!(decks::open(&st.db, &a.id).unwrap(), a);
        assert!(st.blobs.locate(&st.db, &img.blob).unwrap().is_some());
    }

    #[test]
    fn unprofitable_images_are_not_offered_again() {
        let (_d, st) = test_state();
        let with_alpha = put(&st, &photo(1, 200));
        let a = deck(&st, "A", vec![card("c", with_alpha.clone())]);
        assert_eq!(optimizable_decks(&st).unwrap().len(), 1);
        let r = optimize(
            &st,
            std::slice::from_ref(&a.id),
            &AtomicBool::new(false),
            |_, _| {},
        )
        .unwrap();
        assert_eq!(r.images, 0);
        assert_eq!(decks::open(&st.db, &a.id).unwrap(), a);
        assert!(optimizable_decks(&st).unwrap().is_empty());
    }
}
