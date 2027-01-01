//! **Image**: all card processing, in Rust and in a fixed order.
//!
//! decode → corners → framing (rotation, zoom, offset, resampling) →
//! adjustments → darken edges → bleed → encode.
//!
//! The same pipeline serves the screen thumbnails and the PDF images: what you see is
//! what you print.

pub mod adjust;
pub mod bleed;
pub mod blur;
pub mod compact;
pub mod corners;
pub mod decode;
pub mod edges;
pub mod encode;
pub mod frame;
pub mod halves;
pub mod pipeline;
pub mod probe;
pub mod sharper;

/// What can fail when processing an image.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImagingError {
    #[error("unsupported format")]
    Unsupported,
    #[error("corrupt image: {0}")]
    Corrupt(String),
    #[error("image too large")]
    TooLarge,
    #[error("could not encode: {0}")]
    Encode(String),
}

/// Maximum side accepted when decoding.
pub const MAX_SIDE: u32 = 12_000;
