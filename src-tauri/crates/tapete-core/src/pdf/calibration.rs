//! **Duplex calibration sheet.**
//!
//! Front: the outline of each slot, its label and two centered millimeter rulers
//! (±5 mm). Back: a red cross at the center of each slot, placed with the same mirror,
//! rotation and offsets as the backs.
//! Looking at the sheet against the light from the front, you read on the rulers how far
//! the cross deviates in each row.

use krilla::geom::Point;
use krilla::page::PageSettings;
use krilla::text::{Font, TextDirection};

use super::compose::{document, draw_lines, page_size, PdfMeta};
use super::{PdfError, FONT};
use crate::layout::{plan, LineMm, SheetSide};
use crate::model::{
    BackSpec, CardEdits, CardMeta, CardSource, Deck, DeckCard, Duplex, PrintSettings,
    DECK_SCHEMA_VERSION,
};
use crate::units::mm_to_pt;

fn pt(mm: f64) -> f32 {
    mm_to_pt(mm) as f32
}

/// Generates the calibration sheet for these settings. If no duplex is chosen, long edge
/// is used.
pub fn calibration(
    settings: &PrintSettings,
    texts: &CalibrationTexts,
) -> Result<Vec<u8>, PdfError> {
    let mut s = settings.clone();
    if s.duplex == Duplex::Off {
        s.duplex = Duplex::LongEdge;
    }
    s.interleave_dfc = false;
    s.cut_guides.enabled = false;
    // A sheet full of cards without images: only the geometry matters.
    let base = Deck {
        id: "calibration".into(),
        name: String::new(),
        decklist_text: String::new(),
        cards: Vec::new(),
        settings: s.clone(),
        default_back: None,
        schema_version: DECK_SCHEMA_VERSION,
    };
    let cap = plan(&base).map_err(|_| PdfError::Geometry)?.grid.capacity() as usize;
    let deck = Deck {
        cards: (0..cap)
            .map(|i| DeckCard {
                id: format!("c{i}"),
                source: CardSource::Custom {
                    scryfall_id: None,
                    external: None,
                },
                front: None,
                back: BackSpec::DeckDefault,
                edits: CardEdits::default(),
                locked: false,
                meta: CardMeta::default(),
                design: None,
                mark: None,
                own_data: None,
            })
            .collect(),
        ..base
    };
    let p = plan(&deck).map_err(|_| PdfError::Geometry)?;
    let source = Font::new(FONT.to_vec().into(), 0).ok_or(PdfError::Write("font".into()))?;
    let mut doc = document(&PdfMeta {
        title: texts.title.clone(),
        document_id: "tapete-calibration".into(),
        sheet: None,
    });

    for page in p.pages.iter().take(2) {
        let mut sheet = doc.start_page_with(PageSettings::new(page_size(page)?));
        let mut sup = sheet.surface();
        match page.side {
            SheetSide::Front => {
                let mut outlines = Vec::new();
                let mut rules = Vec::new();
                for slot in &page.slots {
                    let t = slot.trim;
                    outlines.extend([
                        LineMm {
                            x1: t.x,
                            y1: t.y,
                            x2: t.right(),
                            y2: t.y,
                        },
                        LineMm {
                            x1: t.right(),
                            y1: t.y,
                            x2: t.right(),
                            y2: t.bottom(),
                        },
                        LineMm {
                            x1: t.right(),
                            y1: t.bottom(),
                            x2: t.x,
                            y2: t.bottom(),
                        },
                        LineMm {
                            x1: t.x,
                            y1: t.bottom(),
                            x2: t.x,
                            y2: t.y,
                        },
                    ]);
                    let (cx, cy) = (t.x + t.w / 2.0, t.y + t.h / 2.0);
                    rules.push(LineMm {
                        x1: cx - 5.0,
                        y1: cy,
                        x2: cx + 5.0,
                        y2: cy,
                    });
                    rules.push(LineMm {
                        x1: cx,
                        y1: cy - 5.0,
                        x2: cx,
                        y2: cy + 5.0,
                    });
                    for k in -5i32..=5 {
                        let length = if k % 5 == 0 { 1.6 } else { 0.8 };
                        let d = f64::from(k);
                        rules.push(LineMm {
                            x1: cx + d,
                            y1: cy - length,
                            x2: cx + d,
                            y2: cy + length,
                        });
                        rules.push(LineMm {
                            x1: cx - length,
                            y1: cy + d,
                            x2: cx + length,
                            y2: cy + d,
                        });
                    }
                    let label = format!("R{}C{}", slot.row + 1, slot.col + 1);
                    sup.draw_text(
                        Point::from_xy(pt(t.x + 2.0), pt(t.y + 5.0)),
                        source.clone(),
                        8.0,
                        &label,
                        false,
                        TextDirection::Auto,
                    );
                    sup.draw_text(
                        Point::from_xy(pt(cx + 1.0), pt(cy - 2.5)),
                        source.clone(),
                        4.5,
                        "+5 →",
                        false,
                        TextDirection::Auto,
                    );
                }
                draw_lines(&mut sup, &outlines, (0, 0, 0), 0.6)?;
                draw_lines(&mut sup, &rules, (40, 40, 40), 0.3)?;
                let mut y = 4.0;
                for text_line in &texts.instructions {
                    sup.draw_text(
                        Point::from_xy(pt(5.0), pt(y)),
                        source.clone(),
                        6.5,
                        text_line,
                        false,
                        TextDirection::Auto,
                    );
                    y += 2.8;
                }
            }
            SheetSide::Back => {
                let mut crosses = Vec::new();
                for slot in &page.slots {
                    let t = slot.trim;
                    let (cx, cy) = (t.x + t.w / 2.0, t.y + t.h / 2.0);
                    crosses.push(LineMm {
                        x1: cx - 6.0,
                        y1: cy,
                        x2: cx + 6.0,
                        y2: cy,
                    });
                    crosses.push(LineMm {
                        x1: cx,
                        y1: cy - 6.0,
                        x2: cx,
                        y2: cy + 6.0,
                    });
                }
                draw_lines(&mut sup, &crosses, (220, 0, 0), 1.0)?;
            }
        }
        sup.finish();
        sheet.finish();
    }
    doc.finish().map_err(|e| PdfError::Write(format!("{e:?}")))
}

/// The sheet's texts, in the interface language (set by the screen).
#[derive(Debug, Clone)]
pub struct CalibrationTexts {
    pub title: String,
    pub instructions: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::content::Content;
    use lopdf::Document as Lop;

    fn texts() -> CalibrationTexts {
        CalibrationTexts {
            title: "Calibración".into(),
            instructions: vec!["Imprime a doble cara.".into()],
        }
    }

    #[test]
    fn two_pages_and_back_crosses_follow_plan() {
        let s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        let pdf = calibration(&s, &texts()).unwrap();
        let doc = Lop::load_mem(&pdf).unwrap();
        assert_eq!(doc.get_pages().len(), 2);
        let back = doc.get_pages()[&2];
        let ops = Content::decode(&doc.get_page_content(back))
            .unwrap()
            .operations;
        // 9 slots × 2 segments, in a single stroke.
        assert_eq!(ops.iter().filter(|o| o.operator == "m").count(), 18);
    }

    #[test]
    fn back_offset_moves_cross_mirrored() {
        let cross_x = |off: f64| {
            let mut s = PrintSettings {
                duplex: Duplex::LongEdge,
                ..Default::default()
            };
            s.row_offsets.back = vec![crate::model::Offset {
                x_mm: off,
                y_mm: 0.0,
            }];
            let d = Deck {
                id: "x".into(),
                name: String::new(),
                decklist_text: String::new(),
                cards: vec![DeckCard {
                    id: "a".into(),
                    source: CardSource::Custom {
                        scryfall_id: None,
                        external: None,
                    },
                    front: None,
                    back: BackSpec::DeckDefault,
                    edits: CardEdits::default(),
                    locked: false,
                    meta: CardMeta::default(),
                    design: None,
                    mark: None,
                    own_data: None,
                }],
                settings: s,
                default_back: None,
                schema_version: 1,
            };
            let p = plan(&d).unwrap();
            p.pages[1].slots[0].trim.x
        };
        assert!((cross_x(-0.5) - cross_x(0.0) - 0.5).abs() < 1e-9);
    }
}
