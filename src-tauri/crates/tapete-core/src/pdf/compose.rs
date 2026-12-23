//! Translating a `PagePlan` into krilla pages.

use krilla::color::rgb;
use krilla::geom::{PathBuilder, Rect, Size, Transform};
use krilla::image::Image;
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::paint::{FillRule, LineCap, Stroke};
use krilla::surface::Surface;
use krilla::{Document, SerializeSettings};

use super::seal::{draw_seal, draw_sheet_line, Fonts, SlotSeal};
use super::{color_hex, PdfError};
use crate::layout::{LineMm, Page, PagePlan, RectMm, Slot};
use crate::model::CutGuides;
use crate::units::{css_px_to_pt, mm_to_pt};

/// Document metadata. No date: that way the same deck gives the same bytes.
#[derive(Debug, Clone)]
pub struct PdfMeta {
    pub title: String,
    /// Stable identifier (e.g. the fingerprint of the plan and the images).
    pub document_id: String,
    /// The language of each sheet's margin line ("Made with Tapete · Not for sale"): the
    /// app's. `None` only in the calibration sheet, which has no cards.
    pub sheet: Option<crate::design::model::DesignLang>,
}

/// What goes in a slot: the already prepared image and its seal (text on top).
#[derive(Clone)]
pub struct SheetCell {
    pub image: Image,
    pub seal: Option<SlotSeal>,
}

fn pt(mm: f64) -> f32 {
    mm_to_pt(mm) as f32
}

fn rect(r: &RectMm) -> Option<Rect> {
    Rect::from_xywh(pt(r.x), pt(r.y), pt(r.w), pt(r.h))
}

/// Draws a slot: the image (which carries the full bleed) cropped to the slot's bleed box
/// (always upright, never rotated).
pub(crate) fn draw_slot(s: &mut Surface, slot: &Slot, img: Image) -> Result<(), PdfError> {
    let rect = rect(&slot.bleed).ok_or(PdfError::Geometry)?;
    let mut pb = PathBuilder::new();
    pb.push_rect(rect);
    let crop = pb.finish().ok_or(PdfError::Geometry)?;
    let bf = slot.bleed_full_mm;
    let (x, y) = (pt(slot.trim.x - bf), pt(slot.trim.y - bf));
    let (w, h) = (pt(slot.trim.w + 2.0 * bf), pt(slot.trim.h + 2.0 * bf));
    let size_pt = Size::from_wh(w, h).ok_or(PdfError::Geometry)?;

    s.push_clip_path(&crop, &FillRule::NonZero);
    s.push_transform(&Transform::from_translate(x, y));
    s.draw_image(img, size_pt);
    s.pop();
    s.pop();
    Ok(())
}

pub(crate) fn draw_lines(
    s: &mut Surface,
    text_lines: &[LineMm],
    color: (u8, u8, u8),
    thickness_pt: f32,
) -> Result<(), PdfError> {
    if text_lines.is_empty() {
        return Ok(());
    }
    let mut pb = PathBuilder::new();
    for l in text_lines {
        pb.move_to(pt(l.x1), pt(l.y1));
        pb.line_to(pt(l.x2), pt(l.y2));
    }
    let Some(path) = pb.finish() else {
        return Ok(());
    };
    s.set_fill(None);
    s.set_stroke(Some(Stroke {
        paint: rgb::Color::new(color.0, color.1, color.2).into(),
        width: thickness_pt.max(0.05),
        line_cap: LineCap::Butt,
        ..Stroke::default()
    }));
    s.draw_path(&path);
    s.set_stroke(None);
    Ok(())
}

pub(crate) fn document(meta: &PdfMeta) -> Document {
    let mut doc = Document::new_with(SerializeSettings {
        xmp_metadata: false,
        ..SerializeSettings::default()
    });
    doc.set_metadata(
        Metadata::new()
            .title(meta.title.clone())
            .producer("Tapete".to_string())
            .creator("Tapete".to_string())
            .document_id(meta.document_id.clone()),
    );
    doc
}

pub(crate) fn page_size(p: &Page) -> Result<Size, PdfError> {
    Size::from_wh(pt(p.width_mm), pt(p.height_mm)).ok_or(PdfError::Geometry)
}

/// Writes the PDF. `print_slot(page, slot)` gives the already prepared image of each slot
/// and its seal (or `None` if it is blank); `page_done(i)` is called when each page is
/// finished and can ask to stop by returning `false`.
pub fn compose(
    plan: &PagePlan,
    guides: &CutGuides,
    meta: &PdfMeta,
    mut print_slot: impl FnMut(&Page, &Slot) -> Result<Option<SheetCell>, PdfError>,
    mut page_done: impl FnMut(usize) -> bool,
) -> Result<Vec<u8>, PdfError> {
    let mut doc = document(meta);
    let color = color_hex(&guides.color);
    let thickness = css_px_to_pt(guides.width_px) as f32;
    let mut fonts = Fonts::default();
    for (i, p) in plan.pages.iter().enumerate() {
        let mut sheet = doc.start_page_with(PageSettings::new(page_size(p)?));
        let mut s = sheet.surface();
        for slot in &p.slots {
            if let Some(c) = print_slot(p, slot)? {
                draw_slot(&mut s, slot, c.image)?;
                if let Some(seal) = &c.seal {
                    draw_seal(&mut s, &mut fonts, &slot.trim, seal);
                }
            }
        }
        draw_lines(&mut s, &p.guides, color, thickness)?;
        if let Some(lang) = meta.sheet {
            draw_sheet_line(&mut s, &mut fonts, p, lang);
        }
        s.finish();
        sheet.finish();
        if !page_done(i) {
            return Err(PdfError::Cancelled);
        }
    }
    doc.finish().map_err(|e| PdfError::Write(format!("{e:?}")))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::imaging::encode;
    use crate::layout::plan;
    use crate::model::*;
    use image::{Rgba, RgbaImage};
    use krilla::Data;
    use lopdf::content::Content;
    use lopdf::{Document as Lop, Object};

    pub fn deck(n: usize, s: PrintSettings) -> Deck {
        let img = FaceImage {
            blob: "a".repeat(64),
            width: 10,
            height: 10,
            origin: ImageOrigin::Upload,
        };
        Deck {
            id: "d".into(),
            name: "Prueba".into(),
            decklist_text: String::new(),
            cards: (0..n)
                .map(|i| DeckCard {
                    id: format!("c{i}"),
                    source: CardSource::Custom {
                        scryfall_id: None,
                        external: None,
                    },
                    front: Some(img.clone()),
                    back: BackSpec::DeckDefault,
                    edits: CardEdits::default(),
                    locked: false,
                    meta: CardMeta::default(),
                    design: None,
                    mark: None,
                    own_data: None,
                })
                .collect(),
            settings: s,
            default_back: Some(img),
            schema_version: DECK_SCHEMA_VERSION,
        }
    }

    pub fn test_jpeg() -> Vec<u8> {
        encode::jpeg(&RgbaImage::from_pixel(64, 90, Rgba([200, 30, 30, 255])), 90).unwrap()
    }

    fn generate(d: &Deck) -> Vec<u8> {
        let p = plan(d).unwrap();
        let jpg = test_jpeg();
        let img = Image::from_jpeg(Data::from(jpg), true).unwrap();
        compose(
            &p,
            &d.settings.cut_guides,
            &PdfMeta {
                title: "t".into(),
                document_id: "id".into(),
                sheet: None,
            },
            |_, _| {
                Ok(Some(SheetCell {
                    image: img.clone(),
                    seal: None,
                }))
            },
            |_| true,
        )
        .unwrap()
    }

    /// For each drawn image, its rectangle on the page (x, y from the TOP, w, h), in points,
    /// from the content's matrices.
    pub fn image_rects(pdf: &[u8]) -> Vec<Vec<(f32, f32, f32, f32)>> {
        let doc = Lop::load_mem(pdf).unwrap();
        let mut out = Vec::new();
        for (_n, id) in doc.get_pages() {
            let height = {
                let page = doc.get_object(id).unwrap().as_dict().unwrap();
                let mb = page.get(b"MediaBox").unwrap().as_array().unwrap();
                mb[3].as_float().unwrap()
            };
            let content = Content::decode(&doc.get_page_content(id)).unwrap();
            let mut stack: Vec<[f32; 6]> = vec![[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]];
            let mut rects = Vec::new();
            for op in content.operations {
                match op.operator.as_str() {
                    "q" => stack.push(*stack.last().unwrap()),
                    "Q" => {
                        stack.pop();
                    }
                    "cm" => {
                        let v: Vec<f32> = op
                            .operands
                            .iter()
                            .map(|o| match o {
                                Object::Integer(i) => *i as f32,
                                Object::Real(r) => *r,
                                _ => 0.0,
                            })
                            .collect();
                        let m = [v[0], v[1], v[2], v[3], v[4], v[5]];
                        let c = *stack.last().unwrap();
                        let n = [
                            m[0] * c[0] + m[1] * c[2],
                            m[0] * c[1] + m[1] * c[3],
                            m[2] * c[0] + m[3] * c[2],
                            m[2] * c[1] + m[3] * c[3],
                            m[4] * c[0] + m[5] * c[2] + c[4],
                            m[4] * c[1] + m[5] * c[3] + c[5],
                        ];
                        *stack.last_mut().unwrap() = n;
                    }
                    "Do" => {
                        let c = *stack.last().unwrap();
                        let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(
                            |(x, y): (f32, f32)| {
                                (c[0] * x + c[2] * y + c[4], c[1] * x + c[3] * y + c[5])
                            },
                        );
                        let xs = corners.map(|e| e.0);
                        let ys = corners.map(|e| e.1);
                        let (x0, x1) = (
                            xs.iter().cloned().fold(f32::MAX, f32::min),
                            xs.iter().cloned().fold(f32::MIN, f32::max),
                        );
                        let (y0, y1) = (
                            ys.iter().cloned().fold(f32::MAX, f32::min),
                            ys.iter().cloned().fold(f32::MIN, f32::max),
                        );
                        rects.push((x0, height - y1, x1 - x0, y1 - y0));
                    }
                    _ => {}
                }
            }
            out.push(rects);
        }
        out
    }

    #[test]
    fn ten_cards_give_two_a4_pages_and_one_embedded_image() {
        let pdf = generate(&deck(10, PrintSettings::default()));
        let doc = Lop::load_mem(&pdf).unwrap();
        assert_eq!(doc.get_pages().len(), 2);
        let (_, id) = doc.get_pages().into_iter().next().unwrap();
        let mb = doc
            .get_object(id)
            .unwrap()
            .as_dict()
            .unwrap()
            .get(b"MediaBox")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        assert!((mb[2].as_float().unwrap() - 595.2756).abs() < 0.01);
        assert!((mb[3].as_float().unwrap() - 841.8898).abs() < 0.01);
        let images: Vec<_> = doc
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .filter(|s| {
                s.dict.get(b"Subtype").ok().and_then(|n| n.as_name().ok())
                    == Some(b"Image".as_slice())
            })
            .collect();
        assert_eq!(images.len(), 1, "identical copies are written once");
        let filter = images[0].dict.get(b"Filter").unwrap();
        let is_dct = match filter {
            Object::Name(n) => n == b"DCTDecode",
            Object::Array(a) => a
                .iter()
                .any(|x| x.as_name().ok() == Some(b"DCTDecode".as_slice())),
            _ => false,
        };
        assert!(is_dct);
        assert_eq!(images[0].content.len(), test_jpeg().len());
    }

    fn with_seal(d: &Deck, background: crate::seal::Backdrop) -> Vec<u8> {
        let p = plan(d).unwrap();
        let img = Image::from_jpeg(Data::from(test_jpeg()), true).unwrap();
        let placement = crate::seal::Placement {
            spot: crate::seal::SPOTS[0],
            background,
            weight: crate::seal::SealWeight::Normal,
        };
        compose(
            &p,
            &d.settings.cut_guides,
            &PdfMeta {
                title: "t".into(),
                document_id: "id".into(),
                sheet: Some(crate::design::model::DesignLang::Ja),
            },
            |_, slot| {
                Ok(Some(SheetCell {
                    image: img.clone(),
                    seal: Some(SlotSeal {
                        lang: slot.seal,
                        placement,
                    }),
                }))
            },
            |_| true,
        )
        .unwrap()
    }

    fn operators(pdf: &[u8], op: &str) -> Vec<usize> {
        let doc = Lop::load_mem(pdf).unwrap();
        doc.get_pages()
            .into_values()
            .map(|id| {
                Content::decode(&doc.get_page_content(id))
                    .unwrap()
                    .operations
                    .iter()
                    .filter(|o| o.operator == op)
                    .count()
            })
            .collect()
    }

    /// The seal goes on top as text: one per card and each sheet's line, without touching the
    /// card image (the JPEG goes in the same as without a seal).
    #[test]
    fn each_card_gets_its_seal_and_each_sheet_its_line() {
        use crate::seal::Backdrop;
        let d = deck(12, PrintSettings::default());
        let p = plan(&d).unwrap();
        let pdf = with_seal(&d, Backdrop::Band { light: true });
        let texts = operators(&pdf, "BT");
        for (page, n) in p.pages.iter().zip(&texts) {
            assert_eq!(*n, page.slots.len() + 1, "{texts:?}");
        }
        let doc = Lop::load_mem(&pdf).unwrap();
        let images: Vec<_> = doc
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .filter(|s| {
                s.dict.get(b"Subtype").ok().and_then(|n| n.as_name().ok())
                    == Some(b"Image".as_slice())
            })
            .collect();
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].content.len(), test_jpeg().len());
        // It can be searched: the text carries its Unicode mapping.
        let text = doc.extract_text(&[1]).unwrap();
        assert!(text.contains("Tapete"), "{text}");
        // With a pill, also a fill per card.
        let with = operators(&with_seal(&d, Backdrop::Pill), "f");
        let without = operators(&pdf, "f");
        for ((c, s), page) in with.iter().zip(&without).zip(&p.pages) {
            assert_eq!(*c, *s + page.slots.len());
        }
        // And it still comes out the same twice.
        assert_eq!(pdf, with_seal(&d, Backdrop::Band { light: true }));
    }

    #[test]
    fn sheet_line_sits_in_the_margin() {
        let mut s = PrintSettings::default();
        s.cut_guides.enabled = true;
        let p = plan(&deck(9, s)).unwrap();
        for page in &p.pages {
            let base = super::super::seal::sheet_baseline(page).expect("fits in the margin");
            let card_backdrops = page
                .slots
                .iter()
                .map(|x| x.bleed.y + x.bleed.h)
                .chain(page.guides.iter().map(|g| g.y1.max(g.y2)))
                .fold(0.0, f64::max);
            // 6 pt: the tallest part of the font (≈ 1.6 mm above the baseline) stays below.
            assert!(base - 1.7 > card_backdrops, "{base} vs {card_backdrops}");
            assert!(base < page.height_mm - 0.5);
        }
    }

    #[test]
    fn same_input_gives_same_bytes() {
        let d = deck(
            12,
            PrintSettings {
                duplex: Duplex::LongEdge,
                ..Default::default()
            },
        );
        assert_eq!(generate(&d), generate(&d));
    }

    #[test]
    fn each_image_lands_where_the_plan_says() {
        for (duplex, landscape) in [
            (Duplex::Off, false),
            (Duplex::LongEdge, false),
            (Duplex::LongEdge, true),
        ] {
            let s = PrintSettings {
                duplex,
                landscape,
                ..Default::default()
            };
            let d = deck(9, s);
            let p = plan(&d).unwrap();
            let rects = image_rects(&generate(&d));
            for (page, rs) in p.pages.iter().zip(&rects) {
                assert_eq!(page.slots.len(), rs.len());
                for (slot, r) in page.slots.iter().zip(rs) {
                    let bf = slot.bleed_full_mm;
                    let expected = (
                        pt(slot.trim.x - bf),
                        pt(slot.trim.y - bf),
                        pt(slot.trim.w + 2.0 * bf),
                        pt(slot.trim.h + 2.0 * bf),
                    );
                    let ok = (r.0 - expected.0).abs() < 0.01
                        && (r.1 - expected.1).abs() < 0.01
                        && (r.2 - expected.2).abs() < 0.01
                        && (r.3 - expected.3).abs() < 0.01;
                    assert!(ok, "{duplex:?} {landscape}: {r:?} ≠ {expected:?}");
                }
            }
        }
    }

    #[test]
    fn guides_are_drawn_only_on_the_front() {
        let mut s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        s.cut_guides.enabled = true;
        let pdf = generate(&deck(9, s));
        let doc = Lop::load_mem(&pdf).unwrap();
        let pages: Vec<_> = doc.get_pages().into_values().collect();
        let strokes = |id| {
            Content::decode(&doc.get_page_content(id))
                .unwrap()
                .operations
                .iter()
                .filter(|o| o.operator == "S")
                .count()
        };
        assert!(strokes(pages[0]) >= 1);
        assert_eq!(strokes(pages[1]), 0);
    }

    /// Measurement in millimeters of what comes out in the PDF, not of the plan: if someone
    /// touches the geometry or the units, the printed card cannot change size without this
    /// failing.
    #[test]
    fn card_in_pdf_has_its_size_in_mm() {
        for card_size in [CardSize::MTG, CardSize::POKER, CardSize::SLEEVE] {
            for duplex in [Duplex::Off, Duplex::LongEdge] {
                let s = PrintSettings {
                    card_size,
                    duplex,
                    bleed_mm: 0.0,
                    ..Default::default()
                };
                let d = deck(9, s);
                for page in image_rects(&generate(&d)) {
                    for (_, _, w, h) in page {
                        let mm = |points: f32| f64::from(points) * 25.4 / 72.0;
                        assert!((mm(w) - card_size.width_mm).abs() < 0.01, "{w} pt wide");
                        assert!((mm(h) - card_size.height_mm).abs() < 0.01, "{h} pt tall");
                    }
                }
            }
        }
    }
}
