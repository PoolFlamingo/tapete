//! **The image of a card, the best there is.** Scryfall's PNG and, if it only has a low-resolution
//! scan (`image_status: "lowres"`, almost every card that is not in English), the sharp one of
//! Gatherer, the catalogue of Wizards, which has the same printing in the same language.
//!
//! - It is asked by the id Scryfall gives of each printing (`multiverse_ids`), never by name, and
//!   what comes is compared with Scryfall's (`tapete_core::imaging::sharper`): Gatherer answers with a
//!   card back, the other face or a tiny image without saying so.
//! - 🛑 It never stops anything: without Gatherer, Scryfall's image.
//! - The deck card says it (`CardMeta::image_status` = `GATHERER`): the table shares the image with
//!   the others instead of telling them to download Scryfall's (`table/setup.rs`).

use std::sync::atomic::{AtomicBool, Ordering};

use futures::future::join_all;
use serde::Serialize;
use tapete_core::imaging::sharper::{compare, Verdict};
use tapete_core::model::{CardMeta, FaceImage, ImageOrigin};
use ts_rs::TS;

use super::client::CardApi;
use super::models::{Identifier, ScryCard};
use super::resolve::ResolveStore;
use crate::error::AppResult;

/// What is known of an image beyond what Scryfall says of it (`CardMeta::image_status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    AsScryfallSays,
    /// Scryfall calls it low resolution, but it is as sharp as Gatherer's.
    Sharp,
    /// It is Gatherer's.
    Gatherer,
}

/// `CardMeta::image_status` of a card whose image is Gatherer's.
pub const GATHERER: &str = "gatherer";
/// And of one that was already sharp.
const SHARP: &str = "sharp";

impl Quality {
    pub fn is_good(self) -> bool {
        self != Quality::AsScryfallSays
    }

    fn status(self) -> Option<&'static str> {
        match self {
            Quality::AsScryfallSays => None,
            Quality::Sharp => Some(SHARP),
            Quality::Gatherer => Some(GATHERER),
        }
    }

    /// Notes it in the card: it no longer has a low-resolution image.
    pub fn note(self, meta: &mut CardMeta) {
        if let Some(status) = self.status() {
            meta.image_status = Some(status.to_string());
            meta.highres = true;
        }
    }
}

/// The image of a face.
#[derive(Debug, Clone)]
pub struct CardImage {
    pub bytes: Vec<u8>,
    /// Gatherer's is left exactly like Scryfall's, and an origin of its own would stop earlier
    /// versions from opening the deck.
    pub origin: ImageOrigin,
    pub quality: Quality,
}

/// Does Scryfall say that it only has a small scan of it?
pub fn is_lowres(c: &ScryCard) -> bool {
    c.image_status.as_deref() == Some("lowres")
}

/// The image of a face; `None` if the card has none.
pub async fn of<A: CardApi>(api: &A, c: &ScryCard, face: usize) -> AppResult<Option<CardImage>> {
    let Some((url, is_png)) = c.print_url(face) else {
        return Ok(None);
    };
    let bytes = api.download(&url).await?;
    let verdict = if is_lowres(c) {
        ask_gatherer(api, c, face, &bytes).await
    } else {
        Verdict::Unknown
    };
    let scryfalls = if is_png {
        ImageOrigin::ScryfallPng
    } else {
        ImageOrigin::ScryfallLarge
    };
    Ok(Some(match verdict {
        Verdict::Better(png) => CardImage {
            bytes: png,
            origin: ImageOrigin::ScryfallPng,
            quality: Quality::Gatherer,
        },
        Verdict::AlreadySharp => CardImage {
            bytes,
            origin: scryfalls,
            quality: Quality::Sharp,
        },
        Verdict::Unknown => CardImage {
            bytes,
            origin: scryfalls,
            quality: Quality::AsScryfallSays,
        },
    }))
}

async fn ask_gatherer<A: CardApi>(api: &A, c: &ScryCard, face: usize, now: &[u8]) -> Verdict {
    let ids = match &c.multiverse_ids {
        Some(ids) => ids.clone(),
        // From the cache of an earlier version.
        None => match api.card(&c.id).await {
            Ok(Some(c)) => c.multiverse_ids.unwrap_or_default(),
            _ => return Verdict::Unknown,
        },
    };
    // That of the face first: with two, each one usually has its own.
    let first = ids.get(face).copied();
    let rest = ids.iter().copied().filter(|id| Some(*id) != first);
    for id in first.into_iter().chain(rest) {
        let Some(other) = api.gatherer(id).await else {
            continue;
        };
        let now = now.to_vec();
        match tokio::task::spawn_blocking(move || compare(&now, &other)).await {
            Ok(Ok(Verdict::Unknown)) | Ok(Err(_)) | Err(_) => {}
            Ok(Ok(v)) => return v,
        }
    }
    Verdict::Unknown
}

/// What is known now of a deck card that said "low resolution".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SharperCard {
    pub scryfall_id: String,
    /// The sharp images; `None` = the one it has stays.
    pub front: Option<FaceImage>,
    pub back: Option<FaceImage>,
    /// What its `CardMeta` has to say from now on.
    pub image_status: String,
}

/// How many cards at once.
const AT_ONCE: usize = 6;

/// Looks for the sharp image of cards that are already in a deck, by their Scryfall id. It only
/// returns those that change. Cancelling keeps what was already found.
pub async fn sharpen<A: CardApi, G: ResolveStore>(
    api: &A,
    store: &G,
    ids: &[String],
    cancelled: &AtomicBool,
    mut progress: impl FnMut(u32, u32) + Send,
) -> AppResult<Vec<SharperCard>> {
    let total = ids.len() as u32;
    progress(0, total);
    let mut cards = Vec::new();
    // `/cards/collection` takes 75.
    for group in ids.chunks(75) {
        let ids: Vec<Identifier> = group
            .iter()
            .map(|id| Identifier::Id { id: id.clone() })
            .collect();
        cards.extend(api.collection(&ids).await?.data);
    }
    let mut out = Vec::new();
    let mut done = total - (cards.len() as u32).min(total);
    for group in cards.chunks(AT_ONCE) {
        if cancelled.load(Ordering::SeqCst) {
            break;
        }
        for r in join_all(group.iter().map(|c| sharper_card(api, store, c))).await {
            out.extend(r?);
        }
        done += group.len() as u32;
        progress(done, total);
    }
    Ok(out)
}

async fn sharper_card<A: CardApi, G: ResolveStore>(
    api: &A,
    store: &G,
    c: &ScryCard,
) -> AppResult<Option<SharperCard>> {
    let Some(front) = of(api, c, 0).await? else {
        return Ok(None);
    };
    if !is_lowres(c) {
        // Scryfall has a good one since the deck was made.
        return Ok(Some(SharperCard {
            scryfall_id: c.id.clone(),
            front: Some(store.save(&front.bytes, front.origin)?),
            back: match c.is_dfc() {
                true => of(api, c, 1)
                    .await?
                    .map(|i| store.save(&i.bytes, i.origin))
                    .transpose()?,
                false => None,
            },
            image_status: c.image_status.clone().unwrap_or_default(),
        }));
    }
    let Some(status) = front.quality.status() else {
        return Ok(None);
    };
    let save = |i: CardImage| match i.quality {
        Quality::Gatherer => store.save(&i.bytes, i.origin).map(Some),
        _ => Ok(None),
    };
    let back = match c.is_dfc() {
        true => of(api, c, 1).await?,
        false => None,
    };
    Ok(Some(SharperCard {
        scryfall_id: c.id.clone(),
        front: save(front)?,
        back: back.map(save).transpose()?.flatten(),
        image_status: status.to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scryfall::client::Scryfall;
    use crate::scryfall::models::Collection;
    use crate::scryfall::resolve::tests::{sample_card, FakeStore};
    use crate::scryfall::resolve::{resolve, ImagePolicy, ResolveOptions};
    use image::imageops::{resize, FilterType};
    use image::{Rgba, RgbaImage};
    use serde_json::json;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use tapete_core::decklist::parse;
    use tapete_core::imaging::{decode::decode, encode};

    /// A card of fine lines whose drawing depends on `seed`.
    fn card(seed: u32) -> RgbaImage {
        RgbaImage::from_fn(646, 902, |x, y| {
            if y < 480 {
                let c = ((x / (40 + seed * 37) + y / (60 + seed * 11)) % 2 * 180) as u8;
                return Rgba([c, 200 - c, (seed * 90 % 255) as u8, 255]);
            }
            let ink = x % 4 < 2 && y % 12 < 6;
            Rgba(if ink {
                [10, 10, 10, 255]
            } else {
                [235, 230, 220, 255]
            })
        })
    }
    fn sharp(seed: u32) -> Vec<u8> {
        encode::png(&card(seed)).unwrap()
    }
    fn blurry(seed: u32) -> Vec<u8> {
        let small = resize(&card(seed), 180, 251, FilterType::Triangle);
        encode::png(&resize(&small, 745, 1040, FilterType::Triangle)).unwrap()
    }

    /// Scryfall and Gatherer, each with its images.
    #[derive(Default)]
    struct Both {
        cards: Vec<ScryCard>,
        images: HashMap<String, Vec<u8>>,
        gatherer: HashMap<u64, Vec<u8>>,
        asked: Mutex<Vec<u64>>,
    }

    impl CardApi for Both {
        async fn collection(&self, ids: &[Identifier]) -> AppResult<Collection> {
            let wanted = |c: &ScryCard| {
                ids.iter().any(|i| match i {
                    Identifier::Id { id } => *id == c.id,
                    Identifier::Name { name } => c.answers_to(name),
                    _ => false,
                })
            };
            Ok(Collection {
                data: self.cards.iter().filter(|c| wanted(c)).cloned().collect(),
                not_found: vec![],
            })
        }
        async fn card(&self, id: &str) -> AppResult<Option<ScryCard>> {
            Ok(self.cards.iter().find(|c| c.id == id).cloned())
        }
        async fn card_lang(&self, _: &str, _: &str, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn search(&self, _: &str, _: bool, _: usize) -> AppResult<Vec<ScryCard>> {
            Ok(self.cards.clone())
        }
        async fn download(&self, url: &str) -> AppResult<Vec<u8>> {
            Ok(self.images[url].clone())
        }
        async fn gatherer(&self, id: u64) -> Option<Vec<u8>> {
            self.asked.lock().unwrap().push(id);
            self.gatherer.get(&id).cloned()
        }
    }

    fn nahiri(status: &str, ids: serde_json::Value) -> ScryCard {
        sample_card(json!({
            "id": "nahiri", "name": "Nahiri", "lang": "es", "set": "c14", "collector_number": "10",
            "layout": "normal", "image_uris": {"png": "front"}, "image_status": status,
            "highres_image": status != "lowres", "multiverse_ids": ids
        }))
    }

    fn api(c: ScryCard, front: Vec<u8>, gatherer: &[(u64, Vec<u8>)]) -> Both {
        Both {
            cards: vec![c],
            images: HashMap::from([("front".into(), front)]),
            gatherer: gatherer.iter().cloned().collect(),
            ..Both::default()
        }
    }

    #[tokio::test]
    async fn a_blurry_card_gets_gatherers_image_and_says_so() {
        // The first id is that of a back: the other one is asked too.
        let a = api(
            nahiri("lowres", json!([7, 8])),
            blurry(1),
            &[(7, sharp(4)), (8, sharp(1))],
        );
        let i = of(&a, &a.cards[0], 0).await.unwrap().unwrap();
        assert_eq!(i.quality, Quality::Gatherer);
        assert_eq!(i.origin, ImageOrigin::ScryfallPng);
        assert_eq!(decode(&i.bytes).unwrap().dimensions(), (745, 1040));
        assert_eq!(*a.asked.lock().unwrap(), [7, 8]);
        let mut meta = CardMeta::default();
        i.quality.note(&mut meta);
        assert_eq!(meta.image_status.as_deref(), Some(GATHERER));
        assert!(meta.highres);
    }

    #[tokio::test]
    async fn without_gatherer_it_keeps_scryfalls() {
        for answers in [vec![], vec![(7, sharp(4))], vec![(7, b"<html>".to_vec())]] {
            let a = api(nahiri("lowres", json!([7])), blurry(1), &answers);
            let i = of(&a, &a.cards[0], 0).await.unwrap().unwrap();
            assert_eq!((i.quality, i.bytes), (Quality::AsScryfallSays, blurry(1)));
        }
        // One in high resolution asks nobody.
        let a = api(nahiri("highres_scan", json!([7])), sharp(1), &[]);
        of(&a, &a.cards[0], 0).await.unwrap();
        assert!(a.asked.lock().unwrap().is_empty());
        // One from the cache of an earlier version looks for its ids.
        let a = api(nahiri("lowres", json!([7])), blurry(1), &[(7, sharp(1))]);
        let old = nahiri("lowres", json!(null));
        let i = of(&a, &old, 0).await.unwrap().unwrap();
        assert_eq!(i.quality, Quality::Gatherer);
    }

    #[tokio::test]
    async fn in_high_resolution_only_a_sharp_one_is_enough() {
        let options = ResolveOptions {
            lang: "es".into(),
            image_policy: ImagePolicy::HighresOnly,
            add_tokens: false,
        };
        let run = async |a: &Both| {
            let stop = AtomicBool::new(false);
            resolve(a, &FakeStore, &parse("1 Nahiri"), &options, &stop, |_| {})
                .await
                .unwrap()
        };
        let a = api(nahiri("lowres", json!([7])), blurry(1), &[(7, sharp(1))]);
        let r = run(&a).await;
        assert_eq!(r.cards[0].meta.image_status.as_deref(), Some(GATHERER));
        // Asked only once, although it is looked at twice.
        assert_eq!(a.asked.lock().unwrap().len(), 1);
        let a = api(nahiri("lowres", json!([7])), blurry(1), &[]);
        assert_eq!(run(&a).await.cards.len(), 0);
    }

    #[tokio::test]
    async fn the_cards_of_a_deck_are_sharpened_by_their_id() {
        let go = async |a: &Both, stop: bool| {
            let mut steps = Vec::new();
            let ids = ["nahiri".to_string()];
            let r = sharpen(a, &FakeStore, &ids, &AtomicBool::new(stop), |d, t| {
                steps.push((d, t))
            })
            .await
            .unwrap();
            (r, steps)
        };
        let a = api(nahiri("lowres", json!([7])), blurry(1), &[(7, sharp(1))]);
        let (r, steps) = go(&a, false).await;
        assert_eq!(r[0].image_status, GATHERER);
        assert!(r[0].front.is_some() && r[0].back.is_none());
        assert_eq!(steps, [(0, 1), (1, 1)]);
        assert!(go(&a, true).await.0.is_empty());
        // Already sharp: only what is said of it changes.
        let a = api(nahiri("lowres", json!([7])), sharp(1), &[(7, sharp(1))]);
        let (r, _) = go(&a, false).await;
        assert_eq!((r[0].image_status.as_str(), &r[0].front), (SHARP, &None));
        // Nothing better: it is not in the answer.
        let a = api(nahiri("lowres", json!([7])), blurry(1), &[]);
        assert!(go(&a, false).await.0.is_empty());
        // Scryfall has scanned it again since.
        let a = api(nahiri("highres_scan", json!([7])), sharp(1), &[]);
        let (r, _) = go(&a, false).await;
        assert_eq!(r[0].image_status, "highres_scan");
        assert!(r[0].front.is_some());
    }

    /// What is measured of real pairs, to choose the limits of `sharper`. With `TAPETE_PAIRS=<folder>`
    /// it leaves each pair side by side. `cargo test --lib -- --ignored gatherer_live --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn gatherer_live() {
        use tapete_core::imaging::sharper::prepare;
        let s = Scryfall::new().unwrap();
        let out = std::env::var("TAPETE_PAIRS").ok();
        for q in [
            "lang:es set:fdn",
            "lang:es set:mmq",
            "lang:es set:4ed",
            "lang:es set:m10",
            "lang:de set:dom",
            "lang:fr set:khm is:dfc",
            "lang:ja set:neo",
            "lang:ru set:dom",
            "lang:pt set:m21",
            "lang:zhs set:war",
            "lang:es t:token",
            "lang:es frame:showcase",
        ] {
            let cards = s.search(q, true, 60).await.unwrap_or_default();
            for c in cards.iter().step_by(20).take(3) {
                for face in 0..if c.is_dfc() { 2 } else { 1 } {
                    let Some((url, _)) = c.print_url(face) else {
                        continue;
                    };
                    let now = s.download(&url).await.unwrap();
                    for id in c.multiverse_ids.iter().flatten().take(2) {
                        let Some(other) = s.gatherer(*id).await else {
                            println!("{q}: {} {id}: nothing", c.name);
                            continue;
                        };
                        let size = imagesize::blob_size(&other).unwrap();
                        let status = c.image_status.as_deref().unwrap_or("");
                        let name = format!("{} {} {} f{face}", c.name, c.set, c.lang);
                        match prepare(&now, &other).unwrap() {
                            None => println!("{name} {status}: {}x{} no", size.width, size.height),
                            Some((img, m)) => {
                                println!(
                                    "{name} {status}: {}x{} {:.3} ×{:.2}",
                                    size.width, size.height, m.difference, m.detail
                                );
                                if let Some(dir) = &out {
                                    let a = decode(&now).unwrap();
                                    let mut both = image::RgbaImage::new(1490, 1040);
                                    image::imageops::overlay(&mut both, &a, 0, 0);
                                    image::imageops::overlay(&mut both, &img, 745, 0);
                                    let f = name.replace(['/', ' ', ','], "_");
                                    std::fs::write(
                                        format!("{dir}/{f}-{id}.jpg"),
                                        encode::jpeg(&both, 85).unwrap(),
                                    )
                                    .unwrap();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
