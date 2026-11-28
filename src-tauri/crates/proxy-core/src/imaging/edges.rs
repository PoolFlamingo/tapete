//! **Oscurecer bordes**: igualar a negro los bordes grisáceos de escaneos
//! viejos, sin tocar cartas de borde blanco, sin borde o de arte completo.

use image::RgbaImage;

use crate::model::{EdgeDarkening, EdgeMode};

fn luma(p: [u8; 4]) -> f32 {
    (0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])) / 255.0
}

fn saturation(p: [u8; 4]) -> f32 {
    let max = p[0].max(p[1]).max(p[2]);
    let min = p[0].min(p[1]).min(p[2]);
    f32::from(max - min) / 255.0
}

/// Un píxel «de borde»: oscuro y casi sin color.
fn is_edge_color(p: [u8; 4]) -> bool {
    luma(p) < 0.40 && saturation(p) < 0.25
}

/// Detección automática: ¿esta carta tiene un borde oscuro uniforme?
/// Mira el anillo exterior del 1,5 %: borde claro (luma media > 0,55) o muy
/// variado (desviación > 0,12, arte a sangre) → no se toca.
pub fn has_dark_border(img: &RgbaImage) -> bool {
    let (w, h) = img.dimensions();
    let a = ((w as f32) * 0.015).round().max(1.0) as u32;
    let mut v = Vec::new();
    let step = (w.min(h) / 150).max(1);
    for d in 0..a {
        let mut x = 0;
        while x < w {
            v.push(luma(img.get_pixel(x, d).0));
            v.push(luma(img.get_pixel(x, h - 1 - d).0));
            x += step;
        }
        let mut y = 0;
        while y < h {
            v.push(luma(img.get_pixel(d, y).0));
            v.push(luma(img.get_pixel(w - 1 - d, y).0));
            y += step;
        }
    }
    if v.is_empty() {
        return false;
    }
    let n = v.len() as f32;
    let average = v.iter().sum::<f32>() / n;
    let deviation = (v.iter().map(|x| (x - average).powi(2)).sum::<f32>() / n).sqrt();
    average <= 0.55 && deviation <= 0.12
}

/// Aplica el oscurecido. Devuelve `false` si la detección automática lo descartó.
pub fn apply(img: &mut RgbaImage, e: &EdgeDarkening) -> bool {
    if e.auto_detect && !has_dark_border(img) {
        return false;
    }
    let (w, h) = img.dimensions();
    let band = ((w as f64) * e.width_pct / 100.0).round().max(1.0) as u32;
    let amount = (e.amount / 100.0).clamp(0.0, 1.0) as f32;

    // Máscara de la zona de borde: desde cada canto hacia dentro, mientras el
    // píxel sea «de borde» y sin pasar de la banda.
    let mut zone = vec![false; (w * h) as usize];
    let mark_it = |x: u32, y: u32, zone: &mut Vec<bool>| zone[(y * w + x) as usize] = true;
    for y in 0..h {
        for x in 0..band.min(w) {
            if !is_edge_color(img.get_pixel(x, y).0) {
                break;
            }
            mark_it(x, y, &mut zone);
        }
        for x in (w.saturating_sub(band)..w).rev() {
            if !is_edge_color(img.get_pixel(x, y).0) {
                break;
            }
            mark_it(x, y, &mut zone);
        }
    }
    for x in 0..w {
        for y in 0..band.min(h) {
            if !is_edge_color(img.get_pixel(x, y).0) {
                break;
            }
            mark_it(x, y, &mut zone);
        }
        for y in (h.saturating_sub(band)..h).rev() {
            if !is_edge_color(img.get_pixel(x, y).0) {
                break;
            }
            mark_it(x, y, &mut zone);
        }
    }

    for y in 0..h {
        for x in 0..w {
            let in_band = x < band || y < band || x >= w - band || y >= h - band;
            if !in_band {
                continue;
            }
            let p = img.get_pixel_mut(x, y);
            let in_zone = zone[(y * w + x) as usize];
            match e.mode {
                EdgeMode::SolidBlack if in_zone => p.0[..3].fill(0),
                EdgeMode::ContrastEdges if in_zone => {
                    for c in &mut p.0[..3] {
                        *c = (f32::from(*c) * (1.0 - amount)).round() as u8;
                    }
                }
                EdgeMode::Threshold if luma(p.0) < 0.5 * amount => p.0[..3].fill(0),
                _ => {}
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imaging::corners::tests::card;

    fn adjustments(mode: EdgeMode) -> EdgeDarkening {
        EdgeDarkening {
            enabled: true,
            mode,
            ..Default::default()
        }
    }

    #[test]
    fn solid_black_zeroes_edge_and_keeps_inside() {
        let mut img = card(400, 560, [51, 51, 51, 255], [51, 51, 51, 255]);
        assert!(apply(&mut img, &adjustments(EdgeMode::SolidBlack)));
        assert_eq!(img.get_pixel(5, 200).0[..3], [0, 0, 0]);
        assert_eq!(img.get_pixel(200, 280).0[..3], [180, 170, 160]);
    }

    #[test]
    fn contrast_darkens_by_amount() {
        let mut img = card(400, 560, [50, 50, 50, 255], [50, 50, 50, 255]);
        apply(&mut img, &adjustments(EdgeMode::ContrastEdges));
        assert_eq!(img.get_pixel(5, 200).0[0], 10);
    }

    #[test]
    fn white_border_card_is_untouched() {
        let mut img = card(400, 560, [245, 245, 245, 255], [245, 245, 245, 255]);
        let before = img.clone();
        assert!(!apply(&mut img, &adjustments(EdgeMode::SolidBlack)));
        assert_eq!(img, before);
    }

    #[test]
    fn full_bleed_art_is_untouched() {
        let mut img = RgbaImage::from_fn(400, 560, |x, y| {
            image::Rgba([
                ((x * 37 + y * 11) % 256) as u8,
                ((x * 7) % 256) as u8,
                ((y * 13) % 256) as u8,
                255,
            ])
        });
        let before = img.clone();
        assert!(!apply(&mut img, &adjustments(EdgeMode::SolidBlack)));
        assert_eq!(img, before);
    }
}
