//! **Tapete's pure core.**
//!
//! Everything deterministic in the product lives here: the data model, the units, the
//! paper formats, the page geometry (`PagePlan`), the card list parser and, later, the
//! image processing and the PDF. No Tauri, no network and no database: it is tested with
//! `cargo test -p tapete-core` in seconds.
//!
//! 🛑 This crate does not know `AppError` (it lives in the app crate). Each module has
//! its own error and the app converts them with `From`.

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod decklist;
pub mod design;
pub mod icon;
pub mod imaging;
pub mod layout;
pub mod model;
pub mod paper;
pub mod pdf;
pub mod photo;
pub mod seal;
pub mod share;
pub mod stats;
pub mod units;

/// Core version, for the PDF metadata and deck packages.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
