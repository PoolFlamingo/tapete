//! **Laying the card flat**: from the four corners given by `detect` to a
//! `WIDTH × HEIGHT` card seen head-on (homography and bilinear resampling, with several
//! samples per pixel if the card in the photo is much larger).

use image::RgbaImage;
use rayon::prelude::*;

use super::{Corners, Point};

/// Size of the rectified card: that of an enlarged Scryfall "normal" image, with the
/// title and footer in type large enough for the OCR.
pub const WIDTH: u32 = 630;
pub const HEIGHT: u32 = 880;

/// A projective transformation of the plane (the 3 × 3 matrix with h₈ = 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Homography([f64; 8]);

impl Homography {
    /// The one that takes each point of `from` to the same one of `until`. `None` if the
    /// points are aligned (there is none).
    pub fn from(from: &[Point; 4], until: &[Point; 4]) -> Option<Homography> {
        // x' = (h0 x + h1 y + h2) / (h6 x + h7 y + 1); y' likewise with h3, h4, h5.
        let mut m = [[0.0f64; 9]; 8];
        for (i, (p, q)) in from.iter().zip(until).enumerate() {
            let (x, y, u, v) = (p.x as f64, p.y as f64, q.x as f64, q.y as f64);
            m[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
            m[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
        }
        resolve(m).map(Homography)
    }

    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        let h = &self.0;
        let (x, y) = (x as f64, y as f64);
        let w = h[6] * x + h[7] * y + 1.0;
        (
            ((h[0] * x + h[1] * y + h[2]) / w) as f32,
            ((h[3] * x + h[4] * y + h[5]) / w) as f32,
        )
    }
}

/// Gaussian elimination with partial pivoting of an 8 × 8 system (the last column is
/// the constant term).
fn resolve(mut m: [[f64; 9]; 8]) -> Option<[f64; 8]> {
    for col in 0..8 {
        let pivot = (col..8).max_by(|&a, &b| m[a][col].abs().total_cmp(&m[b][col].abs()))?;
        if m[pivot][col].abs() < 1e-12 {
            return None;
        }
        m.swap(col, pivot);
        let row = m[col];
        for (f, another) in m.iter_mut().enumerate() {
            if f == col {
                continue;
            }
            let k = another[col] / row[col];
            if k != 0.0 {
                for (a, b) in another.iter_mut().zip(row.iter()).skip(col) {
                    *a -= k * b;
                }
            }
        }
    }
    let mut x = [0.0f64; 8];
    for (i, xi) in x.iter_mut().enumerate() {
        *xi = m[i][8] / m[i][i];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// A pixel of `img` at (x, y) with bilinear interpolation (outside, the border).
fn sample(img: &RgbaImage, x: f32, y: f32) -> [f32; 4] {
    let (w, h) = (img.width() as i64, img.height() as i64);
    let (x, y) = (x - 0.5, y - 0.5);
    let (x0, y0) = (x.floor() as i64, y.floor() as i64);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let px = |xi: i64, yi: i64| img.get_pixel(xi.clamp(0, w - 1) as u32, yi.clamp(0, h - 1) as u32);
    let (a, b, c, d) = (
        px(x0, y0),
        px(x0 + 1, y0),
        px(x0, y0 + 1),
        px(x0 + 1, y0 + 1),
    );
    let mut r = [0.0f32; 4];
    for (i, v) in r.iter_mut().enumerate() {
        let top = a[i] as f32 * (1.0 - fx) + b[i] as f32 * fx;
        let bottom = c[i] as f32 * (1.0 - fx) + d[i] as f32 * fx;
        *v = top * (1.0 - fy) + bottom * fy;
    }
    r
}

/// The card from the photo, flat and `WIDTH × HEIGHT`, with `corners[0]` at the top
/// left. `None` if the corners do not form a quadrilateral.
pub fn rectify(photo: &RgbaImage, corners: &Corners) -> Option<RgbaImage> {
    rectify_to(photo, corners, WIDTH, HEIGHT)
}

/// Like `rectify`, at whatever size is asked for.
pub fn rectify_to(
    photo: &RgbaImage,
    corners: &Corners,
    width: u32,
    height: u32,
) -> Option<RgbaImage> {
    let destination = [
        Point { x: 0.0, y: 0.0 },
        Point {
            x: width as f32,
            y: 0.0,
        },
        Point {
            x: width as f32,
            y: height as f32,
        },
        Point {
            x: 0.0,
            y: height as f32,
        },
    ];
    let h = Homography::from(&destination, corners)?;
    // How many photo pixels fall into one of the card: if many, n × n samples are taken per
    // pixel so as not to lose the small print.
    let side = corners[0]
        .distance(corners[3])
        .max(corners[1].distance(corners[2]));
    let n = ((side / height as f32).ceil() as usize).clamp(1, 3);
    let mut px = vec![0u8; (width * height * 4) as usize];
    px.par_chunks_mut((width * 4) as usize)
        .enumerate()
        .for_each(|(v, row)| {
            for u in 0..width as usize {
                let mut s = [0.0f32; 4];
                for j in 0..n {
                    for i in 0..n {
                        let du = u as f32 + (i as f32 + 0.5) / n as f32;
                        let dv = v as f32 + (j as f32 + 0.5) / n as f32;
                        let (x, y) = h.apply(du, dv);
                        for (a, b) in s.iter_mut().zip(sample(photo, x, y)) {
                            *a += b;
                        }
                    }
                }
                let total = (n * n) as f32;
                for (destination, v) in row[u * 4..u * 4 + 4].iter_mut().zip(s) {
                    *destination = (v / total).round().clamp(0.0, 255.0) as u8;
                }
            }
        });
    RgbaImage::from_raw(width, height, px)
}

/// The card reversed (it was upside down in the photo).
pub fn rotate180(img: &RgbaImage) -> RgbaImage {
    image::imageops::rotate180(img)
}

#[cfg(test)]
mod tests {
    use super::super::extra_tests;
    use super::*;

    fn mean_error(a: &RgbaImage, b: &RgbaImage, margin: u32) -> f32 {
        let mut sum = 0.0f32;
        let mut n = 0.0f32;
        for y in margin..a.height() - margin {
            for x in margin..a.width() - margin {
                let (p, q) = (a.get_pixel(x, y), b.get_pixel(x, y));
                for k in 0..3 {
                    sum += (p[k] as f32 - q[k] as f32).abs();
                }
                n += 3.0;
            }
        }
        sum / n
    }

    #[test]
    fn homography_maps_each_corner() {
        let a = [(10.0, 20.0), (300.0, 40.0), (280.0, 400.0), (5.0, 380.0)]
            .map(|(x, y)| Point { x, y });
        let b =
            [(0.0, 0.0), (630.0, 0.0), (630.0, 880.0), (0.0, 880.0)].map(|(x, y)| Point { x, y });
        let h = Homography::from(&a, &b).expect("homography");
        for (p, q) in a.iter().zip(&b) {
            let (x, y) = h.apply(p.x, p.y);
            assert!(
                (x - q.x).abs() < 1e-2 && (y - q.y).abs() < 1e-2,
                "{p:?} → ({x}, {y})"
            );
        }
    }

    #[test]
    fn collinear_points_give_no_homography() {
        let a = [(0.0, 0.0), (1.0, 1.0), (2.0, 2.0), (3.0, 3.0)].map(|(x, y)| Point { x, y });
        let b = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(x, y)| Point { x, y });
        assert!(Homography::from(&a, &b).is_none());
    }

    #[test]
    fn rectify_undoes_perspective() {
        let card = extra_tests::card(3);
        // A trapezoid: the card seen from below and somewhat rotated.
        let corners = [
            (310.0, 140.0),
            (760.0, 175.0),
            (820.0, 820.0),
            (230.0, 790.0),
        ]
        .map(|(x, y)| Point { x, y });
        let photo = extra_tests::photo(&card, 1100, 950, corners);
        let flat = rectify(&photo, &corners).expect("enderezada");
        assert_eq!((flat.width(), flat.height()), (WIDTH, HEIGHT));
        let e = mean_error(&card, &flat, 12);
        assert!(e <= 6.0, "average error {e}");
    }

    #[test]
    fn image_corners_leave_it_unchanged() {
        let card = extra_tests::card(5);
        let corners =
            [(0.0, 0.0), (630.0, 0.0), (630.0, 880.0), (0.0, 880.0)].map(|(x, y)| Point { x, y });
        let flat = rectify(&card, &corners).expect("enderezada");
        assert!(mean_error(&card, &flat, 1) < 1.0);
    }

    #[test]
    fn rotate180_twice_restores_original() {
        let card = extra_tests::card(2);
        assert_eq!(rotate180(&rotate180(&card)), card);
    }
}
