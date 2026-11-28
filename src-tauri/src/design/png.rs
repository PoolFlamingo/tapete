//! **Exportar imágenes PNG** de las cartas diseñadas (Fase 6, paso 6.2 del
//! plan de la 2.0): cada cara a la medida exacta del corte y a los PPP
//! pedidos, cada idioma en su carpeta (`es/`, `en/`, `fr/`…), con el nombre
//! `NN - Nombre.png`.

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use proxy_core::design::compose::size_mm;
use proxy_core::design::layout_engine::printed_faces;
use proxy_core::design::model::DesignLang;
use proxy_core::design::render::RenderTarget;
use proxy_core::model::{CardSize, DeckCard};
use serde::Serialize;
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
    /// Ficheros escritos.
    pub files: u32,
    pub error: Option<AppError>,
}

/// Un nombre de fichero sin lo que los sistemas no admiten.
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

/// Cada idioma en su carpeta, con su código (`es/`, `en/`, `fr/`…).
fn folder(lang: DesignLang) -> &'static str {
    lang.code()
}

/// Lo que hay que escribir: una entrada por diseño distinto, cara e idioma
/// (las copias de una carta salen una vez).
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
        // Lo que no cambia la imagen no cuenta: dos copias iguales salen una vez.
        let mut only = d.clone();
        only.thumb_key = None;
        only.status = proxy_core::design::model::DesignStatus::Draft;
        only.before = proxy_core::design::model::BeforeDesign {
            source: proxy_core::model::CardSource::Blank,
            front: None,
            back: proxy_core::model::BackSpec::DeckDefault,
            edits: proxy_core::model::CardEdits::default(),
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

/// Escribe los PNG. `progreso(hechos, total)` tras cada fichero.
#[allow(clippy::too_many_arguments)]
pub fn export_png(
    state: &AppState,
    cards: &[DeckCard],
    destination: &Path,
    card: CardSize,
    dpi: u32,
    langs: &[DesignLang],
    cancelled: &AtomicBool,
    on_progress: &dyn Fn(u32, u32),
) -> AppResult<u32> {
    let cols = collections_by_id(state)?;
    let list = tasks(cards, langs);
    let total = list.len() as u32;
    let io = |e: std::io::Error| AppError::new(ErrorCode::Io).with("detalle", e);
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
        let name = proxy_core::design::draft::effective_name(d, t.face as usize, t.lang);
        let base = file_name_for(&format!("{} - {}", d.footer.number, name));
        let base = if printed_faces(&d.card) > 1 {
            format!("{base} ({})", t.face + 1)
        } else {
            base
        };
        // Dos diseños distintos con el mismo número y nombre no se pisan.
        let mut file = format!("{base}.png");
        let mut n = 2;
        while !used.insert(format!("{}/{file}", folder(t.lang))) {
            file = format!("{base} ~{n}.png");
            n += 1;
        }
        // El sello de Tapete va siempre en lo que se exporta, en el idioma de la carta.
        let mut image = r.image;
        proxy_core::seal::paint_as(&mut image, t.lang, proxy_core::seal::Origin::Design);
        let bytes = proxy_core::imaging::encode::png(&image)
            .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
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
    use proxy_core::design::model::{ByLang, CardData, FaceData};
    use proxy_core::model::{BackSpec, CardEdits, CardMeta, CardSource};

    #[test]
    fn valid_names() {
        assert_eq!(
            file_name_for("0001 - Fuego // Hielo"),
            "0001 - Fuego - Hielo"
        );
        assert_eq!(file_name_for("¿Qué? <x>."), "¿Qué- -x-");
    }

    /// Medida exacta del corte a los PPP pedidos, carpetas por idioma y
    /// mismos bytes al repetir.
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
            &AtomicBool::new(false),
            &|_, _| {},
        )
        .unwrap();
        assert_eq!(n, 2, "las copias salen una vez, en los dos idiomas");
        let es = destination.join("es/0001 - Sol Ring.png");
        let img = image::open(&es).unwrap();
        // 63 × 88 mm a 300 PPP.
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
            &AtomicBool::new(false),
            &|_, _| {},
        )
        .unwrap();
        assert_eq!(std::fs::read(&es).unwrap(), before);
        // Otro idioma, en su carpeta.
        let n = export_png(
            &s,
            &cards,
            &destination,
            CardSize::MTG,
            300,
            &[DesignLang::Fr],
            &AtomicBool::new(false),
            &|_, _| {},
        )
        .unwrap();
        assert_eq!(n, 1);
        assert!(destination.join("fr/0001 - Sol Ring.png").exists());
    }
}
