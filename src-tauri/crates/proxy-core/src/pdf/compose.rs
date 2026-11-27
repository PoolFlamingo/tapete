//! Traducir un `PagePlan` a páginas de krilla.

use krilla::color::rgb;
use krilla::geom::{PathBuilder, Rect, Size, Transform};
use krilla::image::Image;
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::paint::{FillRule, LineCap, Stroke};
use krilla::surface::Surface;
use krilla::{Document, SerializeSettings};

use super::seal::{draw_seal, draw_sheet_line, Fonts, SlotSeal};
use super::{color_hex, PdfError};
use crate::layout::{LineMm, Page, PagePlan, RectMm, Slot};
use crate::model::CutGuides;
use crate::units::{css_px_to_pt, mm_to_pt};

/// Metadatos del documento. Sin fecha: así el mismo deck da los mismos bytes.
#[derive(Debug, Clone)]
pub struct PdfMeta {
    pub title: String,
    /// Identificador estable (p. ej. la huella del plan y de las imágenes).
    pub document_id: String,
    /// El idioma de la línea del margen de cada hoja («Hecho con Tapete · No a la venta»): el
    /// de la app. `None` solo en la hoja de calibración, que no lleva cartas.
    pub sheet: Option<crate::diseno::modelo::DesignLang>,
}

/// Lo que va en una casilla: la imagen ya preparada y su sello (texto encima).
#[derive(Clone)]
pub struct SheetCell {
    pub image: Image,
    pub seal: Option<SlotSeal>,
}

fn pt(mm: f64) -> f32 {
    mm_to_pt(mm) as f32
}

fn rect(r: &RectMm) -> Option<Rect> {
    Rect::from_xywh(pt(r.x), pt(r.y), pt(r.w), pt(r.h))
}

/// Dibuja una casilla: la imagen (que trae el sangrado completo) recortada a
/// la caja de sangrado de la casilla (siempre derecha, nunca girada).
pub(crate) fn draw_slot(s: &mut Surface, slot: &Slot, img: Image) -> Result<(), PdfError> {
    let caja = rect(&slot.bleed).ok_or(PdfError::Geometry)?;
    let mut pb = PathBuilder::new();
    pb.push_rect(caja);
    let recorte = pb.finish().ok_or(PdfError::Geometry)?;
    let bf = slot.bleed_full_mm;
    let (x, y) = (pt(slot.trim.x - bf), pt(slot.trim.y - bf));
    let (w, h) = (pt(slot.trim.w + 2.0 * bf), pt(slot.trim.h + 2.0 * bf));
    let tam = Size::from_wh(w, h).ok_or(PdfError::Geometry)?;

    s.push_clip_path(&recorte, &FillRule::NonZero);
    s.push_transform(&Transform::from_translate(x, y));
    s.draw_image(img, tam);
    s.pop();
    s.pop();
    Ok(())
}

pub(crate) fn draw_lines(
    s: &mut Surface,
    lineas: &[LineMm],
    color: (u8, u8, u8),
    grosor_pt: f32,
) -> Result<(), PdfError> {
    if lineas.is_empty() {
        return Ok(());
    }
    let mut pb = PathBuilder::new();
    for l in lineas {
        pb.move_to(pt(l.x1), pt(l.y1));
        pb.line_to(pt(l.x2), pt(l.y2));
    }
    let Some(camino) = pb.finish() else {
        return Ok(());
    };
    s.set_fill(None);
    s.set_stroke(Some(Stroke {
        paint: rgb::Color::new(color.0, color.1, color.2).into(),
        width: grosor_pt.max(0.05),
        line_cap: LineCap::Butt,
        ..Stroke::default()
    }));
    s.draw_path(&camino);
    s.set_stroke(None);
    Ok(())
}

pub(crate) fn document(meta: &PdfMeta) -> Document {
    let mut doc = Document::new_with(SerializeSettings {
        xmp_metadata: false,
        ..SerializeSettings::default()
    });
    doc.set_metadata(
        Metadata::new()
            .title(meta.title.clone())
            .producer("Tapete".to_string())
            .creator("Tapete".to_string())
            .document_id(meta.document_id.clone()),
    );
    doc
}

pub(crate) fn page_size(p: &Page) -> Result<Size, PdfError> {
    Size::from_wh(pt(p.width_mm), pt(p.height_mm)).ok_or(PdfError::Geometry)
}

/// Escribe el PDF. `casilla(page, slot)` da la imagen ya preparada de cada
/// casilla y su sello (o `None` si va en blanco); `pagina_hecha(i)` se llama al
/// terminar cada página y puede pedir que se pare devolviendo `false`.
pub fn compose(
    plan: &PagePlan,
    guides: &CutGuides,
    meta: &PdfMeta,
    mut casilla: impl FnMut(&Page, &Slot) -> Result<Option<SheetCell>, PdfError>,
    mut pagina_hecha: impl FnMut(usize) -> bool,
) -> Result<Vec<u8>, PdfError> {
    let mut doc = document(meta);
    let color = color_hex(&guides.color);
    let grosor = css_px_to_pt(guides.width_px) as f32;
    let mut letras = Fonts::default();
    for (i, p) in plan.pages.iter().enumerate() {
        let mut hoja = doc.start_page_with(PageSettings::new(page_size(p)?));
        let mut s = hoja.surface();
        for slot in &p.slots {
            if let Some(c) = casilla(p, slot)? {
                draw_slot(&mut s, slot, c.image)?;
                if let Some(sello) = &c.seal {
                    draw_seal(&mut s, &mut letras, &slot.trim, sello);
                }
            }
        }
        draw_lines(&mut s, &p.guides, color, grosor)?;
        if let Some(lang) = meta.sheet {
            draw_sheet_line(&mut s, &mut letras, p, lang);
        }
        s.finish();
        hoja.finish();
        if !pagina_hecha(i) {
            return Err(PdfError::Cancelled);
        }
    }
    doc.finish().map_err(|e| PdfError::Write(format!("{e:?}")))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::imaging::encode;
    use crate::layout::plan;
    use crate::model::*;
    use image::{Rgba, RgbaImage};
    use krilla::Data;
    use lopdf::content::Content;
    use lopdf::{Document as Lop, Object};

    pub fn deck(n: usize, s: PrintSettings) -> Deck {
        let img = FaceImage {
            blob: "a".repeat(64),
            width: 10,
            height: 10,
            origin: ImageOrigin::Upload,
        };
        Deck {
            id: "d".into(),
            name: "Prueba".into(),
            decklist_text: String::new(),
            cards: (0..n)
                .map(|i| DeckCard {
                    id: format!("c{i}"),
                    source: CardSource::Custom {
                        scryfall_id: None,
                        external: None,
                    },
                    front: Some(img.clone()),
                    back: BackSpec::DeckDefault,
                    edits: CardEdits::default(),
                    locked: false,
                    meta: CardMeta::default(),
                    design: None,
                    mark: None,
                })
                .collect(),
            settings: s,
            default_back: Some(img),
            schema_version: DECK_SCHEMA_VERSION,
        }
    }

    pub fn test_jpeg() -> Vec<u8> {
        encode::jpeg(&RgbaImage::from_pixel(64, 90, Rgba([200, 30, 30, 255])), 90).unwrap()
    }

    fn generate(d: &Deck) -> Vec<u8> {
        let p = plan(d).unwrap();
        let jpg = test_jpeg();
        let img = Image::from_jpeg(Data::from(jpg), true).unwrap();
        compose(
            &p,
            &d.settings.cut_guides,
            &PdfMeta {
                title: "t".into(),
                document_id: "id".into(),
                sheet: None,
            },
            |_, _| {
                Ok(Some(SheetCell {
                    image: img.clone(),
                    seal: None,
                }))
            },
            |_| true,
        )
        .unwrap()
    }

    /// Para cada imagen dibujada, su rectángulo en la página (x, y desde
    /// ARRIBA, w, h), en puntos, a partir de las matrices del contenido.
    pub fn image_rects(pdf: &[u8]) -> Vec<Vec<(f32, f32, f32, f32)>> {
        let doc = Lop::load_mem(pdf).unwrap();
        let mut out = Vec::new();
        for (_n, id) in doc.get_pages() {
            let alto = {
                let pagina = doc.get_object(id).unwrap().as_dict().unwrap();
                let mb = pagina.get(b"MediaBox").unwrap().as_array().unwrap();
                mb[3].as_float().unwrap()
            };
            let contenido = Content::decode(&doc.get_page_content(id)).unwrap();
            let mut pila: Vec<[f32; 6]> = vec![[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]];
            let mut rects = Vec::new();
            for op in contenido.operations {
                match op.operator.as_str() {
                    "q" => pila.push(*pila.last().unwrap()),
                    "Q" => {
                        pila.pop();
                    }
                    "cm" => {
                        let v: Vec<f32> = op
                            .operands
                            .iter()
                            .map(|o| match o {
                                Object::Integer(i) => *i as f32,
                                Object::Real(r) => *r,
                                _ => 0.0,
                            })
                            .collect();
                        let m = [v[0], v[1], v[2], v[3], v[4], v[5]];
                        let c = *pila.last().unwrap();
                        let n = [
                            m[0] * c[0] + m[1] * c[2],
                            m[0] * c[1] + m[1] * c[3],
                            m[2] * c[0] + m[3] * c[2],
                            m[2] * c[1] + m[3] * c[3],
                            m[4] * c[0] + m[5] * c[2] + c[4],
                            m[4] * c[1] + m[5] * c[3] + c[5],
                        ];
                        *pila.last_mut().unwrap() = n;
                    }
                    "Do" => {
                        let c = *pila.last().unwrap();
                        let esquinas = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(
                            |(x, y): (f32, f32)| {
                                (c[0] * x + c[2] * y + c[4], c[1] * x + c[3] * y + c[5])
                            },
                        );
                        let xs = esquinas.map(|e| e.0);
                        let ys = esquinas.map(|e| e.1);
                        let (x0, x1) = (
                            xs.iter().cloned().fold(f32::MAX, f32::min),
                            xs.iter().cloned().fold(f32::MIN, f32::max),
                        );
                        let (y0, y1) = (
                            ys.iter().cloned().fold(f32::MAX, f32::min),
                            ys.iter().cloned().fold(f32::MIN, f32::max),
                        );
                        rects.push((x0, alto - y1, x1 - x0, y1 - y0));
                    }
                    _ => {}
                }
            }
            out.push(rects);
        }
        out
    }

    #[test]
    fn ten_cards_give_two_a4_pages_and_one_embedded_image() {
        let pdf = generate(&deck(10, PrintSettings::default()));
        let doc = Lop::load_mem(&pdf).unwrap();
        assert_eq!(doc.get_pages().len(), 2);
        let (_, id) = doc.get_pages().into_iter().next().unwrap();
        let mb = doc
            .get_object(id)
            .unwrap()
            .as_dict()
            .unwrap()
            .get(b"MediaBox")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        assert!((mb[2].as_float().unwrap() - 595.2756).abs() < 0.01);
        assert!((mb[3].as_float().unwrap() - 841.8898).abs() < 0.01);
        let imagenes: Vec<_> = doc
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .filter(|s| {
                s.dict.get(b"Subtype").ok().and_then(|n| n.as_name().ok())
                    == Some(b"Image".as_slice())
            })
            .collect();
        assert_eq!(imagenes.len(), 1, "las copias iguales se escriben una vez");
        let filtro = imagenes[0].dict.get(b"Filter").unwrap();
        let es_dct = match filtro {
            Object::Name(n) => n == b"DCTDecode",
            Object::Array(a) => a
                .iter()
                .any(|x| x.as_name().ok() == Some(b"DCTDecode".as_slice())),
            _ => false,
        };
        assert!(es_dct);
        assert_eq!(imagenes[0].content.len(), test_jpeg().len());
    }

    fn with_seal(d: &Deck, fondo: crate::seal::Backdrop) -> Vec<u8> {
        let p = plan(d).unwrap();
        let img = Image::from_jpeg(Data::from(test_jpeg()), true).unwrap();
        let colocacion = crate::seal::Placement {
            spot: crate::seal::SPOTS[0],
            background: fondo,
        };
        compose(
            &p,
            &d.settings.cut_guides,
            &PdfMeta {
                title: "t".into(),
                document_id: "id".into(),
                sheet: Some(crate::diseno::modelo::DesignLang::Ja),
            },
            |_, slot| {
                Ok(Some(SheetCell {
                    image: img.clone(),
                    seal: Some(SlotSeal {
                        lang: slot.seal,
                        placement: colocacion,
                    }),
                }))
            },
            |_| true,
        )
        .unwrap()
    }

    fn operators(pdf: &[u8], op: &str) -> Vec<usize> {
        let doc = Lop::load_mem(pdf).unwrap();
        doc.get_pages()
            .into_values()
            .map(|id| {
                Content::decode(&doc.get_page_content(id))
                    .unwrap()
                    .operations
                    .iter()
                    .filter(|o| o.operator == op)
                    .count()
            })
            .collect()
    }

    /// El sello va encima como texto: una por carta y la línea de cada hoja, sin tocar la
    /// imagen de la carta (el JPEG entra igual que sin sello).
    #[test]
    fn each_card_gets_its_seal_and_each_sheet_its_line() {
        use crate::seal::Backdrop;
        let d = deck(12, PrintSettings::default());
        let p = plan(&d).unwrap();
        let pdf = with_seal(&d, Backdrop::Band { light: true });
        let textos = operators(&pdf, "BT");
        for (pagina, n) in p.pages.iter().zip(&textos) {
            assert_eq!(*n, pagina.slots.len() + 1, "{textos:?}");
        }
        let doc = Lop::load_mem(&pdf).unwrap();
        let imagenes: Vec<_> = doc
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .filter(|s| {
                s.dict.get(b"Subtype").ok().and_then(|n| n.as_name().ok())
                    == Some(b"Image".as_slice())
            })
            .collect();
        assert_eq!(imagenes.len(), 1);
        assert_eq!(imagenes[0].content.len(), test_jpeg().len());
        // Se puede buscar: el texto lleva su correspondencia a Unicode.
        let texto = doc.extract_text(&[1]).unwrap();
        assert!(texto.contains("Tapete"), "{texto}");
        // Con pastilla, además, un relleno por carta.
        let con = operators(&with_seal(&d, Backdrop::Pill), "f");
        let sin = operators(&pdf, "f");
        for ((c, s), pagina) in con.iter().zip(&sin).zip(&p.pages) {
            assert_eq!(*c, *s + pagina.slots.len());
        }
        // Y sigue saliendo igual dos veces.
        assert_eq!(pdf, with_seal(&d, Backdrop::Band { light: true }));
    }

    #[test]
    fn sheet_line_sits_in_the_margin() {
        let mut s = PrintSettings::default();
        s.cut_guides.enabled = true;
        let p = plan(&deck(9, s)).unwrap();
        for pagina in &p.pages {
            let base = super::super::seal::sheet_baseline(pagina).expect("cabe en el margen");
            let fondo_cartas = pagina
                .slots
                .iter()
                .map(|x| x.bleed.y + x.bleed.h)
                .chain(pagina.guides.iter().map(|g| g.y1.max(g.y2)))
                .fold(0.0, f64::max);
            // 6 pt: lo más alto de la letra (≈ 1,6 mm sobre la base) queda por debajo.
            assert!(base - 1.7 > fondo_cartas, "{base} vs {fondo_cartas}");
            assert!(base < pagina.height_mm - 0.5);
        }
    }

    #[test]
    fn same_input_gives_same_bytes() {
        let d = deck(
            12,
            PrintSettings {
                duplex: Duplex::LongEdge,
                ..Default::default()
            },
        );
        assert_eq!(generate(&d), generate(&d));
    }

    #[test]
    fn each_image_lands_where_the_plan_says() {
        for (duplex, landscape) in [
            (Duplex::Off, false),
            (Duplex::LongEdge, false),
            (Duplex::LongEdge, true),
        ] {
            let s = PrintSettings {
                duplex,
                landscape,
                ..Default::default()
            };
            let d = deck(9, s);
            let p = plan(&d).unwrap();
            let rects = image_rects(&generate(&d));
            for (pagina, rs) in p.pages.iter().zip(&rects) {
                assert_eq!(pagina.slots.len(), rs.len());
                for (slot, r) in pagina.slots.iter().zip(rs) {
                    let bf = slot.bleed_full_mm;
                    let esperado = (
                        pt(slot.trim.x - bf),
                        pt(slot.trim.y - bf),
                        pt(slot.trim.w + 2.0 * bf),
                        pt(slot.trim.h + 2.0 * bf),
                    );
                    let ok = (r.0 - esperado.0).abs() < 0.01
                        && (r.1 - esperado.1).abs() < 0.01
                        && (r.2 - esperado.2).abs() < 0.01
                        && (r.3 - esperado.3).abs() < 0.01;
                    assert!(ok, "{duplex:?} {landscape}: {r:?} ≠ {esperado:?}");
                }
            }
        }
    }

    #[test]
    fn guides_are_drawn_only_on_the_front() {
        let mut s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        s.cut_guides.enabled = true;
        let pdf = generate(&deck(9, s));
        let doc = Lop::load_mem(&pdf).unwrap();
        let paginas: Vec<_> = doc.get_pages().into_values().collect();
        let trazos = |id| {
            Content::decode(&doc.get_page_content(id))
                .unwrap()
                .operations
                .iter()
                .filter(|o| o.operator == "S")
                .count()
        };
        assert!(trazos(paginas[0]) >= 1);
        assert_eq!(trazos(paginas[1]), 0);
    }

    /// Medida en milímetros de lo que sale en el PDF, no del plan: si alguien
    /// toca la geometría o las unidades, la carta impresa no puede cambiar de
    /// tamaño sin que esto falle.
    #[test]
    fn card_in_pdf_has_its_size_in_mm() {
        for card_size in [CardSize::MTG, CardSize::POKER, CardSize::FUNDA] {
            for duplex in [Duplex::Off, Duplex::LongEdge] {
                let s = PrintSettings {
                    card_size,
                    duplex,
                    bleed_mm: 0.0,
                    ..Default::default()
                };
                let d = deck(9, s);
                for pagina in image_rects(&generate(&d)) {
                    for (_, _, w, h) in pagina {
                        let mm = |pts: f32| f64::from(pts) * 25.4 / 72.0;
                        assert!((mm(w) - card_size.width_mm).abs() < 0.01, "{w} pt de ancho");
                        assert!((mm(h) - card_size.height_mm).abs() < 0.01, "{h} pt de alto");
                    }
                }
            }
        }
    }
}
