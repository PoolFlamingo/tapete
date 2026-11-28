//! **The PDF**, with krilla (the same library as judlex).
//!
//! How krilla draws (checked in its code, 0.8.2): the `Surface` origin is at the TOP
//! left, in points; `draw_image(img, size)` paints the image with its top left corner at
//! the current origin; the 180° rotation around a point is
//! `Transform::from_rotate_at(180, cx, cy)` (degrees). A JPEG is embedded as is with
//! `DCTDecode` and images with the same content are written only once.
//!
//! 🛑 This module computes no positions: it draws the `PagePlan`.

pub mod calibration;
pub mod compose;
pub mod estimate;
pub mod seal;

pub use compose::{compose, PdfMeta, SheetCell};
pub use seal::SlotSeal;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PdfError {
    #[error("impossible dimensions in the PDF")]
    Geometry,
    #[error("invalid image for the PDF: {0}")]
    Image(String),
    #[error("could not write the PDF: {0}")]
    Write(String),
    #[error("cancelado")]
    Cancelled,
}

/// The font of the labels (Caladea, license in `assets/fuentes`).
pub(crate) const FONT: &[u8] = include_bytes!("../../assets/fuentes/Caladea-Regular.ttf");

/// `#rrggbb` → (r, g, b). Anything not understood, black.
pub(crate) fn color_hex(s: &str) -> (u8, u8, u8) {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return (0, 0, 0);
    }
    let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0);
    (c(0), c(2), c(4))
}

#[cfg(test)]
mod tests {
    #[test]
    fn hex_colors() {
        assert_eq!(super::color_hex("#00c853"), (0, 200, 83));
        assert_eq!(super::color_hex("rojo"), (0, 0, 0));
    }
}
