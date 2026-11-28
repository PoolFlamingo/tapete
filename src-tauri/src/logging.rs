//! The app log (`app_log_dir/proxy-builder.log`): every network request is recorded, so that it can
//! be checked that a saved deck downloads nothing (DoD-5).

use std::fs::OpenOptions;
use std::path::Path;
use std::sync::Mutex;

pub fn initialize(dir: &Path) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let Ok(file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("proxy-builder.log"))
    else {
        return;
    };
    let _ = tracing_subscriber::fmt()
        .with_writer(Mutex::new(file))
        .with_ansi(false)
        .with_target(false)
        .with_max_level(tracing::Level::INFO)
        .try_init();
}
