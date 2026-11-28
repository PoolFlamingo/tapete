//! **The live scanner** (Android): recognizing cards without pressing anything, like ManaBox,
//! without heating the phone and without counting the same card twice.
//!
//! Kotlin (`EscanerCartas.kt`) puts the camera behind the web view and sends frames through JNI
//! (`Nativo.fotograma`), but only if Rust wants them (`Nativo.quiere`): there is **a slot for one
//! frame** and a thread that empties it. For each one the card is looked for (`photo::detect`, a
//! few milliseconds) and the frontend is told where it is; when the card stays still (`Tracking`)
//! it is rectified and read whole (OCR, name, printing). What is recognized goes through the
//! frontend channel. The same card is not sent again until it leaves the frame.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use image::RgbaImage;
use proxy_core::photo::{self, Corners, Point};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};
use ts_rs::TS;

use super::RecognizedCard;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;

/// Consecutive frames with the card still before reading it.
const STABLE_FRAMES: u32 = 2;
/// How much the card may move (in proportion to the frame diagonal) and still be "still".
const STILL_TOLERANCE: f32 = 0.02;
/// A jump bigger than this is another card (or it moved a lot): it can be read again.
const JUMP_THRESHOLD: f32 = 0.15;
/// Consecutive frames without a card to consider it gone (and be able to count it again).
const EXIT_FRAMES: u32 = 6;
/// Frames waited after a reading without a result.
const RETRY_FRAMES: u32 = 3;
/// Below this sharpness (`photo::sharpness`) the card is shaky or out of focus and is not read.
const MIN_SHARPNESS: f32 = 20.0;

/// What the scanner tells the frontend.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export)]
pub enum ScannerState {
    /// A frame: where the card is (in fractions of the frame, already upright), its size (to fit it
    /// in the preview) and whether it is being read.
    #[serde(rename = "viendo")]
    Watching {
        #[serde(rename = "esquinas")]
        corners: Option<[Point; 4]>,
        #[serde(rename = "ancho")]
        width: u32,
        #[serde(rename = "alto")]
        height: u32,
        #[serde(rename = "leyendo")]
        is_reading: bool,
    },
    /// A new card.
    #[serde(rename = "reconocida")]
    Recognized {
        #[serde(rename = "reconocida")]
        recognized: Box<RecognizedCard>,
    },
    /// It could not be read (no network for Scryfall, for example); it goes on.
    #[serde(rename = "fallo")]
    Failure { error: AppError },
}

/// What to do with a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanStep {
    Nothing,
    Read,
}

/// When to read and when a card is new. Without camera or OCR: it is tested with sequences of
/// corners.
#[derive(Debug, Default)]
pub struct Tracking {
    previous: Option<Corners>,
    stable_count: u32,
    empty_count: u32,
    /// The last recognized card while it does not leave the frame.
    in_view: Option<String>,
    /// The card there is now has already been read: it is not read again until it leaves or
    /// changes.
    was_read: bool,
    wait: u32,
}

/// How much the card has moved: the average of how much each corner moved.
fn displacement(a: &Corners, b: &Corners) -> f32 {
    a.iter().zip(b).map(|(p, q)| p.distance(*q)).sum::<f32>() / 4.0
}

impl Tracking {
    /// A new frame with the card at `corners` (or without a card). `diagonal`: that of the frame,
    /// in the same units.
    pub fn step(&mut self, corners: Option<&Corners>, diagonal: f32) -> ScanStep {
        let Some(e) = corners else {
            self.empty_count += 1;
            self.stable_count = 0;
            self.previous = None;
            if self.empty_count >= EXIT_FRAMES {
                self.in_view = None;
                self.was_read = false;
            }
            return ScanStep::Nothing;
        };
        self.empty_count = 0;
        let moved = self
            .previous
            .map(|a| displacement(&a, e) / diagonal.max(1.0));
        match moved {
            Some(m) if m < STILL_TOLERANCE => self.stable_count += 1,
            Some(m) if m > JUMP_THRESHOLD => {
                self.stable_count = 1;
                self.was_read = false;
            }
            _ => self.stable_count = 1,
        }
        self.previous = Some(*e);
        if self.wait > 0 {
            self.wait -= 1;
            return ScanStep::Nothing;
        }
        if self.was_read || self.stable_count < STABLE_FRAMES {
            return ScanStep::Nothing;
        }
        ScanStep::Read
    }

    /// The result of reading: `true` if it is a new card that has to be sent.
    pub fn report_read(&mut self, best: Option<String>) -> bool {
        let Some(id) = best else {
            self.wait = RETRY_FRAMES;
            return false;
        };
        self.was_read = true;
        if self.in_view.as_deref() == Some(id.as_str()) {
            return false;
        }
        self.in_view = Some(id);
        true
    }

    /// The card was shaky: wait one frame.
    pub fn report_blurry(&mut self) {
        self.wait = 1;
    }
}

/// A camera frame: contiguous RGBA, without padding between rows, and how much it has to be rotated
/// (clockwise) to be upright.
pub struct Frame {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub rotation: u32,
}

/// What the worker thread and the JNI entry point share.
struct ScannerShared {
    frame_slot: Mutex<Option<Frame>>,
    available: Condvar,
    stop: AtomicBool,
    busy: AtomicBool,
}

static ACTIVE: Mutex<Option<Arc<ScannerShared>>> = Mutex::new(None);

fn active_scanner() -> Option<Arc<ScannerShared>> {
    match ACTIVE.lock() {
        Ok(g) => g.clone(),
        Err(e) => e.into_inner().clone(),
    }
}

/// Does Rust want a frame now? (So Kotlin does not copy the ones that would be thrown away.)
pub fn wants_frame() -> bool {
    active_scanner().is_some_and(|c| {
        !c.busy.load(Ordering::SeqCst) && c.frame_slot.lock().map(|h| h.is_none()).unwrap_or(false)
    })
}

/// Leaves a frame in the slot (overwrites one that has not been taken). `false` if the scanner is
/// not open.
pub fn deliver(f: Frame) -> bool {
    let Some(c) = active_scanner() else {
        return false;
    };
    match c.frame_slot.lock() {
        Ok(mut h) => *h = Some(f),
        Err(_) => return false,
    }
    c.available.notify_one();
    true
}

/// The frame as an image, already upright.
fn to_image(f: Frame) -> Option<RgbaImage> {
    let img = RgbaImage::from_raw(f.width, f.height, f.rgba)?;
    Some(match f.rotation % 360 {
        90 => image::imageops::rotate90(&img),
        180 => image::imageops::rotate180(&img),
        270 => image::imageops::rotate270(&img),
        _ => img,
    })
}

/// Waits for the next frame (or `None` if it has to stop).
fn next_frame(c: &ScannerShared) -> Option<Frame> {
    let mut h = c.frame_slot.lock().ok()?;
    loop {
        if c.stop.load(Ordering::SeqCst) {
            return None;
        }
        if let Some(f) = h.take() {
            return Some(f);
        }
        h = c
            .available
            .wait_timeout(h, Duration::from_millis(500))
            .ok()?
            .0;
    }
}

fn work_loop(app: AppHandle, c: Arc<ScannerShared>, channel: Channel<ScannerState>) {
    let mut tracking = Tracking::default();
    while let Some(f) = next_frame(&c) {
        c.busy.store(true, Ordering::SeqCst);
        if let Some(img) = to_image(f) {
            process(&app, &channel, &mut tracking, &img);
        }
        c.busy.store(false, Ordering::SeqCst);
    }
}

fn process(
    app: &AppHandle,
    channel: &Channel<ScannerState>,
    tracker: &mut Tracking,
    img: &RgbaImage,
) {
    let (w, h) = (img.width(), img.height());
    let corners = photo::detect(img);
    let diagonal = ((w * w + h * h) as f32).sqrt();
    let step = tracker.step(corners.as_ref(), diagonal);
    let fractions = corners.map(|e| {
        e.map(|p| Point {
            x: p.x / w as f32,
            y: p.y / h as f32,
        })
    });
    let _ = channel.send(ScannerState::Watching {
        corners: fractions,
        width: w,
        height: h,
        is_reading: step == ScanStep::Read,
    });
    let (ScanStep::Read, Some(e)) = (step, corners) else {
        return;
    };
    let Some(card) = photo::rectify(img, &e) else {
        return;
    };
    if photo::sharpness(&card) < MIN_SHARPNESS {
        tracker.report_blurry();
        return;
    }
    let state = app.state::<AppState>();
    match tauri::async_runtime::block_on(super::recognize_rectified(&state, fractions, card)) {
        Ok(r) => {
            if tracker.report_read(r.best.clone()) {
                let _ = channel.send(ScannerState::Recognized {
                    recognized: Box::new(r),
                });
            }
        }
        Err(error) => {
            tracker.report_read(None);
            let _ = channel.send(ScannerState::Failure { error });
        }
    }
}

/// Starts handling frames (before opening the camera). If a scanner was already open, it stops it.
pub fn start(app: &AppHandle, channel: Channel<ScannerState>) -> AppResult<()> {
    stop();
    let c = Arc::new(ScannerShared {
        frame_slot: Mutex::new(None),
        available: Condvar::new(),
        stop: AtomicBool::new(false),
        busy: AtomicBool::new(false),
    });
    match ACTIVE.lock() {
        Ok(mut g) => *g = Some(c.clone()),
        Err(_) => return Err(AppError::new(ErrorCode::Internal).with("detalle", "escáner")),
    }
    let app = app.clone();
    std::thread::Builder::new()
        .name("escaner-cartas".into())
        .spawn(move || work_loop(app, c, channel))
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e.to_string()))?;
    Ok(())
}

/// Stops handling frames (the thread ends when it finishes the one it has in hand).
pub fn stop() {
    let old = match ACTIVE.lock() {
        Ok(mut g) => g.take(),
        Err(e) => e.into_inner().take(),
    };
    if let Some(c) = old {
        c.stop.store(true, Ordering::SeqCst);
        c.available.notify_all();
    }
}

/// `Nativo.quiere()`: do I send a frame?
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_estigio_proxybuilder_extra_Nativo_quiere<'l>(
    _env: jni::JNIEnv<'l>,
    _class: jni::objects::JClass<'l>,
) -> jni::sys::jboolean {
    let r = std::panic::catch_unwind(wants_frame).unwrap_or(false);
    u8::from(r)
}

/// `Nativo.fotograma(rgba, ancho, alto, giro)`: a camera frame. `true` if it was taken.
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_estigio_proxybuilder_extra_Nativo_fotograma<'l>(
    env: jni::JNIEnv<'l>,
    _class: jni::objects::JClass<'l>,
    rgba: jni::objects::JByteArray<'l>,
    width: jni::sys::jint,
    height: jni::sys::jint,
    rotation: jni::sys::jint,
) -> jni::sys::jboolean {
    let Ok(bytes) = env.convert_byte_array(&rgba) else {
        return 0;
    };
    let (Ok(width), Ok(height), Ok(rotation)) = (
        u32::try_from(width),
        u32::try_from(height),
        u32::try_from(rotation),
    ) else {
        return 0;
    };
    if bytes.len() != (width as usize) * (height as usize) * 4 {
        return 0;
    }
    let r = std::panic::catch_unwind(move || {
        deliver(Frame {
            rgba: bytes,
            width,
            height,
            rotation,
        })
    });
    u8::from(r.unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIAGONAL: f32 = 1000.0;

    fn sample_card(x: f32) -> Corners {
        [(0.0, 0.0), (300.0, 0.0), (300.0, 420.0), (0.0, 420.0)]
            .map(|(a, b)| Point { x: a + x, y: b })
    }

    /// What happens with a sequence: `Some(x)` = the card offset by `x` px.
    fn steps(s: &mut Tracking, sequence: &[Option<f32>]) -> Vec<ScanStep> {
        sequence
            .iter()
            .map(|x| s.step(x.map(sample_card).as_ref(), DIAGONAL))
            .collect()
    }

    #[test]
    fn reads_when_card_is_still() {
        let mut s = Tracking::default();
        // It comes in moving, then stays still.
        let v = steps(&mut s, &[Some(0.0), Some(60.0), Some(61.0), Some(62.0)]);
        assert_eq!(
            v,
            vec![
                ScanStep::Nothing,
                ScanStep::Nothing,
                ScanStep::Read,
                ScanStep::Read
            ]
        );
    }

    #[test]
    fn read_card_is_not_reread_while_in_view() {
        let mut s = Tracking::default();
        steps(&mut s, &[Some(0.0), Some(0.0)]);
        assert!(s.report_read(Some("bolt".into())));
        let v = steps(&mut s, &[Some(0.0); 20]);
        assert!(v.iter().all(|p| *p == ScanStep::Nothing));
        // A short gap (a flicker of the detection) does not consider it gone.
        steps(&mut s, &[None, None, Some(0.0), Some(0.0)]);
        assert_eq!(s.in_view.as_deref(), Some("bolt"));
    }

    #[test]
    fn same_card_counts_again_after_leaving() {
        let mut s = Tracking::default();
        steps(&mut s, &[Some(0.0), Some(0.0)]);
        assert!(s.report_read(Some("bolt".into())));
        steps(&mut s, &[None; EXIT_FRAMES as usize]);
        let v = steps(&mut s, &[Some(0.0), Some(0.0)]);
        assert_eq!(v[1], ScanStep::Read);
        assert!(s.report_read(Some("bolt".into())));
    }

    #[test]
    fn another_card_in_place_is_read() {
        let mut s = Tracking::default();
        steps(&mut s, &[Some(0.0), Some(0.0)]);
        assert!(s.report_read(Some("bolt".into())));
        // A big jump: another card (without fully leaving the frame).
        let v = steps(&mut s, &[Some(400.0), Some(400.0)]);
        assert_eq!(v[1], ScanStep::Read);
        assert!(s.report_read(Some("shock".into())));
        // And if the previous one comes back just as fast, it counts too.
        steps(&mut s, &[Some(0.0), Some(0.0)]);
        assert!(s.report_read(Some("bolt".into())));
    }

    #[test]
    fn same_name_after_jump_is_not_repeated() {
        let mut s = Tracking::default();
        steps(&mut s, &[Some(0.0), Some(0.0)]);
        assert!(s.report_read(Some("bolt".into())));
        steps(&mut s, &[Some(400.0), Some(400.0)]);
        assert!(!s.report_read(Some("bolt".into())));
    }

    #[test]
    fn no_result_waits_frames_before_retry() {
        let mut s = Tracking::default();
        steps(&mut s, &[Some(0.0), Some(0.0)]);
        assert!(!s.report_read(None));
        let v = steps(&mut s, &[Some(0.0); (RETRY_FRAMES + 1) as usize]);
        assert_eq!(v.iter().filter(|p| **p == ScanStep::Read).count(), 1);
        assert_eq!(v.last(), Some(&ScanStep::Read));
    }

    #[test]
    fn no_frames_wanted_without_scanner() {
        stop();
        assert!(!wants_frame());
        assert!(!deliver(Frame {
            rgba: vec![0; 4],
            width: 1,
            height: 1,
            rotation: 0,
        }));
    }

    #[test]
    fn rotation_straightens_frame() {
        let f = Frame {
            rgba: vec![0; 4 * 6],
            width: 3,
            height: 2,
            rotation: 90,
        };
        let img = to_image(f).expect("image");
        assert_eq!((img.width(), img.height()), (2, 3));
    }
}
