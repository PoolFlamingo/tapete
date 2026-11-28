//! **Color emoji.** The house emoji font (Noto Color Emoji, COLRv1)
//! brings each emoji as color layers. `skrifa` walks them with a
//! `ColorPainter` and here they are painted with `tiny-skia`, one by one, with the same
//! geometry as the rest of the text: solid colors, linear, radial and
//! conic gradients (almost all of Noto's have a gradient) and layers with
//! their blend mode.

use skrifa::color::{
    Brush, ColorPainter, ColorPalettes, ColorStop, CompositeMode, Extend, Transform as Matrix,
};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::types::BoundingBox;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use tiny_skia::{
    BlendMode, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, PixmapMut,
    PixmapPaint, Point, RadialGradient, Rect, Shader, SpreadMode, SweepGradient, Transform,
};

use super::Color;
use crate::design::render::EMOJI_FONT;

/// Whether the house emoji font has this character (and it is not one of those
/// that any text font has, below U+2190): what would be painted
/// with it. It is used for a render's fingerprint (`effective::fingerprint`).
pub fn is_emoji(c: char) -> bool {
    static FONT: std::sync::OnceLock<Option<FontRef<'static>>> = std::sync::OnceLock::new();
    u32::from(c) >= 0x2190
        && FONT
            .get_or_init(|| FontRef::new(EMOJI_FONT).ok())
            .as_ref()
            .is_some_and(|f| f.charmap().map(c).is_some())
}

/// `palette_index` of "the text color".
const FOREGROUND: u16 = 0xFFFF;

/// An outline in font units (with y pointing up).
struct Outline(PathBuilder);

impl OutlinePen for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0.quad_to(cx0, cy0, x, y);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.cubic_to(cx0, cy0, cx1, cy1, x, y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

enum Clip {
    /// The outline of a glyph with the transform there was when clipping:
    /// the brush may bring its own afterwards (Noto's gradients have
    /// one), which does not move the outline.
    Glyph(Path, Transform),
    FullBox,
}

struct GlyphPainter<'a, 'b, 'f> {
    canvas: &'a mut PixmapMut<'b>,
    font: &'a FontRef<'f>,
    palette: &'a [skrifa::color::Color],
    /// From the glyph (font units, y pointing up) to pixels.
    base: Transform,
    transforms: Vec<Transform>,
    clips: Vec<Clip>,
    /// Text color, for `palette_index` 0xFFFF.
    text: Color,
    /// If asked for, everything is painted in this color (shadows).
    forced: Option<Color>,
    /// The open layers (`push_layer`), the size of the canvas, with the mode
    /// they are blended with when closed. Painting goes into the last one.
    layers: Vec<(Pixmap, CompositeMode)>,
}

impl GlyphPainter<'_, '_, '_> {
    fn current(&self) -> Transform {
        self.transforms
            .iter()
            .fold(self.base, |t, c| t.pre_concat(*c))
    }

    fn color(&self, index: u16, opacity_value: f32) -> Color {
        let [r, g, b, a] = if let Some(c) = self.forced {
            c
        } else if index == FOREGROUND {
            self.text
        } else {
            self.palette
                .get(usize::from(index))
                .map_or(self.text, |c| [c.red, c.green, c.blue, c.alpha])
        };
        [
            r,
            g,
            b,
            (f32::from(a) * opacity_value.clamp(0.0, 1.0)).round() as u8,
        ]
    }

    /// The stops of a gradient with their colors already resolved.
    fn resolve_stops(&self, stops: &[ColorStop]) -> Vec<GradientStop> {
        stops
            .iter()
            .map(|p| {
                let [r, g, b, a] = self.color(p.palette_index, p.alpha);
                GradientStop::new(p.offset, tiny_skia::Color::from_rgba8(r, g, b, a))
            })
            .collect()
    }

    /// The average color of some stops: for what cannot be painted as a
    /// gradient (a negative radius, a degenerate gradient).
    fn mid_color(&self, stops: &[ColorStop]) -> Option<Color> {
        if stops.is_empty() {
            return None;
        }
        let mut sum = [0f32; 4];
        for p in stops {
            let c = self.color(p.palette_index, p.alpha);
            for (s, v) in sum.iter_mut().zip(c) {
                *s += f32::from(v);
            }
        }
        let n = stops.len() as f32;
        Some(sum.map(|s| (s / n).round() as u8))
    }

    /// The fill of a brush: a color or a gradient (in glyph
    /// units; `fill_path` applies the same transform to it as to the outline).
    ///
    /// `ts` is the gradient's transform relative to that of the outline.
    fn shader(&self, brush: &Brush<'_>, ts: Transform) -> Option<Shader<'static>> {
        let solid =
            |c: Color| Shader::SolidColor(tiny_skia::Color::from_rgba8(c[0], c[1], c[2], c[3]));
        // Shadows come out in a single color.
        if self.forced.is_some() {
            let (index, opacity_value) = match brush {
                Brush::Solid {
                    palette_index,
                    alpha,
                } => (*palette_index, *alpha),
                Brush::LinearGradient { color_stops, .. }
                | Brush::RadialGradient { color_stops, .. }
                | Brush::SweepGradient { color_stops, .. } => {
                    let p = color_stops.first()?;
                    (p.palette_index, p.alpha)
                }
            };
            return Some(solid(self.color(index, opacity_value)));
        }
        let mode = |e: &Extend| match e {
            Extend::Repeat => SpreadMode::Repeat,
            Extend::Reflect => SpreadMode::Reflect,
            _ => SpreadMode::Pad,
        };
        let gradient = match brush {
            Brush::Solid {
                palette_index,
                alpha,
            } => return Some(solid(self.color(*palette_index, *alpha))),
            Brush::LinearGradient {
                p0,
                p1,
                color_stops,
                extend,
            } => LinearGradient::new(
                Point::from_xy(p0.x, p0.y),
                Point::from_xy(p1.x, p1.y),
                self.resolve_stops(color_stops),
                mode(extend),
                ts,
            ),
            Brush::RadialGradient {
                c0,
                r0,
                c1,
                r1,
                color_stops,
                extend,
            } => RadialGradient::new(
                Point::from_xy(c0.x, c0.y),
                *r0,
                Point::from_xy(c1.x, c1.y),
                *r1,
                self.resolve_stops(color_stops),
                mode(extend),
                ts,
            ),
            Brush::SweepGradient {
                c0,
                start_angle,
                end_angle,
                color_stops,
                extend,
            } => SweepGradient::new(
                Point::from_xy(c0.x, c0.y),
                *start_angle,
                *end_angle,
                self.resolve_stops(color_stops),
                mode(extend),
                ts,
            ),
        };
        let stops = match brush {
            Brush::Solid { .. } => return None,
            Brush::LinearGradient { color_stops, .. }
            | Brush::RadialGradient { color_stops, .. }
            | Brush::SweepGradient { color_stops, .. } => color_stops,
        };
        // With a single stop (or degenerate geometry) `tiny-skia` already gives a
        // solid color; if it does not accept it, the average color.
        gradient.or_else(|| self.mid_color(stops).map(solid))
    }
}

/// The `tiny-skia` blend mode of a COLRv1 mode.
fn to_blend_mode(m: CompositeMode) -> BlendMode {
    match m {
        CompositeMode::Clear => BlendMode::Clear,
        CompositeMode::Src => BlendMode::Source,
        CompositeMode::Dest => BlendMode::Destination,
        CompositeMode::DestOver => BlendMode::DestinationOver,
        CompositeMode::SrcIn => BlendMode::SourceIn,
        CompositeMode::DestIn => BlendMode::DestinationIn,
        CompositeMode::SrcOut => BlendMode::SourceOut,
        CompositeMode::DestOut => BlendMode::DestinationOut,
        CompositeMode::SrcAtop => BlendMode::SourceAtop,
        CompositeMode::DestAtop => BlendMode::DestinationAtop,
        CompositeMode::Xor => BlendMode::Xor,
        CompositeMode::Plus => BlendMode::Plus,
        CompositeMode::Screen => BlendMode::Screen,
        CompositeMode::Overlay => BlendMode::Overlay,
        CompositeMode::Darken => BlendMode::Darken,
        CompositeMode::Lighten => BlendMode::Lighten,
        CompositeMode::ColorDodge => BlendMode::ColorDodge,
        CompositeMode::ColorBurn => BlendMode::ColorBurn,
        CompositeMode::HardLight => BlendMode::HardLight,
        CompositeMode::SoftLight => BlendMode::SoftLight,
        CompositeMode::Difference => BlendMode::Difference,
        CompositeMode::Exclusion => BlendMode::Exclusion,
        CompositeMode::Multiply => BlendMode::Multiply,
        CompositeMode::HslHue => BlendMode::Hue,
        CompositeMode::HslSaturation => BlendMode::Saturation,
        CompositeMode::HslColor => BlendMode::Color,
        CompositeMode::HslLuminosity => BlendMode::Luminosity,
        _ => BlendMode::SourceOver,
    }
}

fn to_transform(m: Matrix) -> Transform {
    Transform::from_row(m.xx, m.yx, m.xy, m.yy, m.dx, m.dy)
}

impl ColorPainter for GlyphPainter<'_, '_, '_> {
    fn push_transform(&mut self, transform: Matrix) {
        self.transforms.push(to_transform(transform));
    }

    fn pop_transform(&mut self) {
        self.transforms.pop();
    }

    fn push_clip_glyph(&mut self, glyph_id: GlyphId) {
        let mut outline = Outline(PathBuilder::new());
        if let Some(g) = self.font.outline_glyphs().get(glyph_id) {
            let _ = g.draw(
                DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
                &mut outline,
            );
        }
        match outline.0.finish() {
            Some(path) => {
                let t = self.current();
                self.clips.push(Clip::Glyph(path, t));
            }
            None => self.clips.push(Clip::FullBox),
        }
    }

    fn push_clip_box(&mut self, _clip_box: BoundingBox<f32>) {
        self.clips.push(Clip::FullBox);
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn fill(&mut self, brush: Brush<'_>) {
        let current = self.current();
        let crop = self.clips.iter().rev().find_map(|r| match r {
            Clip::Glyph(p, t) => Some((p.clone(), *t)),
            Clip::FullBox => None,
        });
        // The outline goes with the transform it was clipped with; the
        // gradient, with the current one, counted from that of the outline.
        let (path, t, ts) = match crop {
            Some((p, t)) => {
                let ts = t
                    .invert()
                    .map_or(Transform::identity(), |inv| current.post_concat(inv));
                (Some(p), t, ts)
            }
            None => (None, current, Transform::identity()),
        };
        let Some(shader) = self.shader(&brush, ts) else {
            return;
        };
        let paint = Paint {
            shader,
            anti_alias: true,
            ..Paint::default()
        };
        let fill_into = |destination: &mut PixmapMut<'_>| match &path {
            Some(path) => destination.fill_path(path, &paint, FillRule::Winding, t, None),
            None => {
                // Without an outline that clips, it fills the whole emoji square.
                if let Some(r) = Rect::from_xywh(-4096.0, -4096.0, 12288.0, 12288.0) {
                    destination.fill_rect(r, &paint, t, None);
                }
            }
        };
        match self.layers.last_mut() {
            Some((layer, _)) => fill_into(&mut layer.as_mut()),
            None => fill_into(self.canvas),
        }
    }

    fn push_layer(&mut self, composite_mode: CompositeMode) {
        let (width, height) = (self.canvas.width(), self.canvas.height());
        if let Some(p) = Pixmap::new(width, height) {
            self.layers.push((p, composite_mode));
        }
    }

    fn pop_layer(&mut self) {
        let Some((layer, mode)) = self.layers.pop() else {
            return;
        };
        let paint = PixmapPaint {
            blend_mode: to_blend_mode(mode),
            ..PixmapPaint::default()
        };
        let blend_onto = |destination: &mut PixmapMut<'_>| {
            destination.draw_pixmap(0, 0, layer.as_ref(), &paint, Transform::identity(), None);
        };
        match self.layers.last_mut() {
            Some((below, _)) => blend_onto(&mut below.as_mut()),
            None => blend_onto(self.canvas),
        }
    }
}

/// Paints a color glyph with its baseline origin at `(x, y)`.
/// `size` is the font size (px) and `sx` the horizontal squeeze.
/// Returns `false` if the glyph is not in color.
#[allow(clippy::too_many_arguments)]
pub fn paint_glyph(
    canvas: &mut PixmapMut,
    font: &FontRef<'_>,
    glyph: u32,
    x: f32,
    y: f32,
    size: f32,
    sx: f32,
    text: Color,
    forced: Option<Color>,
) -> bool {
    let Some(color) = font.color_glyphs().get(GlyphId::new(glyph)) else {
        return false;
    };
    let upem = font
        .metrics(Size::unscaled(), LocationRef::default())
        .units_per_em
        .max(1);
    let scale = size / f32::from(upem);
    let palettes = ColorPalettes::new(font);
    let palette = palettes.get(0);
    let palette = palette.as_ref().map_or(&[][..], |p| p.colors());
    let mut painter = GlyphPainter {
        canvas,
        font,
        palette,
        // Font units to pixels, with y flipped downwards.
        base: Transform::from_row(scale * sx, 0.0, 0.0, -scale, x, y),
        transforms: Vec::new(),
        clips: Vec::new(),
        text,
        forced,
        layers: Vec::new(),
    };
    let _ = color.paint(LocationRef::default(), &mut painter);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn paint(c: char, size: u32, forced: Option<Color>) -> Pixmap {
        let font = FontRef::new(EMOJI_FONT).unwrap();
        let glyph = font.charmap().map(c).unwrap();
        let mut p = Pixmap::new(size, size).unwrap();
        let size_f = size as f32;
        assert!(paint_glyph(
            &mut p.as_mut(),
            &font,
            glyph.to_u32(),
            0.0,
            size_f * 0.88,
            size_f,
            1.0,
            [0, 0, 0, 255],
            forced,
        ));
        p
    }

    fn colors(p: &Pixmap) -> HashSet<[u8; 3]> {
        p.pixels()
            .iter()
            .filter(|c| c.alpha() == 255)
            .map(|c| [c.red(), c.green(), c.blue()])
            .collect()
    }

    #[test]
    fn noto_gradients_are_not_flat() {
        let p = paint('😀', 256, None);
        let n = colors(&p).len();
        assert!(n > 20, "only {n} colors: the gradient comes out flat");
        // The face is yellow and orange.
        assert!(p
            .pixels()
            .iter()
            .any(|c| c.alpha() == 255 && c.red() > 220 && c.green() > 150 && c.blue() < 120));
    }

    #[test]
    fn shadow_is_a_single_color() {
        let p = paint('😀', 128, Some([10, 20, 30, 255]));
        assert_eq!(colors(&p), HashSet::from([[10, 20, 30]]));
    }

    #[test]
    fn only_what_emoji_font_has_is_emoji() {
        assert!(is_emoji('😀'));
        assert!(is_emoji('👍'));
        assert!(!is_emoji('a'));
        assert!(!is_emoji('é'));
        assert!(!is_emoji('漢'));
        assert!(!is_emoji('—'));
    }
}
