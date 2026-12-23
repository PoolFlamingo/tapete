//! **The system tray**: closing the window leaves the app in the tray (Settings > «System tray», on
//! by default), with a menu that opens it where it was, on one of its tabs, or exits for good.
//!
//! - The screen decides and sends the texts already translated (`tray_set`, at startup and when the
//!   language or the setting changes): Rust writes no prose. Until then there is no icon.
//! - Closing the window reaches the screen (`confirm-close.tsx`), which saves and calls
//!   `tray_hide`: `true` if the window was hidden, `false` if it has to close as without a tray.
//! - «Exit» does not exit here: it goes through the screen (`tray://exit`), which saves and asks if
//!   something would be lost, with the same watchdog as a close (`lifecycle::watch_close`).
//! - The icon is the logo in the theme color, like the window one (`app_icon.rs`).
//!
//! 🛑 **On Linux a tray may not exist** (GNOME without its extension): the window is only hidden if
//! somebody shows the icons ([`available`], asked again on every close), or it would be left running
//! with no way to reach it. And the indicator library is loaded at run time and panics if it is
//! missing, so it is looked for first. As a last way back, opening the app again shows its window
//! (the single instance plugin, in `lib.rs`).

use serde::{Deserialize, Serialize};
#[cfg(not(desktop))]
use tauri::AppHandle;
use ts_rs::TS;

/// The tray menu texts, already translated.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrayTexts {
    pub open: String,
    pub table: String,
    pub library: String,
    pub deck: String,
    pub design: String,
    pub search: String,
    pub exit: String,
}

/// The tabs the menu opens (the screen's `View`), in the order of the top bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum TrayView {
    Table,
    Library,
    Deck,
    Design,
    Search,
}

/// What a menu entry does.
#[cfg(desktop)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    Open,
    View(TrayView),
    Exit,
}

#[cfg(desktop)]
impl Entry {
    const ALL: [Self; 7] = [
        Self::Open,
        Self::View(TrayView::Table),
        Self::View(TrayView::Library),
        Self::View(TrayView::Deck),
        Self::View(TrayView::Design),
        Self::View(TrayView::Search),
        Self::Exit,
    ];

    const fn id(self) -> &'static str {
        match self {
            Self::Open => "tray-open",
            Self::View(TrayView::Table) => "tray-table",
            Self::View(TrayView::Library) => "tray-library",
            Self::View(TrayView::Deck) => "tray-deck",
            Self::View(TrayView::Design) => "tray-design",
            Self::View(TrayView::Search) => "tray-search",
            Self::Exit => "tray-exit",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.id() == id)
    }

    fn text(self, t: &TrayTexts) -> &str {
        match self {
            Self::Open => &t.open,
            Self::View(TrayView::Table) => &t.table,
            Self::View(TrayView::Library) => &t.library,
            Self::View(TrayView::Deck) => &t.deck,
            Self::View(TrayView::Design) => &t.design,
            Self::View(TrayView::Search) => &t.search,
            Self::Exit => &t.exit,
        }
    }
}

#[cfg(desktop)]
pub use desktop::{available, hide, on_exit, set, set_colors, show};

#[cfg(desktop)]
mod desktop {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, MutexGuard, PoisonError};

    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};
    use tauri_plugin_window_state::AppHandleExt;

    use super::{Entry, TrayTexts};
    use crate::app_icon;
    use crate::state::AppState;

    const ID: &str = "tapete";
    /// The side the icon is painted at, in px: Windows does not scale it down well.
    const SIDE: u32 = if cfg!(target_os = "windows") { 32 } else { 64 };

    /// The icon is in the tray (the setting is on and it could be created).
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    /// One change at a time: the screen can send two in a row (the language and the setting).
    static CHANGE: Mutex<()> = Mutex::new(());
    /// The window as it was before being hidden: on Linux hiding it gives a false move (it loses its
    /// frame), and showing it lets the window manager place it again.
    struct Before {
        /// `None` maximized or in full screen.
        position: Option<PhysicalPosition<i32>>,
        /// The window-state file, with its content.
        state: Option<(PathBuf, Vec<u8>)>,
    }

    static HIDDEN: Mutex<Option<Before>> = Mutex::new(None);

    fn hidden_window() -> MutexGuard<'static, Option<Before>> {
        HIDDEN.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn image(c: &tapete_core::icon::IconColors) -> Option<tauri::image::Image<'static>> {
        let img = tapete_core::icon::paint(c, SIDE)?;
        let (w, h) = img.dimensions();
        Some(tauri::image::Image::new_owned(img.into_raw(), w, h))
    }

    fn menu(app: &AppHandle, t: &TrayTexts) -> tauri::Result<Menu<tauri::Wry>> {
        let menu = Menu::new(app)?;
        for e in Entry::ALL {
            if e == Entry::Exit {
                menu.append(&PredefinedMenuItem::separator(app)?)?;
            }
            menu.append(&MenuItem::with_id(
                app,
                e.id(),
                e.text(t),
                true,
                None::<&str>,
            )?)?;
            if e == Entry::Open {
                menu.append(&PredefinedMenuItem::separator(app)?)?;
            }
        }
        Ok(menu)
    }

    /// Puts the icon in the tray with these texts, or removes it with `None`. 🛑 Never from the main
    /// thread: it waits for it.
    pub fn set(app: &AppHandle, texts: Option<&TrayTexts>) -> tauri::Result<()> {
        let _turn = CHANGE.lock().unwrap_or_else(PoisonError::into_inner);
        let current = app.tray_by_id(ID);
        let Some(texts) = texts else {
            ACTIVE.store(false, Ordering::SeqCst);
            // It is kept hidden: on Linux a second indicator with the same name does not register.
            return current.map_or(Ok(()), |t| t.set_visible(false));
        };
        let menu = menu(app, texts)?;
        if let Some(tray) = current {
            tray.set_menu(Some(menu))?;
            tray.set_visible(true)?;
        } else {
            if !library_present() {
                tracing::info!("without the indicator library there is no tray icon");
                return Ok(());
            }
            let mut b = TrayIconBuilder::with_id(ID)
                .menu(&menu)
                .tooltip("Tapete")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| {
                    if let Some(entry) = Entry::from_id(e.id().as_ref()) {
                        chosen(app, entry);
                    }
                })
                // Linux gives no clicks: there the left button opens the menu too.
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = e
                    {
                        show(tray.app_handle());
                    }
                });
            let colors = app_icon::saved_colors(&app.state::<AppState>());
            if let Some(i) = image(&colors) {
                b = b.icon(i);
            }
            b.build(app)?;
        }
        ACTIVE.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// The theme changed: the icon with its colors (`app_icon::apply`).
    pub fn set_colors(app: &AppHandle, c: &tapete_core::icon::IconColors) {
        let _turn = CHANGE.lock().unwrap_or_else(PoisonError::into_inner);
        let (Some(tray), Some(i)) = (app.tray_by_id(ID), image(c)) else {
            return;
        };
        if let Err(e) = tray.set_icon(Some(i)) {
            tracing::warn!("could not set the tray icon: {e}");
        }
    }

    fn chosen(app: &AppHandle, entry: Entry) {
        match entry {
            Entry::Open => show(app),
            Entry::View(v) => {
                show(app);
                let _ = app.emit("tray://view", v);
            }
            Entry::Exit => {
                // The window-state plugin only looks at whether it is maximized when the window itself
                // asks to close, which does not happen here.
                if hidden_window().is_none() {
                    window_state(app);
                }
                crate::lifecycle::watch_close(app);
                let _ = app.emit("tray://exit", ());
            }
        }
    }

    /// Hides the window if the tray shows the icon; `false` if it cannot be hidden. 🛑 Never from the
    /// main thread: it waits for it.
    pub fn hide(app: &AppHandle) -> bool {
        if !ACTIVE.load(Ordering::SeqCst) || !available() {
            return false;
        }
        let Some(w) = app.get_webview_window("main") else {
            return false;
        };
        let full = w.is_maximized().unwrap_or(false) || w.is_fullscreen().unwrap_or(false);
        leave_fullscreen(&w);
        let (done, wait) = std::sync::mpsc::channel();
        let h = app.clone();
        // All on the main thread: the window-state plugin keeps its lock while it asks the window,
        // and from another thread it could wait for the main one forever.
        let sent = app.run_on_main_thread(move || {
            let before = Before {
                position: if full { None } else { w.outer_position().ok() },
                state: window_state(&h),
            };
            let hidden = w.hide();
            if hidden.is_ok() {
                *hidden_window() = Some(before);
            }
            let _ = done.send(hidden);
        });
        match sent.and_then(|()| wait.recv().unwrap_or(Ok(()))) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("could not hide the window: {e}");
                false
            }
        }
    }

    /// Saves the window as it is now and gives its window-state file (`None` with a profile: without
    /// the plugin). 🛑 On the main thread.
    fn window_state(app: &AppHandle) -> Option<(PathBuf, Vec<u8>)> {
        if crate::net::profile::current().is_some() {
            return None;
        }
        app.save_window_state(crate::lifecycle::window_state_flags())
            .ok()?;
        let path = app.path().app_config_dir().ok()?.join(app.filename());
        let bytes = std::fs::read(&path).ok()?;
        Some((path, bytes))
    }

    /// The app ends (`RunEvent::Exit`, after the plugins): if the window was still hidden, what the
    /// window-state plugin has just written is not where it was, and the good one is put back.
    pub fn on_exit() {
        let Some((path, bytes)) = hidden_window().take().and_then(|b| b.state) else {
            return;
        };
        if let Err(e) = crate::store::blobs::write_atomic(&path, &bytes) {
            tracing::warn!(code = ?e.code, "could not keep the window position");
        }
    }

    /// On macOS a full screen window has its own space, which would stay there, black: it leaves
    /// it first (an animation, so it waits for it, at most 2 s).
    #[cfg(target_os = "macos")]
    fn leave_fullscreen(w: &WebviewWindow) {
        if !w.is_fullscreen().unwrap_or(false) || w.set_fullscreen(false).is_err() {
            return;
        }
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if !w.is_fullscreen().unwrap_or(false) {
                break;
            }
        }
        // The state changes a little before the animation ends.
        std::thread::sleep(std::time::Duration::from_millis(500));
    }

    #[cfg(not(target_os = "macos"))]
    fn leave_fullscreen(_: &WebviewWindow) {}

    /// Shows the window, above the others and with the focus.
    ///
    /// 🛑 On Linux not with `show` and `set_focus`: tao only queues the first one and drops the second
    /// if the window does not show yet, and it asks for the focus without a time. A window that comes
    /// back saying nothing newer than the one being used is one that steals the focus for the window
    /// manager, which leaves it behind. So it is presented with the time of the X server, which GTK
    /// also gives to the window when it maps it. (On Wayland there is no such time: the compositor
    /// decides.)
    #[cfg(target_os = "linux")]
    fn to_front(w: &WebviewWindow) {
        use gtk::prelude::*;
        let window = w.clone();
        let _ = w.run_on_main_thread(move || {
            let Ok(g) = window.gtk_window() else {
                return;
            };
            let now = g
                .window()
                .and_then(|x| x.downcast::<gdkx11::X11Window>().ok())
                .map_or(gtk::gdk::ffi::GDK_CURRENT_TIME as u32, |x| {
                    gdkx11::functions::x11_get_server_time(&x)
                });
            g.deiconify();
            // The first one shows it if it was hidden; the second one raises it and asks for the
            // focus (nothing changes if it already has it).
            g.present_with_time(now);
            g.present_with_time(now);
        });
    }

    #[cfg(not(target_os = "linux"))]
    fn to_front(w: &WebviewWindow) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }

    /// Brings the window back, as it was and to the front.
    pub fn show(app: &AppHandle) {
        let Some(w) = app.get_webview_window("main") else {
            return;
        };
        let position = hidden_window().take().and_then(|b| b.position);
        to_front(&w);
        if let Some(p) = position {
            let _ = w.set_position(p);
        }
    }

    /// Whether this desktop shows tray icons.
    #[cfg(not(target_os = "linux"))]
    pub fn available() -> bool {
        true
    }

    /// Whether this desktop shows tray icons: the library is there and somebody on the session bus
    /// is painting the indicators (the panel, or the GNOME extension).
    #[cfg(target_os = "linux")]
    pub fn available() -> bool {
        library_present() && host_present()
    }

    #[cfg(not(target_os = "linux"))]
    fn library_present() -> bool {
        true
    }

    /// The same names `libappindicator-sys` looks for, which panics without any of them.
    #[cfg(target_os = "linux")]
    fn library_present() -> bool {
        static PRESENT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *PRESENT.get_or_init(|| {
            ["libayatana-appindicator3.so.1", "libappindicator3.so.1"]
                .iter()
                .any(|name| {
                    // SAFETY: the same library the tray loads right afterwards; its
                    // initialization only registers GObject types.
                    unsafe { libloading::Library::new(name) }
                        // It stays loaded: GObject types cannot be unregistered.
                        .map(std::mem::forget)
                        .is_ok()
                })
        })
    }

    #[cfg(target_os = "linux")]
    fn host_present() -> bool {
        use gtk::gio;
        use gtk::glib::ToVariant;
        const WATCHER: &str = "org.kde.StatusNotifierWatcher";
        let answer =
            gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).and_then(|bus| {
                bus.call_sync(
                    Some(WATCHER),
                    "/StatusNotifierWatcher",
                    "org.freedesktop.DBus.Properties",
                    "Get",
                    Some(&(WATCHER, "IsStatusNotifierHostRegistered").to_variant()),
                    None,
                    gio::DBusCallFlags::NO_AUTO_START,
                    1000,
                    gio::Cancellable::NONE,
                )
            });
        match answer {
            Ok(v) => v
                .try_child_value(0)
                .and_then(|v| v.as_variant())
                .and_then(|v| v.get::<bool>())
                .unwrap_or(false),
            Err(e) => {
                tracing::info!("nobody shows tray icons: {e}");
                false
            }
        }
    }
}

/// On mobile there is no tray.
#[cfg(not(desktop))]
pub fn set(_: &AppHandle, _: Option<&TrayTexts>) -> tauri::Result<()> {
    Ok(())
}
#[cfg(not(desktop))]
pub fn set_colors(_: &AppHandle, _: &tapete_core::icon::IconColors) {}
#[cfg(not(desktop))]
pub fn hide(_: &AppHandle) -> bool {
    false
}
#[cfg(not(desktop))]
pub fn show(_: &AppHandle) {}
#[cfg(not(desktop))]
pub fn available() -> bool {
    false
}

#[cfg(all(test, desktop))]
mod tests {
    use super::*;

    #[test]
    fn every_entry_is_found_by_its_id_and_has_its_text() {
        let t = TrayTexts {
            open: "Open".into(),
            table: "Play".into(),
            library: "Library".into(),
            deck: "Deck".into(),
            design: "Design".into(),
            search: "Search".into(),
            exit: "Exit".into(),
        };
        let texts: Vec<&str> = Entry::ALL
            .into_iter()
            .map(|e| {
                assert_eq!(Entry::from_id(e.id()), Some(e));
                e.text(&t)
            })
            .collect();
        assert_eq!(
            texts,
            ["Open", "Play", "Library", "Deck", "Design", "Search", "Exit"]
        );
        assert_eq!(Entry::from_id("other"), None);
    }

    #[test]
    fn views_travel_with_the_names_of_the_screen() {
        let json = serde_json::to_string(&[
            TrayView::Table,
            TrayView::Library,
            TrayView::Deck,
            TrayView::Design,
            TrayView::Search,
        ])
        .unwrap();
        assert_eq!(json, r#"["table","library","deck","design","search"]"#);
    }
}
