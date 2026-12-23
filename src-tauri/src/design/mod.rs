//! **Card editor in the app** (2.0): what needs network, disk or database around the pure engine of
//! `tapete_core::design`.
//!
//! - `draft`: from the Scryfall card (English + Spanish printing) to a `CardDesign` with its
//!   mechanical snapshot.

pub mod art;
pub mod batch;
pub mod cjk_fonts;
pub mod clipboard;
pub mod downloadable_packs;
pub mod draft;
pub mod free_fonts;
pub mod language;
pub mod original;
pub mod own_cards;
pub mod paint;
pub mod png;
pub mod preview;
pub mod resources;
pub mod translation;
