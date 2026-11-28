//! **Encontrar la carta en la foto**: sus cuatro esquinas, aunque esté girada,
//! en perspectiva o con fondo.
//!
//! Como un escáner de documentos: la foto en grises a 480 px, desenfocada; los
//! bordes (Sobel) por encima de un percentil; sus contornos; de cada contorno
//! grande, el polígono convexo simplificado hasta cuatro vértices (o, si no
//! sale, el rectángulo mínimo que lo encierra si lo llena bien); y de esos
//! cuadriláteros, el mayor con la proporción de una carta (63 × 88 mm, con
//! margen para la perspectiva).

use image::RgbaImage;
use rten_imageproc::{
    convex_hull, find_contours, min_area_rect, simplify_polygon, PointF, RetrievalMode,
};
use rten_tensor::prelude::*;
use rten_tensor::NdTensor;

use super::{reduced_gray, Corners, GrayImage, Point, ASPECT_RATIO};

/// Lado mayor de la imagen en la que se busca (en píxeles).
pub const WORK_SIDE: u32 = 480;

/// Lo poco que puede ocupar la carta en la foto (fracción del área).
const MIN_AREA: f32 = 0.08;

/// Cuánto puede alejarse su proporción de la de una carta (relativo): la
/// perspectiva acorta un lado. Una carta vista desde abajo llega a un 18 %;
/// una pantalla de 16:9 queda a un 21 %.
const ASPECT_TOLERANCE: f32 = 0.20;

/// Qué parte de los píxeles se toma como borde (los más marcados).
const EDGE_PERCENTILE: f32 = 0.86;

/// Las esquinas de la carta en la foto, en píxeles de la original, o `None`
/// si no se ve ninguna.
pub fn detect(img: &RgbaImage) -> Option<Corners> {
    let (g, sx, sy) = reduced_gray(img, WORK_SIDE);
    let q = to_gray(&g)?;
    Some(q.map(|p| Point {
        x: p.x * sx,
        y: p.y * sy,
    }))
}

/// La detección sobre la imagen reducida (en sus píxeles).
pub(crate) fn to_gray(g: &GrayImage) -> Option<Corners> {
    let (w, h) = (g.width, g.height);
    if w < 16 || h < 16 {
        return None;
    }
    let soft = crate::imaging::blur::gauss(&g.px, w, h, 1.2);
    let edges = sobel(&soft, w, h);
    let mask = threshold(&edges, w, h);
    let outlines = find_contours(mask.view(), RetrievalMode::List);

    let photo_area = (w * h) as f32;
    let mut best: Option<(f32, Corners)> = None;
    for outline in outlines.iter() {
        if outline.len() < 16 {
            continue;
        }
        let dots: Vec<PointF> = outline.iter().map(|p| p.to_f32()).collect();
        let hull = convex_hull(&dots);
        let area = polygon_area(&hull);
        if area < MIN_AREA * photo_area || area > 0.995 * photo_area {
            continue;
        }
        let Some(q) = quad(&hull, area) else {
            continue;
        };
        if !looks_like_card(&q) {
            continue;
        }
        let area_q = polygon_area(&q);
        if best.as_ref().is_none_or(|(a, _)| area_q > *a) {
            best = Some((area_q, sort(&q)?));
        }
    }
    best.map(|(_, q)| q)
}

/// Magnitud del gradiente (Sobel 3 × 3); el borde de la imagen queda a 0.
fn sobel(p: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut m = vec![0.0f32; w * h];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let a = |dx: usize, dy: usize| p[(y + dy - 1) * w + (x + dx - 1)];
            let gx = (a(2, 0) + 2.0 * a(2, 1) + a(2, 2)) - (a(0, 0) + 2.0 * a(0, 1) + a(0, 2));
            let gy = (a(0, 2) + 2.0 * a(1, 2) + a(2, 2)) - (a(0, 0) + 2.0 * a(1, 0) + a(2, 0));
            m[y * w + x] = (gx * gx + gy * gy).sqrt();
        }
    }
    m
}

/// Los píxeles de borde (por encima del percentil, y no del ruido de una foto
/// lisa), engordados un píxel para cerrar los huecos del contorno.
fn threshold(m: &[f32], w: usize, h: usize) -> NdTensor<bool, 2> {
    let mut order: Vec<f32> = m.to_vec();
    let k = ((order.len() as f32 * EDGE_PERCENTILE) as usize).min(order.len() - 1);
    let (_, cut, _) = order.select_nth_unstable_by(k, f32::total_cmp);
    let cut = cut.max(24.0);
    let mut mask = NdTensor::<bool, 2>::zeros([h, w]);
    for y in 0..h {
        for x in 0..w {
            if m[y * w + x] <= cut {
                continue;
            }
            for yy in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    mask[[yy, xx]] = true;
                }
            }
        }
    }
    mask
}

/// Área de un polígono (fórmula del cordón), en valor absoluto.
fn polygon_area(p: &[PointF]) -> f32 {
    let n = p.len();
    if n < 3 {
        return 0.0;
    }
    let double: f32 = (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    double.abs() / 2.0
}

fn perimeter(p: &[PointF]) -> f32 {
    (0..p.len())
        .map(|i| p[i].distance(p[(i + 1) % p.len()]))
        .sum()
}

/// Cuatro vértices para el casco convexo: simplificándolo poco a poco o, si
/// no sale, el rectángulo mínimo que lo encierra (una esquina tapada por un
/// dedo, una funda con las esquinas muy redondas).
fn quad(hull: &[PointF], area: f32) -> Option<Vec<PointF>> {
    if hull.len() < 4 {
        return None;
    }
    // Douglas-Peucker conserva siempre el primer punto: se empieza por el más
    // alejado del centro, que es una esquina (si no, recorta una).
    let (cx, cy) = (
        hull.iter().map(|p| p.x).sum::<f32>() / hull.len() as f32,
        hull.iter().map(|p| p.y).sum::<f32>() / hull.len() as f32,
    );
    let center = PointF::from_yx(cy, cx);
    let far = (0..hull.len())
        .max_by(|&a, &b| {
            hull[a]
                .distance(center)
                .total_cmp(&hull[b].distance(center))
        })
        .unwrap_or(0);
    let mut rotated = hull.to_vec();
    rotated.rotate_left(far);
    let hull = rotated.as_slice();
    let p = perimeter(hull);
    for step in 1..=10 {
        let s = simplify_polygon(hull, p * 0.008 * step as f32);
        match s.len() {
            4 => {
                let a = polygon_area(&s);
                // Que no se haya comido un trozo grande del contorno.
                return (a > 0.85 * area && a < 1.15 * area).then_some(s);
            }
            n if n < 4 => break,
            _ => {}
        }
    }
    let r = min_area_rect(hull)?;
    (area >= 0.85 * r.area()).then(|| r.corners().to_vec())
}

/// Lo que el contorno queda por fuera del borde de verdad, en píxeles de la
/// imagen reducida: el desenfoque y el engordado de un píxel lo ensanchan.
const BAND: f32 = 2.0;

/// ¿Tiene la proporción de una carta (contando con la perspectiva)? Se mide
/// sin la banda del contorno: con ella, todo rectángulo parece más cuadrado
/// (una pantalla de 16:9 pasaba por carta).
fn looks_like_card(q: &[PointF]) -> bool {
    let l = |i: usize| q[i].distance(q[(i + 1) % 4]);
    let (a, b) = (
        (l(0) + l(2)) / 2.0 - 2.0 * BAND,
        (l(1) + l(3)) / 2.0 - 2.0 * BAND,
    );
    if a.min(b) < 1.0 {
        return false;
    }
    let ratio = a.min(b) / a.max(b);
    (ratio - ASPECT_RATIO).abs() <= ASPECT_RATIO * ASPECT_TOLERANCE
}

/// Las pone en el sentido del reloj empezando por la esquina de arriba a la
/// izquierda de la carta: el primer lado es uno de los cortos, el que queda
/// más arriba en la foto (o el de la izquierda si la carta está tumbada). Una
/// carta boca abajo sale al revés; lo arregla quien lee (`girar180`).
pub(crate) fn sort(q: &[PointF]) -> Option<Corners> {
    if q.len() != 4 {
        return None;
    }
    let (cx, cy) = (
        q.iter().map(|p| p.x).sum::<f32>() / 4.0,
        q.iter().map(|p| p.y).sum::<f32>() / 4.0,
    );
    let mut p: Vec<Point> = q.iter().map(|p| Point { x: p.x, y: p.y }).collect();
    // Con la y hacia abajo, el ángulo creciente va en el sentido del reloj.
    p.sort_by(|a, b| {
        (a.y - cy)
            .atan2(a.x - cx)
            .total_cmp(&(b.y - cy).atan2(b.x - cx))
    });
    let l = |i: usize| p[i].distance(p[(i + 1) % 4]);
    // Los lados cortos: 0 y 2, o 1 y 3.
    let short_ones = if l(0) + l(2) <= l(1) + l(3) {
        [0, 2]
    } else {
        [1, 3]
    };
    let middle = |i: usize| {
        let (a, b) = (p[i], p[(i + 1) % 4]);
        Point {
            x: (a.x + b.x) / 2.0,
            y: (a.y + b.y) / 2.0,
        }
    };
    let (m0, m1) = (middle(short_ones[0]), middle(short_ones[1]));
    let short = l(short_ones[0]).min(l(short_ones[1]));
    let inicio = if (m0.y - m1.y).abs() > 0.25 * short {
        if m0.y < m1.y {
            short_ones[0]
        } else {
            short_ones[1]
        }
    } else if m0.x <= m1.x {
        short_ones[0]
    } else {
        short_ones[1]
    };
    Some([0, 1, 2, 3].map(|k| p[(inicio + k) % 4]))
}

#[cfg(test)]
mod tests {
    use super::super::{extra_tests, Point};
    use super::*;

    /// Cada esquina esperada tiene una detectada a menos de `tolerancia` px.
    fn same_ones(detected_ones: &Corners, expected_values: &Corners, tolerancia: f32) -> bool {
        expected_values
            .iter()
            .all(|e| detected_ones.iter().any(|d| d.distance(*e) <= tolerancia))
    }

    fn attempt(degrees: f32) {
        let card = extra_tests::card(1);
        let corners = extra_tests::tapped(500.0, 420.0, 600.0, degrees);
        let photo = extra_tests::photo(&card, 1000, 840, corners);
        let d = detect(&photo).unwrap_or_else(|| panic!("sin carta a {degrees}°"));
        assert!(
            same_ones(&d, &corners, 600.0 * 0.02),
            "{degrees}°: {d:?} frente a {corners:?}"
        );
        // El primer lado es corto y va en el sentido del reloj.
        assert!(
            d[0].distance(d[1]) < d[1].distance(d[2]),
            "{degrees}°: {d:?}"
        );
        let cruz = (d[1].x - d[0].x) * (d[2].y - d[1].y) - (d[1].y - d[0].y) * (d[2].x - d[1].x);
        assert!(cruz > 0.0, "{degrees}°: no va en el sentido del reloj");
    }

    #[test]
    fn head_on() {
        attempt(0.0);
        let d = detect(&extra_tests::photo(
            &extra_tests::card(1),
            1000,
            840,
            extra_tests::tapped(500.0, 420.0, 600.0, 0.0),
        ))
        .expect("carta");
        // De frente, la primera es la de arriba a la izquierda.
        assert!(d[0].x < 400.0 && d[0].y < 300.0, "{d:?}");
    }

    #[test]
    fn tapped() {
        attempt(15.0);
        attempt(-25.0);
    }

    #[test]
    fn sideways() {
        attempt(90.0);
    }

    #[test]
    fn face_down() {
        attempt(170.0);
    }

    #[test]
    fn in_perspective() {
        let card = extra_tests::card(4);
        let corners = [
            (330.0, 160.0),
            (700.0, 190.0),
            (760.0, 700.0),
            (250.0, 690.0),
        ]
        .map(|(x, y)| Point { x, y });
        let photo = extra_tests::photo(&card, 1000, 840, corners);
        let d = detect(&photo).expect("carta");
        assert!(same_ones(&d, &corners, 14.0), "{d:?}");
    }

    #[test]
    fn a_big_photo_gives_corners_in_its_pixels() {
        let card = extra_tests::card(2);
        let corners = extra_tests::tapped(1500.0, 1200.0, 1800.0, 8.0);
        let photo = extra_tests::photo(&card, 3000, 2400, corners);
        let d = detect(&photo).expect("carta");
        assert!(same_ones(&d, &corners, 1800.0 * 0.02), "{d:?}");
    }

    #[test]
    fn no_card_no_corners() {
        let mut random = extra_tests::Lcg(3);
        let photo = RgbaImage::from_fn(800, 600, |_, _| {
            let v = 40 + (random.sig() % 30) as u8;
            image::Rgba([v, v, v, 255])
        });
        assert_eq!(detect(&photo), None);
    }

    #[test]
    fn a_16_9_screen_is_not_a_card() {
        // Una tele o un móvil de frente: 16:9 = 0,5625, fuera del margen.
        let photo = RgbaImage::from_fn(1000, 800, |x, y| {
            if (300..525).contains(&x) && (200..600).contains(&y) {
                image::Rgba([220, 220, 220, 255])
            } else {
                image::Rgba([40, 40, 40, 255])
            }
        });
        assert_eq!(detect(&photo), None);
    }

    #[test]
    fn a_non_card_rectangle_is_rejected() {
        // Una caja apaisada de 2:1 no es una carta.
        let photo = RgbaImage::from_fn(1000, 800, |x, y| {
            if (200..800).contains(&x) && (250..550).contains(&y) {
                image::Rgba([220, 220, 220, 255])
            } else {
                image::Rgba([40, 40, 40, 255])
            }
        });
        assert_eq!(detect(&photo), None);
    }
}
