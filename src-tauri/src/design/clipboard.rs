//! **The clipboard image**, read from Rust: WebKitGTK does not let the web view use
//! `navigator.clipboard.read()` ("The request is not allowed by the user agent…"). On Linux it is
//! requested from the GTK clipboard (that of our own window, which works the same on X11 and on
//! Wayland); on Windows and macOS, with arboard; on mobile it cannot be done (Tauri only gives text
//! on Android).

use image::RgbaImage;
use tauri::AppHandle;

use crate::error::{AppError, AppResult, ErrorCode};

#[cfg(not(mobile))]
fn failure(e: impl ToString) -> AppError {
    AppError::new(ErrorCode::Internal).with("detalle", e)
}

/// The image in the clipboard, if any; `None` if there is none.
#[cfg(target_os = "linux")]
pub async fn image(app: &AppHandle) -> AppResult<Option<RgbaImage>> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    // GTK is only touched on the main thread. `request_image` does not block: GTK calls back when
    // the clipboard owner has delivered the image.
    app.run_on_main_thread(move || {
        gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).request_image(move |_, p| {
            let _ = tx.send(p.and_then(rgba));
        });
    })
    .map_err(failure)?;
    rx.await.map_err(failure)
}

/// Copies the pixels of a `Pixbuf` (8-bit RGB or RGBA, rows with padding).
#[cfg(target_os = "linux")]
fn rgba(p: &gtk::gdk_pixbuf::Pixbuf) -> Option<RgbaImage> {
    let n = usize::try_from(p.n_channels()).ok()?;
    if p.bits_per_sample() != 8 || !(3..=4).contains(&n) {
        return None;
    }
    let (w, h) = (
        u32::try_from(p.width()).ok()?,
        u32::try_from(p.height()).ok()?,
    );
    let stride = usize::try_from(p.rowstride()).ok()?;
    let width = w as usize * n;
    let bytes = p.read_pixel_bytes();
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h as usize {
        let row = bytes.get(y * stride..y * stride + width)?;
        for px in row.chunks_exact(n) {
            out.extend_from_slice(&px[..3]);
            out.push(px.get(3).copied().unwrap_or(255));
        }
    }
    RgbaImage::from_raw(w, h, out)
}

/// The image in the clipboard, if any; `None` if there is none.
#[cfg(any(target_os = "windows", target_os = "macos"))]
pub async fn image(_app: &AppHandle) -> AppResult<Option<RgbaImage>> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut cb = arboard::Clipboard::new().map_err(failure)?;
        match cb.get_image() {
            Ok(i) => Ok(RgbaImage::from_raw(
                u32::try_from(i.width).map_err(failure)?,
                u32::try_from(i.height).map_err(failure)?,
                i.bytes.into_owned(),
            )),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(e) => Err(failure(e)),
        }
    })
    .await
    .map_err(failure)?
}

/// The image in the clipboard: it cannot be read on mobile.
#[cfg(mobile)]
pub async fn image(_app: &AppHandle) -> AppResult<Option<RgbaImage>> {
    Err(AppError::new(ErrorCode::Unsupported))
}
