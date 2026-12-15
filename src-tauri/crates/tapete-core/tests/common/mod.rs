//! What the golden tests share: sample art, emblem and symbols
//! (made here, nothing copyrighted) and image comparison.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use image::{Rgba, RgbaImage};
use tapete_core::design::pack::Pack;
use tapete_core::design::render::{Engine, ImageSource};
use tapete_core::design::symbols::Symbols;
use tapete_core::model::{FaceImage, ImageOrigin};

pub const WIDTH: u32 = 420;

pub struct Arts(pub HashMap<String, Arc<RgbaImage>>);

impl ImageSource for Arts {
    fn image(&self, blob: &str) -> Option<Arc<RgbaImage>> {
        self.0.get(blob).cloned()
    }
}

/// Sample "art": gradient with circles, always the same.
pub fn art(seed: u32) -> RgbaImage {
    RgbaImage::from_fn(600, 840, |x, y| {
        let (fx, fy) = (x as f32 / 600.0, y as f32 / 840.0);
        let s = seed as f32;
        let cx = 300.0 + 120.0 * (s * 1.7).sin();
        let cy = 380.0 + 90.0 * (s * 2.3).cos();
        let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
        let ring = if ((d / 40.0) as u32).is_multiple_of(2) {
            30.0
        } else {
            0.0
        };
        Rgba([
            (60.0 + 150.0 * fx + ring + s * 10.0) as u8,
            (40.0 + 120.0 * fy + ring) as u8,
            (120.0 + 90.0 * (1.0 - fx) * fy) as u8,
            255,
        ])
    })
}

/// A sample emblem: a blue oval with a shine.
pub fn emblem() -> RgbaImage {
    RgbaImage::from_fn(90, 60, |x, y| {
        let (dx, dy) = ((x as f32 - 45.0) / 44.0, (y as f32 - 30.0) / 28.0);
        if dx * dx + dy * dy <= 1.0 {
            Rgba([90, 160, 240, 255])
        } else {
            Rgba([0, 0, 0, 0])
        }
    })
}

/// Sample symbols drawn here: a colored circle and a different mark
/// per symbol (without text, which usvg does not paint without fonts).
pub fn symbols() -> Symbols {
    let mut s = Symbols::empty();
    let colors = [
        (
            "W",
            "#f8f6d8",
            "M50 20 L58 42 L80 50 L58 58 L50 80 L42 58 L20 50 L42 42 Z",
        ),
        (
            "U",
            "#aae0fa",
            "M50 18 C66 44 72 58 50 82 C28 58 34 44 50 18 Z",
        ),
        ("B", "#cbc2bf", "M30 35 H70 V65 H30 Z"),
        ("R", "#f9aa8f", "M50 20 L80 75 H20 Z"),
        (
            "G",
            "#9bd3ae",
            "M50 18 L74 50 L60 50 L74 80 H26 L40 50 L26 50 Z",
        ),
        ("C", "#cccccc", "M50 25 L75 50 L50 75 L25 50 Z"),
        (
            "T",
            "#cac5c0",
            "M30 30 C55 20 75 40 70 60 L80 60 L65 78 L52 60 L60 60 C62 45 50 35 30 40 Z",
        ),
        ("1", "#cac5c0", "M46 25 H56 V75 H46 Z"),
        (
            "2",
            "#cac5c0",
            "M35 30 H65 V50 H45 V65 H65 V75 H35 V45 H55 V40 H35 Z",
        ),
        (
            "3",
            "#cac5c0",
            "M35 25 H65 V75 H35 V65 H55 V55 H40 V45 H55 V35 H35 Z",
        ),
    ];
    for (c, background, mark) in colors {
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><circle cx="50" cy="50" r="48" fill="{background}"/><path d="{mark}" fill="#111111"/></svg>"##
        );
        s.load(c, svg.as_bytes()).unwrap();
    }
    s
}

pub fn img(blob: &str) -> FaceImage {
    FaceImage {
        blob: blob.into(),
        width: 1,
        height: 1,
        origin: ImageOrigin::Upload,
    }
}

/// Percentage of pixels with some channel more than 8/255 different.
pub fn difference(a: &RgbaImage, b: &RgbaImage) -> f64 {
    if a.dimensions() != b.dimensions() {
        return 100.0;
    }
    let distinct = a
        .pixels()
        .zip(b.pixels())
        .filter(|(p, q)| p.0.iter().zip(q.0.iter()).any(|(x, y)| x.abs_diff(*y) > 8))
        .count();
    distinct as f64 * 100.0 / (a.width() * a.height()) as f64
}

/// The pack from the `TAPETE_BALATRO` folder (without `source/`, `extras/` or
/// `golden/`) and the output folder (`TAPETE_SALIDA` or the temporary one).
pub fn pack_balatro() -> (PathBuf, PathBuf, Pack) {
    let base = PathBuf::from(std::env::var("TAPETE_BALATRO").expect("TAPETE_BALATRO"));
    let output = std::env::var("TAPETE_SALIDA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("balatro"));
    std::fs::create_dir_all(&output).unwrap();
    let mut files = std::collections::BTreeMap::new();
    let mut images = std::collections::BTreeMap::new();
    let mut stack = vec![base.clone()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            let rel = p
                .strip_prefix(&base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if p.is_dir() {
                if !["source", "extras", "golden"].contains(&rel.as_str()) {
                    stack.push(p);
                }
            } else if rel.ends_with(".png") {
                images.insert(rel, Arc::new(std::fs::read(&p).unwrap()));
            } else if rel.ends_with(".json") || rel.ends_with(".svg") {
                files.insert(rel, std::fs::read_to_string(&p).unwrap());
            }
        }
    }
    (base, output, Pack::load_with_images(files, images).unwrap())
}

pub fn balatro_engine(base: &std::path::Path) -> Engine {
    let mut engine = Engine::factory_default().unwrap();
    engine
        .fonts
        .load(std::fs::read(base.join("fonts/m6x11plus.ttf")).unwrap())
        .unwrap();
    engine
}
