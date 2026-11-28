// No command for the web view: only Rust calls the plugin
// (`src/android.rs` in the app), so there are no permissions to declare.
const COMMANDS: &[&str] = &[];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
