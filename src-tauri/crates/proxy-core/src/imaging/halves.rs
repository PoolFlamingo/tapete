//! **Las dos ilustraciones de una carta de dos mitades.** Scryfall da un solo
//! `art_crop` para las partidas, las de Fusionar, las Habitaciones y las
//! Secuelas, con las dos ilustraciones una al lado de la otra (la de la
//! primera mitad a la izquierda) y siempre de pie, aunque en la carta vayan
//! giradas. Aquí se corta por la costura para que cada mitad lleve la suya.

use image::RgbaImage;

/// Dónde se juntan las dos en las partidas, Fusionar y Habitaciones
/// (fracción del ancho): a la mitad.
pub const SPLIT_SEAM: f32 = 0.5;
/// En las Secuelas: la de arriba es más ancha (Dusk // Dawn, Cut // Ribbons,
/// Never // Return y Commit // Memory la tienen al 61,2 %).
pub const AFTERMATH_SEAM: f32 = 0.612;
/// Cuánto se busca a cada lado de lo esperado (fracción del ancho).
const WINDOW: f32 = 0.03;

/// La columna donde empieza la segunda ilustración, cerca de `esperada`
/// (fracción del ancho): la del mayor salto de color con la de su izquierda,
/// tomando la mediana de las filas. Entre dos cuadros distintos salta en casi
/// todas; un borde fuerte dentro de un cuadro, solo en unas pocas (con la
/// suma, Commit // Memory se iba 12 px).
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

/// La ilustración de la mitad `cual` (0, la de la izquierda; 1, la de la
/// derecha), sin unos píxeles a cada lado de la costura (el JPEG la emborrona).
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

    /// Dos «cuadros» con textura (rayas finas) que cambian en `corte`.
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
        // Sin sitio para cortar, la imagen entera.
        let img = RgbaImage::new(2, 2);
        assert_eq!(half(&img, SPLIT_SEAM, 1).dimensions(), (2, 2));
        let empty_one = RgbaImage::new(0, 0);
        assert_eq!(half(&empty_one, SPLIT_SEAM, 0).dimensions(), (0, 0));
    }
}
