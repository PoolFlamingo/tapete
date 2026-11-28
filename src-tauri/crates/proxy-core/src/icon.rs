//! **The Tapete logo in the theme's colors**: the same SVG as the app icon
//! (`src-tauri/icons/icono.svg`) with the felt and the card in the colors the screen
//! gives it (those of `<Logo>`: the theme's primary darkened as a gradient and the card
//! almost white), painted with resvg. The app sets it as the window icon and, on Linux,
//! in the user's icon theme (the app's `crate::app_icon`).

use image::RgbaImage;

/// The icon SVG, as is (the default colors, those of the Nature theme).
const SVG: &str = include_str!("../../../icons/icono.svg");

/// The logo's four colors (`[r, g, b]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconColors {
    /// Top of the felt gradient.
    pub light: [u8; 3],
    /// The middle of the gradient and the background.
    pub middle: [u8; 3],
    /// Bottom of the gradient.
    pub dark: [u8; 3],
    /// The hand and the card.
    pub shape: [u8; 3],
}

/// Those of the installed app's icon (those of `icono.svg`).
pub const FACTORY: IconColors = IconColors {
    light: [0x1f, 0x7a, 0x45],
    middle: [0x14, 0x53, 0x2d],
    dark: [0x0b, 0x3b, 0x1f],
    shape: [0xf0, 0xfd, 0xf4],
};

/// A `#rrggbb` (no alpha).
pub fn from_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// The SVG with `c`'s colors.
pub fn svg(c: &IconColors) -> String {
    let f = FACTORY;
    // First to placeholders and then to the colors: a new color equal to a default one is
    // not changed again.
    let pairs = [
        (f.light, c.light, "\u{1}claro"),
        (f.middle, c.middle, "\u{1}medio"),
        (f.dark, c.dark, "\u{1}oscuro"),
        (f.shape, c.shape, "\u{1}figura"),
    ];
    let mut s = SVG.to_string();
    for (from, _, mark) in pairs {
        s = s.replace(&hex(from), mark);
    }
    for (_, a, mark) in pairs {
        s = s.replace(mark, &hex(a));
    }
    s
}

/// The `side` × `side` px icon, unpremultiplied (as the PNG and the windows want it).
/// `None` if the SVG is not understood (it does not happen: it is ours).
pub fn paint(c: &IconColors, side: u32) -> Option<RgbaImage> {
    let tree = resvg::usvg::Tree::from_str(&svg(c), &resvg::usvg::Options::default()).ok()?;
    let mut canvas = tiny_skia::Pixmap::new(side, side)?;
    let scale = side as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut canvas.as_mut(),
    );
    let mut rgba = Vec::with_capacity((side * side * 4) as usize);
    for p in canvas.pixels() {
        let c = p.demultiply();
        rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    RgbaImage::from_raw(side, side, rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factory_is_the_usual_svg() {
        assert_eq!(svg(&FACTORY), SVG);
        // Each default color is in the SVG (if the icon changes, this warns).
        for c in [FACTORY.light, FACTORY.middle, FACTORY.dark, FACTORY.shape] {
            assert!(SVG.contains(&hex(c)), "{}", hex(c));
        }
    }

    #[test]
    fn paints_with_requested_colors() {
        let orange = IconColors {
            light: [0xc2, 0x41, 0x0c],
            middle: [0x9a, 0x34, 0x12],
            dark: [0x7c, 0x2d, 0x12],
            shape: [0xff, 0xf7, 0xed],
        };
        let s = svg(&orange);
        assert!(!s.contains("#14532d") && s.contains("#9a3412") && s.contains("#fff7ed"));
        let img = paint(&orange, 64).unwrap();
        assert_eq!(img.dimensions(), (64, 64));
        // In the bottom corner, the felt (opaque and orange, not green).
        let p = img.get_pixel(8, 56);
        assert_eq!(p[3], 255);
        assert!(p[0] > p[1], "{p:?}");
    }

    #[test]
    fn valid_and_invalid_hex() {
        assert_eq!(from_hex("#1f7a45"), Some([0x1f, 0x7a, 0x45]));
        assert_eq!(from_hex("1f7a45"), None);
        assert_eq!(from_hex("#1f7a4"), None);
        assert_eq!(from_hex("#zz7a45"), None);
    }
}
