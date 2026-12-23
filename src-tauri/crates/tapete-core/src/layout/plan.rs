//! **The page plan** (`PagePlan`): where each card goes on each side of each sheet, in
//! millimeters.
//!
//! 🛑 It is the product's ONLY geometry. The preview paints it and the PDF draws it;
//! neither of the two computes positions on its own.
//!
//! ## DFC modes (the plan's truth table, Step 1.3)
//!
//! | duplex | DFC pairs | what comes out for a DFC                     | back of a non-DFC     |
//! |--------|-----------|----------------------------------------------|-----------------------|
//! | no     | no        | only face 0 (warning)                        | —                     |
//! | no     | yes       | face 0 and face 1 in consecutive slots       | —                     |
//! | yes    | no        | face 0 in front, face 1 on its back          | deck back             |
//! | yes    | yes       | consecutive faces; both with the deck back   | deck back             |
//!
//! `DfcFilter::HideDfc` removes DFCs from the plan.
//!
//! ## Duplex
//!
//! After each front sheet comes its back sheet (F1, B1, F2, B2…). Flip axis:
//!
//! | orientation | edge      | back                                     |
//! |-------------|-----------|------------------------------------------|
//! | portrait    | long      | horizontal mirror (`x' = W − x − w`)     |
//! | portrait    | short     | vertical mirror (`y' = H − y − h`) + 180° |
//! | landscape   | long      | vertical mirror + 180°                   |
//! | landscape   | short     | horizontal mirror                        |
//!
//! The back's offsets are in the front frame and are added BEFORE the mirror
//! (`model::RowOffsets`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::grid::{grid, Grid, RectMm};
use super::LayoutError;
use crate::model::{BackSpec, Deck, DfcFilter, Duplex, FaceImage, PrintSettings};

/// Which side of the sheet a page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SheetSide {
    Front,
    Back,
}

/// Which side of the card a slot shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SlotFace {
    /// The card's front (with its adjustments).
    Front,
    /// The back face of a DFC placed as a separate card (DFC pairs).
    DfcFace,
    /// The card back on a back sheet.
    Back,
}

/// An occupied slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Slot {
    /// Position in the order of the page's front slots (row by row, left to right).
    pub index: u32,
    /// FRONT row it belongs to (on back sheets too).
    pub row: u32,
    pub col: u32,
    pub card_id: String,
    pub face: SlotFace,
    /// `None` = slot without an image (blank slot, pending image or no back).
    pub image: Option<FaceImage>,
    /// Whether the card's adjustments apply (only to the front).
    pub apply_edits: bool,
    /// Cut rectangle.
    pub trim: RectMm,
    /// How far the image is painted (trim + trimmed bleed).
    pub bleed: RectMm,
    /// Full bleed the render carries on each side (mm).
    pub bleed_full_mm: f64,
    /// The language of this slot's Tapete seal (`seal::card_language`): used by the
    /// thumbnail and the PDF, so the screen decides nothing.
    #[serde(alias = "sello")]
    pub seal: crate::design::model::DesignLang,
}

/// A cut guide segment, in millimeters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LineMm {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Page {
    /// Index of the page in the PDF (0, 1, 2…).
    pub index: u32,
    /// Physical sheet it belongs to (0, 1, 2…).
    pub sheet: u32,
    pub side: SheetSide,
    pub width_mm: f64,
    pub height_mm: f64,
    pub slots: Vec<Slot>,
    pub guides: Vec<LineMm>,
    /// Sheet of large cards (planes, schemes, Vanguard): its own grid.
    #[serde(default)]
    pub big: bool,
}

/// Something the user should be warned about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum PlanWarning {
    /// Without duplex or pairs: these DFCs come out without their back face.
    DfcWithoutBack { count: u32 },
    /// Duplex without a default back: these cards come out with a blank back.
    MissingDefaultBack { count: u32 },
    /// The large cards do not fit on this paper: they are left out.
    BigCardsDoNotFit { count: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PagePlan {
    pub grid: Grid,
    /// Trims of all the front slots without offsets (to paint the empty slots of the last
    /// page).
    pub cells: Vec<RectMm>,
    pub pages: Vec<Page>,
    pub sheets: u32,
    /// Cards placed (each occupied front slot counts as one).
    pub placed: u32,
    pub warnings: Vec<PlanWarning>,
    /// The grid and slots of the large-card sheets, if any.
    /// They go at the end, without mixing with the normal ones.
    #[serde(default)]
    pub big_grid: Option<Grid>,
    #[serde(default)]
    pub big_cells: Vec<RectMm>,
}

/// What goes in a front slot before placing it.
struct Item {
    card_id: String,
    face: SlotFace,
    image: Option<FaceImage>,
    apply_edits: bool,
    back: Option<FaceImage>,
    /// The card has a back to print (blank slots do not).
    has_back: bool,
    /// Large card (goes on its own sheets).
    large: bool,
    seal: crate::design::model::DesignLang,
}

/// Is it a large card? Only designed ones know (a Scryfall plane without a design comes
/// out with the image at normal size).
pub fn is_large(c: &crate::model::DeckCard) -> bool {
    c.design.as_ref().is_some_and(|d| {
        d.card.oversized
            && crate::design::layout_engine::card_layout(&d.card)
                .0
                .is_large()
    })
}

/// Builds the sequence of front slots according to the DFC modes table.
fn items(deck: &Deck, warnings: &mut Vec<PlanWarning>) -> Vec<Item> {
    let s = &deck.settings;
    let duplex = s.duplex != Duplex::Off;
    let mut out = Vec::with_capacity(deck.cards.len());
    let mut dfc_without_back = 0u32;
    let mut without_back = 0u32;
    let deck_back = deck.default_back.clone();

    for c in &deck.cards {
        let dfc_face = match &c.back {
            BackSpec::Dfc { image } => Some(image.clone()),
            _ => None,
        };
        let is_double_faced = dfc_face.is_some();
        if is_double_faced && s.dfc_filter == DfcFilter::HideDfc {
            continue;
        }
        let is_empty_slot = matches!(c.source, crate::model::CardSource::Blank);
        let normal_back = match &c.back {
            BackSpec::Custom { image } => Some(image.clone()),
            _ => deck_back.clone(),
        };

        if is_double_faced && s.interleave_dfc {
            for (face, image, edits) in [
                (SlotFace::Front, c.front.clone(), true),
                (SlotFace::DfcFace, dfc_face.clone(), false),
            ] {
                if duplex && normal_back.is_none() {
                    without_back += 1;
                }
                out.push(Item {
                    card_id: c.id.clone(),
                    face,
                    image,
                    apply_edits: edits,
                    back: normal_back.clone(),
                    has_back: true,
                    large: is_large(c),
                    seal: crate::seal::card_language(c, s.design_lang),
                });
            }
            continue;
        }

        let large = is_large(c);
        // A large card without its own back does not carry the deck's unless asked for (their
        // backs are not those of normal cards).
        let normal_back =
            if large && !s.big_cards_back && !matches!(c.back, BackSpec::Custom { .. }) {
                None
            } else {
                normal_back
            };
        let back = if is_double_faced {
            dfc_face
        } else {
            normal_back
        };
        if is_double_faced && !duplex {
            dfc_without_back += 1;
        }
        if duplex && !is_empty_slot && back.is_none() && !large {
            without_back += 1;
        }
        let has_back = !is_empty_slot && (back.is_some() || !large);
        out.push(Item {
            card_id: c.id.clone(),
            face: SlotFace::Front,
            image: c.front.clone(),
            apply_edits: true,
            back,
            has_back,
            large,
            seal: crate::seal::card_language(c, s.design_lang),
        });
    }
    if dfc_without_back > 0 {
        warnings.push(PlanWarning::DfcWithoutBack {
            count: dfc_without_back,
        });
    }
    if without_back > 0 {
        warnings.push(PlanWarning::MissingDefaultBack {
            count: without_back,
        });
    }
    out
}

/// Bleed sides (left, right, top, bottom) of slot `(row, col)` in the front frame: full
/// towards the outside of the grid, `min(bleed, gap/2)` towards another card.
fn bleed_sides(g: &Grid, row: u32, col: u32, bleed: f64, gap: f64) -> [f64; 4] {
    let inner = bleed.min(gap / 2.0);
    let l = if col == 0 { bleed } else { inner };
    let r = if col + 1 == g.cols { bleed } else { inner };
    let t = if row == 0 { bleed } else { inner };
    let b = if row + 1 == g.rows { bleed } else { inner };
    [l, r, t, b]
}

fn enlarge(trim: RectMm, [l, r, t, b]: [f64; 4], width: f64, height: f64) -> RectMm {
    let x0 = (trim.x - l).max(0.0);
    let y0 = (trim.y - t).max(0.0);
    let x1 = (trim.right() + r).min(width);
    let y1 = (trim.bottom() + b).min(height);
    RectMm {
        x: x0,
        y: y0,
        w: (x1 - x0).max(0.0),
        h: (y1 - y0).max(0.0),
    }
}

/// Cut guides of a front page: in the margins, at the height of each cut line. The top
/// ones follow the first row, the bottom ones the last, and the side ones each row
/// (which may have its offset).
fn guides(
    slots_per_row: &[Vec<RectMm>],
    width: f64,
    height: f64,
    offset: f64,
    length: f64,
) -> Vec<LineMm> {
    let mut out = Vec::new();
    if length <= 0.0 {
        return out;
    }
    let clamp_y = |y: f64| y.clamp(0.0, height);
    let clamp_x = |x: f64| x.clamp(0.0, width);
    let rows: Vec<&Vec<RectMm>> = slots_per_row.iter().filter(|f| !f.is_empty()).collect();
    let (Some(first_one), Some(last)) = (rows.first(), rows.last()) else {
        return out;
    };
    let top = first_one.iter().map(|r| r.y).fold(f64::INFINITY, f64::min);
    let bottom = last
        .iter()
        .map(|r| r.bottom())
        .fold(f64::NEG_INFINITY, f64::max);
    let mut portraits = |row: &Vec<RectMm>, y_from: f64, upward: bool| {
        for r in row {
            for x in [r.x, r.right()] {
                let (y1, y2) = if upward {
                    (clamp_y(y_from - offset - length), clamp_y(y_from - offset))
                } else {
                    (clamp_y(y_from + offset), clamp_y(y_from + offset + length))
                };
                if y2 > y1 {
                    out.push(LineMm {
                        x1: x,
                        y1,
                        x2: x,
                        y2,
                    });
                }
            }
        }
    };
    portraits(first_one, top, true);
    portraits(last, bottom, false);
    for row in &rows {
        let left_side = row.iter().map(|r| r.x).fold(f64::INFINITY, f64::min);
        let right_side = row
            .iter()
            .map(|r| r.right())
            .fold(f64::NEG_INFINITY, f64::max);
        let y_top = row[0].y;
        let y_bot = row[0].bottom();
        for y in [y_top, y_bot] {
            let (a1, a2) = (
                clamp_x(left_side - offset - length),
                clamp_x(left_side - offset),
            );
            if a2 > a1 {
                out.push(LineMm {
                    x1: a1,
                    y1: y,
                    x2: a2,
                    y2: y,
                });
            }
            let (b1, b2) = (
                clamp_x(right_side + offset),
                clamp_x(right_side + offset + length),
            );
            if b2 > b1 {
                out.push(LineMm {
                    x1: b1,
                    y1: y,
                    x2: b2,
                    y2: y,
                });
            }
        }
    }
    out
}

/// The sheets of a run of slots (normal or large) with their grid.
#[allow(clippy::too_many_arguments)]
fn paginate(
    items: &[&Item],
    g: &Grid,
    cells: &[RectMm],
    s: &PrintSettings,
    width: f64,
    height: f64,
    first_sheet: u32,
    big: bool,
    pages: &mut Vec<Page>,
) -> u32 {
    let cap = g.capacity() as usize;
    let duplex = s.duplex != Duplex::Off;
    let sheets: Vec<&[&Item]> = items.chunks(cap.max(1)).collect();
    for (n, chunk) in sheets.iter().enumerate() {
        let sheet = first_sheet + n as u32;
        let mut fronts = Vec::with_capacity(chunk.len());
        let mut per_row: Vec<Vec<RectMm>> = vec![Vec::new(); g.rows as usize];
        let mut backs_found = Vec::new();

        for (i, it) in chunk.iter().enumerate() {
            let (row, col) = ((i as u32) / g.cols, (i as u32) % g.cols);
            let base = cells[i];
            let sides = bleed_sides(g, row, col, s.bleed_mm, s.gap_mm);

            // Front.
            let off = s.row_offsets.front_row(row as usize);
            let trim = RectMm {
                x: base.x + off.x_mm,
                y: base.y + off.y_mm,
                ..base
            };
            per_row[row as usize].push(trim);
            fronts.push(Slot {
                index: i as u32,
                row,
                col,
                card_id: it.card_id.clone(),
                face: it.face,
                image: it.image.clone(),
                apply_edits: it.apply_edits,
                trim,
                bleed: enlarge(trim, sides, width, height),
                bleed_full_mm: s.bleed_mm,
                seal: it.seal,
            });

            // Back.
            if duplex && it.has_back {
                let off = s.row_offsets.back_row(row as usize);
                let pre = RectMm {
                    x: base.x + off.x_mm,
                    y: base.y + off.y_mm,
                    ..base
                };
                let [l, r, t, b] = if s.bleed_on_backs { sides } else { [0.0; 4] };
                // The back is mirrored in x and never rotated: the content always comes out upright,
                // in the PDF too.
                let trim_b = RectMm {
                    x: width - pre.x - pre.w,
                    ..pre
                };
                let sides_b = [r, l, t, b];
                let bleed_full = if s.bleed_on_backs { s.bleed_mm } else { 0.0 };
                backs_found.push(Slot {
                    index: i as u32,
                    row,
                    col,
                    card_id: it.card_id.clone(),
                    face: SlotFace::Back,
                    image: it.back.clone(),
                    apply_edits: false,
                    trim: trim_b,
                    bleed: enlarge(trim_b, sides_b, width, height),
                    bleed_full_mm: bleed_full,
                    seal: it.seal,
                });
            }
        }

        let guides = if s.cut_guides.enabled {
            guides(
                &per_row,
                width,
                height,
                s.cut_guides.offset_mm,
                s.cut_guides.length_mm,
            )
        } else {
            Vec::new()
        };

        pages.push(Page {
            index: pages.len() as u32,
            sheet,
            side: SheetSide::Front,
            width_mm: width,
            height_mm: height,
            slots: fronts,
            guides,
            big,
        });
        if duplex {
            pages.push(Page {
                index: pages.len() as u32,
                sheet,
                side: SheetSide::Back,
                width_mm: width,
                height_mm: height,
                slots: backs_found,
                // The guides go only on the front: on the back, held up to the light, they would be
                // confused with those of the other side.
                guides: Vec::new(),
                big,
            });
        }
    }
    sheets.len() as u32
}

fn grid_cells(g: &Grid, cw: f64, ch: f64, gap: f64) -> Vec<RectMm> {
    (0..g.rows)
        .flat_map(|r| (0..g.cols).map(move |c| (r, c)))
        .map(|(r, c)| g.cell(r, c, cw, ch, gap))
        .collect()
}

/// Computes a deck's page plan. Large cards (planes, schemes, Vanguard) go at the end on
/// their own sheets, with their grid and the same paper, margins and spacing.
pub fn plan(deck: &Deck) -> Result<PagePlan, LayoutError> {
    let s: &PrintSettings = &deck.settings;
    let (width, height) = s.paper.oriented_mm(s.landscape);
    let (cw, ch) = (s.card_size.width_mm, s.card_size.height_mm);
    let g = grid(width, height, cw, ch, s.gap_mm, s.min_margin_mm, s.bleed_mm)?;
    let cells = grid_cells(&g, cw, ch, s.gap_mm);

    let mut warnings = Vec::new();
    let items = items(deck, &mut warnings);
    let (large_ones, normal_ones): (Vec<&Item>, Vec<&Item>) = items.iter().partition(|i| i.large);

    let mut pages = Vec::new();
    let mut sheets = paginate(
        &normal_ones,
        &g,
        &cells,
        s,
        width,
        height,
        0,
        false,
        &mut pages,
    );
    let (mut big_grid, mut big_cells) = (None, Vec::new());
    let mut placed = normal_ones.len() as u32;
    if !large_ones.is_empty() {
        let (gw, gh) = crate::design::layout_engine::large_size_mm();
        match grid(width, height, gw, gh, s.gap_mm, s.min_margin_mm, s.bleed_mm) {
            Ok(g2) => {
                let c2 = grid_cells(&g2, gw, gh, s.gap_mm);
                sheets += paginate(
                    &large_ones,
                    &g2,
                    &c2,
                    s,
                    width,
                    height,
                    sheets,
                    true,
                    &mut pages,
                );
                placed += large_ones.len() as u32;
                big_grid = Some(g2);
                big_cells = c2;
            }
            // On small paper they do not fit: the normal ones come out all the same.
            Err(_) => warnings.push(PlanWarning::BigCardsDoNotFit {
                count: large_ones.len() as u32,
            }),
        }
    }

    Ok(PagePlan {
        sheets,
        placed,
        grid: g,
        cells,
        pages,
        warnings,
        big_grid,
        big_cells,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use crate::paper::PaperFormat;

    fn img(n: &str) -> FaceImage {
        FaceImage {
            blob: n.repeat(64).chars().take(64).collect(),
            width: 745,
            height: 1040,
            origin: ImageOrigin::ScryfallPng,
        }
    }

    fn card(id: &str) -> DeckCard {
        DeckCard {
            id: id.into(),
            source: CardSource::Scryfall {
                scryfall_id: id.into(),
            },
            front: Some(img("a")),
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta::default(),
            design: None,
            mark: None,
            own_data: None,
        }
    }

    fn dfc(id: &str) -> DeckCard {
        DeckCard {
            back: BackSpec::Dfc { image: img("d") },
            ..card(id)
        }
    }

    fn deck(cards: Vec<DeckCard>, s: PrintSettings) -> Deck {
        Deck {
            id: "d".into(),
            name: "t".into(),
            decklist_text: String::new(),
            cards,
            settings: s,
            default_back: Some(img("b")),
            schema_version: DECK_SCHEMA_VERSION,
        }
    }

    fn n(k: usize) -> Vec<DeckCard> {
        (0..k).map(|i| card(&format!("c{i}"))).collect()
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn ten_cards_on_a4_are_two_sheets() {
        let p = plan(&deck(n(10), PrintSettings::default())).unwrap();
        assert_eq!(p.sheets, 2);
        assert_eq!(p.pages.len(), 2);
        assert_eq!(p.pages[0].slots.len(), 9);
        assert_eq!(p.pages[1].slots.len(), 1);
        assert!(p.pages.iter().all(|pg| pg.side == SheetSide::Front));
        assert!(near(p.pages[0].slots[0].trim.x, 8.5) && near(p.pages[0].slots[0].trim.y, 14.5));
    }

    #[test]
    fn duplex_pages_alternate_front_back() {
        let s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        let p = plan(&deck(n(10), s)).unwrap();
        let sides: Vec<SheetSide> = p.pages.iter().map(|pg| pg.side).collect();
        use SheetSide::*;
        assert_eq!(sides, vec![Front, Back, Front, Back]);
    }

    #[test]
    fn long_edge_portrait_mirrors_columns() {
        let s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        let p = plan(&deck(n(9), s)).unwrap();
        let front_face = &p.pages[0].slots[0];
        let back = &p.pages[1].slots[0];
        // (row 0, col 0) → its back falls where column 2 is.
        assert!(near(back.trim.x, p.cells[2].x), "{back:?}");
        assert!(near(back.trim.y, front_face.trim.y));
        assert_eq!(back.image, Some(img("b")));
    }

    #[test]
    fn back_is_never_rotated() {
        for landscape in [false, true] {
            let s = PrintSettings {
                duplex: Duplex::LongEdge,
                landscape,
                ..Default::default()
            };
            let p = plan(&deck(n(9), s)).unwrap();
            let back = &p.pages[1].slots[0];
            // Always a mirror in x: the row does not change.
            assert!(near(back.trim.y, p.pages[0].slots[0].trim.y), "{back:?}");
        }
    }

    #[test]
    fn old_short_edge_reads_as_long_edge() {
        let d: Duplex = serde_json::from_str("\"shortEdge\"").unwrap();
        assert_eq!(d, Duplex::LongEdge);
    }

    #[test]
    fn back_offset_is_measured_from_front() {
        // +1 mm in x (front frame) moves the back −1 mm on the back page.
        let mut s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        let without = plan(&deck(n(1), s.clone())).unwrap().pages[1].slots[0].trim;
        s.row_offsets.back = vec![Offset {
            x_mm: 1.0,
            y_mm: 0.0,
        }];
        let with = plan(&deck(n(1), s)).unwrap().pages[1].slots[0].trim;
        assert!(near(with.x, without.x - 1.0), "{without:?} → {with:?}");
    }

    #[test]
    fn front_offset_moves_only_its_row() {
        let s = PrintSettings {
            row_offsets: RowOffsets {
                front: vec![
                    Offset::default(),
                    Offset {
                        x_mm: 0.5,
                        y_mm: -0.25,
                    },
                ],
                back: vec![],
            },
            ..Default::default()
        };
        let p = plan(&deck(n(9), s)).unwrap();
        let sl = &p.pages[0].slots;
        assert!(near(sl[0].trim.x, p.cells[0].x));
        assert!(near(sl[3].trim.x, p.cells[3].x + 0.5));
        assert!(near(sl[3].trim.y, p.cells[3].y - 0.25));
        assert!(near(sl[6].trim.x, p.cells[6].x));
    }

    #[test]
    fn factory_values_leave_a_white_gap() {
        let p = plan(&deck(n(9), PrintSettings::default())).unwrap();
        let s = &p.pages[0].slots;
        assert!(near(s[1].bleed.x - s[0].bleed.right(), 2.0));
        assert!(near(s[0].bleed.w, s[0].trim.w));
    }

    #[test]
    fn adjacent_bleeds_touch_without_overlap() {
        let s = PrintSettings {
            bleed_mm: 1.0,
            ..Default::default()
        };
        let p = plan(&deck(n(9), s)).unwrap();
        let s = &p.pages[0].slots;
        assert!(near(s[0].bleed.right(), s[1].bleed.x));
        assert!(near(s[0].bleed.bottom(), s[3].bleed.y));
        // Outwards, the full bleed.
        assert!(near(s[0].bleed.x, s[0].trim.x - 1.0));
    }

    #[test]
    fn without_gap_no_inner_bleed() {
        let s = PrintSettings {
            gap_mm: 0.0,
            bleed_mm: 1.0,
            ..Default::default()
        };
        let p = plan(&deck(n(9), s)).unwrap();
        let sl = &p.pages[0].slots;
        assert!(near(sl[0].bleed.right(), sl[0].trim.right()));
        assert!(near(sl[0].bleed.x, sl[0].trim.x - 1.0));
    }

    #[test]
    fn no_bleed_leaves_the_paper_in_any_format() {
        for paper in PaperFormat::ALL {
            for landscape in [false, true] {
                for duplex in [Duplex::Off, Duplex::LongEdge] {
                    let s = PrintSettings {
                        paper,
                        landscape,
                        duplex,
                        bleed_mm: 3.0,
                        ..Default::default()
                    };
                    let p = plan(&deck(n(20), s)).unwrap();
                    for pg in &p.pages {
                        for sl in &pg.slots {
                            let b = sl.bleed;
                            assert!(b.x >= -1e-9 && b.y >= -1e-9, "{paper:?}");
                            assert!(b.right() <= pg.width_mm + 1e-9, "{paper:?}");
                            assert!(b.bottom() <= pg.height_mm + 1e-9, "{paper:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn mirroring_twice_returns_to_place() {
        for (duplex, landscape) in [(Duplex::LongEdge, false), (Duplex::LongEdge, true)] {
            let s = PrintSettings {
                duplex,
                landscape,
                ..Default::default()
            };
            let p = plan(&deck(n(9), s.clone())).unwrap();
            let (w, _) = s.paper.oriented_mm(landscape);
            for (f, b) in p.pages[0].slots.iter().zip(&p.pages[1].slots) {
                let roundtrip = RectMm {
                    x: w - b.trim.x - b.trim.w,
                    ..b.trim
                };
                assert!(near(roundtrip.x, f.trim.x) && near(roundtrip.y, f.trim.y));
            }
        }
    }

    // ── DFC modes table ─────────────────────────────────────────────────

    #[test]
    fn dfc_without_duplex_prints_front_and_warns() {
        let p = plan(&deck(vec![dfc("x"), card("y")], PrintSettings::default())).unwrap();
        assert_eq!(p.placed, 2);
        assert_eq!(p.pages.len(), 1);
        assert!(p
            .warnings
            .contains(&PlanWarning::DfcWithoutBack { count: 1 }));
    }

    #[test]
    fn dfc_pairs_without_duplex_print_both_faces() {
        let s = PrintSettings {
            interleave_dfc: true,
            ..Default::default()
        };
        let p = plan(&deck(vec![dfc("x"), card("y")], s)).unwrap();
        let sl = &p.pages[0].slots;
        assert_eq!(sl.len(), 3);
        assert_eq!(
            (sl[0].face, sl[1].face, sl[2].face),
            (SlotFace::Front, SlotFace::DfcFace, SlotFace::Front)
        );
        assert_eq!(sl[1].image, Some(img("d")));
        assert!(!sl[1].apply_edits);
        assert!(p.warnings.is_empty());
    }

    #[test]
    fn duplex_dfc_puts_back_face_on_the_back() {
        let s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        let p = plan(&deck(vec![dfc("x"), card("y")], s)).unwrap();
        let backs = &p.pages[1].slots;
        assert_eq!(backs[0].image, Some(img("d")));
        assert_eq!(backs[1].image, Some(img("b")));
    }

    #[test]
    fn duplex_dfc_with_pairs_uses_deck_back_on_both() {
        let s = PrintSettings {
            duplex: Duplex::LongEdge,
            interleave_dfc: true,
            ..Default::default()
        };
        let p = plan(&deck(vec![dfc("x")], s)).unwrap();
        assert_eq!(p.pages[0].slots.len(), 2);
        let backs = &p.pages[1].slots;
        assert_eq!(backs.len(), 2);
        assert!(backs.iter().all(|d| d.image == Some(img("b"))));
    }

    #[test]
    fn hide_dfc_removes_them_from_plan() {
        let s = PrintSettings {
            dfc_filter: DfcFilter::HideDfc,
            ..Default::default()
        };
        let p = plan(&deck(vec![dfc("x"), card("y")], s)).unwrap();
        assert_eq!(p.placed, 1);
        assert_eq!(p.pages[0].slots[0].card_id, "y");
    }

    #[test]
    fn duplex_without_deck_back_warns_and_leaves_blank() {
        let s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        let mut d = deck(n(2), s);
        d.default_back = None;
        let p = plan(&d).unwrap();
        assert!(p
            .warnings
            .contains(&PlanWarning::MissingDefaultBack { count: 2 }));
        assert!(p.pages[1].slots.iter().all(|s| s.image.is_none()));
    }

    #[test]
    fn guides_only_on_front_and_inside_paper() {
        let mut s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        s.cut_guides.enabled = true;
        let p = plan(&deck(n(9), s)).unwrap();
        let g = &p.pages[0].guides;
        // 3 columns × 2 edges × (top + bottom) + 3 rows × 2 edges × (left + right)
        assert_eq!(g.len(), 12 + 12);
        assert!(p.pages[1].guides.is_empty());
        for l in g {
            assert!(l.x1 >= 0.0 && l.x2 <= 210.0 && l.y1 >= 0.0 && l.y2 <= 297.0);
        }
        // The top ones end just above the edge of the first row.
        assert!(g.iter().any(|l| near(l.y2, 14.5) && near(l.y1, 9.5)));
    }

    #[test]
    fn blank_slot_takes_a_cell_without_a_back() {
        let s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        let mut cards = n(2);
        cards.insert(
            1,
            DeckCard {
                source: CardSource::Blank,
                front: None,
                ..card("hueco")
            },
        );
        let p = plan(&deck(cards, s)).unwrap();
        assert_eq!(p.pages[0].slots.len(), 3);
        assert_eq!(p.pages[1].slots.len(), 2);
        assert!(p.warnings.is_empty());
    }

    fn flat_one(id: &str) -> DeckCard {
        let mut d = crate::design::model::tests::test_design();
        d.card.layout = "planar".into();
        d.card.oversized = true;
        DeckCard {
            design: Some(d),
            ..card(id)
        }
    }

    /// 60 normal cards and 10 planes (step 5.11): the normal sheets and then the plane ones,
    /// with their exact size.
    #[test]
    fn big_cards_go_last_on_their_own_sheets() {
        let mut cards: Vec<DeckCard> = (0..60).map(|i| card(&format!("n{i}"))).collect();
        // Mixed in the deck: the plan puts them at the end all the same.
        for i in 0..10 {
            cards.insert(i * 6, flat_one(&format!("p{i}")));
        }
        let s = PrintSettings::default();
        let p = plan(&deck(cards, s)).unwrap();
        let g2 = p.big_grid.clone().unwrap();
        assert_eq!((g2.cols, g2.rows), (2, 2), "A4: 4 planes per sheet");
        let normal_ones: Vec<_> = p.pages.iter().filter(|x| !x.big).collect();
        let large_ones: Vec<_> = p.pages.iter().filter(|x| x.big).collect();
        assert_eq!(normal_ones.len(), 7, "60 cards, 9 at a time");
        assert_eq!(large_ones.len(), 3, "10 planes, 4 at a time");
        assert!(
            p.pages.iter().position(|x| x.big) == Some(7),
            "the large ones, at the end"
        );
        for pg in &large_ones {
            for sl in &pg.slots {
                assert!(sl.card_id.starts_with('p'));
                assert!((sl.trim.w - 88.9).abs() < 1e-9 && (sl.trim.h - 127.0).abs() < 1e-9);
            }
        }
        for pg in &normal_ones {
            assert!(pg.slots.iter().all(|sl| sl.card_id.starts_with('n')));
        }
        assert_eq!(p.sheets, 10);
        assert_eq!(p.placed, 70);
    }

    /// Without large cards, the plan is exactly the earlier one.
    #[test]
    fn without_big_cards_plan_is_unchanged() {
        let cards: Vec<DeckCard> = (0..20).map(|i| card(&format!("n{i}"))).collect();
        let p = plan(&deck(cards, PrintSettings::default())).unwrap();
        assert!(p.big_grid.is_none() && p.big_cells.is_empty());
        assert!(p.pages.iter().all(|x| !x.big));
        assert_eq!(p.pages.len(), 3);
    }

    /// On paper where a large card does not fit, the normal ones come out all the same.
    #[test]
    fn normal_cards_print_even_if_big_do_not_fit() {
        let s = PrintSettings {
            paper: PaperFormat::Photo4x6,
            landscape: true,
            ..Default::default()
        };
        let p = plan(&deck(vec![card("n0"), flat_one("p0")], s)).unwrap();
        assert!(p
            .warnings
            .contains(&PlanWarning::BigCardsDoNotFit { count: 1 }));
        assert_eq!(p.placed, 1);
        assert!(p.pages.iter().all(|x| !x.big));
    }
}
