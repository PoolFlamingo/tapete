//! **Mana symbols** and others (`{T}`, `{2/U}`, `{W/P}`…): the Scryfall
//! SVGs (`/symbology`), which the app downloads and stores. Here they are only
//! interpreted and painted.

use std::collections::HashMap;
use std::sync::Arc;

use image::RgbaImage;
use resvg::tiny_skia::{self, Paint, PathBuilder, PixmapMut, PixmapPaint, Transform};
use resvg::usvg;

use super::DesignError;

/// The loaded symbols, by their code without braces ("T", "2/U", "W/P"). Those
/// of a frame pack (`custom`) override Scryfall's.
#[derive(Default, Clone)]
pub struct Symbols {
    trees: Arc<HashMap<String, usvg::Tree>>,
    custom: Option<Arc<CustomSymbols>>,
}

/// The own symbols of a frame pack (the poker chips of the Balatro
/// pack): SVG or PNG per code. Those it does not bring, Scryfall's.
#[derive(Default)]
pub struct CustomSymbols {
    trees: HashMap<String, usvg::Tree>,
    images: HashMap<String, RgbaImage>,
    /// Pixel art: when rescaling, without smoothing.
    pixel: bool,
}

impl std::fmt::Debug for CustomSymbols {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut c: Vec<&String> = self.trees.keys().chain(self.images.keys()).collect();
        c.sort();
        f.debug_struct("CustomSymbols").field("codes", &c).finish()
    }
}

impl CustomSymbols {
    pub fn empty(pixel: bool) -> CustomSymbols {
        CustomSymbols {
            pixel,
            ..CustomSymbols::default()
        }
    }

    pub fn load_svg(&mut self, symbol: &str, svg: &[u8]) -> Result<(), DesignError> {
        let tree = usvg::Tree::from_data(svg, &usvg::Options::default())
            .map_err(|e| DesignError::InvalidSymbol(format!("{symbol}: {e}")))?;
        self.trees.insert(code(symbol), tree);
        Ok(())
    }

    pub fn load_png(&mut self, symbol: &str, png: &[u8]) -> Result<(), DesignError> {
        let img = image::load_from_memory(png)
            .map_err(|e| DesignError::InvalidSymbol(format!("{symbol}: {e}")))?
            .to_rgba8();
        self.images.insert(code(symbol), img);
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.trees.len() + self.images.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn has(&self, c: &str) -> bool {
        self.trees.contains_key(c) || self.images.contains_key(c)
    }

    fn paint(&self, c: &str, canvas: &mut PixmapMut, x: f32, y: f32, side: f32) -> bool {
        if let Some(tree) = self.trees.get(c) {
            paint_tree(tree, canvas, x, y, side);
            return true;
        }
        let Some(img) = self.images.get(c) else {
            return false;
        };
        // Without distortion, centered in the square.
        let scale = side / img.width().max(img.height()).max(1) as f32;
        let (w, h) = (
            (img.width() as f32 * scale).round().max(1.0) as u32,
            (img.height() as f32 * scale).round().max(1.0) as u32,
        );
        let filter = if !self.pixel {
            image::imageops::FilterType::Lanczos3
        } else if w >= img.width() {
            image::imageops::FilterType::Nearest
        } else {
            image::imageops::FilterType::Triangle
        };
        let sized = image::imageops::resize(img, w, h, filter);
        if let Some(p) = super::render::to_pixmap(&sized) {
            let dx = (side - w as f32) / 2.0;
            let dy = (side - h as f32) / 2.0;
            canvas.draw_pixmap(
                (x + dx).round() as i32,
                (y + dy).round() as i32,
                p.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        true
    }
}

fn paint_tree(tree: &usvg::Tree, canvas: &mut PixmapMut, x: f32, y: f32, side: f32) {
    let t = tree.size();
    let scale = side / t.width().max(t.height());
    let dx = (side - t.width() * scale) / 2.0;
    let dy = (side - t.height() * scale) / 2.0;
    resvg::render(
        tree,
        Transform::from_row(scale, 0.0, 0.0, scale, x + dx, y + dy),
        canvas,
    );
}

/// The footer icons went by Spanish codes up to 4.1: a text that names them still draws.
fn house(code: &str) -> &str {
    match code {
        "PINCEL" => "BRUSH",
        "ESTRELLA" => "STAR",
        other => other,
    }
}

/// The code of a symbol as it is stored: without braces and uppercase.
pub fn code(text: &str) -> String {
    text.trim_matches(|c| c == '{' || c == '}').to_uppercase()
}

impl Symbols {
    /// Without Scryfall symbols, only the footer's own icons (`{BRUSH}`
    /// and `{STAR}`), which go inside the app.
    pub fn empty() -> Symbols {
        let mut s = Symbols::default();
        for (c, svg) in [
            ("BRUSH", &include_bytes!("../../assets/icons/brush.svg")[..]),
            ("STAR", &include_bytes!("../../assets/icons/star.svg")[..]),
        ] {
            if let Ok(a) = usvg::Tree::from_data(svg, &usvg::Options::default()) {
                Arc::make_mut(&mut s.trees).insert(c.into(), a);
            }
        }
        s
    }

    /// The loaded Scryfall symbols (not counting the own icons).
    pub fn scryfall_count(&self) -> usize {
        self.trees.len().saturating_sub(2)
    }

    /// Loads a symbol. `symbol` can come with braces ("{T}") or without them.
    pub fn load(&mut self, symbol: &str, svg: &[u8]) -> Result<(), DesignError> {
        let tree = usvg::Tree::from_data(svg, &usvg::Options::default())
            .map_err(|e| DesignError::InvalidSymbol(format!("{symbol}: {e}")))?;
        Arc::make_mut(&mut self.trees).insert(code(symbol), tree);
        Ok(())
    }

    /// The same ones with a pack's own on top (without copying anything:
    /// everything is shared).
    pub fn with_custom(&self, own_ones: Arc<CustomSymbols>) -> Symbols {
        Symbols {
            trees: self.trees.clone(),
            custom: Some(own_ones),
        }
    }

    pub fn len(&self) -> usize {
        self.trees.len()
    }

    pub fn is_empty(&self) -> bool {
        self.trees.is_empty()
    }

    pub fn has(&self, symbol: &str) -> bool {
        let c = code(symbol);
        self.custom.as_ref().is_some_and(|p| p.has(&c)) || self.trees.contains_key(house(&c))
    }

    /// Paints the symbol inside the square `(x, y, side)`. If it is not
    /// loaded, paints a gray circle and returns `false` (the app warns).
    pub fn paint(&self, symbol: &str, canvas: &mut PixmapMut, x: f32, y: f32, side: f32) -> bool {
        let c = code(symbol);
        if let Some(p) = &self.custom {
            if p.paint(&c, canvas, x, y, side) {
                return true;
            }
        }
        let Some(tree) = self.trees.get(house(&c)) else {
            circle(
                canvas,
                x + side / 2.0,
                y + side / 2.0,
                side / 2.0,
                [150, 150, 150, 255],
            );
            return false;
        };
        paint_tree(tree, canvas, x, y, side);
        true
    }
}

/// The symbols of a cost, in order: `{2}{W}{U/B}` → `["2", "W", "U/B"]`.
pub fn sequence(cost: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut rest = cost;
    while let Some(i) = rest.find('{') {
        let Some(f) = rest[i..].find('}') else {
            break;
        };
        v.push(code(&rest[i..=i + f]));
        rest = &rest[i + f + 1..];
    }
    v
}

/// A filled circle (box painting uses it too).
pub fn circle(canvas: &mut PixmapMut, cx: f32, cy: f32, r: f32, color: super::Color) {
    let Some(path) = PathBuilder::from_circle(cx, cy, r) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color_rgba8(color[0], color[1], color[2], color[3]);
    paint.anti_alias = true;
    canvas.fill_path(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        Transform::identity(),
        None,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><circle cx="50" cy="50" r="50" fill="#ff0000"/></svg>"##;

    #[test]
    fn pack_symbols_override_scryfall() {
        let mut base = Symbols::empty();
        base.load("{W}", SVG).unwrap();
        base.load("{U}", SVG).unwrap();
        // A 2×2 green chip for W, in pixel art.
        let green = image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 200, 0, 255]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(green)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let mut own_ones = CustomSymbols::empty(true);
        own_ones.load_png("W", &png).unwrap();
        let s = base.with_custom(Arc::new(own_ones));
        let color = |code: &str| {
            let mut px = tiny_skia::Pixmap::new(20, 20).unwrap();
            assert!(s.paint(code, &mut px.as_mut(), 0.0, 0.0, 20.0));
            let c = px.pixel(10, 10).unwrap();
            (c.red(), c.green())
        };
        assert_eq!(color("W"), (0, 200));
        // The pack does not bring U: Scryfall's (red).
        assert_eq!(color("U"), (255, 0));
        assert!(s.has("W") && s.has("U"));
        // The base does not change.
        assert!(base.custom.is_none());
    }

    #[test]
    fn loads_and_paints() {
        let mut s = Symbols::empty();
        assert!(s.has("BRUSH") && s.has("STAR"));
        assert!(s.has("PINCEL") && s.has("ESTRELLA"));
        assert_eq!(s.scryfall_count(), 0);
        s.load("{T}", SVG).unwrap();
        assert!(s.has("t"));
        assert!(s.has("{T}"));
        let mut p = tiny_skia::Pixmap::new(20, 20).unwrap();
        assert!(s.paint("T", &mut p.as_mut(), 0.0, 0.0, 20.0));
        assert_eq!(p.pixel(10, 10).unwrap().red(), 255);
        // The missing one comes out gray and is reported.
        assert!(!s.paint("Q", &mut p.as_mut(), 0.0, 0.0, 20.0));
        assert!(s.load("X", b"<nada").is_err());
        assert_eq!(sequence("{2}{W}{u/b}{G/P}"), ["2", "W", "U/B", "G/P"]);
        assert!(sequence("").is_empty());
    }
}
