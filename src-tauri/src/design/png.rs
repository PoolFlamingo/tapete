//! **Exporting PNG images** of the designed cards (Phase 6, step 6.2 of the 2.0 plan): each face at
//! the exact cut size and at the requested PPI, each language in its folder (`es/`, `en/`, `fr/`…),
//! with the name `NN - Name.png`.

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tapete_core::design::compose::size_mm;
use tapete_core::design::layout_engine::printed_faces;
use tapete_core::design::model::DesignLang;
use tapete_core::design::render::RenderTarget;
use tapete_core::model::{CardSize, DeckCard};
use ts_rs::TS;

use super::paint::{collections_by_id, effective_of, paint};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DesignPngProgressEvent {
    pub job_id: u32,
    pub done: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DesignPngDoneEvent {
    pub job_id: u32,
    /// Files written.
    pub files: u32,
    pub error: Option<AppError>,
}

/// A file name without what the systems do not allow.
pub fn file_name_for(s: &str) -> String {
    let clean: String = s
        .replace(" // ", " - ")
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    clean.trim().trim_end_matches('.').to_string()
}

/// Each language in its folder, with its code (`es/`, `en/`, `fr/`…).
fn folder(lang: DesignLang) -> &'static str {
    lang.code()
}

/// What has to be written: one entry per distinct design, face and language (the copies of a card
/// come out once).
struct PngTask {
    card: DeckCard,
    face: u32,
    lang: DesignLang,
}

fn tasks(cards: &[DeckCard], langs: &[DesignLang]) -> Vec<PngTask> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for c in cards {
        let Some(d) = &c.design else { continue };
        // What does not change the image does not count: two identical copies come out once.
        let mut only = d.clone();
        only.thumb_key = None;
        only.status = tapete_core::design::model::DesignStatus::Draft;
        only.before = tapete_core::design::model::BeforeDesign {
            source: tapete_core::model::CardSource::Blank,
            front: None,
            back: tapete_core::model::BackSpec::DeckDefault,
            edits: tapete_core::model::CardEdits::default(),
        };
        let key = serde_json::to_string(&only).unwrap_or_default();
        if !seen.insert(key) {
            continue;
        }
        let faces = printed_faces(&d.card) as u32;
        for &lang in langs {
            for face in 0..faces {
                out.push(PngTask {
                    card: c.clone(),
                    face,
                    lang,
                });
            }
        }
    }
    out
}

/// Writes the PNGs. `on_progress(done, total)` after each file.
#[allow(clippy::too_many_arguments)]
pub fn export_png(
    state: &AppState,
    cards: &[DeckCard],
    destination: &Path,
    card: CardSize,
    dpi: u32,
    langs: &[DesignLang],
    seal: tapete_core::seal::SealStyle,
    cancelled: &AtomicBool,
    on_progress: &dyn Fn(u32, u32),
) -> AppResult<u32> {
    let cols = collections_by_id(state)?;
    let list = tasks(cards, langs);
    let total = list.len() as u32;
    let io = |e: std::io::Error| AppError::new(ErrorCode::Io).with("detail", e);
    for lang in langs {
        std::fs::create_dir_all(destination.join(folder(*lang))).map_err(io)?;
    }
    let mut written = 0;
    let mut used: HashSet<String> = HashSet::new();
    for (i, t) in list.iter().enumerate() {
        if cancelled.load(Ordering::SeqCst) {
            return Err(AppError::new(ErrorCode::Cancelled));
        }
        let Some(d) = &t.card.design else { continue };
        let e = effective_of(d, &cols);
        let (w_mm, _) = size_mm(&e, card);
        let width = (w_mm / 25.4 * f64::from(dpi)).round() as u32;
        let r = paint(state, &e, t.face, t.lang, card, width, RenderTarget::Print)?;
        let name = tapete_core::design::draft::effective_name(d, t.face as usize, t.lang);
        let base = file_name_for(&format!("{} - {}", d.footer.number, name));
        let base = if printed_faces(&d.card) > 1 {
            format!("{base} ({})", t.face + 1)
        } else {
            base
        };
        // Two different designs with the same number and name do not overwrite each other.
        let mut file = format!("{base}.png");
        let mut n = 2;
        while !used.insert(format!("{}/{file}", folder(t.lang))) {
            file = format!("{base} ~{n}.png");
            n += 1;
        }
        // The Tapete seal always goes on what is exported, in the language of the card.
        let mut image = r.image;
        tapete_core::seal::paint_styled(
            &mut image,
            t.lang,
            tapete_core::seal::Origin::Design,
            seal,
        );
        let bytes = tapete_core::imaging::encode::png(&image)
            .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
        std::fs::write(destination.join(folder(t.lang)).join(file), bytes).map_err(io)?;
        written += 1;
        on_progress(i as u32 + 1, total);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Paths;
    use tapete_core::design::model::{ByLang, CardData, FaceData};
    use tapete_core::model::{BackSpec, CardEdits, CardMeta, CardSource};

    #[test]
    fn valid_names() {
        assert_eq!(
            file_name_for("0001 - Fuego // Hielo"),
            "0001 - Fuego - Hielo"
        );
        assert_eq!(file_name_for("¿Qué? <x>."), "¿Qué- -x-");
    }

    /// Exact cut size at the requested PPI, folders per language and the same bytes when repeated.
    #[test]
    fn png_has_exact_size_and_is_deterministic() {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        let c = DeckCard {
            id: "c".into(),
            source: CardSource::Scryfall {
                scryfall_id: "x".into(),
            },
            front: None,
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta::default(),
            design: None,
            mark: None,
            own_data: None,
        };
        let data = CardData {
            scryfall_id: "x".into(),
            layout: "normal".into(),
            rarity: "common".into(),
            set: "tst".into(),
            collector_number: "1".into(),
            faces: vec![FaceData {
                name: "Sol Ring".into(),
                type_line: ByLang {
                    es: "Artefacto".into(),
                    en: "Artifact".into(),
                    others: Default::default(),
                },
                ..FaceData::default()
            }],
            ..CardData::default()
        };
        let mut c2 = c.clone();
        c2.design = Some(crate::design::draft::assemble_draft(&c, data, None, &[]).design);
        let cards = vec![c2.clone(), c2];
        let destination = dir.path().join("png");
        let n = export_png(
            &s,
            &cards,
            &destination,
            CardSize::MTG,
            300,
            &[DesignLang::Es, DesignLang::En],
            tapete_core::seal::SealStyle::default(),
            &AtomicBool::new(false),
            &|_, _| {},
        )
        .unwrap();
        assert_eq!(n, 2, "the copies come out once, in both languages");
        let es = destination.join("es/0001 - Sol Ring.png");
        let img = image::open(&es).unwrap();
        // 63 × 88 mm at 300 PPI.
        assert_eq!((img.width(), img.height()), (744, 1039));
        assert!(destination.join("en/0001 - Sol Ring.png").exists());
        let before = std::fs::read(&es).unwrap();
        export_png(
            &s,
            &cards,
            &destination,
            CardSize::MTG,
            300,
            &[DesignLang::Es],
            tapete_core::seal::SealStyle::default(),
            &AtomicBool::new(false),
            &|_, _| {},
        )
        .unwrap();
        assert_eq!(std::fs::read(&es).unwrap(), before);
        // Another language, in its folder.
        let n = export_png(
            &s,
            &cards,
            &destination,
            CardSize::MTG,
            300,
            &[DesignLang::Fr],
            tapete_core::seal::SealStyle::default(),
            &AtomicBool::new(false),
            &|_, _| {},
        )
        .unwrap();
        assert_eq!(n, 1);
        assert!(destination.join("fr/0001 - Sol Ring.png").exists());
    }
}
