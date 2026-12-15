//! The app log (`app_log_dir/tapete.log`): every network request is recorded, so that it can
//! be checked that a saved deck downloads nothing (DoD-5).

use std::fs::OpenOptions;
use std::path::Path;
use std::sync::Mutex;

pub fn initialize(dir: &Path) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let path = dir.join("tapete.log");
    // Up to 4.2 it had another name: it goes on in the same file.
    let earlier = dir.join("proxy-builder.log");
    if !path.exists() && earlier.exists() {
        let _ = std::fs::rename(&earlier, &path);
    }
    let Ok(file) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let _ = tracing_subscriber::fmt()
        .with_writer(Mutex::new(file))
        .with_ansi(false)
        .with_target(false)
        .with_max_level(tracing::Level::INFO)
        .try_init();
}
