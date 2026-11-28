//! Codificar a JPEG o PNG. El JPEG va sin alfa (las esquinas ya están
//! rellenas) y con submuestreo de color 4:2:0, que es lo de `image`.

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{DynamicImage, ImageEncoder, RgbaImage};

use super::ImagingError;

pub fn jpeg(img: &RgbaImage, quality: u8) -> Result<Vec<u8>, ImagingError> {
    let rgb = DynamicImage::ImageRgba8(img.clone()).into_rgb8();
    let mut out = Vec::with_capacity(rgb.as_raw().len() / 6);
    JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100))
        .encode_image(&rgb)
        .map_err(|e| ImagingError::Encode(e.to_string()))?;
    Ok(out)
}

pub fn png(img: &RgbaImage) -> Result<Vec<u8>, ImagingError> {
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Adaptive)
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| ImagingError::Encode(e.to_string()))?;
    Ok(out)
}

/// Los formatos en que se puede guardar una carta suelta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageEncoding {
    Png,
    Jpeg,
    Webp,
    Tiff,
    Bmp,
}

impl ImageEncoding {
    /// El formato de una extensión (`png`, `jpg`, `jpeg`, `webp`, `tif`…).
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "webp" => Some(Self::Webp),
            "tif" | "tiff" => Some(Self::Tiff),
            "bmp" => Some(Self::Bmp),
            _ => None,
        }
    }

    /// ¿Guarda transparencia? Los que no, reciben la carta sobre blanco.
    pub fn with_alpha(self) -> bool {
        matches!(self, Self::Png | Self::Webp | Self::Tiff)
    }
}

/// Codifica una imagen en cualquiera de esos formatos. WebP va sin pérdida;
/// `calidad` solo cuenta para JPEG.
pub fn in_format(
    img: &RgbaImage,
    format: ImageEncoding,
    quality: u8,
) -> Result<Vec<u8>, ImagingError> {
    let failure = |e: image::ImageError| ImagingError::Encode(e.to_string());
    let mut on_white;
    let img = if format.with_alpha() {
        img
    } else {
        on_white = img.clone();
        super::corners::on_white(&mut on_white);
        &on_white
    };
    let destination = match format {
        ImageEncoding::Jpeg => return jpeg(img, quality),
        ImageEncoding::Png => return png(img),
        ImageEncoding::Webp => image::ImageFormat::WebP,
        ImageEncoding::Tiff => image::ImageFormat::Tiff,
        ImageEncoding::Bmp => image::ImageFormat::Bmp,
    };
    let mut out = std::io::Cursor::new(Vec::new());
    let dynamic = if format.with_alpha() {
        DynamicImage::ImageRgba8(img.clone())
    } else {
        DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(img.clone()).into_rgb8())
    };
    dynamic.write_to(&mut out, destination).map_err(failure)?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imaging::decode::decode;
    use image::Rgba;

    /// Una imagen con degradado y un hueco transparente, siempre igual.
    fn sample() -> RgbaImage {
        RgbaImage::from_fn(31, 17, |x, y| {
            let a = if x < 4 && y < 4 { 0 } else { 255 };
            Rgba([(x * 8) as u8, (y * 15) as u8, 120, a])
        })
    }

    #[test]
    fn png_is_deterministic_and_lossless() {
        let img = sample();
        let a = png(&img).unwrap();
        let b = png(&img).unwrap();
        // La misma imagen da los mismos bytes (las cachés y los PDF dependen de ello).
        assert_eq!(a, b);
        assert_eq!(&a[..8], b"\x89PNG\r\n\x1a\n");
        // Vuelve igual, alfa incluido.
        assert_eq!(decode(&a).unwrap(), img);
    }

    #[test]
    fn jpeg_is_deterministic_and_drops_alpha() {
        let img = sample();
        let a = jpeg(&img, 90).unwrap();
        assert_eq!(a, jpeg(&img, 90).unwrap());
        assert_eq!(&a[..2], &[0xFF, 0xD8]);
        let d = decode(&a).unwrap();
        assert_eq!(d.dimensions(), (31, 17));
        // El JPEG no lleva alfa: lo transparente sale opaco.
        assert!(d.pixels().all(|p| p.0[3] == 255));
    }

    #[test]
    fn jpeg_quality_is_clamped() {
        let img = sample();
        // 0 no es una calidad válida para el codificador: se usa 1.
        assert_eq!(jpeg(&img, 0).unwrap(), jpeg(&img, 1).unwrap());
        // Más calidad, más bytes.
        assert!(jpeg(&img, 100).unwrap().len() > jpeg(&img, 1).unwrap().len());
        assert_eq!(jpeg(&img, 255).unwrap(), jpeg(&img, 100).unwrap());
    }

    #[test]
    fn a_one_pixel_image_encodes() {
        let img = RgbaImage::from_pixel(1, 1, Rgba([1, 2, 3, 4]));
        assert_eq!(decode(&png(&img).unwrap()).unwrap(), img);
        assert_eq!(
            decode(&jpeg(&img, 80).unwrap()).unwrap().dimensions(),
            (1, 1)
        );
    }

    #[test]
    fn every_format_reads_back() {
        let img = sample();
        for (f, ext) in [
            (ImageEncoding::Png, "png"),
            (ImageEncoding::Jpeg, "jpg"),
            (ImageEncoding::Webp, "webp"),
            (ImageEncoding::Tiff, "tiff"),
            (ImageEncoding::Bmp, "bmp"),
        ] {
            assert_eq!(ImageEncoding::from_extension(ext), Some(f));
            let bytes = in_format(&img, f, 90).unwrap();
            let read_value = image::load_from_memory(&bytes).unwrap();
            assert_eq!(
                (read_value.width(), read_value.height()),
                img.dimensions(),
                "{ext}"
            );
        }
        assert_eq!(ImageEncoding::from_extension("gif"), None);
    }
}
