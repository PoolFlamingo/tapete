//! **The two illustrations of a two-half card.** Scryfall gives a single `art_crop` for
//! split cards, Fuse ones, Rooms and Aftermath ones, with the two illustrations side by
//! side (the first half's on the left) and always upright, even if they are rotated on
//! the card. Here it is cut at the seam so each half gets its own.

use image::RgbaImage;

/// Where the two meet in split cards, Fuse and Rooms (fraction of the width): at the
/// half.
pub const SPLIT_SEAM: f32 = 0.5;
/// In Aftermath cards: the top one is wider (Dusk // Dawn, Cut // Ribbons, Never //
/// Return and Commit // Memory have it at 61.2 %).
pub const AFTERMATH_SEAM: f32 = 0.612;
/// How far to search on each side of the expected spot (fraction of the width).
const WINDOW: f32 = 0.03;

/// The column where the second illustration starts, near `expected_value` (fraction of
/// the width): the one with the largest color jump from the one to its left, taking the
/// median of the rows. Between two different pictures it jumps in almost all of them; a
/// strong edge within one picture, only in a few (with the sum, Commit // Memory was off
/// by 12 px).
pub fn seam(img: &RgbaImage, expected_value: f32) -> u32 {
    let (w, h) = img.dimensions();
    let center = (w as f32 * expected_value).round() as i64;
    if w < 4 || h == 0 {
        return center.clamp(0, i64::from(w)) as u32;
    }
    let radius = (w as f32 * WINDOW).ceil() as i64;
    let from = (center - radius).max(1);
    let until = (center + radius).min(i64::from(w) - 1);
    let jump = |x: u32| -> u16 {
        let mut rows: Vec<u16> = (0..h)
            .map(|y| {
                let (a, b) = (img.get_pixel(x - 1, y), img.get_pixel(x, y));
                (0..3).map(|c| u16::from(a[c].abs_diff(b[c]))).sum::<u16>()
            })
            .collect();
        let middle = rows.len() / 2;
        *rows.select_nth_unstable(middle).1
    };
    (from..=until)
        .map(|x| x as u32)
        .max_by_key(|&x| (jump(x), std::cmp::Reverse((i64::from(x) - center).abs())))
        .unwrap_or(center as u32)
}

/// The illustration of half `which` (0, the left one; 1, the right one), minus a few
/// pixels on each side of the seam (the JPEG smears it).
pub fn half(img: &RgbaImage, expected_value: f32, which: usize) -> RgbaImage {
    let (w, h) = img.dimensions();
    let x = seam(img, expected_value);
    let margin = (w / 200).max(2);
    let (x0, x1) = if which == 0 {
        (0, x.saturating_sub(margin))
    } else {
        ((x + margin).min(w), w)
    };
    if x1 <= x0 {
        return img.clone();
    }
    image::imageops::crop_imm(img, x0, 0, x1 - x0, h).to_image()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    /// Two textured "pictures" (thin stripes) that change at `cut`.
    fn double(w: u32, h: u32, cut: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| {
            let dash = if (x / 3 + y / 5) % 2 == 0 { 20 } else { 0 };
            if x < cut {
                Rgba([180 + dash, 60, 40, 255])
            } else {
                Rgba([40, 90, 170 + dash, 255])
            }
        })
    }

    #[test]
    fn seam_is_found_even_off_position() {
        let img = double(808, 280, 413);
        assert_eq!(seam(&img, SPLIT_SEAM), 413);
        let img = double(1024, 231, 627);
        assert_eq!(seam(&img, AFTERMATH_SEAM), 627);
    }

    #[test]
    fn each_half_carries_only_its_frame() {
        let img = double(808, 280, 404);
        let a = half(&img, SPLIT_SEAM, 0);
        let b = half(&img, SPLIT_SEAM, 1);
        assert_eq!(a.height(), 280);
        assert!(a.width() < 404 && a.width() > 390, "{}", a.width());
        assert!(b.width() < 404 && b.width() > 390, "{}", b.width());
        assert!(a.pixels().all(|p| p[0] > p[2]));
        assert!(b.pixels().all(|p| p[2] > p[0]));
    }

    #[test]
    fn a_tiny_image_does_not_break() {
        // No room to cut, the whole image.
        let img = RgbaImage::new(2, 2);
        assert_eq!(half(&img, SPLIT_SEAM, 1).dimensions(), (2, 2));
        let empty_one = RgbaImage::new(0, 0);
        assert_eq!(half(&empty_one, SPLIT_SEAM, 0).dimensions(), (0, 0));
    }
}
