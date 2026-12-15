//! **A real card in a photo**: finding it (`detect`), laying it flat and upright
//! (`rectify`) and getting a fingerprint of its illustration to know which printing it
//! is (`Signature`). Used by "Identify by photo": the app then reads the title and the
//! footer with OCR and looks up the card on Scryfall.
//!
//! Everything is pure and deterministic (no network or randomness), like the rest of the crate.

pub mod detect;
pub mod rectify;
pub mod signature;

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use detect::detect;
pub use rectify::{rectify, rotate180, HEIGHT, WIDTH};
pub use signature::Signature;

/// Proportion of a Magic card (63 × 88 mm): the short side over the long one.
pub const ASPECT_RATIO: f32 = 63.0 / 88.0;

/// A point in the photo, in pixels of the original image (0, 0 = top left).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn distance(self, o: Point) -> f32 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2)).sqrt()
    }
}

/// The card's four corners, clockwise: top left, top right, bottom right and bottom left
/// (of the card, not of the photo).
pub type Corners = [Point; 4];

/// A grayscale plane (0–255), row by row.
#[derive(Debug, Clone)]
pub(crate) struct GrayImage {
    pub width: usize,
    pub height: usize,
    pub px: Vec<f32>,
}

impl GrayImage {
    pub fn within(&self, x: usize, y: usize) -> f32 {
        self.px[y * self.width + x]
    }
}

/// A pixel's luminance (Rec. 601, the usual one in vision).
fn luma(p: &image::Rgba<u8>) -> f32 {
    0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32
}

/// The `[from, until)` limits of block `i` of `n` into which `total` is split.
fn block(i: usize, n: usize, total: usize) -> (usize, usize) {
    let a = i * total / n;
    let b = ((i + 1) * total / n).max(a + 1).min(total);
    (a.min(total.saturating_sub(1)), b)
}

/// The photo in grays with its longer side at `max_side` at most (average of each block:
/// no aliasing, and fast even if the photo is 12 MP). It also gives how many pixels of
/// the original there are per reduced pixel (x, y).
pub(crate) fn reduced_gray(img: &RgbaImage, max_side: u32) -> (GrayImage, f32, f32) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let factor = (w.max(h) as f32 / max_side as f32).max(1.0);
    let dw = ((w as f32 / factor).round() as usize).clamp(1, w.max(1));
    let dh = ((h as f32 / factor).round() as usize).clamp(1, h.max(1));
    let mut px = vec![0.0f32; dw * dh];
    for dy in 0..dh {
        let (y0, y1) = block(dy, dh, h);
        for dx in 0..dw {
            let (x0, x1) = block(dx, dw, w);
            let mut sum = 0.0f32;
            for y in y0..y1 {
                for x in x0..x1 {
                    sum += luma(img.get_pixel(x as u32, y as u32));
                }
            }
            px[dy * dw + dx] = sum / ((y1 - y0) * (x1 - x0)) as f32;
        }
    }
    let g = GrayImage {
        width: dw,
        height: dh,
        px,
    };
    (g, w as f32 / dw as f32, h as f32 / dh as f32)
}

/// The average color (RGB, 0–255) of each cell of a `columns × rows` grid over the
/// rectangle `[x0, x1) × [y0, y1)` of the image.
pub(crate) fn averages(
    img: &RgbaImage,
    (x0, y0, x1, y1): (u32, u32, u32, u32),
    columns: usize,
    rows: usize,
) -> Vec<[f32; 3]> {
    let (width, height) = ((x1 - x0).max(1) as usize, (y1 - y0).max(1) as usize);
    let mut v = Vec::with_capacity(columns * rows);
    for f in 0..rows {
        let (ya, yb) = block(f, rows, height);
        for c in 0..columns {
            let (xa, xb) = block(c, columns, width);
            let mut s = [0.0f32; 3];
            for y in ya..yb {
                for x in xa..xb {
                    let p = img.get_pixel(x0 + x as u32, y0 + y as u32);
                    s[0] += p[0] as f32;
                    s[1] += p[1] as f32;
                    s[2] += p[2] as f32;
                }
            }
            let n = ((yb - ya) * (xb - xa)).max(1) as f32;
            v.push([s[0] / n, s[1] / n, s[2] / n]);
        }
    }
    v
}

/// How sharp an image is: the variance of the Laplacian of its grays, reduced to 480 px.
/// A shaken or blurred photo gives little; the live scanner does not read until it goes
/// past a threshold.
pub fn sharpness(img: &RgbaImage) -> f32 {
    let (g, _, _) = reduced_gray(img, 480);
    if g.width < 3 || g.height < 3 {
        return 0.0;
    }
    let mut values = Vec::with_capacity((g.width - 2) * (g.height - 2));
    for y in 1..g.height - 1 {
        for x in 1..g.width - 1 {
            let l =
                g.within(x - 1, y) + g.within(x + 1, y) + g.within(x, y - 1) + g.within(x, y + 1)
                    - 4.0 * g.within(x, y);
            values.push(l);
        }
    }
    let n = values.len() as f32;
    let average = values.iter().sum::<f32>() / n;
    values.iter().map(|v| (v - average).powi(2)).sum::<f32>() / n
}

#[cfg(test)]
pub(crate) mod extra_tests {
    //! Made-up photos for the tests: a card (with its illustration) pasted on a noisy
    //! background, in whatever position is wanted.

    use image::{Rgba, RgbaImage};

    use super::rectify::Homography;
    use super::{Point, HEIGHT, WIDTH};

    /// Fixed pseudorandom number generator (no dependencies).
    pub struct Lcg(pub u64);

    impl Lcg {
        pub fn sig(&mut self) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as u32
        }
    }

    /// A smooth, made-up illustration (`seed` changes it).
    pub fn illustration(seed: u32, x: f32, y: f32) -> [f32; 3] {
        let s = seed as f32;
        let a = ((x * (3.0 + s * 0.7)).sin() * (y * (2.0 + s * 0.3)).cos() + 1.0) * 0.5;
        let b = ((x * (1.5 + s * 0.2) + y * (4.0 - s * 0.4)).sin() + 1.0) * 0.5;
        [
            60.0 + 180.0 * a,
            40.0 + 160.0 * b,
            50.0 + 150.0 * (1.0 - a * b),
        ]
    }

    /// A flat card of `WIDTH × HEIGHT`: black border, light frame, an illustration (from
    /// 0.11 to 0.55 of the height) and a text box.
    pub fn card(seed: u32) -> RgbaImage {
        RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| {
            let (u, v) = (x as f32 / WIDTH as f32, y as f32 / HEIGHT as f32);
            let c = if !(0.04..=0.96).contains(&u) || !(0.03..=0.97).contains(&v) {
                [15.0, 15.0, 15.0]
            } else if (0.08..0.92).contains(&u) && (0.11..0.55).contains(&v) {
                illustration(seed, u * 6.0, v * 6.0)
            } else if (0.08..0.92).contains(&u) && (0.6..0.9).contains(&v) {
                [235.0, 228.0, 210.0]
            } else {
                [200.0, 190.0, 170.0]
            };
            Rgba([c[0] as u8, c[1] as u8, c[2] as u8, 255])
        })
    }

    /// Pastes `card` onto a `w × h` photo with a dark noise background, with its corners
    /// (TL, TR, BR, BL) at `corners`.
    pub fn photo(card: &RgbaImage, w: u32, h: u32, corners: [Point; 4]) -> RgbaImage {
        // From the photo to the card: the inverse of the one that rectifies.
        let destination = [
            Point { x: 0.0, y: 0.0 },
            Point {
                x: card.width() as f32,
                y: 0.0,
            },
            Point {
                x: card.width() as f32,
                y: card.height() as f32,
            },
            Point {
                x: 0.0,
                y: card.height() as f32,
            },
        ];
        let toward_card = Homography::from(&corners, &destination);
        let mut random = Lcg(7);
        RgbaImage::from_fn(w, h, |x, y| {
            let noise = 40 + (random.sig() % 30) as u8;
            let background = Rgba([noise, noise.saturating_sub(5), noise + 10, 255]);
            let Some(hc) = &toward_card else {
                return background;
            };
            let (u, v) = hc.apply(x as f32 + 0.5, y as f32 + 0.5);
            if u < 0.0 || v < 0.0 || u >= card.width() as f32 || v >= card.height() as f32 {
                background
            } else {
                *card.get_pixel(u as u32, v as u32)
            }
        })
    }

    /// The four corners of a card rectangle `height` px tall centered at (cx, cy) and
    /// rotated `degrees` (clockwise).
    pub fn tapped(cx: f32, cy: f32, height: f32, degrees: f32) -> [Point; 4] {
        let width = height * super::ASPECT_RATIO;
        let (s, c) = degrees.to_radians().sin_cos();
        [
            (-width / 2.0, -height / 2.0),
            (width / 2.0, -height / 2.0),
            (width / 2.0, height / 2.0),
            (-width / 2.0, height / 2.0),
        ]
        .map(|(x, y)| Point {
            x: cx + x * c - y * s,
            y: cy + x * s + y * c,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_keeps_ratio_and_average() {
        let img = RgbaImage::from_pixel(1000, 500, image::Rgba([100, 100, 100, 255]));
        let (g, sx, sy) = reduced_gray(&img, 200);
        assert_eq!((g.width, g.height), (200, 100));
        assert!((sx - 5.0).abs() < 1e-3 && (sy - 5.0).abs() < 1e-3);
        assert!(g.px.iter().all(|v| (v - 100.0).abs() < 0.5));
    }

    #[test]
    fn a_moved_image_is_less_sharp() {
        let card = extra_tests::card(1);
        let flat_one: Vec<f32> = card.pixels().map(luma).collect();
        let blurry = crate::imaging::blur::gauss(&flat_one, WIDTH as usize, HEIGHT as usize, 4.0);
        let moved = RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| {
            let v = blurry[(y * WIDTH + x) as usize] as u8;
            image::Rgba([v, v, v, 255])
        });
        assert!(sharpness(&card) > 2.0 * sharpness(&moved));
    }
}
