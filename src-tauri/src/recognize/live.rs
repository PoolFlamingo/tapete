//! **El escáner en vivo** (Android): reconocer cartas sin pulsar nada, como
//! ManaBox, sin calentar el móvil y sin contar dos veces la misma carta.
//!
//! Kotlin (`EscanerCartas.kt`) pone la cámara detrás de la vista web y manda
//! fotogramas por JNI (`Nativo.fotograma`), pero solo si Rust los quiere
//! (`Nativo.quiere`): hay **un hueco de un fotograma** y un hilo que lo vacía.
//! Por cada uno se busca la carta (`foto::detectar`, unos milisegundos) y se
//! le manda a la pantalla dónde está; cuando la carta se queda quieta
//! (`Seguimiento`) se endereza y se lee entera (OCR, nombre, impresión). Lo
//! reconocido va por el canal de la pantalla. La misma carta no se vuelve a
//! mandar hasta que sale del encuadre.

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

/// Fotogramas seguidos con la carta quieta antes de leerla.
const STABLE_FRAMES: u32 = 2;
/// Cuánto se puede mover la carta (en proporción a la diagonal del
/// fotograma) y seguir «quieta».
const STILL_TOLERANCE: f32 = 0.02;
/// Un salto mayor que este es otra carta (o se movió mucho): se puede leer
/// otra vez.
const JUMP_THRESHOLD: f32 = 0.15;
/// Fotogramas seguidos sin carta para darla por ida (y poder contarla otra vez).
const EXIT_FRAMES: u32 = 6;
/// Fotogramas que se espera tras una lectura sin resultado.
const RETRY_FRAMES: u32 = 3;
/// Por debajo de esta nitidez (`foto::nitidez`) la carta está movida o
/// desenfocada y no se lee.
const MIN_SHARPNESS: f32 = 20.0;

/// Lo que el escáner le cuenta a la pantalla.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export)]
pub enum ScannerState {
    /// Un fotograma: dónde está la carta (en fracciones del fotograma, ya
    /// derecho), su medida (para encajarlo en la vista previa) y si se está
    /// leyendo.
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
    /// Una carta nueva.
    #[serde(rename = "reconocida")]
    Recognized {
        #[serde(rename = "reconocida")]
        recognized: Box<RecognizedCard>,
    },
    /// No se pudo leer (sin red para Scryfall, por ejemplo); se sigue.
    #[serde(rename = "fallo")]
    Failure { error: AppError },
}

/// Qué hacer con un fotograma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanStep {
    Nothing,
    Read,
}

/// Cuándo leer y cuándo una carta es nueva. Sin cámara ni OCR: se prueba con
/// secuencias de esquinas.
#[derive(Debug, Default)]
pub struct Tracking {
    previous: Option<Corners>,
    stable_count: u32,
    empty_count: u32,
    /// La última carta reconocida mientras no salga del encuadre.
    in_view: Option<String>,
    /// La carta que hay ahora ya se leyó: no se relee hasta que salga o cambie.
    was_read: bool,
    wait: u32,
}

/// Lo que se ha movido la carta: la media de lo que se movió cada esquina.
fn displacement(a: &Corners, b: &Corners) -> f32 {
    a.iter().zip(b).map(|(p, q)| p.distance(*q)).sum::<f32>() / 4.0
}

impl Tracking {
    /// Un fotograma nuevo con la carta en `esquinas` (o sin carta).
    /// `diagonal`: la del fotograma, en las mismas unidades.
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

    /// El resultado de leer: `true` si es una carta nueva que hay que mandar.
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

    /// La carta estaba movida: se espera un fotograma.
    pub fn report_blurry(&mut self) {
        self.wait = 1;
    }
}

/// Un fotograma de la cámara: RGBA seguido, sin relleno entre filas, y lo
/// que hay que girarlo (en el sentido del reloj) para que quede derecho.
pub struct Frame {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub rotation: u32,
}

/// Lo que comparten el hilo de trabajo y la entrada de JNI.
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

/// ¿Quiere Rust un fotograma ahora? (Así Kotlin no copia los que se tirarían.)
pub fn wants_frame() -> bool {
    active_scanner().is_some_and(|c| {
        !c.busy.load(Ordering::SeqCst) && c.frame_slot.lock().map(|h| h.is_none()).unwrap_or(false)
    })
}

/// Deja un fotograma en el hueco (pisa al que no se haya cogido). `false` si
/// el escáner no está abierto.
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

/// El fotograma como imagen, ya derecho.
fn to_image(f: Frame) -> Option<RgbaImage> {
    let img = RgbaImage::from_raw(f.width, f.height, f.rgba)?;
    Some(match f.rotation % 360 {
        90 => image::imageops::rotate90(&img),
        180 => image::imageops::rotate180(&img),
        270 => image::imageops::rotate270(&img),
        _ => img,
    })
}

/// Espera el siguiente fotograma (o `None` si hay que parar).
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

/// Empieza a atender fotogramas (antes de abrir la cámara). Si ya había un
/// escáner abierto, lo para.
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

/// Deja de atender fotogramas (el hilo acaba al terminar el que tenga entre manos).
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

/// `Nativo.quiere()`: ¿mando un fotograma?
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_estigio_proxybuilder_extra_Nativo_quiere<'l>(
    _env: jni::JNIEnv<'l>,
    _class: jni::objects::JClass<'l>,
) -> jni::sys::jboolean {
    let r = std::panic::catch_unwind(wants_frame).unwrap_or(false);
    u8::from(r)
}

/// `Nativo.fotograma(rgba, ancho, alto, giro)`: un fotograma de la cámara.
/// `true` si se cogió.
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

    /// Lo que pasa con una secuencia: `Some(x)` = la carta desplazada `x` px.
    fn steps(s: &mut Tracking, sequence: &[Option<f32>]) -> Vec<ScanStep> {
        sequence
            .iter()
            .map(|x| s.step(x.map(sample_card).as_ref(), DIAGONAL))
            .collect()
    }

    #[test]
    fn reads_when_card_is_still() {
        let mut s = Tracking::default();
        // Entra moviéndose, luego se queda quieta.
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
        // Un hueco corto (un parpadeo de la detección) no la da por ida.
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
        // Un salto grande: otra carta (sin salir del todo del encuadre).
        let v = steps(&mut s, &[Some(400.0), Some(400.0)]);
        assert_eq!(v[1], ScanStep::Read);
        assert!(s.report_read(Some("shock".into())));
        // Y si la de antes vuelve igual de rápido, también cuenta.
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
        let img = to_image(f).expect("imagen");
        assert_eq!((img.width(), img.height()), (2, 3));
    }
}
