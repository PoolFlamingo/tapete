//! **A sharper image of the same card.** Of many printed cards (almost all those that are not in
//! English) Scryfall only has a small scan, enlarged: blurry. Wizards' own catalogue has the same
//! card sharp, but it also answers with the back of a card, the other face or a tiny image. Here it
//! is decided whether what came is worth it, and it is left like Scryfall's: same size and the same
//! transparent corners, so that nothing else in the app has to know.

use image::imageops::{resize, FilterType};
use image::RgbaImage;

use super::{corners, decode::decode, encode, ImagingError};
use crate::photo::signature::{Signature, ART, FULL};

/// The size of a Scryfall PNG.
const SIZE: (u32, u32) = (745, 1040);
/// Narrower than this it is not worth it: enlarged, it would be as blurry as the other one.
const MIN_WIDTH: u32 = 560;
/// How far from the ratio of a card it may be.
const MAX_OFF_RATIO: f32 = 0.05;
/// From what difference they are not the same card (`photo::signature`), in the whole card and in
/// its illustration. The same card in both places stays far below; another face or a back, above.
const SAME_CARD: f32 = 0.25;
/// How much more detail it must have than the one there is. What Scryfall calls low resolution is
/// sometimes as sharp as this one (×0.8 to ×1.2) and sometimes blurry (×2.4 or more).
const WORTH_IT: f32 = 1.5;

/// What was measured of a pair of images.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Comparison {
    /// The biggest difference of the two zones.
    pub difference: f32,
    /// The detail of the other one against that of the one there is.
    pub detail: f32,
}

/// What the other image says of the one there is.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// It is the same card and much sharper: this one (PNG) instead.
    Better(Vec<u8>),
    /// It is the same card and no sharper: the one there is was already good.
    AlreadySharp,
    /// It is not the same card, or it is too small: nothing is known.
    Unknown,
}

/// How fine the detail is: the average of how much each pixel differs from its neighbours, inside
/// the border of the card.
fn detail(img: &RgbaImage) -> f32 {
    let (w, h) = img.dimensions();
    let light = |x: u32, y: u32| {
        let p = img.get_pixel(x, y).0;
        0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2])
    };
    let (mut sum, mut n) = (0.0f32, 0u32);
    for y in (h / 16..h - h / 16).step_by(2) {
        for x in (w / 16..w - w / 16).step_by(2) {
            let around = light(x - 1, y) + light(x + 1, y) + light(x, y - 1) + light(x, y + 1);
            sum += (4.0 * light(x, y) - around).abs();
            n += 1;
        }
    }
    sum / n.max(1) as f32
}

/// `other`, prepared like `now` (the image of the card there is), and how they compare. `None` if it
/// is too small or has not the shape of a card.
pub fn prepare(now: &[u8], other: &[u8]) -> Result<Option<(RgbaImage, Comparison)>, ImagingError> {
    let mut new = decode(other)?;
    let (w, h) = new.dimensions();
    let ratio = (w as f32 / h.max(1) as f32) / (SIZE.0 as f32 / SIZE.1 as f32);
    if w < MIN_WIDTH || (ratio - 1.0).abs() > MAX_OFF_RATIO {
        return Ok(None);
    }
    // What is transparent in its corners is not always of the color of the border.
    corners::fill(&mut new);
    let mut new = resize(&new, SIZE.0, SIZE.1, FilterType::Lanczos3);
    let now = decode(now)?;
    let now = if now.dimensions() == SIZE {
        now
    } else {
        resize(&now, SIZE.0, SIZE.1, FilterType::Lanczos3)
    };
    let difference = [ART, FULL]
        .map(|zone| Signature::of_zone(&now, zone).distance(&Signature::of_zone(&new, zone)))
        .into_iter()
        .fold(0.0, f32::max);
    let detail = detail(&new) / detail(&now).max(0.01);
    for (p, was) in new.pixels_mut().zip(now.pixels()) {
        p.0[3] = was.0[3];
    }
    Ok(Some((new, Comparison { difference, detail })))
}

/// Compares the image of a card with another one of the same card.
pub fn compare(now: &[u8], other: &[u8]) -> Result<Verdict, ImagingError> {
    Ok(match prepare(now, other)? {
        Some((_, c)) if c.difference > SAME_CARD => Verdict::Unknown,
        Some((img, c)) if c.detail >= WORTH_IT => Verdict::Better(encode::png(&img)?),
        Some(_) => Verdict::AlreadySharp,
        None => Verdict::Unknown,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    /// A card with a black border, a drawing that depends on `seed` and fine lines of text.
    fn card(w: u32, h: u32, seed: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| {
            let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
            if !(0.05..0.95).contains(&fx) || !(0.04..0.96).contains(&fy) {
                return Rgba([20, 20, 20, 255]);
            }
            if fy < 0.55 {
                let k = (fx * 7.0 + seed as f32 * 1.7).sin() + (fy * 9.0 * (1 + seed) as f32).cos();
                let c = ((k + 2.0) * 60.0) as u8;
                return Rgba([c, 255 - c, (seed * 90 % 255) as u8, 255]);
            }
            let ink =
                ((fx * 180.0) as u32).is_multiple_of(3) && ((fy * 90.0) as u32).is_multiple_of(2);
            Rgba(if ink {
                [10, 10, 10, 255]
            } else {
                [235, 230, 220, 255]
            })
        })
    }

    /// Like a small scan enlarged, with the transparent corners of Scryfall's PNGs.
    fn scan(seed: u32) -> Vec<u8> {
        let small = resize(&card(745, 1040, seed), 180, 251, FilterType::Triangle);
        let mut big = resize(&small, SIZE.0, SIZE.1, FilterType::Triangle);
        for (x, y) in [(0, 0), (744, 0), (0, 1039), (744, 1039)] {
            big.put_pixel(x, y, Rgba([0, 0, 0, 0]));
        }
        encode::png(&big).unwrap()
    }

    fn png(img: &RgbaImage) -> Vec<u8> {
        encode::png(img).unwrap()
    }

    #[test]
    fn a_sharp_one_of_the_same_card_replaces_the_scan() {
        let Verdict::Better(new) = compare(&scan(1), &png(&card(646, 902, 1))).unwrap() else {
            panic!("not better");
        };
        let new = decode(&new).unwrap();
        assert_eq!(new.dimensions(), SIZE);
        // With the corners of Scryfall's, which is what the rest of the app expects.
        assert_eq!(new.get_pixel(0, 0).0[3], 0);
        assert_eq!(new.get_pixel(372, 500).0[3], 255);
    }

    #[test]
    fn what_is_already_sharp_stays() {
        let now = png(&card(745, 1040, 1));
        assert_eq!(
            compare(&now, &png(&card(646, 902, 1))).unwrap(),
            Verdict::AlreadySharp
        );
    }

    #[test]
    fn another_card_or_a_tiny_one_says_nothing() {
        for other in [
            card(646, 902, 2),
            card(265, 370, 1),
            // Not the shape of a card.
            card(800, 800, 1),
            RgbaImage::from_pixel(646, 902, Rgba([120, 70, 30, 255])),
        ] {
            let v = compare(&scan(1), &png(&other)).unwrap();
            assert_eq!(v, Verdict::Unknown, "{:?}", other.dimensions());
        }
        assert!(compare(&scan(1), b"<html>").is_err());
    }
}
