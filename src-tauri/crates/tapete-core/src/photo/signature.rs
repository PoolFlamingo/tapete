//! **Illustration fingerprint**: to know which printing of a card is the one in the
//! photo when the footer does not say (cards before 2014, or a footer the OCR does not
//! read), its illustration is compared with those of each Scryfall printing.
//!
//! Two parts, each robust to what changes from a photo to a scan:
//! - a 16 × 16 dHash (whether each area is lighter than the one to its right): it
//!   withstands brightness, contrast, JPEG and a bit of blur;
//! - the average color of a 6 × 4 grid in Lab, with centered lightness (the room's light
//!   changes brightness, not hue so much).

use image::RgbaImage;

use super::averages;

/// Where the illustration goes, as fractions of the card (x0, y0, x1, y1). Valid for the
/// modern and the old frame; frames without a window (extended, full-bleed) also have
/// the illustration there.
pub const ART: (f32, f32, f32, f32) = (0.08, 0.11, 0.92, 0.55);

/// The whole card: to tell apart, among printings with the same illustration, the one
/// with a different frame (M10 versus 2X2, extended, borderless).
pub const FULL: (f32, f32, f32, f32) = (0.0, 0.0, 1.0, 1.0);

const COLUMNS: usize = 6;
const ROWS: usize = 4;

/// From what average color difference (ΔE) two illustrations no longer look alike at all.
const MAX_DELTA_E: f32 = 40.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Signature {
    hash: [u64; 4],
    color: Vec<[f32; 3]>,
}

impl Signature {
    /// The fingerprint of a card's illustration (flat and upright, of any size).
    pub fn from(card: &RgbaImage) -> Signature {
        Signature::of_zone(card, ART)
    }

    /// The fingerprint of an area of the card (`x0, y0, x1, y1` as fractions).
    pub fn of_zone(card: &RgbaImage, zone: (f32, f32, f32, f32)) -> Signature {
        let (w, h) = (card.width() as f32, card.height() as f32);
        let x0 = ((zone.0 * w) as u32).min(card.width().saturating_sub(1));
        let y0 = ((zone.1 * h) as u32).min(card.height().saturating_sub(1));
        let rect = (
            x0,
            y0,
            ((zone.2 * w) as u32).clamp(x0 + 1, card.width().max(x0 + 1)),
            ((zone.3 * h) as u32).clamp(y0 + 1, card.height().max(y0 + 1)),
        );
        Signature {
            hash: dhash(&averages(card, rect, 17, 16)),
            color: lab_centered(&averages(card, rect, COLUMNS, ROWS)),
        }
    }

    /// How different two fingerprints are: 0 = equal, 1 = nothing in common.
    pub fn distance(&self, another: &Signature) -> f32 {
        let bits: u32 = self
            .hash
            .iter()
            .zip(&another.hash)
            .map(|(a, b)| (a ^ b).count_ones())
            .sum();
        let hamming = bits as f32 / 256.0;
        let from: f32 = self
            .color
            .iter()
            .zip(&another.color)
            .map(|(a, b)| {
                ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
            })
            .sum::<f32>()
            / self.color.len().max(1) as f32;
        0.5 * hamming + 0.5 * (from / MAX_DELTA_E).min(1.0)
    }
}

/// dHash of a 17 × 16 color grid: one bit per area, whether it is lighter than the one
/// to its right.
fn dhash(grid: &[[f32; 3]]) -> [u64; 4] {
    let gray: Vec<f32> = grid
        .iter()
        .map(|c| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2])
        .collect();
    let mut hash = [0u64; 4];
    for y in 0..16 {
        for x in 0..16 {
            if gray[y * 17 + x + 1] > gray[y * 17 + x] {
                let bit = y * 16 + x;
                hash[bit / 64] |= 1 << (bit % 64);
            }
        }
    }
    hash
}

/// sRGB (0–255) to CIE Lab (D65).
fn lab(c: [f32; 3]) -> [f32; 3] {
    let linear = |v: f32| {
        let v = v / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (linear(c[0]), linear(c[1]), linear(c[2]));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.950_47;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.088_83;
    let f = |t: f32| {
        if t > 0.008_856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// The colors in Lab, with the average lightness subtracted.
fn lab_centered(grid: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let mut v: Vec<[f32; 3]> = grid.iter().map(|c| lab(*c)).collect();
    let average = v.iter().map(|c| c[0]).sum::<f32>() / v.len().max(1) as f32;
    for c in &mut v {
        c[0] -= average;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::super::{extra_tests, HEIGHT, WIDTH};
    use super::*;
    use crate::imaging::{decode::decode, encode::jpeg};

    /// The same card as it would come out of a photo: lighter, blurred and in a bad JPEG.
    fn as_photo(card: &RgbaImage) -> RgbaImage {
        let mut c = card.clone();
        for p in c.pixels_mut() {
            for k in 0..3 {
                p[k] = (p[k] as f32 * 1.2).min(255.0) as u8;
            }
        }
        let c = image::imageops::blur(&c, 1.0);
        decode(&jpeg(&c, 60).expect("jpeg")).expect("decode")
    }

    #[test]
    fn same_art_is_closer_than_another() {
        let a = extra_tests::card(1);
        let photo = Signature::from(&as_photo(&a));
        let fa = Signature::from(&a);
        for another in 2..6 {
            let fb = Signature::from(&extra_tests::card(another));
            assert!(
                photo.distance(&fa) < photo.distance(&fb),
                "seed {another}: {} versus {}",
                photo.distance(&fa),
                photo.distance(&fb)
            );
        }
    }

    #[test]
    fn size_does_not_matter() {
        // Scryfall "small" is 146 × 204; the rectified photo, 630 × 880.
        let a = extra_tests::card(3);
        let small = image::imageops::resize(&a, 146, 204, image::imageops::FilterType::Triangle);
        let d = Signature::from(&a).distance(&Signature::from(&small));
        assert!(d < 0.12, "{d}");
        assert_eq!((a.width(), a.height()), (WIDTH, HEIGHT));
    }

    #[test]
    fn full_card_tells_frames_apart() {
        let a = extra_tests::card(4);
        // The same illustration with another frame (darker and colder).
        let mut b = a.clone();
        for (x, y, p) in b.enumerate_pixels_mut() {
            let (u, v) = (x as f32 / WIDTH as f32, y as f32 / HEIGHT as f32);
            let on_art = (ART.0..ART.2).contains(&u) && (ART.1..ART.3).contains(&v);
            if !on_art {
                *p = image::Rgba([60, 70, 110, 255]);
            }
        }
        let photo = as_photo(&a);
        let art = |c: &RgbaImage| Signature::from(&photo).distance(&Signature::from(c));
        let whole =
            |c: &RgbaImage| Signature::of_zone(&photo, FULL).distance(&Signature::of_zone(c, FULL));
        assert!((art(&a) - art(&b)).abs() < 0.05, "the art is the same");
        assert!(whole(&a) < whole(&b), "{} versus {}", whole(&a), whole(&b));
    }

    #[test]
    fn a_signature_has_zero_distance_to_itself() {
        let f = Signature::from(&extra_tests::card(7));
        assert_eq!(f.distance(&f), 0.0);
    }

    #[test]
    fn white_in_lab() {
        let l = lab([255.0, 255.0, 255.0]);
        assert!(
            (l[0] - 100.0).abs() < 0.5 && l[1].abs() < 0.5 && l[2].abs() < 0.5,
            "{l:?}"
        );
    }
}
