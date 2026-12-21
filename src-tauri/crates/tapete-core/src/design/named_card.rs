//! **A card of which only the name is known** (one that is not released yet, on the game table):
//! its frame is empty, so the name also goes large where the art would be. It is all there is to
//! tell one from another when they are seen small.

use image::RgbaImage;

use super::paint::paint_text_box;
use super::render::{from_pixmap, to_pixmap, Engine};
use super::symbols::Symbols;
use super::text::{plain, typeset_rules, Spacing, TextAlign, TextStyle};

/// Where the name goes, in fractions of the card: left, top, width and height.
const AREA: [f32; 4] = [0.08, 0.15, 0.84, 0.54];
/// The largest and the smallest letter, in fractions of the card's width.
const LARGEST: f32 = 0.16;
const SMALLEST: f32 = 0.05;
const STEP: f32 = 0.005;

/// Writes the name, centered and as large as it fits.
pub fn write_large_name(m: &mut Engine, img: &mut RgbaImage, name: &str) {
    let Some(mut px) = to_pixmap(img) else { return };
    let (w, h) = (img.width() as f32, img.height() as f32);
    let [x, y, width, height] = [AREA[0] * w, AREA[1] * h, AREA[2] * w, AREA[3] * h];
    let paragraphs = [plain(name.trim())];
    let mut size = LARGEST * w;
    let text = loop {
        let style = TextStyle {
            family: "Spectral".into(),
            weight: 700.0,
            size,
            line_spacing: 1.05,
            color: [255, 255, 255, 235],
            align: TextAlign::Center,
            small_caps: false,
            highlight: None,
            ability: None,
        };
        let t = typeset_rules(
            &mut m.m,
            &mut m.fonts,
            &paragraphs,
            &[],
            &style,
            width,
            Spacing::default(),
        );
        // A long word is not cut: the letter shrinks until it fits.
        let fits = t.height <= height && t.blocks.iter().all(|(b, _)| b.width <= width);
        if fits || size <= SMALLEST * w {
            break t;
        }
        size -= STEP * w;
    };
    let top = y + ((height - text.height) / 2.0).max(0.0);
    paint_text_box(
        &mut px.as_mut(),
        &text,
        x,
        top,
        width,
        [255, 255, 255, 255],
        &Symbols::default(),
    );
    *img = from_pixmap(&px);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The box of what is written on a plain card: left, top, right and bottom.
    fn written(name: &str) -> [u32; 4] {
        let mut m = Engine::factory_default().unwrap();
        let plain_card = RgbaImage::from_pixel(250, 350, image::Rgba([20, 20, 20, 255]));
        let mut img = plain_card.clone();
        write_large_name(&mut m, &mut img, name);
        let mut b = [u32::MAX, u32::MAX, 0, 0];
        for (x, y, p) in img.enumerate_pixels() {
            if p != plain_card.get_pixel(x, y) {
                b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            }
        }
        b
    }

    #[test]
    fn the_name_is_centered_and_never_leaves_its_area() {
        for name in [
            "Marea",
            "Xalora, Reina de las Sirenas",
            "Donaudampfschifffahrtsgesellschaft",
            "Our Market Research Shows That Players Like Really Long Card Names So We Made this Card",
        ] {
            let [left, top, right, bottom] = written(name);
            assert!(left >= 18 && right <= 232, "{name}: {left}..{right}");
            assert!(top >= 45 && bottom <= 245, "{name}: {top}..{bottom}");
            assert!((left + right).abs_diff(250) <= 12, "{name}: {left}..{right}");
        }
        let height = |[_, top, _, bottom]: [u32; 4]| bottom - top;
        assert!(
            height(written("Marea")) >= 20,
            "large enough to read it small"
        );
    }
}
