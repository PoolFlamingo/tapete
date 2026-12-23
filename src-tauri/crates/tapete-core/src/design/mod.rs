//! **Card design** (2.0): the engine that paints a proxy card from
//! the data of the real card and the themed things the user puts in.
//!
//! - `fonts`: the loaded fonts (the house ones and the imported ones).
//! - `text`: the rich text (rules, flavor, symbols) and its layout
//!   with `parley`, including the adjustment so that it fits.
//! - `symbols`: the mana symbols (Scryfall SVGs) and how they are painted.
//! - `paint`: turning a laid out block into pixels with `tiny-skia`.
//!
//! Everything works in pixels of the output image: the caller converts from
//! millimeters with their pixels per mm. Nothing reads system fonts: only those
//! loaded here, so that the result is the same on any computer.

pub mod bodies;
pub mod compose;
pub mod draft;
pub mod effective;
pub mod emoji;
pub mod engine_texts;
pub mod fonts;
pub mod language_types;
pub mod layout_engine;
pub mod model;
pub mod named_card;
pub mod own_card;
pub mod pack;
mod pack_legacy;
pub mod paint;
pub mod render;
pub mod structure;
pub mod symbols;
pub mod text;

/// What can fail when designing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DesignError {
    #[error("the file is not a valid font")]
    InvalidFont,
    #[error("damaged symbol: {0}")]
    InvalidSymbol(String),
    #[error("canvas of impossible size")]
    Canvas,
}

/// Version of the render engine: it goes into the fingerprint, so raising it redoes
/// all design renders.
pub const ENGINE_VERSION: u32 = 5;

/// Typographic points to millimeters.
pub const MM_PER_PT: f32 = 25.4 / 72.0;

/// An unpremultiplied RGBA color.
pub type Color = [u8; 4];
