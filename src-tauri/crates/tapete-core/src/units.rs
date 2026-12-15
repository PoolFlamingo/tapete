//! Units. The whole core works in **millimeters** (`f64`); PDF points and pixels come
//! from here and only from here.

/// Millimeters per inch.
pub const MM_PER_INCH: f64 = 25.4;

/// Millimeters to PDF points (1 pt = 1/72 of an inch).
pub fn mm_to_pt(mm: f64) -> f64 {
    mm * 72.0 / MM_PER_INCH
}

/// Millimeters to pixels at a given resolution, rounding to the nearest integer (an
/// image has no half pixel).
pub fn mm_to_px(mm: f64, dpi: f64) -> u32 {
    let px = (mm / MM_PER_INCH * dpi).round();
    if px <= 0.0 {
        0
    } else {
        px as u32
    }
}

/// CSS pixels (1/96 of an inch) to PDF points: the thickness of the cut guides is chosen
/// in "px" as in fabricard.
pub fn css_px_to_pt(px: f64) -> f64 {
    px * 0.75
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inch_is_72_points() {
        assert!((mm_to_pt(25.4) - 72.0).abs() < 1e-9);
    }

    #[test]
    fn a_63_mm_card_at_600_ppi_is_1488_px() {
        assert_eq!(mm_to_px(63.0, 600.0), 1488);
        assert_eq!(mm_to_px(88.0, 600.0), 2079);
        assert_eq!(mm_to_px(1.0, 600.0), 24);
    }

    #[test]
    fn a_css_px_is_three_quarters_of_a_point() {
        assert!((css_px_to_pt(0.5) - 0.375).abs() < 1e-12);
    }
}
