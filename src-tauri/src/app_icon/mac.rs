//! **macOS: the Dock and the Finder icon in the theme color.** A window icon does not exist on
//! macOS (`set_icon` does nothing there), so:
//!
//! - while the app runs, the Dock paints `NSApplication.applicationIconImage` (what Electron's
//!   `app.dock.setIcon` does); `nil` brings back the bundle's;
//! - so that the Dock (pinned), Launchpad and Finder show it with the app closed too, the bundle
//!   gets a custom icon with `NSWorkspace.setIcon:forFile:options:` (Finder's «Get Info» does the
//!   same: an `Icon\r` file at the root of the `.app`, outside `Contents`, and a bit in its
//!   `FinderInfo`); with the factory colors it is removed. An update replaces the bundle and
//!   loses it: it is set again at startup. Not done if the app runs from a read-only place (the
//!   disk image) or translocated by Gatekeeper (`/AppTranslocation/`), where it would be lost.
//!   The pinned Dock icon may keep the old one until the Dock reloads (it does not watch the
//!   bundle); while the app runs the Dock shows the new one anyway.

use std::path::{Path, PathBuf};

use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSImage, NSWorkspace, NSWorkspaceIconCreationOptions};
use objc2_foundation::{NSData, NSString};

/// The `.app` this executable is in (`…/Tapete.app/Contents/MacOS/<exe>`), if any.
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let app = exe.parent()?.parent()?.parent()?;
    app.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("app"))
        .then(|| app.to_path_buf())
}

/// Sets the icon (`png`: the color PNG; `None`: the factory one). Only on the main thread.
pub fn apply(mtm: MainThreadMarker, png: Option<&[u8]>, bundle: Option<&Path>) {
    let image = png.and_then(|bytes| {
        let data = NSData::with_bytes(bytes);
        NSImage::initWithData(NSImage::alloc(), &data)
    });
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: on the main thread (the marker proves it), with an image we own or `nil`.
    unsafe { app.setApplicationIconImage(image.as_deref()) };
    let Some(bundle) = bundle else { return };
    let path = bundle.to_string_lossy();
    if path.contains("/AppTranslocation/") {
        return;
    }
    let readonly = std::fs::metadata(bundle).map_or(true, |m| m.permissions().readonly());
    if readonly {
        return;
    }
    let ok = NSWorkspace::sharedWorkspace().setIcon_forFile_options(
        image.as_deref(),
        &NSString::from_str(&path),
        NSWorkspaceIconCreationOptions(0),
    );
    if !ok {
        tracing::warn!("could not set the app bundle icon");
    }
}
