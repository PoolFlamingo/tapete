//! **Editor de cartas en la app** (la 2.0): lo que necesita red, disco o
//! base de datos alrededor del motor puro de `proxy_core::diseno`.
//!
//! - `borrador`: de la carta de Scryfall (inglés + impresión española) a un
//!   `CardDesign` con su instantánea mecánica.

pub mod art;
pub mod batch;
pub mod cjk_fonts;
pub mod clipboard;
pub mod downloadable_packs;
pub mod draft;
pub mod free_fonts;
pub mod language;
pub mod original;
pub mod paint;
pub mod png;
pub mod preview;
pub mod resources;
pub mod translation;
