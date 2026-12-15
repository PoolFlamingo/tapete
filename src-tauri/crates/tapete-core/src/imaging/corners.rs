//! **Filling corners.** Scryfall's PNGs come with transparent rounded corners, and many
//! scans have them white: when cropping or bleeding they would come out as light
//! triangles. They are painted in the border color.

use image::{Rgba, RgbaImage};

/// Distance (0..1) between two RGB colors.
fn distance(a: [u8; 4], b: [u8; 4]) -> f32 {
    let d: f32 = (0..3)
        .map(|i| {
            let x = (f32::from(a[i]) - f32::from(b[i])) / 255.0;
            x * x
        })
        .sum();
    (d / 3.0).sqrt()
}

/// Border color: the median (per channel) of the opaque pixels of a ring between 1 %
/// and 2.5 % of the width from the edge.
pub fn edge_color(img: &RgbaImage) -> [u8; 4] {
    let (w, h) = img.dimensions();
    let a = ((w as f32) * 0.01).round().max(1.0) as u32;
    let b = ((w as f32) * 0.025).round().max(2.0) as u32;
    let mut channels: [Vec<u8>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut insert = |x: u32, y: u32| {
        let p = img.get_pixel(x, y).0;
        if p[3] > 200 {
            for (i, c) in channels.iter_mut().enumerate() {
                c.push(p[i]);
            }
        }
    };
    let step = (w.min(h) / 200).max(1);
    for d in a..b.min(w / 2).min(h / 2) {
        let mut x = 0;
        while x < w {
            insert(x, d);
            insert(x, h - 1 - d);
            x += step;
        }
        let mut y = 0;
        while y < h {
            insert(d, y);
            insert(w - 1 - d, y);
            y += step;
        }
    }
    let median = |v: &mut Vec<u8>| {
        if v.is_empty() {
            0
        } else {
            v.sort_unstable();
            v[v.len() / 2]
        }
    };
    let [r, g, bb] = &mut channels;
    [median(r), median(g), median(bb), 255]
}

/// What part of a corner's box what gets filled may occupy. What lies outside the arc of
/// a rounded corner is at most 21 % of the square of its radius (1 − π/4); if what is
/// flooded is more, it is not a corner but part of the drawing (a stripe, a background)
/// and it is not touched.
const MAX_CORNER: f32 = 0.3;

/// Radius of the rounded corner, measured on the diagonal of the top left corner: the
/// first opaque pixel is at `r·(1 − 1/√2)` from the vertex.
fn radius_by_alpha(img: &RgbaImage) -> Option<u32> {
    let (w, h) = img.dimensions();
    if img.get_pixel(0, 0).0[3] == 255 {
        return None;
    }
    let cap = (w.min(h) / 8).max(1);
    let d = (0..cap).find(|&d| img.get_pixel(d, d).0[3] == 255)?;
    let r = (d as f32 / (1.0 - std::f32::consts::FRAC_1_SQRT_2)).round() as u32;
    Some(r.clamp(1, cap))
}

/// Without filling: what is transparent (the corners of Scryfall's PNGs) is put over
/// white, the paper color.
pub fn on_white(img: &mut RgbaImage) {
    for p in img.pixels_mut() {
        let a = u32::from(p.0[3]);
        if a < 255 {
            for c in &mut p.0[..3] {
                *c = ((u32::from(*c) * a + 255 * (255 - a)) / 255) as u8;
            }
            p.0[3] = 255;
        }
    }
}

/// Fills transparent corners and, in opaque images, light corners that do not match the
/// border. Returns the border color used.
pub fn fill(img: &mut RgbaImage) -> [u8; 4] {
    let edge = edge_color(img);
    let (w, h) = img.dimensions();

    // (0) Rounded corners with alpha (Scryfall's PNGs): everything outside the corner
    // circle (and a pixel and a half inwards, where the smoothed edge is, which carries
    // light RGB and left a gray arc when printing) is painted in the border color.
    if let Some(r) = radius_by_alpha(img) {
        let r_f = r as f32;
        let limit = (r_f - 1.5).max(0.0);
        for (cx, cy, x0, y0) in [
            (r_f, r_f, 0u32, 0u32),
            (w as f32 - 1.0 - r_f, r_f, w - r, 0),
            (r_f, h as f32 - 1.0 - r_f, 0, h - r),
            (w as f32 - 1.0 - r_f, h as f32 - 1.0 - r_f, w - r, h - r),
        ] {
            for y in y0..(y0 + r).min(h) {
                for x in x0..(x0 + r).min(w) {
                    let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                    if d > limit {
                        img.put_pixel(x, y, Rgba(edge));
                    }
                }
            }
        }
    }

    // (1) Whatever transparency remains is composited over the border color.
    let mut had_alpha = false;
    for p in img.pixels_mut() {
        let a = u32::from(p.0[3]);
        if a < 255 {
            had_alpha = true;
            for (c, &b) in p.0[..3].iter_mut().zip(&edge[..3]) {
                *c = ((u32::from(*c) * a + u32::from(b) * (255 - a)) / 255) as u8;
            }
            p.0[3] = 255;
        }
    }
    if had_alpha {
        return edge;
    }

    // (2) Without alpha: flood from each vertex, without leaving a 4 % box.
    // 🛑 Only if what is flooded is shaped like a rounded corner (a small bit of the box).
    // On a full-bleed card with a dark stripe at the bottom, the "corner" is the whole
    // stripe: it filled the whole box and a square in the border color came out at each
    // bottom corner (Pablo, 2026-10-13).
    let rect = ((w as f32) * 0.04).round().max(2.0) as u32;
    for (vx, vy) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
        let seed = img.get_pixel(vx, vy).0;
        if distance(seed, edge) <= 0.25 {
            continue;
        }
        let x0 = if vx == 0 { 0 } else { w - rect };
        let y0 = if vy == 0 { 0 } else { h - rect };
        let mut stack = vec![(vx, vy)];
        let mut seen = vec![false; (rect * rect) as usize];
        let mut flooded = Vec::new();
        while let Some((x, y)) = stack.pop() {
            let i = ((y - y0) * rect + (x - x0)) as usize;
            if seen[i] {
                continue;
            }
            seen[i] = true;
            if distance(img.get_pixel(x, y).0, seed) > 0.12 {
                continue;
            }
            flooded.push((x, y));
            if x > x0 {
                stack.push((x - 1, y));
            }
            if x + 1 < x0 + rect {
                stack.push((x + 1, y));
            }
            if y > y0 {
                stack.push((x, y - 1));
            }
            if y + 1 < y0 + rect {
                stack.push((x, y + 1));
            }
        }
        // A rounded corner reaches more or less equally far along the top (or bottom) edge as
        // along the side one; a stripe does not.
        let per_row = flooded.iter().filter(|(_, y)| *y == vy).count() as f32;
        let per_column = flooded.iter().filter(|(x, _)| *x == vx).count() as f32;
        let symmetric = (per_row - per_column).abs() <= (0.25 * per_row.max(per_column)).max(2.0);
        if !symmetric || flooded.len() as f32 > MAX_CORNER * (rect * rect) as f32 {
            continue;
        }
        for (x, y) in flooded {
            img.put_pixel(x, y, Rgba(edge));
        }
    }
    edge
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A fake card: a 35 px border of the given color, light gray interior, and rounded
    /// corners of radius 30 in the `corner` color.
    pub fn card(w: u32, h: u32, edge: [u8; 4], corner: [u8; 4]) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(w, h, Rgba([180, 170, 160, 255]));
        let g = 35;
        for y in 0..h {
            for x in 0..w {
                if x < g || y < g || x >= w - g || y >= h - g {
                    img.put_pixel(x, y, Rgba(edge));
                }
            }
        }
        let r = 30i64;
        for (cx, cy) in [
            (r, r),
            (w as i64 - 1 - r, r),
            (r, h as i64 - 1 - r),
            (w as i64 - 1 - r, h as i64 - 1 - r),
        ] {
            for y in 0..h as i64 {
                for x in 0..w as i64 {
                    let outside_x = (x < r && cx == r) || (x > w as i64 - 1 - r && cx != r);
                    let outside_y = (y < r && cy == r) || (y > h as i64 - 1 - r && cy != r);
                    if outside_x && outside_y && (x - cx).pow(2) + (y - cy).pow(2) > r * r {
                        img.put_pixel(x as u32, y as u32, Rgba(corner));
                    }
                }
            }
        }
        img
    }

    #[test]
    fn transparent_corners_take_the_edge_color() {
        let mut img = card(745, 1040, [10, 10, 10, 255], [0, 0, 0, 0]);
        let b = fill(&mut img);
        assert!(b[0] < 20);
        assert!(img.pixels().all(|p| p.0[3] == 255));
        assert!(img.get_pixel(0, 0).0[0] < 20);
        assert!(img.get_pixel(744, 1039).0[0] < 20);
    }

    #[test]
    fn smoothed_corner_edge_leaves_no_light_arc() {
        // Transparent corner with a semi-transparent WHITE ring, like the smoothing of
        // Scryfall's PNGs.
        let mut img = card(745, 1040, [10, 10, 10, 255], [0, 0, 0, 0]);
        let r = 30.0f32;
        for y in 0..31u32 {
            for x in 0..31u32 {
                let d = ((x as f32 - r).powi(2) + (y as f32 - r).powi(2)).sqrt();
                if (r - 0.8..=r + 0.8).contains(&d) {
                    img.put_pixel(x, y, Rgba([255, 255, 255, 120]));
                }
            }
        }
        fill(&mut img);
        for y in 0..31u32 {
            for x in 0..31u32 {
                assert!(
                    img.get_pixel(x, y).0[0] < 40,
                    "({x},{y}) = {:?}",
                    img.get_pixel(x, y)
                );
            }
        }
    }

    #[test]
    fn white_scan_corners_take_the_edge_color() {
        let mut img = card(745, 1040, [12, 12, 12, 255], [255, 255, 255, 255]);
        fill(&mut img);
        assert!(img.get_pixel(0, 0).0[0] < 30, "{:?}", img.get_pixel(0, 0));
        assert!(img.get_pixel(744, 0).0[0] < 30);
        // The interior is not touched.
        assert_eq!(img.get_pixel(372, 520).0, [180, 170, 160, 255]);
    }

    #[test]
    fn full_bleed_card_with_dark_strip_is_unchanged() {
        // Full-bleed art (light sky at the top, green in the middle) with a black stripe at the
        // bottom from side to side, like full-art lands: the bottom corners are black and
        // different from the "border", but they are not rounded corners and are not painted.
        let (w, h) = (745u32, 1040u32);
        let mut img = RgbaImage::from_fn(w, h, |_, y| {
            if y < 300 {
                Rgba([150, 190, 230, 255])
            } else if y < h - 60 {
                Rgba([60, 140, 50, 255])
            } else {
                Rgba([5, 5, 5, 255])
            }
        });
        let before = img.clone();
        fill(&mut img);
        assert_eq!(img, before);

        // And with a narrow stripe (shorter than the corner box).
        let mut img = RgbaImage::from_fn(w, h, |_, y| {
            if y < h - 6 {
                Rgba([40, 90, 200, 255])
            } else {
                Rgba([5, 5, 5, 255])
            }
        });
        let before = img.clone();
        fill(&mut img);
        assert_eq!(img, before);
    }

    #[test]
    fn without_fill_transparent_corners_stay_white() {
        let mut img = card(745, 1040, [10, 10, 10, 255], [0, 0, 0, 0]);
        on_white(&mut img);
        assert_eq!(img.get_pixel(0, 0).0, [255, 255, 255, 255]);
        assert_eq!(img.get_pixel(372, 520).0, [180, 170, 160, 255]);
    }

    #[test]
    fn white_border_card_is_unchanged() {
        let mut img = card(745, 1040, [250, 250, 250, 255], [255, 255, 255, 255]);
        let before = img.clone();
        fill(&mut img);
        assert_eq!(img, before);
    }
}

/// Test with a real image: `TAPETE_IMG=<png> cargo test -p tapete-core
/// corners::live_tests -- --ignored --nocapture` says how many pixels it changes.
#[cfg(test)]
mod live_tests {
    #[test]
    #[ignore]
    fn changed_pixels() {
        let bytes = std::fs::read(std::env::var("TAPETE_IMG").unwrap()).unwrap();
        let img = crate::imaging::decode::decode(&bytes).unwrap();
        let mut after = img.clone();
        super::fill(&mut after);
        let changed = img
            .pixels()
            .zip(after.pixels())
            .filter(|(a, b)| a != b)
            .count();
        println!("{changed} pixels changed");
        for (x, y, p) in img.enumerate_pixels() {
            if p != after.get_pixel(x, y) {
                println!("  ({x},{y}) {:?} → {:?}", p.0, after.get_pixel(x, y).0);
                break;
            }
        }
    }
}
