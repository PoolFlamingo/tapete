//! **Which printing the one in the photo is.**
//!
//! First the footer: cards since 2014 carry the set and number (and since 2023 the language) and
//! that gives the exact printing. If the footer cannot be read, the art is compared: the `small`
//! thumbnails of the printings of the name are downloaded (one per piece of art, up to
//! `MAX_ARTWORKS`) to `app_cache_dir/reconocer/` (a derivative: deleting it loses nothing) and they
//! are sorted by how much they resemble the photo (`tapete_core::photo::Signature`).

use std::path::Path;

use futures::StreamExt;
use image::RgbaImage;
use tapete_core::photo::signature::FULL;
use tapete_core::photo::Signature;

use super::{MatchedBy, ScoredPrinting};
use crate::commands::cards::{printings_query, summarize, CardSummary};
use crate::commands::identify::{normalize, CardIdentify};
use crate::scryfall::client::CardApi;
use crate::scryfall::models::ScryCard;
use crate::state::AppState;
use crate::store::blobs::write_atomic;

/// How many different pieces of art are compared at most (basic lands and Sol Ring have hundreds of
/// printings).
pub const MAX_ARTWORKS: usize = 40;

/// Above this distance no art is that of the photo (a proxy, art Scryfall does not have). With real
/// cards the right one is around 0.11 and the others around 0.5.
pub const IMAGE_THRESHOLD: f32 = 0.30;

/// How many printings of the winning art are compared whole, to pick the frame (one per set and
/// number).
pub const MAX_FRAMES: usize = 12;

/// How many thumbnails are downloaded at once.
const AT_ONCE: usize = 4;

/// How many printings are requested from Scryfall.
const MAX_PRINTINGS: usize = 175;

/// The folder of the thumbnails for comparing.
pub fn folder(cache: &Path) -> std::path::PathBuf {
    cache.join("reconocer")
}

/// The proposed printing, the sorted printings and how it was found out.
pub async fn choose(
    state: &AppState,
    card: &RgbaImage,
    ident: &CardIdentify,
) -> (Option<String>, Vec<ScoredPrinting>, MatchedBy) {
    let Some(chosen) = ident
        .best
        .as_ref()
        .and_then(|b| ident.candidates.iter().find(|c| &c.id == b))
    else {
        return (None, Vec::new(), MatchedBy::Nothing);
    };
    // A card from another source (a Cockatrice token): it has no printings.
    if chosen.source.is_some() {
        let single = ScoredPrinting {
            card: chosen.clone(),
            distance: None,
        };
        return (Some(chosen.id.clone()), vec![single], MatchedBy::Name);
    }

    let api = &*state.scryfall;
    // The footer: the exact printing, if it belongs to the card read (a misread footer may give
    // another one).
    let mut from_footer: Option<ScryCard> = None;
    if let Some(p) = &ident.footer {
        let language = p.language.as_deref().unwrap_or("en");
        if let Ok(Some(c)) = api.card_lang(&p.set, &p.number, language).await {
            if same_name(&c, chosen) {
                from_footer = Some(c);
            }
        }
    }

    let language = from_footer
        .as_ref()
        .map(|c| c.lang.clone())
        .unwrap_or_else(|| chosen.lang.clone());
    let printings = printings_of(api, &chosen.name, &language).await;

    if let Some(exact_one) = from_footer {
        let mut list = vec![exact_one.clone()];
        list.extend(printings.into_iter().filter(|c| c.id != exact_one.id));
        let list = scored(state, list.into_iter().map(|c| (c, None)).collect());
        return (Some(exact_one.id), list, MatchedBy::Footer);
    }

    let signatures = CardSignatures::of(card);
    let dir = folder(&state.paths.cache);
    let sorted = sort_by_image(api, &dir, &signatures, printings, &language).await;
    // It only counts if the art really resembles: otherwise, the photo is of art Scryfall does not
    // have (a proxy) and it is picked by hand.
    let (best, matched_by) = match sorted.first() {
        Some((c, Some(d))) if *d <= IMAGE_THRESHOLD => (Some(c.id.clone()), MatchedBy::Artwork),
        _ => (Some(chosen.id.clone()), MatchedBy::Name),
    };
    (best, scored(state, sorted), matched_by)
}

fn same_name(c: &ScryCard, chosen: &CardSummary) -> bool {
    normalize(&c.name) == normalize(&chosen.name)
}

/// The printings of a name in that language (or in English if there are none in it).
async fn printings_of(api: &impl CardApi, name: &str, language: &str) -> Vec<ScryCard> {
    let lang = (language != "en" && !language.is_empty()).then(|| language.to_string());
    let q = printings_query(name, &lang, false);
    let v = api
        .search(&q, true, MAX_PRINTINGS)
        .await
        .unwrap_or_default();
    if !v.is_empty() || lang.is_none() {
        return v;
    }
    let q = printings_query(name, &None, false);
    api.search(&q, true, MAX_PRINTINGS)
        .await
        .unwrap_or_default()
}

fn scored(state: &AppState, v: Vec<(ScryCard, Option<f32>)>) -> Vec<ScoredPrinting> {
    let (cards, distances): (Vec<ScryCard>, Vec<Option<f32>>) = v.into_iter().unzip();
    summarize(state, cards)
        .into_iter()
        .zip(distances)
        .map(|(card, distance)| ScoredPrinting { card, distance })
        .collect()
}

/// The URL of the thumbnail used for comparing (the front face).
fn small_url(c: &ScryCard) -> Option<String> {
    let u = c.face_uris(0)?;
    u.small.clone().or_else(|| u.normal.clone())
}

/// The thumbnail file: the Scryfall id, with nothing that is not a letter, digit or dash (it goes
/// in a path).
fn file_name_for(id: &str) -> Option<String> {
    let clean: String = id
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-')
        .collect();
    (!clean.is_empty()).then(|| format!("{clean}.jpg"))
}

/// The two signatures of a card: that of its art (to know which art it is) and that of the whole
/// card (for the frame, among those with the same art).
pub struct CardSignatures {
    pub art: Signature,
    pub whole: Signature,
}

impl CardSignatures {
    pub fn of(card: &RgbaImage) -> CardSignatures {
        CardSignatures {
            art: Signature::from(card),
            whole: Signature::of_zone(card, FULL),
        }
    }
}

/// The signatures of the thumbnail of a printing, from the cache or downloading it.
async fn signatures_of(api: &impl CardApi, dir: &Path, c: &ScryCard) -> Option<CardSignatures> {
    let url = small_url(c)?;
    let path = dir.join(file_name_for(&c.id)?);
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(_) => {
            let b = api.download(&url).await.ok()?;
            if let Err(e) = write_atomic(&path, &b) {
                tracing::warn!(code = ?e.code, "recognize: the thumbnail was not saved");
            }
            b
        }
    };
    let img = tapete_core::imaging::decode::decode(&bytes).ok()?;
    Some(CardSignatures::of(&img))
}

/// The illustration of a printing (its own, or the printing itself if Scryfall does not give one).
fn illustration(c: &ScryCard) -> String {
    c.illustration_id.clone().unwrap_or_else(|| c.id.clone())
}

fn by_distance(a: Option<f32>, b: Option<f32>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

/// Sorts the printings by how much their art resembles that of the photo. Those with the same art
/// are compared once; those past `MAX_ARTWORKS` or that could not be downloaded go at the end
/// without a distance. Within the winning art (if it really resembles), first those in the card's
/// `language` and, among them, the one with the most similar frame.
pub async fn sort_by_image(
    api: &impl CardApi,
    dir: &Path,
    photo: &CardSignatures,
    printings: Vec<ScryCard>,
    language: &str,
) -> Vec<(ScryCard, Option<f32>)> {
    // Groups by art, in the order they arrive.
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, c) in printings.iter().enumerate() {
        let key = illustration(c);
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(i),
            None => groups.push((key, vec![i])),
        }
    }
    // From each group, the first printing with an image.
    let representatives: Vec<Option<usize>> = groups
        .iter()
        .take(MAX_ARTWORKS)
        .map(|(_, v)| {
            v.iter()
                .copied()
                .find(|&i| small_url(&printings[i]).is_some())
        })
        .collect();
    let all = &printings;
    let distances: Vec<Option<f32>> = futures::stream::iter(representatives)
        .map(|r| async move {
            let c = &all[r?];
            Some(photo.art.distance(&signatures_of(api, dir, c).await?.art))
        })
        .buffered(AT_ONCE)
        .collect()
        .await;

    let mut by_printing: Vec<Option<f32>> = vec![None; printings.len()];
    for ((_, v), d) in groups.iter().zip(&distances) {
        for &i in v {
            by_printing[i] = *d;
        }
    }
    let mut v: Vec<(ScryCard, Option<f32>)> = printings.into_iter().zip(by_printing).collect();
    // The compared ones first, from the most similar to the least; the rest, as they came (stable
    // order).
    v.sort_by(|a, b| by_distance(a.1, b.1));
    refine_frame(api, dir, photo, &mut v, language).await;
    v
}

/// Among the printings of the winning art (the first ones of `v`), those in the card language first
/// and, among them, the one with the frame most similar to the photo: one per set and number (the
/// languages of a printing share the frame).
async fn refine_frame(
    api: &impl CardApi,
    dir: &Path,
    photo: &CardSignatures,
    v: &mut [(ScryCard, Option<f32>)],
    language: &str,
) {
    let Some((first_one, Some(d))) = v.first() else {
        return;
    };
    if *d > IMAGE_THRESHOLD {
        return;
    }
    let winner = illustration(first_one);
    let n = v
        .iter()
        .take_while(|(c, _)| illustration(c) == winner)
        .count();
    if n < 2 {
        return;
    }
    let block = &mut v[..n];
    let key = |c: &ScryCard| (c.set.clone(), c.collector_number.clone());
    // One printing per set and number, that of the language if there is one.
    let mut chosen: Vec<((String, String), usize)> = Vec::new();
    for (i, (c, _)) in block.iter().enumerate() {
        if small_url(c).is_none() {
            continue;
        }
        let k = key(c);
        match chosen.iter_mut().find(|(x, _)| *x == k) {
            Some((_, j)) if block[*j].0.lang != language && c.lang == language => *j = i,
            Some(_) => {}
            None => chosen.push((k, i)),
        }
    }
    chosen.truncate(MAX_FRAMES);
    let cards = &*block;
    let frames: Vec<((String, String), Option<f32>)> = futures::stream::iter(chosen)
        .map(|(k, i)| async move {
            let h = signatures_of(api, dir, &cards[i].0).await;
            (k, h.map(|h| photo.whole.distance(&h.whole)))
        })
        .buffered(AT_ONCE)
        .collect()
        .await;
    let frame = |c: &ScryCard| {
        let k = key(c);
        frames.iter().find(|(x, _)| *x == k).and_then(|(_, d)| *d)
    };
    block.sort_by(|a, b| {
        (a.0.lang != language)
            .cmp(&(b.0.lang != language))
            .then_with(|| by_distance(frame(&a.0), frame(&b.0)))
    });
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::error::AppResult;
    use crate::scryfall::models::{Collection, Identifier, ImageUris};

    /// A made-up card with its art (`seed`) in the art window, at whatever size is asked.
    fn sample_card(seed: u32, w: u32, h: u32) -> RgbaImage {
        let s = seed as f32;
        RgbaImage::from_fn(w, h, |x, y| {
            let (u, v) = (x as f32 / w as f32 * 6.0, y as f32 / h as f32 * 6.0);
            let a = ((u * (2.0 + s)).sin() * (v * (1.0 + 0.5 * s)).cos() + 1.0) * 0.5;
            let b = ((u + v * (3.0 - 0.4 * s)).sin() + 1.0) * 0.5;
            image::Rgba([
                (40.0 + 200.0 * a) as u8,
                (30.0 + 190.0 * b) as u8,
                (90.0 * (a + b)) as u8,
                255,
            ])
        })
    }

    /// Art 1 with a frame of color `n` around it (another printing of the same art).
    fn with_frame(n: u32, w: u32, h: u32) -> RgbaImage {
        let mut c = sample_card(1, w, h);
        let art = tapete_core::photo::signature::ART;
        for (x, y, p) in c.enumerate_pixels_mut() {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            if !((art.0..art.2).contains(&u) && (art.1..art.3).contains(&v)) {
                *p = image::Rgba([(40 + 50 * n) as u8, 70, (200 - 40 * n) as u8, 255]);
            }
        }
        c
    }

    fn jpeg(img: &RgbaImage) -> Vec<u8> {
        tapete_core::imaging::encode::jpeg(img, 85).expect("jpeg")
    }

    fn printing(id: &str, illustration: Option<&str>, url: Option<&str>) -> ScryCard {
        ScryCard {
            id: id.into(),
            name: "Prueba".into(),
            lang: "en".into(),
            illustration_id: illustration.map(String::from),
            image_uris: url.map(|u| ImageUris {
                small: Some(u.into()),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    /// Fake Scryfall: every URL "img/<n>" is art `n`; every "marco/<n>", art 1 with frame `n`.
    struct Api {
        downloads: Mutex<Vec<String>>,
    }

    impl CardApi for Api {
        async fn collection(&self, _: &[Identifier]) -> AppResult<Collection> {
            Ok(Collection::default())
        }
        async fn card(&self, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn card_lang(&self, _: &str, _: &str, _: &str) -> AppResult<Option<ScryCard>> {
            Ok(None)
        }
        async fn search(&self, _: &str, _: bool, _: usize) -> AppResult<Vec<ScryCard>> {
            Ok(Vec::new())
        }
        async fn download(&self, url: &str) -> AppResult<Vec<u8>> {
            self.downloads.lock().expect("lock").push(url.to_string());
            if let Some(n) = url.strip_prefix("marco/") {
                return Ok(jpeg(&with_frame(n.parse().unwrap_or(0), 146, 204)));
            }
            let n: u32 = url.trim_start_matches("img/").parse().unwrap_or(0);
            Ok(jpeg(&sample_card(n, 146, 204)))
        }
    }

    fn fake() -> Api {
        Api {
            downloads: Mutex::new(Vec::new()),
        }
    }

    #[tokio::test]
    async fn photo_artwork_wins_and_each_downloads_once() {
        let dir = tempfile::tempdir().expect("tmp");
        let api = fake();
        let printings = vec![
            printing("a1", Some("ilu-1"), Some("img/1")),
            printing("b1", Some("ilu-2"), Some("img/2")),
            printing("b2", Some("ilu-2"), Some("img/2")),
            printing("c1", Some("ilu-3"), Some("img/3")),
        ];
        // The photo: art 2, large and somewhat darker.
        let mut photo = sample_card(2, 630, 880);
        for p in photo.pixels_mut() {
            for k in 0..3 {
                p[k] = (p[k] as f32 * 0.85) as u8;
            }
        }
        let v = sort_by_image(
            &api,
            dir.path(),
            &CardSignatures::of(&photo),
            printings,
            "en",
        )
        .await;
        let ids: Vec<&str> = v.iter().map(|(c, _)| c.id.as_str()).collect();
        assert_eq!(&ids[..2], &["b1", "b2"], "{ids:?}");
        assert!(v.iter().all(|(_, d)| d.is_some()));
        assert_eq!(api.downloads.lock().expect("lock").len(), 3);

        // The second time, from the cache: no further downloads.
        let another = fake();
        let printings = vec![printing("a1", Some("ilu-1"), Some("img/1"))];
        sort_by_image(
            &another,
            dir.path(),
            &CardSignatures::of(&photo),
            printings,
            "en",
        )
        .await;
        assert!(another.downloads.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn imageless_go_last_without_distance() {
        let dir = tempfile::tempdir().expect("tmp");
        let printings = vec![
            printing("sin", Some("ilu-9"), None),
            printing("con", Some("ilu-1"), Some("img/1")),
        ];
        let photo = CardSignatures::of(&sample_card(1, 630, 880));
        let v = sort_by_image(&fake(), dir.path(), &photo, printings, "en").await;
        assert_eq!(v[0].0.id, "con");
        assert_eq!(v[1].0.id, "sin");
        assert!(v[1].1.is_none());
    }

    #[tokio::test]
    async fn only_first_artworks_are_compared() {
        let dir = tempfile::tempdir().expect("tmp");
        let api = fake();
        let printings: Vec<ScryCard> = (0..MAX_ARTWORKS + 5)
            .map(|i| {
                printing(
                    &format!("p{i}"),
                    Some(&format!("ilu-{i}")),
                    Some(&format!("img/{}", i % 7)),
                )
            })
            .collect();
        let photo = CardSignatures::of(&sample_card(1, 630, 880));
        let v = sort_by_image(&api, dir.path(), &photo, printings, "en").await;
        assert_eq!(v.iter().filter(|(_, d)| d.is_some()).count(), MAX_ARTWORKS);
        assert_eq!(api.downloads.lock().expect("lock").len(), MAX_ARTWORKS);
    }

    fn printed_as(mut c: ScryCard, set: &str, number: &str, lang: &str) -> ScryCard {
        c.set = set.into();
        c.collector_number = number.into();
        c.lang = lang.into();
        c
    }

    #[tokio::test]
    async fn same_art_prefers_photo_frame() {
        let dir = tempfile::tempdir().expect("tmp");
        let printings = vec![
            printed_as(
                printing("m1", Some("ilu"), Some("marco/1")),
                "aaa",
                "1",
                "en",
            ),
            printed_as(
                printing("m2", Some("ilu"), Some("marco/2")),
                "bbb",
                "2",
                "en",
            ),
            printed_as(
                printing("m3", Some("ilu"), Some("marco/3")),
                "ccc",
                "3",
                "en",
            ),
        ];
        let photo = CardSignatures::of(&with_frame(2, 630, 880));
        let v = sort_by_image(&fake(), dir.path(), &photo, printings, "en").await;
        assert_eq!(v[0].0.id, "m2");
    }

    #[tokio::test]
    async fn same_art_prefers_card_language() {
        let dir = tempfile::tempdir().expect("tmp");
        let printings = vec![
            printed_as(
                printing("ingles", Some("ilu"), Some("img/1")),
                "neo",
                "271",
                "en",
            ),
            printed_as(
                printing("espanol", Some("ilu"), Some("img/1")),
                "neo",
                "271",
                "es",
            ),
            printed_as(
                printing("otra", Some("otra"), Some("img/4")),
                "neo",
                "9",
                "es",
            ),
        ];
        let photo = CardSignatures::of(&sample_card(1, 630, 880));
        let v = sort_by_image(&fake(), dir.path(), &photo, printings, "es").await;
        let ids: Vec<&str> = v.iter().map(|(c, _)| c.id.as_str()).collect();
        assert_eq!(ids, vec!["espanol", "ingles", "otra"]);
    }

    #[tokio::test]
    async fn no_frame_downloads_when_no_art_matches() {
        let dir = tempfile::tempdir().expect("tmp");
        let api = fake();
        let printings = vec![
            printed_as(printing("x1", Some("ilu"), Some("img/5")), "aaa", "1", "en"),
            printed_as(printing("x2", Some("ilu"), Some("img/5")), "bbb", "2", "en"),
        ];
        // The photo is another art: nothing resembles it.
        let photo = CardSignatures::of(&sample_card(1, 630, 880));
        let v = sort_by_image(&api, dir.path(), &photo, printings, "en").await;
        assert!(v[0].1.is_some_and(|d| d > IMAGE_THRESHOLD), "{:?}", v[0].1);
        // Only the one with the art: the frame is not compared.
        assert_eq!(api.downloads.lock().expect("lock").len(), 1);
    }

    #[test]
    fn a_weird_id_stays_inside_folder() {
        assert_eq!(file_name_for("../../etc").as_deref(), Some("etc.jpg"));
        assert_eq!(file_name_for("0a1b-2c").as_deref(), Some("0a1b-2c.jpg"));
        assert_eq!(file_name_for("../"), None);
    }
}
