//! **Hacer ligera una imagen para compartirla**: un PNG sin transparencia pasa
//! a JPEG con las mismas medidas. Lo usa el `.pbdeck` «optimizado»; lo que hay
//! en el almacén de blobs de quien comparte no cambia.
//!
//! Un JPEG nunca se vuelve a comprimir (perdería calidad dos veces), y un PNG
//! con transparencia se queda como está: las esquinas de las cartas salen del
//! color del papel. Tampoco se toca lo que apenas ganaría: un icono pequeño o
//! de colores planos se ve peor y no ahorra nada.

use super::{decode, encode};

const PNG_SIGNATURE: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
/// Por debajo de esto no compensa perder nada.
const MIN_PNG: usize = 64 * 1024;

/// El JPEG de este PNG, si no tiene transparencia y pesa al menos un 10 %
/// menos. `None`: la imagen se queda como está (también si no se puede leer:
/// el paquete la lleva tal cual y quien la reciba decide).
pub fn png_to_jpeg(bytes: &[u8], quality: u8) -> Option<Vec<u8>> {
    if bytes.len() < MIN_PNG || !bytes.starts_with(PNG_SIGNATURE) {
        return None;
    }
    let img = decode::decode(bytes).ok()?;
    // Con una orientación EXIF, el deck apunta otras medidas: mejor no tocarlo.
    let measures = imagesize::blob_size(bytes).ok()?;
    if (measures.width as u32, measures.height as u32) != img.dimensions() {
        return None;
    }
    if img.pixels().any(|p| p.0[3] < u8::MAX) {
        return None;
    }
    let jpeg = encode::jpeg(&img, quality).ok()?;
    (jpeg.len() <= bytes.len() / 10 * 9).then_some(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    /// Una imagen con detalle: como PNG pesa mucho más que como JPEG.
    fn photo(alpha: u8) -> RgbaImage {
        let mut seed = 7u32;
        RgbaImage::from_fn(400, 300, |x, y| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed >> 28) as u8;
            Rgba([
                (x / 2) as u8 + noise,
                (y / 2) as u8 + noise,
                ((x + y) / 4) as u8 + noise,
                alpha,
            ])
        })
    }

    #[test]
    fn opaque_png_becomes_jpeg_same_size() {
        let png = encode::png(&photo(u8::MAX)).unwrap();
        let jpeg = png_to_jpeg(&png, 92).unwrap();
        assert!(jpeg.starts_with(&[0xFF, 0xD8]));
        assert!(jpeg.len() < png.len());
        assert_eq!(decode::decode(&jpeg).unwrap().dimensions(), (400, 300));
        // El mismo PNG da siempre el mismo JPEG (y la misma huella).
        assert_eq!(png_to_jpeg(&png, 92).unwrap(), jpeg);
    }

    #[test]
    fn transparent_images_stay_as_they_are() {
        let mut img = photo(u8::MAX);
        img.put_pixel(0, 0, Rgba([0, 0, 0, 0]));
        let png = encode::png(&img).unwrap();
        assert!(png.len() >= MIN_PNG);
        assert_eq!(png_to_jpeg(&png, 92), None);
    }

    #[test]
    fn jpeg_is_not_recompressed() {
        let jpeg = encode::jpeg(&photo(u8::MAX), 100).unwrap();
        assert!(jpeg.len() >= MIN_PNG);
        assert_eq!(png_to_jpeg(&jpeg, 50), None);
    }

    #[test]
    fn small_or_barely_better_stays() {
        let small_one = encode::png(&RgbaImage::from_pixel(8, 8, Rgba([9, 9, 9, 255]))).unwrap();
        assert_eq!(png_to_jpeg(&small_one, 92), None);
        assert_eq!(png_to_jpeg(b"no soy una imagen", 92), None);
        // Basura con cabecera de PNG y tamaño de sobra: no revienta.
        let mut broken = PNG_SIGNATURE.to_vec();
        broken.resize(MIN_PNG, 0);
        assert_eq!(png_to_jpeg(&broken, 92), None);
    }
}
