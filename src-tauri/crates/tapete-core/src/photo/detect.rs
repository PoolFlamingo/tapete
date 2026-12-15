//! **Finding the card in the photo**: its four corners, even if it is rotated, in
//! perspective or with a background.
//!
//! Like a document scanner: the photo in grays at 480 px, blurred; the edges (Sobel)
//! above a percentile; their contours; of each large contour, the convex polygon
//! simplified down to four vertices (or, if that does not work out, the minimum
//! rectangle enclosing it if it fills it well); and of those quadrilaterals, the largest
//! with a card's proportion (63 × 88 mm, with a margin for perspective).

use image::RgbaImage;
use rten_imageproc::{
    convex_hull, find_contours, min_area_rect, simplify_polygon, PointF, RetrievalMode,
};
use rten_tensor::prelude::*;
use rten_tensor::NdTensor;

use super::{reduced_gray, Corners, GrayImage, Point, ASPECT_RATIO};

/// Longer side of the image searched in (in pixels).
pub const WORK_SIDE: u32 = 480;

/// The least the card may occupy in the photo (fraction of the area).
const MIN_AREA: f32 = 0.08;

/// How far its proportion may be from a card's (relative): perspective shortens one
/// side. A card seen from below reaches 18 %; a 16:9 screen is 21 % off.
const ASPECT_TOLERANCE: f32 = 0.20;

/// Which share of the pixels is taken as edge (the most marked ones).
const EDGE_PERCENTILE: f32 = 0.86;

/// The card's corners in the photo, in pixels of the original, or `None` if none is seen.
pub fn detect(img: &RgbaImage) -> Option<Corners> {
    let (g, sx, sy) = reduced_gray(img, WORK_SIDE);
    let q = to_gray(&g)?;
    Some(q.map(|p| Point {
        x: p.x * sx,
        y: p.y * sy,
    }))
}

/// Detection on the reduced image (in its pixels).
pub(crate) fn to_gray(g: &GrayImage) -> Option<Corners> {
    let (w, h) = (g.width, g.height);
    if w < 16 || h < 16 {
        return None;
    }
    let soft = crate::imaging::blur::gauss(&g.px, w, h, 1.2);
    let edges = sobel(&soft, w, h);
    let mask = threshold(&edges, w, h);
    let outlines = find_contours(mask.view(), RetrievalMode::List);

    let photo_area = (w * h) as f32;
    let mut best: Option<(f32, Corners)> = None;
    for outline in outlines.iter() {
        if outline.len() < 16 {
            continue;
        }
        let dots: Vec<PointF> = outline.iter().map(|p| p.to_f32()).collect();
        let hull = convex_hull(&dots);
        let area = polygon_area(&hull);
        if area < MIN_AREA * photo_area || area > 0.995 * photo_area {
            continue;
        }
        let Some(q) = quad(&hull, area) else {
            continue;
        };
        if !looks_like_card(&q) {
            continue;
        }
        let area_q = polygon_area(&q);
        if best.as_ref().is_none_or(|(a, _)| area_q > *a) {
            best = Some((area_q, sort(&q)?));
        }
    }
    best.map(|(_, q)| q)
}

/// Gradient magnitude (3 × 3 Sobel); the image border stays at 0.
fn sobel(p: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut m = vec![0.0f32; w * h];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let a = |dx: usize, dy: usize| p[(y + dy - 1) * w + (x + dx - 1)];
            let gx = (a(2, 0) + 2.0 * a(2, 1) + a(2, 2)) - (a(0, 0) + 2.0 * a(0, 1) + a(0, 2));
            let gy = (a(0, 2) + 2.0 * a(1, 2) + a(2, 2)) - (a(0, 0) + 2.0 * a(1, 0) + a(2, 0));
            m[y * w + x] = (gx * gx + gy * gy).sqrt();
        }
    }
    m
}

/// The edge pixels (above the percentile, and not from the noise of a flat photo),
/// thickened by one pixel to close the gaps in the contour.
fn threshold(m: &[f32], w: usize, h: usize) -> NdTensor<bool, 2> {
    let mut order: Vec<f32> = m.to_vec();
    let k = ((order.len() as f32 * EDGE_PERCENTILE) as usize).min(order.len() - 1);
    let (_, cut, _) = order.select_nth_unstable_by(k, f32::total_cmp);
    let cut = cut.max(24.0);
    let mut mask = NdTensor::<bool, 2>::zeros([h, w]);
    for y in 0..h {
        for x in 0..w {
            if m[y * w + x] <= cut {
                continue;
            }
            for yy in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    mask[[yy, xx]] = true;
                }
            }
        }
    }
    mask
}

/// Area of a polygon (shoelace formula), in absolute value.
fn polygon_area(p: &[PointF]) -> f32 {
    let n = p.len();
    if n < 3 {
        return 0.0;
    }
    let double: f32 = (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    double.abs() / 2.0
}

fn perimeter(p: &[PointF]) -> f32 {
    (0..p.len())
        .map(|i| p[i].distance(p[(i + 1) % p.len()]))
        .sum()
}

/// Four vertices for the convex hull: simplifying it little by little or, if that does
/// not work out, the minimum rectangle enclosing it (a corner covered by a finger, a
/// sleeve with very round corners).
fn quad(hull: &[PointF], area: f32) -> Option<Vec<PointF>> {
    if hull.len() < 4 {
        return None;
    }
    // Douglas-Peucker always keeps the first point: we start at the one farthest from the
    // center, which is a corner (otherwise, it cuts one off).
    let (cx, cy) = (
        hull.iter().map(|p| p.x).sum::<f32>() / hull.len() as f32,
        hull.iter().map(|p| p.y).sum::<f32>() / hull.len() as f32,
    );
    let center = PointF::from_yx(cy, cx);
    let far = (0..hull.len())
        .max_by(|&a, &b| {
            hull[a]
                .distance(center)
                .total_cmp(&hull[b].distance(center))
        })
        .unwrap_or(0);
    let mut rotated = hull.to_vec();
    rotated.rotate_left(far);
    let hull = rotated.as_slice();
    let p = perimeter(hull);
    for step in 1..=10 {
        let s = simplify_polygon(hull, p * 0.008 * step as f32);
        match s.len() {
            4 => {
                let a = polygon_area(&s);
                // That it has not eaten a large chunk of the contour.
                return (a > 0.85 * area && a < 1.15 * area).then_some(s);
            }
            n if n < 4 => break,
            _ => {}
        }
    }
    let r = min_area_rect(hull)?;
    (area >= 0.85 * r.area()).then(|| r.corners().to_vec())
}

/// How far the contour lies outside the real edge, in pixels of the reduced image: the
/// blur and the one-pixel thickening widen it.
const BAND: f32 = 2.0;

/// Does it have a card's proportion (counting perspective)? It is measured without the
/// contour band: with it, every rectangle looks squarer (a 16:9 screen passed for a
/// card).
fn looks_like_card(q: &[PointF]) -> bool {
    let l = |i: usize| q[i].distance(q[(i + 1) % 4]);
    let (a, b) = (
        (l(0) + l(2)) / 2.0 - 2.0 * BAND,
        (l(1) + l(3)) / 2.0 - 2.0 * BAND,
    );
    if a.min(b) < 1.0 {
        return false;
    }
    let ratio = a.min(b) / a.max(b);
    (ratio - ASPECT_RATIO).abs() <= ASPECT_RATIO * ASPECT_TOLERANCE
}

/// Puts them clockwise starting at the card's top left corner: the first side is one of
/// the short ones, the one that is higher up in the photo (or the left one if the card
/// is lying down). An upside-down card comes out reversed; whoever reads it fixes it
/// (`rotate180`).
pub(crate) fn sort(q: &[PointF]) -> Option<Corners> {
    if q.len() != 4 {
        return None;
    }
    let (cx, cy) = (
        q.iter().map(|p| p.x).sum::<f32>() / 4.0,
        q.iter().map(|p| p.y).sum::<f32>() / 4.0,
    );
    let mut p: Vec<Point> = q.iter().map(|p| Point { x: p.x, y: p.y }).collect();
    // With y pointing down, the increasing angle goes clockwise.
    p.sort_by(|a, b| {
        (a.y - cy)
            .atan2(a.x - cx)
            .total_cmp(&(b.y - cy).atan2(b.x - cx))
    });
    let l = |i: usize| p[i].distance(p[(i + 1) % 4]);
    // The short sides: 0 and 2, or 1 and 3.
    let short_ones = if l(0) + l(2) <= l(1) + l(3) {
        [0, 2]
    } else {
        [1, 3]
    };
    let middle = |i: usize| {
        let (a, b) = (p[i], p[(i + 1) % 4]);
        Point {
            x: (a.x + b.x) / 2.0,
            y: (a.y + b.y) / 2.0,
        }
    };
    let (m0, m1) = (middle(short_ones[0]), middle(short_ones[1]));
    let short = l(short_ones[0]).min(l(short_ones[1]));
    let start = if (m0.y - m1.y).abs() > 0.25 * short {
        if m0.y < m1.y {
            short_ones[0]
        } else {
            short_ones[1]
        }
    } else if m0.x <= m1.x {
        short_ones[0]
    } else {
        short_ones[1]
    };
    Some([0, 1, 2, 3].map(|k| p[(start + k) % 4]))
}

#[cfg(test)]
mod tests {
    use super::super::{extra_tests, Point};
    use super::*;

    /// Each expected corner has a detected one less than `tolerance` px away.
    fn same_ones(detected_ones: &Corners, expected_values: &Corners, tolerance: f32) -> bool {
        expected_values
            .iter()
            .all(|e| detected_ones.iter().any(|d| d.distance(*e) <= tolerance))
    }

    fn attempt(degrees: f32) {
        let card = extra_tests::card(1);
        let corners = extra_tests::tapped(500.0, 420.0, 600.0, degrees);
        let photo = extra_tests::photo(&card, 1000, 840, corners);
        let d = detect(&photo).unwrap_or_else(|| panic!("no card at {degrees}°"));
        assert!(
            same_ones(&d, &corners, 600.0 * 0.02),
            "{degrees}°: {d:?} versus {corners:?}"
        );
        // The first side is short and goes clockwise.
        assert!(
            d[0].distance(d[1]) < d[1].distance(d[2]),
            "{degrees}°: {d:?}"
        );
        let cruz = (d[1].x - d[0].x) * (d[2].y - d[1].y) - (d[1].y - d[0].y) * (d[2].x - d[1].x);
        assert!(cruz > 0.0, "{degrees}°: does not go clockwise");
    }

    #[test]
    fn head_on() {
        attempt(0.0);
        let d = detect(&extra_tests::photo(
            &extra_tests::card(1),
            1000,
            840,
            extra_tests::tapped(500.0, 420.0, 600.0, 0.0),
        ))
        .expect("carta");
        // Head-on, the first one is the top left one.
        assert!(d[0].x < 400.0 && d[0].y < 300.0, "{d:?}");
    }

    #[test]
    fn tapped() {
        attempt(15.0);
        attempt(-25.0);
    }

    #[test]
    fn sideways() {
        attempt(90.0);
    }

    #[test]
    fn face_down() {
        attempt(170.0);
    }

    #[test]
    fn in_perspective() {
        let card = extra_tests::card(4);
        let corners = [
            (330.0, 160.0),
            (700.0, 190.0),
            (760.0, 700.0),
            (250.0, 690.0),
        ]
        .map(|(x, y)| Point { x, y });
        let photo = extra_tests::photo(&card, 1000, 840, corners);
        let d = detect(&photo).expect("carta");
        assert!(same_ones(&d, &corners, 14.0), "{d:?}");
    }

    #[test]
    fn a_big_photo_gives_corners_in_its_pixels() {
        let card = extra_tests::card(2);
        let corners = extra_tests::tapped(1500.0, 1200.0, 1800.0, 8.0);
        let photo = extra_tests::photo(&card, 3000, 2400, corners);
        let d = detect(&photo).expect("carta");
        assert!(same_ones(&d, &corners, 1800.0 * 0.02), "{d:?}");
    }

    #[test]
    fn no_card_no_corners() {
        let mut random = extra_tests::Lcg(3);
        let photo = RgbaImage::from_fn(800, 600, |_, _| {
            let v = 40 + (random.sig() % 30) as u8;
            image::Rgba([v, v, v, 255])
        });
        assert_eq!(detect(&photo), None);
    }

    #[test]
    fn a_16_9_screen_is_not_a_card() {
        // A head-on TV or phone: 16:9 = 0.5625, outside the margin.
        let photo = RgbaImage::from_fn(1000, 800, |x, y| {
            if (300..525).contains(&x) && (200..600).contains(&y) {
                image::Rgba([220, 220, 220, 255])
            } else {
                image::Rgba([40, 40, 40, 255])
            }
        });
        assert_eq!(detect(&photo), None);
    }

    #[test]
    fn a_non_card_rectangle_is_rejected() {
        // A 2:1 landscape box is not a card.
        let photo = RgbaImage::from_fn(1000, 800, |x, y| {
            if (200..800).contains(&x) && (250..550).contains(&y) {
                image::Rgba([220, 220, 220, 255])
            } else {
                image::Rgba([40, 40, 40, 255])
            }
        });
        assert_eq!(detect(&photo), None);
    }
}
