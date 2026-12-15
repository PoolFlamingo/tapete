//! **Framing**: bringing any image to the exact card size.
//! Rotation (lossless) → crop box (zoom and offset) → Lanczos3 resampling to the exact
//! slot.
//!
//! 🛑 **The card is stretched to fill the slot** (Pablo, 2026-10-13): an image with a
//! slightly different ratio from 63×88 is deformed a bit instead of losing the name
//! line or the footer to a crop. Only if the ratio is further off than [`MAX_STRETCH`]
//! (an unrotated landscape photo, for example) is it cropped to cover, because
//! stretching it would wreck it.

use fast_image_resize::images::{Image, ImageRef};
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::{imageops, RgbaImage};

use super::ImagingError;
use crate::model::{CardSize, Crop, Rotation};
use crate::units::mm_to_px;

/// What it is rendered for: the PDF asks for a resolution; the screen, a width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    Dpi(f64),
    /// Trim width in pixels (the thumbnail).
    Width(u32),
}

/// Trim dimensions in pixels. 🛑 The only function that computes them.
pub fn trim_px(card: CardSize, target: Target) -> (u32, u32) {
    match target {
        Target::Dpi(d) => (mm_to_px(card.width_mm, d), mm_to_px(card.height_mm, d)),
        Target::Width(w) => {
            let h = (f64::from(w) * card.height_mm / card.width_mm).round() as u32;
            (w.max(1), h.max(1))
        }
    }
}

/// Pixels per millimeter with that trim (for the radii of the adjustments and the bleed).
pub fn px_per_mm(card: CardSize, trim_w: u32) -> f64 {
    f64::from(trim_w) / card.width_mm
}

pub fn rotate_by(img: RgbaImage, r: Rotation) -> RgbaImage {
    match r {
        Rotation::R0 => img,
        Rotation::R90 => imageops::rotate90(&img),
        Rotation::R180 => imageops::rotate180(&img),
        Rotation::R270 => imageops::rotate270(&img),
    }
}

/// Ratio difference (relative) up to which it is stretched instead of cropped.
pub const MAX_STRETCH: f64 = 0.15;

/// Is this image stretched to the slot (instead of cropped to cover it)?
pub fn stretches(src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> bool {
    let a = f64::from(src_w) / f64::from(src_h.max(1));
    let b = f64::from(dst_w) / f64::from(dst_h.max(1));
    (a / b - 1.0).abs() <= MAX_STRETCH
}

/// The crop box (left, top, w, h) in source pixels. Without zoom it is the whole image
/// (which is then stretched to the slot); if the ratio is very far off, the largest box
/// with the slot's ratio.
pub fn rect(src_w: u32, src_h: u32, dst_w: u32, dst_h: u32, crop: Crop) -> (f64, f64, f64, f64) {
    let (sw, sh) = (f64::from(src_w), f64::from(src_h));
    let aspect = f64::from(dst_w) / f64::from(dst_h);
    let (mut cw, mut ch) = if stretches(src_w, src_h, dst_w, dst_h) {
        (sw, sh)
    } else if sw / sh > aspect {
        (sh * aspect, sh)
    } else {
        (sw, sw / aspect)
    };
    let z = crop.zoom.max(1.0);
    cw /= z;
    ch /= z;
    let mx = (sw - cw) / 2.0;
    let my = (sh - ch) / 2.0;
    let left = mx + crop.offset_x.clamp(-1.0, 1.0) * mx;
    let top = my + crop.offset_y.clamp(-1.0, 1.0) * my;
    (left, top, cw, ch)
}

pub fn fit(
    img: RgbaImage,
    rotation: Rotation,
    crop: Crop,
    dst_w: u32,
    dst_h: u32,
) -> Result<RgbaImage, ImagingError> {
    let img = rotate_by(img, rotation);
    let (sw, sh) = img.dimensions();
    let (l, t, cw, ch) = rect(sw, sh, dst_w, dst_h, crop);
    let src = ImageRef::new(sw, sh, img.as_raw(), PixelType::U8x4)
        .map_err(|e| ImagingError::Encode(e.to_string()))?;
    let mut dst = Image::new(dst_w, dst_h, PixelType::U8x4);
    let options = ResizeOptions::new()
        .resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3))
        .crop(l, t, cw, ch)
        .use_alpha(false);
    Resizer::new()
        .resize(&src, &mut dst, &options)
        .map_err(|e| ImagingError::Encode(e.to_string()))?;
    RgbaImage::from_raw(dst_w, dst_h, dst.into_vec())
        .ok_or_else(|| ImagingError::Encode("buffer of unexpected size".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn trim_measures() {
        assert_eq!(trim_px(CardSize::MTG, Target::Dpi(600.0)), (1488, 2079));
        assert_eq!(trim_px(CardSize::MTG, Target::Width(745)), (745, 1041));
        assert_eq!(trim_px(CardSize::MTG, Target::Width(488)), (488, 682));
    }

    #[test]
    fn center_maps_to_center() {
        let mut img = RgbaImage::from_pixel(745, 1040, Rgba([0, 0, 0, 255]));
        for y in 510..530 {
            for x in 362..382 {
                img.put_pixel(x, y, Rgba([255, 0, 0, 255]));
            }
        }
        let r = fit(img, Rotation::R0, Crop::default(), 1488, 2079).unwrap();
        assert_eq!(r.dimensions(), (1488, 2079));
        assert!(r.get_pixel(744, 1039).0[0] > 200);
        assert!(r.get_pixel(100, 100).0[0] < 20);
    }

    #[test]
    fn rotating_a_landscape_image_makes_it_portrait() {
        let img = RgbaImage::from_pixel(1040, 745, Rgba([9, 9, 9, 255]));
        let r = rotate_by(img, Rotation::R90);
        assert_eq!(r.dimensions(), (745, 1040));
    }

    #[test]
    fn offset_leaves_no_empty_strips() {
        for (ox, oy) in [(-1.0, -1.0), (1.0, 1.0), (1.0, -1.0)] {
            let (l, t, w, h) = rect(
                1000,
                1000,
                630,
                880,
                Crop {
                    zoom: 1.5,
                    offset_x: ox,
                    offset_y: oy,
                },
            );
            assert!(l >= -1e-9 && t >= -1e-9);
            assert!(l + w <= 1000.0 + 1e-9 && t + h <= 1000.0 + 1e-9);
        }
    }

    #[test]
    fn a_similar_ratio_is_stretched_whole() {
        // 700×1040 is narrower than 63×88: nothing is cut, it is stretched.
        let (l, t, w, h) = rect(700, 1040, 630, 880, Crop::default());
        assert_eq!((l, t, w, h), (0.0, 0.0, 700.0, 1040.0));
        // With zoom, the box keeps the image's ratio.
        let (_, _, w, h) = rect(
            700,
            1040,
            630,
            880,
            Crop {
                zoom: 2.0,
                ..Crop::default()
            },
        );
        assert!((w - 350.0).abs() < 1e-9 && (h - 520.0).abs() < 1e-9);
    }

    #[test]
    fn name_line_is_not_lost() {
        // An image taller than the card: a red stripe at the top (the name).
        let mut img = RgbaImage::from_pixel(700, 1100, Rgba([0, 0, 0, 255]));
        for y in 0..20 {
            for x in 0..700 {
                img.put_pixel(x, y, Rgba([255, 0, 0, 255]));
            }
        }
        let r = fit(img, Rotation::R0, Crop::default(), 630, 880).unwrap();
        assert!(
            r.get_pixel(315, 3).0[0] > 200,
            "the top stripe is still there"
        );
    }

    #[test]
    fn a_wide_image_is_cropped_at_sides() {
        let (l, t, w, h) = rect(2000, 1000, 630, 880, Crop::default());
        assert!((h - 1000.0).abs() < 1e-9 && t.abs() < 1e-9);
        assert!((w - 1000.0 * 630.0 / 880.0).abs() < 1e-6);
        assert!((l - (2000.0 - w) / 2.0).abs() < 1e-6);
    }
}
