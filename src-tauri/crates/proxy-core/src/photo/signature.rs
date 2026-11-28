//! **Huella de la ilustración**: para saber qué impresión de una carta es la
//! de la foto cuando el pie no lo dice (cartas anteriores a 2014, o un pie que
//! el OCR no lee), se compara su ilustración con las de cada impresión de
//! Scryfall.
//!
//! Dos partes, cada una robusta a lo que cambia de una foto a un escaneo:
//! - un dHash de 16 × 16 (si cada zona es más clara que la de su derecha):
//!   aguanta brillo, contraste, JPEG y un poco de desenfoque;
//! - el color medio de una rejilla de 6 × 4 en Lab, con la luminosidad
//!   centrada (la luz de la habitación cambia el brillo, no tanto el tono).

use image::RgbaImage;

use super::averages;

/// Dónde va la ilustración, en fracciones de la carta (x0, y0, x1, y1). Vale
/// para el marco moderno y el antiguo; los marcos sin ventana (extendidos,
/// a sangre) también tienen la ilustración ahí.
pub const ART: (f32, f32, f32, f32) = (0.08, 0.11, 0.92, 0.55);

/// La carta entera: para distinguir, entre las impresiones con la misma
/// ilustración, la de marco distinto (M10 frente a 2X2, extendida, sin borde).
pub const FULL: (f32, f32, f32, f32) = (0.0, 0.0, 1.0, 1.0);

const COLUMNS: usize = 6;
const ROWS: usize = 4;

/// A partir de qué diferencia media de color (ΔE) dos ilustraciones ya no
/// se parecen nada.
const MAX_DELTA_E: f32 = 40.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Signature {
    hash: [u64; 4],
    color: Vec<[f32; 3]>,
}

impl Signature {
    /// La huella de la ilustración de una carta (plana y derecha, de
    /// cualquier medida).
    pub fn from(card: &RgbaImage) -> Signature {
        Signature::of_zone(card, ART)
    }

    /// La huella de una zona de la carta (`x0, y0, x1, y1` en fracciones).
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

    /// Lo distintas que son dos huellas: 0 = iguales, 1 = nada que ver.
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

/// dHash de una rejilla de 17 × 16 colores: un bit por zona, si es más clara
/// que la de su derecha.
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

/// sRGB (0–255) a CIE Lab (D65).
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

/// Los colores en Lab, con la luminosidad media restada.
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

    /// La misma carta como saldría de una foto: más clara, desenfocada y en
    /// un JPEG malo.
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
                "semilla {another}: {} frente a {}",
                photo.distance(&fa),
                photo.distance(&fb)
            );
        }
    }

    #[test]
    fn size_does_not_matter() {
        // Scryfall «small» es de 146 × 204; la foto enderezada, de 630 × 880.
        let a = extra_tests::card(3);
        let small = image::imageops::resize(&a, 146, 204, image::imageops::FilterType::Triangle);
        let d = Signature::from(&a).distance(&Signature::from(&small));
        assert!(d < 0.12, "{d}");
        assert_eq!((a.width(), a.height()), (WIDTH, HEIGHT));
    }

    #[test]
    fn full_card_tells_frames_apart() {
        let a = extra_tests::card(4);
        // La misma ilustración con otro marco (más oscuro y frío).
        let mut b = a.clone();
        for (x, y, p) in b.enumerate_pixels_mut() {
            let (u, v) = (x as f32 / WIDTH as f32, y as f32 / HEIGHT as f32);
            let on_art = (ART.0..ART.2).contains(&u) && (ART.1..ART.3).contains(&v);
            if !on_art {
                *p = image::Rgba([60, 70, 110, 255]);
            }
        }
        let photo = as_photo(&a);
        let arte = |c: &RgbaImage| Signature::from(&photo).distance(&Signature::from(c));
        let whole =
            |c: &RgbaImage| Signature::of_zone(&photo, FULL).distance(&Signature::of_zone(c, FULL));
        assert!((arte(&a) - arte(&b)).abs() < 0.05, "el arte es el mismo");
        assert!(
            whole(&a) < whole(&b),
            "{} frente a {}",
            whole(&a),
            whole(&b)
        );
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
