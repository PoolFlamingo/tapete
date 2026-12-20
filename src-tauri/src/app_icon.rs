//! **The app icon in the theme color.** The frontend sends the four colors of `<Logo>` (the theme
//! primary, darkened as a gradient, and the almost white card) with `app_icon` every time the theme
//! changes; here the logo is painted with them (`tapete_core::icon`) and:
//!
//! - it is set as the icon of every window (the taskbar on Windows and on the Linux desktops that
//!   use the window one), and again after 6 s (`notify_again`), for the panels that paint the icon
//!   theme one;
//! - on Linux it is also left in the user's icon theme
//!   (`~/.local/share/icons/hicolor/<side>/apps/tapete.png`), which takes precedence over
//!   the system one: this way the menu, the desktop and the panels that use the `.desktop` icon
//!   (Cinnamon) change too; and the desktop shortcuts point to a PNG of the color. With the factory
//!   colors everything is removed and the package one comes back;
//! - on Windows the shortcuts of the Start menu, the desktop and the pinned taskbar point to a
//!   color `.ico` (`app_icon/win.rs`): the window icon alone only reaches the running button;
//! - on macOS the Dock (`applicationIconImage`) and the bundle's custom icon, which Finder,
//!   Launchpad and the pinned Dock show (`app_icon/mac.rs`): `set_icon` does nothing there;
//! - the tray icon is painted with them too (`tray.rs`);
//! - the colors are saved (`app_settings` `app.icon`) and at startup they are set again before
//!   showing the window: the app already opens with its color (and the shortcuts an update or a
//!   reinstall rewrote get it back).
//!
//! The name `tapete` is that of the program, and the package gives it to the icon it installs
//! (`Icon=` in the `.desktop`). Up to 4.2 it was `proxy-builder`: shortcuts made then are still
//! recognized, and corrected.

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "windows")]
mod win;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::settings;

pub(crate) const KEY: &str = "app.icon";

/// The logo colors as `#rrggbb`, as the frontend sends them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IconColorsHex {
    #[serde(alias = "claro")]
    pub light: String,
    #[serde(alias = "medio")]
    pub middle: String,
    #[serde(alias = "oscuro")]
    pub dark: String,
    #[serde(alias = "figura")]
    pub shape: String,
}

impl IconColorsHex {
    fn colors(&self) -> Option<tapete_core::icon::IconColors> {
        use tapete_core::icon::from_hex;
        Some(tapete_core::icon::IconColors {
            light: from_hex(&self.light)?,
            middle: from_hex(&self.middle)?,
            dark: from_hex(&self.dark)?,
            shape: from_hex(&self.shape)?,
        })
    }
}

/// Every color change raises this number: the second notification to the panel (`notify_again`)
/// only goes out if no other color has arrived since.
static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn read_saved(st: &AppState) -> Option<tapete_core::icon::IconColors> {
    settings::get(&st.db, KEY)
        .ok()
        .flatten()
        .and_then(|j| serde_json::from_str::<IconColorsHex>(&j).ok())
        .and_then(|c| c.colors())
}

/// The colors of the last theme, or the factory ones (the tray icon is created with them).
#[cfg(desktop)]
pub(crate) fn saved_colors(st: &AppState) -> tapete_core::icon::IconColors {
    read_saved(st).unwrap_or(tapete_core::icon::FACTORY)
}

/// At startup: the icon with the saved colors (if there are any).
pub fn apply_at_startup(app: &AppHandle, st: &AppState) {
    let saved = read_saved(st);
    #[cfg(target_os = "linux")]
    {
        // Bring the system side up to date without slowing down startup (and remove the launcher
        // copy that test versions used to leave).
        let app = app.clone();
        let data = st.paths.data.clone();
        let c = saved.unwrap_or(tapete_core::icon::FACTORY);
        std::thread::spawn(move || update_linux_theme(&app, &data, &c));
    }
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    system_icons(
        app,
        &st.paths.data,
        &saved.unwrap_or(tapete_core::icon::FACTORY),
    );
    if let Some(c) = saved {
        set_on_windows(app, &c, 256);
    }
}

/// Sets the icon with `hex`, saves it and (on Linux) leaves it in the icon theme.
pub fn apply(app: &AppHandle, st: &AppState, hex: &IconColorsHex) -> AppResult<()> {
    let c = hex
        .colors()
        .ok_or_else(|| AppError::new(ErrorCode::InvalidInput).with("reason", "color"))?;
    let json = serde_json::to_string(hex)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    if settings::get(&st.db, KEY)?.as_deref() != Some(json.as_str()) {
        settings::set(&st.db, KEY, &json)?;
    }
    // First the icon theme and then the window: when the window icon changes, the panel looks up
    // the launcher one in the theme again.
    #[cfg(target_os = "linux")]
    update_linux_theme(app, &st.paths.data, &c);
    set_on_windows(app, &c, 256);
    crate::tray::set_colors(app, &c);
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    system_icons(app, &st.paths.data, &c);
    notify_again(app, c);
    Ok(())
}

/// **Windows**: the shortcuts, in their own thread (COM and the disk, without holding the command).
#[cfg(target_os = "windows")]
fn system_icons(app: &AppHandle, app_data: &std::path::Path, c: &tapete_core::icon::IconColors) {
    use tauri::Manager;
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    // On Windows `data_dir` is the roaming AppData, where the Start menu and the pinned taskbar live.
    let Ok(roaming) = app.path().data_dir() else {
        return;
    };
    let folders = win::shortcut_folders(&roaming, app.path().desktop_dir().ok());
    let dir = app_data.join("app-icon");
    let c = *c;
    // Several theme changes in a row: one at a time, and only the last one is written.
    static LATEST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let mine = LATEST.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        let _turn = ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if LATEST.load(std::sync::atomic::Ordering::SeqCst) != mine {
            return;
        }
        let ico = color_file(&dir, &c, "ico", || tapete_core::icon::ico(&c));
        win::update_shortcuts(&folders, &exe, ico.as_deref(), &[dir.as_path()]);
        prune_old_files(&dir, 8);
    });
}

/// **macOS**: the Dock and the bundle icon, on the main thread (AppKit asks for it).
#[cfg(target_os = "macos")]
fn system_icons(app: &AppHandle, _app_data: &std::path::Path, c: &tapete_core::icon::IconColors) {
    let png = if *c == tapete_core::icon::FACTORY {
        None
    } else {
        tapete_core::icon::png(c, 1024)
    };
    // The bundle is only touched to color it or to remove a custom icon that is there.
    let bundle = std::env::current_exe()
        .ok()
        .and_then(|e| mac::bundle_of(&e))
        .filter(|b| png.is_some() || b.join("Icon\r").exists());
    let run = app.run_on_main_thread(move || {
        if let Some(mtm) = objc2::MainThreadMarker::new() {
            mac::apply(mtm, png.as_deref(), bundle.as_deref());
        }
    });
    if let Err(e) = run {
        tracing::warn!("could not set the Dock icon: {e}");
    }
}

/// **Which icon a Windows shortcut should get** (`app_icon/win.rs`), or `None` to leave it: only
/// a shortcut that opens this `.exe` (`target`) and whose icon (`current`) is none, the `.exe`'s
/// or one of ours (inside `ours`) changes, and only if it is not already `wanted`. Paths are
/// compared as Windows does: without the `\\?\` prefix, either slash, any case.
#[cfg(any(target_os = "windows", test))]
fn shortcut_icon_change(
    target: &str,
    current: &str,
    exe: &std::path::Path,
    wanted: &std::path::Path,
    ours: &[&std::path::Path],
) -> Option<std::path::PathBuf> {
    fn norm(p: &str) -> String {
        p.trim_start_matches(r"\\?\")
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    }
    let exe_n = norm(&exe.to_string_lossy());
    if norm(target) != exe_n {
        return None;
    }
    let cur = norm(current);
    let wanted_n = norm(&wanted.to_string_lossy());
    // No icon is the same as the `.exe`'s.
    let shown = if cur.is_empty() {
        exe_n.clone()
    } else {
        cur.clone()
    };
    if shown == wanted_n {
        return None;
    }
    let is_ours = cur.is_empty()
        || cur == exe_n
        || ours
            .iter()
            .any(|d| cur.starts_with(&format!("{}\\", norm(&d.to_string_lossy()))));
    is_ours.then(|| wanted.to_path_buf())
}

/// **The later notifications to the panel.** The Cinnamon one (`grouped-window-list`) paints the
/// launcher icon every time the window one changes (`notify::icon`), but it reloads the `.desktop`
/// a moment after it changes, and GTK only reads the theme again if 5 s have passed: the first
/// notification may paint the old one. After 2 and 6 s the window icon is set again (at another
/// size, so that it is a different one and notifies) and the panel then paints it with the reloaded
/// launcher. If another color arrived in the meantime, it is not done.
fn notify_again(app: &AppHandle, c: tapete_core::icon::IconColors) {
    use std::sync::atomic::Ordering;
    let g = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        for (wait_secs, side) in [(2, 255), (4, 254)] {
            std::thread::sleep(std::time::Duration::from_secs(wait_secs));
            if GENERATION.load(Ordering::SeqCst) != g {
                return;
            }
            set_on_windows(&app, &c, side);
        }
    });
}

/// The icon of every window, `side` px (there is none on mobile).
#[allow(unused_variables)]
fn set_on_windows(app: &AppHandle, c: &tapete_core::icon::IconColors, side: u32) {
    #[cfg(desktop)]
    {
        use tauri::Manager;
        let Some(img) = tapete_core::icon::paint(c, side) else {
            return;
        };
        let (w, h) = img.dimensions();
        let rgba = img.into_raw();
        for v in app.webview_windows().values() {
            if let Err(e) = v.set_icon(tauri::image::Image::new_owned(rgba.clone(), w, h)) {
                tracing::warn!("could not set the window icon: {e}");
            }
        }
    }
}

/// The sizes left in the icon theme (the same ones the package installs and a few more).
#[cfg(target_os = "linux")]
const ICON_SIZES: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];

/// The program, which is also the name of the icon in the theme.
#[cfg(target_os = "linux")]
const PROGRAM: &str = "tapete";
/// Its name up to 4.2.
#[cfg(target_os = "linux")]
const EARLIER_PROGRAM: &str = "proxy-builder";

/// The user's icon theme and the desktop shortcuts.
#[cfg(target_os = "linux")]
fn update_linux_theme(
    app: &AppHandle,
    app_data: &std::path::Path,
    c: &tapete_core::icon::IconColors,
) {
    use tauri::Manager;
    let Ok(data) = app.path().data_dir() else {
        return;
    };
    let png_dir = app_data.join("app-icon");
    // Where 4.1 left its PNGs: the shortcuts that point there are repointed. The old ones stay.
    let old_png_dir = app_data.join("icono");
    let png = color_png(&png_dir, c);
    if let Ok(desktop) = app.path().desktop_dir() {
        update_desktop_shortcuts(
            &desktop,
            png.as_deref(),
            &[&png_dir, &old_png_dir],
            std::path::Path::new("/usr/bin").join(PROGRAM).exists(),
        );
    }
    launcher(&data, png.as_deref());
    // The old color PNGs, but not the latest ones: the panel or the file manager may still be
    // painting one of them (if it is deleted, a gap shows).
    prune_old_files(&png_dir, 8);
    let root = data.join("icons").join("hicolor");
    let is_factory = *c == tapete_core::icon::FACTORY;
    let mut changed = false;
    for side in ICON_SIZES {
        let path = root
            .join(format!("{side}x{side}"))
            .join("apps")
            .join(format!("{PROGRAM}.png"));
        // The one left by 4.2 and earlier, under the name of then.
        let _ = std::fs::remove_file(path.with_file_name(format!("{EARLIER_PROGRAM}.png")));
        if is_factory {
            // The factory one is the package one: ours is removed.
            changed |= std::fs::remove_file(&path).is_ok();
            continue;
        }
        let Some(img) = tapete_core::icon::paint(c, side) else {
            continue;
        };
        let mut png = Vec::new();
        if img
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .is_err()
        {
            continue;
        }
        if std::fs::read(&path).ok().as_deref() == Some(png.as_slice()) {
            continue;
        }
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match crate::store::blobs::write_atomic(&path, &png) {
            Ok(()) => changed = true,
            Err(e) => tracing::warn!(code = ?e.code, "could not leave the icon in the theme"),
        }
    }
    // GTK reads the theme again when the date of its folder changes; it also invalidates an old
    // `icon-theme.cache`.
    if changed {
        let _ =
            std::fs::File::open(&root).and_then(|f| f.set_modified(std::time::SystemTime::now()));
    }
}

/// The mark of our copy of the launcher: only the one that carries it is touched or deleted.
#[cfg(target_os = "linux")]
const LAUNCHER_MARK: &str = "# Tapete: the icon in the theme color (src-tauri/src/app_icon.rs).";
/// The mark 4.1 wrote.
#[cfg(target_os = "linux")]
const OLD_LAUNCHER_MARK: &str =
    "# Tapete: el icono con el color del tema (src-tauri/src/icono.rs).";

/// The color PNG in `png_dir` (one name per color: a new path that neither the panel nor the file
/// manager has cached), marked as the newest one. `None` with the factory colors (the package icon
/// comes back).
#[cfg(target_os = "linux")]
fn color_png(
    png_dir: &std::path::Path,
    c: &tapete_core::icon::IconColors,
) -> Option<std::path::PathBuf> {
    color_file(png_dir, c, "png", || tapete_core::icon::png(c, 256))
}

/// The color file (`<colors>.<ext>`, made with `make` if it is not there yet) in `dir`, marked as
/// the newest one. `None` with the factory colors (the package icon comes back).
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn color_file(
    dir: &std::path::Path,
    c: &tapete_core::icon::IconColors,
    ext: &str,
    make: impl FnOnce() -> Option<Vec<u8>>,
) -> Option<std::path::PathBuf> {
    if *c == tapete_core::icon::FACTORY {
        return None;
    }
    let name: String = [c.light, c.middle, c.dark, c.shape]
        .iter()
        .flatten()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let path = dir.join(format!("{name}.{ext}"));
    let _ = std::fs::create_dir_all(dir);
    let ready = path.is_file()
        || make().is_some_and(|bytes| crate::store::blobs::write_atomic(&path, &bytes).is_ok());
    if !ready {
        return None;
    }
    let _ = std::fs::File::open(&path).and_then(|f| f.set_modified(std::time::SystemTime::now()));
    Some(path)
}

/// Leaves in `dir` only the `keep` newest files.
#[cfg(any(target_os = "linux", target_os = "windows"))]
fn prune_old_files(dir: &std::path::Path, keep: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut v: Vec<(std::time::SystemTime, std::path::PathBuf)> = rd
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    for (_, p) in v.into_iter().skip(keep) {
        let _ = std::fs::remove_file(p);
    }
}

/// **The launcher.** The Cinnamon menu and bar paint the icon of the `.desktop`, and they watch the
/// launcher folders: a copy of the system `.desktop` in `~/.local/share/applications` (which takes
/// precedence over it) with `Icon=` pointing to the color PNG makes them reload the app with its
/// new icon. It carries `TryExec`, so without the app installed the menu hides it; it is rebuilt
/// from the system one at every startup; with the factory colors (`None`) it is deleted (if it is
/// ours) and the package one comes back. Without a system `.desktop` (AppImage, tests without
/// installing) nothing is done.
#[cfg(target_os = "linux")]
fn launcher(data: &std::path::Path, png: Option<&std::path::Path>) {
    const FILE_NAME: &str = "Tapete.desktop";
    let copy = data.join("applications").join(FILE_NAME);
    let is_ours = std::fs::read_to_string(&copy).is_ok_and(|t| is_our_launcher(&t));
    let Some(png) = png else {
        if is_ours {
            let _ = std::fs::remove_file(&copy);
        }
        return;
    };
    // A copy that is not ours (the person wrote it) is not touched.
    if copy.exists() && !is_ours {
        return;
    }
    let dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let Some(original) = dirs
        .split(':')
        .map(|d| std::path::Path::new(d).join("applications").join(FILE_NAME))
        .find(|p| p.is_file() && *p != copy)
        .and_then(|p| std::fs::read_to_string(p).ok())
    else {
        return;
    };
    let text = launcher_text(&original, png);
    if std::fs::read_to_string(&copy).ok().as_deref() != Some(text.as_str()) {
        if let Some(dir) = copy.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = crate::store::blobs::write_atomic(&copy, text.as_bytes()) {
            tracing::warn!(code = ?e.code, "could not write the launcher with the icon");
        }
    }
}

/// Whether a launcher copy was written by this app (any version).
#[cfg(target_os = "linux")]
fn is_our_launcher(text: &str) -> bool {
    text.contains(LAUNCHER_MARK) || text.contains(OLD_LAUNCHER_MARK)
}

/// The copy of the system `.desktop` with `Icon=` set to `png`, the mark and `TryExec` (if it had
/// none, the program from `Exec`).
#[cfg(target_os = "linux")]
fn launcher_text(original: &str, png: &std::path::Path) -> String {
    let mut text = String::new();
    let mut try_exec = false;
    for line in original.lines() {
        if line.starts_with("Icon=") {
            text.push_str(&format!("Icon={}\n", png.display()));
            continue;
        }
        try_exec |= line.starts_with("TryExec=");
        text.push_str(line);
        text.push('\n');
        if line.trim() == "[Desktop Entry]" {
            text.push_str(LAUNCHER_MARK);
            text.push('\n');
        }
    }
    if !try_exec {
        if let Some(exec) = original
            .lines()
            .find_map(|l| l.strip_prefix("Exec="))
            .and_then(|e| e.split_whitespace().next())
        {
            text = text.replacen(
                "[Desktop Entry]\n",
                &format!("[Desktop Entry]\nTryExec={exec}\n"),
                1,
            );
        }
    }
    text
}

/// **The desktop shortcuts** (copies of the `.desktop` that the person left there): the file
/// manager looks up their `Icon=tapete` in the icon theme only from time to time; with
/// `Icon=` pointing to the color PNG it repaints it right away (it watches the folder). Only those
/// that open this app (`Exec=tapete`) and whose icon is the package one or one of ours; only that
/// line is changed (and, in one made by 4.2 or earlier, the program's name if `installed`), writing over the same file (which keeps the execute permission, the
/// position and the trust). With `None` (the factory colors), it goes back to `Icon=tapete`.
#[cfg(target_os = "linux")]
fn update_desktop_shortcuts(
    desktop: &std::path::Path,
    png: Option<&std::path::Path>,
    png_dirs: &[&std::path::Path],
    installed: bool,
) {
    let Ok(rd) = std::fs::read_dir(desktop) else {
        return;
    };
    for e in rd.flatten() {
        let path = e.path();
        if path.extension().is_none_or(|x| x != "desktop")
            || std::fs::symlink_metadata(&path).map_or(true, |m| !m.is_file())
        {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Some(fresh) = shortcut_with_icon(&text, png, png_dirs, installed) {
            if let Err(e) = std::fs::write(&path, fresh) {
                tracing::warn!("could not change the shortcut icon: {e}");
            }
        }
    }
}

/// The text of a shortcut with its icon changed, or `None` if it is not from this app, its icon is
/// another one or it is already fine. `installed`: the package of 4.3 or later is there, so a
/// shortcut with the earlier name can change to the current one (otherwise it would open nothing).
#[cfg(target_os = "linux")]
fn shortcut_with_icon(
    text: &str,
    png: Option<&std::path::Path>,
    png_dirs: &[&std::path::Path],
    installed: bool,
) -> Option<String> {
    let program = text.lines().find_map(|l| {
        l.strip_prefix("Exec=")
            .and_then(|e| e.split_whitespace().next())
            .and_then(|p| std::path::Path::new(p).file_name())
            .and_then(|n| n.to_str())
            .filter(|n| [PROGRAM, EARLIER_PROGRAM].contains(n))
    })?;
    let rename = installed && program == EARLIER_PROGRAM;
    let name = if rename { PROGRAM } else { program };
    let icon = png.map_or_else(|| name.to_string(), |p| p.display().to_string());
    let mut changed = false;
    let mut output = String::with_capacity(text.len() + 64);
    for line in text.split_inclusive('\n') {
        if let Some(v) = line.trim_end().strip_prefix("Icon=") {
            let ours = [PROGRAM, EARLIER_PROGRAM].contains(&v)
                || png_dirs
                    .iter()
                    .any(|d| std::path::Path::new(v).starts_with(d));
            if ours && v != icon {
                output.push_str(&format!("Icon={icon}"));
                output.push_str(&line[line.trim_end().len()..]);
                changed = true;
                continue;
            }
        }
        if rename && ["Exec=", "TryExec="].iter().any(|k| line.starts_with(k)) {
            output.push_str(&line.replacen(EARLIER_PROGRAM, PROGRAM, 1));
            changed = true;
            continue;
        }
        output.push_str(line);
    }
    changed.then_some(output)
}

#[cfg(test)]
mod shortcut_tests {
    use super::shortcut_icon_change;
    use std::path::Path;

    #[test]
    fn only_this_apps_shortcuts_with_its_icon_change() {
        let exe = Path::new(r"C:\Users\a\AppData\Local\Tapete\tapete.exe");
        let dir = Path::new(r"C:\Users\a\AppData\Roaming\com.estigio.proxybuilder\app-icon");
        let ico = dir.join("abc.ico");
        let ours = [dir];
        let target = r"c:\users\a\appdata\local\tapete\TAPETE.EXE";
        // No icon or the exe's: to the color one.
        assert_eq!(
            shortcut_icon_change(target, "", exe, &ico, &ours),
            Some(ico.clone())
        );
        assert_eq!(
            shortcut_icon_change(target, &exe.to_string_lossy(), exe, &ico, &ours),
            Some(ico.clone())
        );
        // Already that one: nothing. Another color of ours: to this one. Factory: back to the exe.
        assert_eq!(
            shortcut_icon_change(target, &ico.to_string_lossy(), exe, &ico, &ours),
            None
        );
        let old = dir.join("def.ico");
        assert_eq!(
            shortcut_icon_change(target, &old.to_string_lossy(), exe, &ico, &ours),
            Some(ico.clone())
        );
        assert_eq!(
            shortcut_icon_change(target, &old.to_string_lossy(), exe, exe, &ours),
            Some(exe.to_path_buf())
        );
        assert_eq!(shortcut_icon_change(target, "", exe, exe, &ours), None);
        // Another app, or an icon the person chose: not touched.
        assert_eq!(
            shortcut_icon_change(r"C:\code.exe", "", exe, &ico, &ours),
            None
        );
        assert_eq!(
            shortcut_icon_change(target, r"C:\mine.ico", exe, &ico, &ours),
            None
        );
        // A folder whose name only starts like ours is not ours.
        assert_eq!(
            shortcut_icon_change(
                target,
                &format!("{}-x\\a.ico", dir.display()),
                exe,
                &ico,
                &ours
            ),
            None
        );
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn launcher_changes_only_the_icon() {
        let original =
            "[Desktop Entry]\nName=Tapete\nExec=tapete %u\nIcon=tapete\nType=Application\n";
        let t = launcher_text(original, std::path::Path::new("/d/icono/abc.png"));
        assert_eq!(
            t,
            format!(
                "[Desktop Entry]\nTryExec=tapete\n{LAUNCHER_MARK}\nName=Tapete\nExec=tapete %u\nIcon=/d/icono/abc.png\nType=Application\n"
            )
        );
        let with_given = original.replace("Name=", "TryExec=/opt/x\nName=");
        let t = launcher_text(&with_given, std::path::Path::new("/p.png"));
        assert_eq!(t.matches("TryExec=").count(), 1);
    }

    #[test]
    fn desktop_shortcut_changes_only_its_icon() {
        let dir = std::path::Path::new("/d/app-icon");
        let dirs: &[&std::path::Path] = &[dir, std::path::Path::new("/d/icono")];
        let shortcut = "[Desktop Entry]\nExec=tapete\nIcon=tapete\nName=Tapete\n";
        let png = std::path::Path::new("/d/app-icon/abc.png");
        let fresh = shortcut_with_icon(shortcut, Some(png), dirs, true).unwrap();
        assert_eq!(
            fresh,
            shortcut.replace("Icon=tapete", "Icon=/d/app-icon/abc.png")
        );
        // Another color, and back to the factory one.
        let other = shortcut_with_icon(
            &fresh,
            Some(std::path::Path::new("/d/app-icon/def.png")),
            dirs,
            true,
        )
        .unwrap();
        assert!(other.contains("Icon=/d/app-icon/def.png"));
        assert_eq!(
            shortcut_with_icon(&other, None, dirs, true).unwrap(),
            shortcut
        );
        // One 4.1 left, pointing into its folder, is ours too.
        let from_4_1 = shortcut.replace("Icon=tapete", "Icon=/d/icono/abc.png");
        assert_eq!(
            shortcut_with_icon(&from_4_1, Some(png), dirs, true).unwrap(),
            fresh
        );
        // Already fine, from another app or with an icon the person set: not touched.
        assert_eq!(shortcut_with_icon(shortcut, None, dirs, true), None);
        assert_eq!(
            shortcut_with_icon(
                &shortcut.replace("Exec=tapete", "Exec=code"),
                Some(png),
                dirs,
                true
            ),
            None
        );
        assert_eq!(
            shortcut_with_icon(
                &shortcut.replace("Icon=tapete", "Icon=/mio.png"),
                Some(png),
                dirs,
                true
            ),
            None
        );
    }

    /// A shortcut from 4.2 or earlier opens the program by its earlier name.
    #[test]
    fn a_shortcut_with_the_earlier_name_changes_to_the_current_one() {
        let old = "[Desktop Entry]\nExec=/usr/bin/proxy-builder %u\nIcon=proxy-builder\n";
        let new = "[Desktop Entry]\nExec=/usr/bin/tapete %u\nIcon=tapete\n";
        assert_eq!(shortcut_with_icon(old, None, &[], true).unwrap(), new);
        // Without the package of the new name it has to keep opening the one that is there.
        assert_eq!(shortcut_with_icon(old, None, &[], false), None);
        let png = std::path::Path::new("/d/a.png");
        assert_eq!(
            shortcut_with_icon(old, Some(png), &[], false).unwrap(),
            old.replace("Icon=proxy-builder", "Icon=/d/a.png")
        );
    }

    #[test]
    fn the_launcher_copy_4_1_wrote_is_still_ours() {
        assert!(is_our_launcher(&format!(
            "[Desktop Entry]\n{LAUNCHER_MARK}\n"
        )));
        assert!(is_our_launcher(&format!(
            "[Desktop Entry]\n{OLD_LAUNCHER_MARK}\n"
        )));
        assert!(!is_our_launcher("[Desktop Entry]\nName=Mine\n"));
    }
}
