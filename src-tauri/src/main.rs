// Avoids an extra console on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    proxy_builder_lib::run()
}
