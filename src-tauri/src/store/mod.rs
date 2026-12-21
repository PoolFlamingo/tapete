//! **The local library**: SQLite (`library.db`) and the image store by hash (`blobs/`), both in
//! `app_data_dir`.

pub mod blobs;
pub mod collections;
pub mod combos;
pub mod db;
pub mod decks;
pub mod friends;
pub mod game_lists;
pub mod games;
pub mod lineage;
pub mod missing_cards;
pub mod presets;
pub mod settings;
pub mod tags;

/// Milliseconds since 1970: this is how all dates are saved.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}
