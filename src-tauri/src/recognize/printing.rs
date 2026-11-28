//! **Qué impresión es la de la foto.**
//!
//! Primero el pie: las cartas desde 2014 llevan la colección y el número (y
//! desde 2023 el idioma) y eso da la impresión exacta. Si el pie no se lee,
//! se comparan las ilustraciones: se bajan las miniaturas `small` de las
//! impresiones del nombre (una por ilustración, hasta `MAX_ILUSTRACIONES`) a
//! `app_cache_dir/reconocer/` (un derivado: borrarlo no pierde nada) y se
//! ordenan por lo que se parecen a la foto (`proxy_core::foto::Firma`).

use std::path::Path;

use futures::StreamExt;
use image::RgbaImage;
use proxy_core::photo::signature::FULL;
use proxy_core::photo::Signature;

use super::{MatchedBy, ScoredPrinting};
use crate::commands::cards::{printings_query, summarize, CardSummary};
use crate::commands::identify::{normalize, CardIdentify};
use crate::scryfall::client::CardApi;
use crate::scryfall::models::ScryCard;
use crate::state::AppState;
use crate::store::blobs::write_atomic;

/// Cuántas ilustraciones distintas se comparan como mucho (las básicas y
/// Sol Ring tienen cientos de impresiones).
pub const MAX_ARTWORKS: usize = 40;

/// Por encima de esta distancia ninguna ilustración es la de la foto (una
/// proxy, un arte que Scryfall no tiene). Con cartas reales la buena queda
/// hacia 0,11 y las demás hacia 0,5.
pub const IMAGE_THRESHOLD: f32 = 0.30;

/// Cuántas impresiones de la ilustración ganadora se comparan enteras, para
/// elegir el marco (una por colección y número).
pub const MAX_FRAMES: usize = 12;

/// Cuántas miniaturas se bajan a la vez.
const AT_ONCE: usize = 4;

/// Cuántas impresiones se piden a Scryfall.
const MAX_PRINTINGS: usize = 175;

/// La carpeta de las miniaturas para comparar.
pub fn folder(cache: &Path) -> std::path::PathBuf {
    cache.join("reconocer")
}

/// La impresión propuesta, las impresiones ordenadas y cómo se supo.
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
    // Una carta de otra fuente (una ficha de Cockatrice): no tiene impresiones.
    if chosen.source.is_some() {
        let single = ScoredPrinting {
            card: chosen.clone(),
            distance: None,
        };
        return (Some(chosen.id.clone()), vec![single], MatchedBy::Name);
    }

    let api = &*state.scryfall;
    // El pie: la impresión exacta, si es de la carta leída (un pie mal leído
    // puede dar otra).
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
    // Solo cuenta si la ilustración se parece de verdad: si no, la foto es de
    // un arte que Scryfall no tiene (una proxy) y se elige a mano.
    let (best, matched_by) = match sorted.first() {
        Some((c, Some(d))) if *d <= IMAGE_THRESHOLD => (Some(c.id.clone()), MatchedBy::Artwork),
        _ => (Some(chosen.id.clone()), MatchedBy::Name),
    };
    (best, scored(state, sorted), matched_by)
}

fn same_name(c: &ScryCard, chosen: &CardSummary) -> bool {
    normalize(&c.name) == normalize(&chosen.name)
}

/// Las impresiones de un nombre en ese idioma (o en inglés si en ese no hay).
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

/// La URL de la miniatura con la que se compara (la cara de delante).
fn small_url(c: &ScryCard) -> Option<String> {
    let u = c.face_uris(0)?;
    u.small.clone().or_else(|| u.normal.clone())
}

/// El fichero de la miniatura: el id de Scryfall, sin nada que no sea letra,
/// cifra o guion (va en una ruta).
fn file_name_for(id: &str) -> Option<String> {
    let clean: String = id
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-')
        .collect();
    (!clean.is_empty()).then(|| format!("{clean}.jpg"))
}

/// Las dos huellas de una carta: la de su ilustración (para saber qué arte
/// es) y la de la carta entera (para el marco, entre las del mismo arte).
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

/// Las huellas de la miniatura de una impresión, de la caché o bajándola.
async fn signatures_of(api: &impl CardApi, dir: &Path, c: &ScryCard) -> Option<CardSignatures> {
    let url = small_url(c)?;
    let path = dir.join(file_name_for(&c.id)?);
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(_) => {
            let b = api.download(&url).await.ok()?;
            if let Err(e) = write_atomic(&path, &b) {
                tracing::warn!(codigo = ?e.code, "reconocer: no se guardó la miniatura");
            }
            b
        }
    };
    let img = proxy_core::imaging::decode::decode(&bytes).ok()?;
    Some(CardSignatures::of(&img))
}

/// La ilustración de una impresión (la suya, o la propia impresión si
/// Scryfall no la da).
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

/// Ordena las impresiones por lo que se parece su ilustración a la de la
/// foto. Las de la misma ilustración se comparan una vez; las que pasan de
/// `MAX_ILUSTRACIONES` o no se pudieron bajar van al final sin distancia.
/// Dentro de la ilustración ganadora (si de verdad se parece), primero las
/// del `idioma` de la carta y, entre ellas, la de marco más parecido.
pub async fn sort_by_image(
    api: &impl CardApi,
    dir: &Path,
    photo: &CardSignatures,
    printings: Vec<ScryCard>,
    language: &str,
) -> Vec<(ScryCard, Option<f32>)> {
    // Grupos por ilustración, en el orden en que llegan.
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, c) in printings.iter().enumerate() {
        let key = illustration(c);
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(i),
            None => groups.push((key, vec![i])),
        }
    }
    // De cada grupo, la primera impresión con imagen.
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
    // Las comparadas primero, de la más parecida a la menos; el resto, como
    // venían (orden estable).
    v.sort_by(|a, b| by_distance(a.1, b.1));
    refine_frame(api, dir, photo, &mut v, language).await;
    v
}

/// Entre las impresiones de la ilustración ganadora (las primeras de `v`),
/// las del idioma de la carta primero y, entre ellas, la de marco más
/// parecido a la foto: una por colección y número (los idiomas de una misma
/// impresión comparten marco).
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
    // Una impresión por colección y número, la del idioma si la hay.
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

    /// Una carta inventada con su ilustración (`semilla`) en la ventana de
    /// arte, de la medida que se pida.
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

    /// La ilustración 1 con un marco de color `n` alrededor (otra impresión
    /// del mismo arte).
    fn with_frame(n: u32, w: u32, h: u32) -> RgbaImage {
        let mut c = sample_card(1, w, h);
        let art = proxy_core::photo::signature::ART;
        for (x, y, p) in c.enumerate_pixels_mut() {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            if !((art.0..art.2).contains(&u) && (art.1..art.3).contains(&v)) {
                *p = image::Rgba([(40 + 50 * n) as u8, 70, (200 - 40 * n) as u8, 255]);
            }
        }
        c
    }

    fn jpeg(img: &RgbaImage) -> Vec<u8> {
        proxy_core::imaging::encode::jpeg(img, 85).expect("jpeg")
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

    /// Scryfall de mentira: cada URL «img/<n>» es la ilustración `n`; cada
    /// «marco/<n>», la ilustración 1 con el marco `n`.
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
            self.downloads
                .lock()
                .expect("cerrojo")
                .push(url.to_string());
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
        // La foto: la ilustración 2, grande y algo más oscura.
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
        assert_eq!(api.downloads.lock().expect("cerrojo").len(), 3);

        // La segunda vez, de la caché: ninguna descarga más.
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
        assert!(another.downloads.lock().expect("cerrojo").is_empty());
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
        assert_eq!(api.downloads.lock().expect("cerrojo").len(), MAX_ARTWORKS);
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
        // La foto es otra ilustración: nada se parece.
        let photo = CardSignatures::of(&sample_card(1, 630, 880));
        let v = sort_by_image(&api, dir.path(), &photo, printings, "en").await;
        assert!(v[0].1.is_some_and(|d| d > IMAGE_THRESHOLD), "{:?}", v[0].1);
        // Solo la del arte: el marco no se compara.
        assert_eq!(api.downloads.lock().expect("cerrojo").len(), 1);
    }

    #[test]
    fn a_weird_id_stays_inside_folder() {
        assert_eq!(file_name_for("../../etc").as_deref(), Some("etc.jpg"));
        assert_eq!(file_name_for("0a1b-2c").as_deref(), Some("0a1b-2c.jpg"));
        assert_eq!(file_name_for("../"), None);
    }
}
