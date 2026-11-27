//! **El plan de páginas** (`PagePlan`): dónde va cada carta en cada cara de
//! cada hoja, en milímetros.
//!
//! 🛑 Es la ÚNICA geometría del producto. La vista previa la pinta y el PDF la
//! dibuja; ninguno de los dos calcula posiciones por su cuenta.
//!
//! ## Modos de DFC (tabla de verdad del plan, Step 1.3)
//!
//! | dúplex | pares DFC | qué sale para una DFC                         | reverso de una no-DFC |
//! |--------|-----------|-----------------------------------------------|-----------------------|
//! | no     | no        | solo la cara 0 (aviso)                        | —                     |
//! | no     | sí        | cara 0 y cara 1 en casillas seguidas          | —                     |
//! | sí     | no        | cara 0 delante, cara 1 en su reverso          | reverso del deck      |
//! | sí     | sí        | caras seguidas; ambas con el reverso del deck | reverso del deck      |
//!
//! `DfcFilter::HideDfc` quita las DFC del plan.
//!
//! ## Dúplex
//!
//! Tras cada hoja frontal va su hoja trasera (F1, B1, F2, B2…). Eje de
//! volteo:
//!
//! | orientación | borde      | reverso                                  |
//! |-------------|------------|------------------------------------------|
//! | vertical    | largo      | espejo horizontal (`x' = W − x − w`)      |
//! | vertical    | corto      | espejo vertical (`y' = H − y − h`) + 180° |
//! | apaisada    | largo      | espejo vertical + 180°                    |
//! | apaisada    | corto      | espejo horizontal                         |
//!
//! Los desplazamientos del reverso van en el marco frontal y se suman ANTES
//! del espejo (`model::RowOffsets`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::grid::{grid, Grid, RectMm};
use super::LayoutError;
use crate::model::{BackSpec, Deck, DfcFilter, Duplex, FaceImage, PrintSettings};

/// Qué cara de la hoja es una página.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SheetSide {
    Front,
    Back,
}

/// Qué cara de la carta enseña una casilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SlotFace {
    /// El frente de la carta (con sus retoques).
    Front,
    /// La cara trasera de una DFC puesta como carta aparte (pares DFC).
    DfcFace,
    /// El dorso de la carta en una hoja trasera.
    Back,
}

/// Una casilla ocupada.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Slot {
    /// Posición en el orden de las casillas frontales de la página
    /// (fila a fila, de izquierda a derecha).
    pub index: u32,
    /// Fila FRONTAL a la que pertenece (también en las hojas traseras).
    pub row: u32,
    pub col: u32,
    pub card_id: String,
    pub face: SlotFace,
    /// `None` = casilla sin imagen (hueco, imagen pendiente o sin reverso).
    pub image: Option<FaceImage>,
    /// Si se aplican los retoques de la carta (solo al frente).
    pub apply_edits: bool,
    /// Rectángulo de corte.
    pub trim: RectMm,
    /// Hasta dónde se pinta la imagen (trim + sangrado recortado).
    pub bleed: RectMm,
    /// Sangrado completo que trae el render por cada lado (mm).
    pub bleed_full_mm: f64,
    /// El idioma del sello de Tapete de esta casilla (`sello::idioma_de_carta`): lo usan la
    /// miniatura y el PDF, así la pantalla no decide nada.
    #[serde(rename = "sello")]
    pub seal: crate::diseno::modelo::DesignLang,
}

/// Un segmento de guía de corte, en milímetros.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LineMm {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Page {
    /// Índice de la página en el PDF (0, 1, 2…).
    pub index: u32,
    /// Hoja física a la que pertenece (0, 1, 2…).
    pub sheet: u32,
    pub side: SheetSide,
    pub width_mm: f64,
    pub height_mm: f64,
    pub slots: Vec<Slot>,
    pub guides: Vec<LineMm>,
    /// Hoja de cartas grandes (planos, planes, Vanguard): su propia rejilla.
    #[serde(default)]
    pub big: bool,
}

/// Algo que conviene avisar al usuario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum PlanWarning {
    /// Sin dúplex ni pares: estas DFC salen sin su cara trasera.
    DfcWithoutBack { count: u32 },
    /// Dúplex sin reverso por defecto: estas cartas salen con el dorso en blanco.
    MissingDefaultBack { count: u32 },
    /// Las cartas grandes no caben en este papel: se quedan fuera.
    BigCardsDoNotFit { count: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PagePlan {
    pub grid: Grid,
    /// Trims de todas las casillas frontales sin desplazamientos (para pintar
    /// los huecos vacíos de la última página).
    pub cells: Vec<RectMm>,
    pub pages: Vec<Page>,
    pub sheets: u32,
    /// Cartas colocadas (cada casilla frontal ocupada cuenta una).
    pub placed: u32,
    pub warnings: Vec<PlanWarning>,
    /// La rejilla y las casillas de las hojas de cartas grandes, si las hay.
    /// Van al final, sin mezclarse con las normales.
    #[serde(default)]
    pub big_grid: Option<Grid>,
    #[serde(default)]
    pub big_cells: Vec<RectMm>,
}

/// Lo que va en una casilla frontal antes de colocarlo.
struct Item {
    card_id: String,
    face: SlotFace,
    image: Option<FaceImage>,
    apply_edits: bool,
    back: Option<FaceImage>,
    /// La carta tiene dorso que imprimir (los huecos en blanco no).
    has_back: bool,
    /// Carta grande (va en sus propias hojas).
    large: bool,
    seal: crate::diseno::modelo::DesignLang,
}

/// ¿Es una carta grande? Solo las diseñadas lo saben (un plano de Scryfall
/// sin diseño sale con la imagen a la medida normal).
pub fn is_large(c: &crate::model::DeckCard) -> bool {
    c.design.as_ref().is_some_and(|d| {
        d.card.oversized
            && crate::diseno::maquetacion::maquetacion(&d.card)
                .0
                .es_grande()
    })
}

/// Construye la secuencia de casillas frontales según la tabla de modos DFC.
fn items(deck: &Deck, warnings: &mut Vec<PlanWarning>) -> Vec<Item> {
    let s = &deck.settings;
    let duplex = s.duplex != Duplex::Off;
    let mut out = Vec::with_capacity(deck.cards.len());
    let mut dfc_sin_dorso = 0u32;
    let mut sin_reverso = 0u32;
    let reverso_deck = deck.default_back.clone();

    for c in &deck.cards {
        let dfc_face = match &c.back {
            BackSpec::Dfc { image } => Some(image.clone()),
            _ => None,
        };
        let es_dfc = dfc_face.is_some();
        if es_dfc && s.dfc_filter == DfcFilter::HideDfc {
            continue;
        }
        let es_hueco = matches!(c.source, crate::model::CardSource::Blank);
        let dorso_normal = match &c.back {
            BackSpec::Custom { image } => Some(image.clone()),
            _ => reverso_deck.clone(),
        };

        if es_dfc && s.interleave_dfc {
            for (face, image, edits) in [
                (SlotFace::Front, c.front.clone(), true),
                (SlotFace::DfcFace, dfc_face.clone(), false),
            ] {
                if duplex && dorso_normal.is_none() {
                    sin_reverso += 1;
                }
                out.push(Item {
                    card_id: c.id.clone(),
                    face,
                    image,
                    apply_edits: edits,
                    back: dorso_normal.clone(),
                    has_back: true,
                    large: is_large(c),
                    seal: crate::seal::card_language(c, s.design_lang),
                });
            }
            continue;
        }

        let grande = is_large(c);
        // Una carta grande sin dorso propio no lleva el del deck salvo que
        // se pida (sus reversos no son los de las cartas normales).
        let dorso_normal =
            if grande && !s.big_cards_back && !matches!(c.back, BackSpec::Custom { .. }) {
                None
            } else {
                dorso_normal
            };
        let back = if es_dfc { dfc_face } else { dorso_normal };
        if es_dfc && !duplex {
            dfc_sin_dorso += 1;
        }
        if duplex && !es_hueco && back.is_none() && !grande {
            sin_reverso += 1;
        }
        let has_back = !es_hueco && (back.is_some() || !grande);
        out.push(Item {
            card_id: c.id.clone(),
            face: SlotFace::Front,
            image: c.front.clone(),
            apply_edits: true,
            back,
            has_back,
            large: grande,
            seal: crate::seal::card_language(c, s.design_lang),
        });
    }
    if dfc_sin_dorso > 0 {
        warnings.push(PlanWarning::DfcWithoutBack {
            count: dfc_sin_dorso,
        });
    }
    if sin_reverso > 0 {
        warnings.push(PlanWarning::MissingDefaultBack { count: sin_reverso });
    }
    out
}

/// Lados del sangrado (izquierda, derecha, arriba, abajo) de la casilla
/// `(row, col)` en el marco frontal: completo hacia el exterior de la rejilla,
/// `min(bleed, gap/2)` hacia otra carta.
fn bleed_sides(g: &Grid, row: u32, col: u32, bleed: f64, gap: f64) -> [f64; 4] {
    let interior = bleed.min(gap / 2.0);
    let l = if col == 0 { bleed } else { interior };
    let r = if col + 1 == g.cols { bleed } else { interior };
    let t = if row == 0 { bleed } else { interior };
    let b = if row + 1 == g.rows { bleed } else { interior };
    [l, r, t, b]
}

fn enlarge(trim: RectMm, [l, r, t, b]: [f64; 4], ancho: f64, alto: f64) -> RectMm {
    let x0 = (trim.x - l).max(0.0);
    let y0 = (trim.y - t).max(0.0);
    let x1 = (trim.right() + r).min(ancho);
    let y1 = (trim.bottom() + b).min(alto);
    RectMm {
        x: x0,
        y: y0,
        w: (x1 - x0).max(0.0),
        h: (y1 - y0).max(0.0),
    }
}

/// Guías de corte de una página frontal: en los márgenes, a la altura de cada
/// línea de corte. Las de arriba siguen a la primera fila, las de abajo a la
/// última, y las laterales a cada fila (que puede llevar su desplazamiento).
fn guides(
    slots_por_fila: &[Vec<RectMm>],
    ancho: f64,
    alto: f64,
    offset: f64,
    largo: f64,
) -> Vec<LineMm> {
    let mut out = Vec::new();
    if largo <= 0.0 {
        return out;
    }
    let clamp_y = |y: f64| y.clamp(0.0, alto);
    let clamp_x = |x: f64| x.clamp(0.0, ancho);
    let filas: Vec<&Vec<RectMm>> = slots_por_fila.iter().filter(|f| !f.is_empty()).collect();
    let (Some(primera), Some(ultima)) = (filas.first(), filas.last()) else {
        return out;
    };
    let arriba = primera.iter().map(|r| r.y).fold(f64::INFINITY, f64::min);
    let abajo = ultima
        .iter()
        .map(|r| r.bottom())
        .fold(f64::NEG_INFINITY, f64::max);
    let mut verticales = |fila: &Vec<RectMm>, y_desde: f64, hacia_arriba: bool| {
        for r in fila {
            for x in [r.x, r.right()] {
                let (y1, y2) = if hacia_arriba {
                    (clamp_y(y_desde - offset - largo), clamp_y(y_desde - offset))
                } else {
                    (clamp_y(y_desde + offset), clamp_y(y_desde + offset + largo))
                };
                if y2 > y1 {
                    out.push(LineMm {
                        x1: x,
                        y1,
                        x2: x,
                        y2,
                    });
                }
            }
        }
    };
    verticales(primera, arriba, true);
    verticales(ultima, abajo, false);
    for fila in &filas {
        let izq = fila.iter().map(|r| r.x).fold(f64::INFINITY, f64::min);
        let der = fila
            .iter()
            .map(|r| r.right())
            .fold(f64::NEG_INFINITY, f64::max);
        let y_top = fila[0].y;
        let y_bot = fila[0].bottom();
        for y in [y_top, y_bot] {
            let (a1, a2) = (clamp_x(izq - offset - largo), clamp_x(izq - offset));
            if a2 > a1 {
                out.push(LineMm {
                    x1: a1,
                    y1: y,
                    x2: a2,
                    y2: y,
                });
            }
            let (b1, b2) = (clamp_x(der + offset), clamp_x(der + offset + largo));
            if b2 > b1 {
                out.push(LineMm {
                    x1: b1,
                    y1: y,
                    x2: b2,
                    y2: y,
                });
            }
        }
    }
    out
}

/// Las hojas de un tramo de casillas (normales o grandes) con su rejilla.
#[allow(clippy::too_many_arguments)]
fn paginate(
    items: &[&Item],
    g: &Grid,
    cells: &[RectMm],
    s: &PrintSettings,
    ancho: f64,
    alto: f64,
    primera_hoja: u32,
    big: bool,
    pages: &mut Vec<Page>,
) -> u32 {
    let cap = g.capacity() as usize;
    let duplex = s.duplex != Duplex::Off;
    let hojas: Vec<&[&Item]> = items.chunks(cap.max(1)).collect();
    for (n, trozo) in hojas.iter().enumerate() {
        let hoja = primera_hoja + n as u32;
        let mut frontales = Vec::with_capacity(trozo.len());
        let mut por_fila: Vec<Vec<RectMm>> = vec![Vec::new(); g.rows as usize];
        let mut traseras = Vec::new();

        for (i, it) in trozo.iter().enumerate() {
            let (row, col) = ((i as u32) / g.cols, (i as u32) % g.cols);
            let base = cells[i];
            let lados = bleed_sides(g, row, col, s.bleed_mm, s.gap_mm);

            // Frente.
            let off = s.row_offsets.front_row(row as usize);
            let trim = RectMm {
                x: base.x + off.x_mm,
                y: base.y + off.y_mm,
                ..base
            };
            por_fila[row as usize].push(trim);
            frontales.push(Slot {
                index: i as u32,
                row,
                col,
                card_id: it.card_id.clone(),
                face: it.face,
                image: it.image.clone(),
                apply_edits: it.apply_edits,
                trim,
                bleed: enlarge(trim, lados, ancho, alto),
                bleed_full_mm: s.bleed_mm,
                seal: it.seal,
            });

            // Dorso.
            if duplex && it.has_back {
                let off = s.row_offsets.back_row(row as usize);
                let pre = RectMm {
                    x: base.x + off.x_mm,
                    y: base.y + off.y_mm,
                    ..base
                };
                let [l, r, t, b] = if s.bleed_on_backs { lados } else { [0.0; 4] };
                // El dorso se refleja en x y no se gira jamás: el contenido
                // sale siempre derecho, también en el PDF.
                let trim_b = RectMm {
                    x: ancho - pre.x - pre.w,
                    ..pre
                };
                let lados_b = [r, l, t, b];
                let bleed_full = if s.bleed_on_backs { s.bleed_mm } else { 0.0 };
                traseras.push(Slot {
                    index: i as u32,
                    row,
                    col,
                    card_id: it.card_id.clone(),
                    face: SlotFace::Back,
                    image: it.back.clone(),
                    apply_edits: false,
                    trim: trim_b,
                    bleed: enlarge(trim_b, lados_b, ancho, alto),
                    bleed_full_mm: bleed_full,
                    seal: it.seal,
                });
            }
        }

        let guides = if s.cut_guides.enabled {
            guides(
                &por_fila,
                ancho,
                alto,
                s.cut_guides.offset_mm,
                s.cut_guides.length_mm,
            )
        } else {
            Vec::new()
        };

        pages.push(Page {
            index: pages.len() as u32,
            sheet: hoja,
            side: SheetSide::Front,
            width_mm: ancho,
            height_mm: alto,
            slots: frontales,
            guides,
            big,
        });
        if duplex {
            pages.push(Page {
                index: pages.len() as u32,
                sheet: hoja,
                side: SheetSide::Back,
                width_mm: ancho,
                height_mm: alto,
                slots: traseras,
                // Las guías van solo en el frente: en el dorso, al trasluz, se
                // confundirían con las del otro lado.
                guides: Vec::new(),
                big,
            });
        }
    }
    hojas.len() as u32
}

fn grid_cells(g: &Grid, cw: f64, ch: f64, gap: f64) -> Vec<RectMm> {
    (0..g.rows)
        .flat_map(|r| (0..g.cols).map(move |c| (r, c)))
        .map(|(r, c)| g.cell(r, c, cw, ch, gap))
        .collect()
}

/// Calcula el plan de páginas de un deck. Las cartas grandes (planos,
/// planes, Vanguard) van al final en hojas propias, con su rejilla y el
/// mismo papel, márgenes y separación.
pub fn plan(deck: &Deck) -> Result<PagePlan, LayoutError> {
    let s: &PrintSettings = &deck.settings;
    let (ancho, alto) = s.paper.oriented_mm(s.landscape);
    let (cw, ch) = (s.card_size.width_mm, s.card_size.height_mm);
    let g = grid(ancho, alto, cw, ch, s.gap_mm, s.min_margin_mm, s.bleed_mm)?;
    let cells = grid_cells(&g, cw, ch, s.gap_mm);

    let mut warnings = Vec::new();
    let items = items(deck, &mut warnings);
    let (grandes, normales): (Vec<&Item>, Vec<&Item>) = items.iter().partition(|i| i.large);

    let mut pages = Vec::new();
    let mut hojas = paginate(&normales, &g, &cells, s, ancho, alto, 0, false, &mut pages);
    let (mut big_grid, mut big_cells) = (None, Vec::new());
    let mut colocadas = normales.len() as u32;
    if !grandes.is_empty() {
        let (gw, gh) = crate::diseno::maquetacion::medida_grande();
        match grid(ancho, alto, gw, gh, s.gap_mm, s.min_margin_mm, s.bleed_mm) {
            Ok(g2) => {
                let c2 = grid_cells(&g2, gw, gh, s.gap_mm);
                hojas += paginate(&grandes, &g2, &c2, s, ancho, alto, hojas, true, &mut pages);
                colocadas += grandes.len() as u32;
                big_grid = Some(g2);
                big_cells = c2;
            }
            // En un papel pequeño no caben: las normales salen igual.
            Err(_) => warnings.push(PlanWarning::BigCardsDoNotFit {
                count: grandes.len() as u32,
            }),
        }
    }

    Ok(PagePlan {
        sheets: hojas,
        placed: colocadas,
        grid: g,
        cells,
        pages,
        warnings,
        big_grid,
        big_cells,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use crate::paper::PaperFormat;

    fn img(n: &str) -> FaceImage {
        FaceImage {
            blob: n.repeat(64).chars().take(64).collect(),
            width: 745,
            height: 1040,
            origin: ImageOrigin::ScryfallPng,
        }
    }

    fn card(id: &str) -> DeckCard {
        DeckCard {
            id: id.into(),
            source: CardSource::Scryfall {
                scryfall_id: id.into(),
            },
            front: Some(img("a")),
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta::default(),
            design: None,
            mark: None,
        }
    }

    fn dfc(id: &str) -> DeckCard {
        DeckCard {
            back: BackSpec::Dfc { image: img("d") },
            ..card(id)
        }
    }

    fn deck(cards: Vec<DeckCard>, s: PrintSettings) -> Deck {
        Deck {
            id: "d".into(),
            name: "t".into(),
            decklist_text: String::new(),
            cards,
            settings: s,
            default_back: Some(img("b")),
            schema_version: DECK_SCHEMA_VERSION,
        }
    }

    fn n(k: usize) -> Vec<DeckCard> {
        (0..k).map(|i| card(&format!("c{i}"))).collect()
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn ten_cards_on_a4_are_two_sheets() {
        let p = plan(&deck(n(10), PrintSettings::default())).unwrap();
        assert_eq!(p.sheets, 2);
        assert_eq!(p.pages.len(), 2);
        assert_eq!(p.pages[0].slots.len(), 9);
        assert_eq!(p.pages[1].slots.len(), 1);
        assert!(p.pages.iter().all(|pg| pg.side == SheetSide::Front));
        assert!(near(p.pages[0].slots[0].trim.x, 8.5) && near(p.pages[0].slots[0].trim.y, 14.5));
    }

    #[test]
    fn duplex_pages_alternate_front_back() {
        let s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        let p = plan(&deck(n(10), s)).unwrap();
        let lados: Vec<SheetSide> = p.pages.iter().map(|pg| pg.side).collect();
        use SheetSide::*;
        assert_eq!(lados, vec![Front, Back, Front, Back]);
    }

    #[test]
    fn long_edge_portrait_mirrors_columns() {
        let s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        let p = plan(&deck(n(9), s)).unwrap();
        let frente = &p.pages[0].slots[0];
        let dorso = &p.pages[1].slots[0];
        // (fila 0, col 0) → su dorso cae donde está la columna 2.
        assert!(near(dorso.trim.x, p.cells[2].x), "{dorso:?}");
        assert!(near(dorso.trim.y, frente.trim.y));
        assert_eq!(dorso.image, Some(img("b")));
    }

    #[test]
    fn back_is_never_rotated() {
        for landscape in [false, true] {
            let s = PrintSettings {
                duplex: Duplex::LongEdge,
                landscape,
                ..Default::default()
            };
            let p = plan(&deck(n(9), s)).unwrap();
            let dorso = &p.pages[1].slots[0];
            // Siempre espejo en x: la fila no cambia.
            assert!(near(dorso.trim.y, p.pages[0].slots[0].trim.y), "{dorso:?}");
        }
    }

    #[test]
    fn old_short_edge_reads_as_long_edge() {
        let d: Duplex = serde_json::from_str("\"shortEdge\"").unwrap();
        assert_eq!(d, Duplex::LongEdge);
    }

    #[test]
    fn back_offset_is_measured_from_front() {
        // +1 mm en x (marco frontal) mueve el dorso −1 mm en la página trasera.
        let mut s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        let sin = plan(&deck(n(1), s.clone())).unwrap().pages[1].slots[0].trim;
        s.row_offsets.back = vec![Offset {
            x_mm: 1.0,
            y_mm: 0.0,
        }];
        let con = plan(&deck(n(1), s)).unwrap().pages[1].slots[0].trim;
        assert!(near(con.x, sin.x - 1.0), "{sin:?} → {con:?}");
    }

    #[test]
    fn front_offset_moves_only_its_row() {
        let s = PrintSettings {
            row_offsets: RowOffsets {
                front: vec![
                    Offset::default(),
                    Offset {
                        x_mm: 0.5,
                        y_mm: -0.25,
                    },
                ],
                back: vec![],
            },
            ..Default::default()
        };
        let p = plan(&deck(n(9), s)).unwrap();
        let sl = &p.pages[0].slots;
        assert!(near(sl[0].trim.x, p.cells[0].x));
        assert!(near(sl[3].trim.x, p.cells[3].x + 0.5));
        assert!(near(sl[3].trim.y, p.cells[3].y - 0.25));
        assert!(near(sl[6].trim.x, p.cells[6].x));
    }

    #[test]
    fn factory_values_leave_a_white_gap() {
        let p = plan(&deck(n(9), PrintSettings::default())).unwrap();
        let s = &p.pages[0].slots;
        assert!(near(s[1].bleed.x - s[0].bleed.right(), 2.0));
        assert!(near(s[0].bleed.w, s[0].trim.w));
    }

    #[test]
    fn adjacent_bleeds_touch_without_overlap() {
        let s = PrintSettings {
            bleed_mm: 1.0,
            ..Default::default()
        };
        let p = plan(&deck(n(9), s)).unwrap();
        let s = &p.pages[0].slots;
        assert!(near(s[0].bleed.right(), s[1].bleed.x));
        assert!(near(s[0].bleed.bottom(), s[3].bleed.y));
        // Hacia fuera, el sangrado completo.
        assert!(near(s[0].bleed.x, s[0].trim.x - 1.0));
    }

    #[test]
    fn without_gap_no_inner_bleed() {
        let s = PrintSettings {
            gap_mm: 0.0,
            bleed_mm: 1.0,
            ..Default::default()
        };
        let p = plan(&deck(n(9), s)).unwrap();
        let sl = &p.pages[0].slots;
        assert!(near(sl[0].bleed.right(), sl[0].trim.right()));
        assert!(near(sl[0].bleed.x, sl[0].trim.x - 1.0));
    }

    #[test]
    fn no_bleed_leaves_the_paper_in_any_format() {
        for paper in PaperFormat::TODOS {
            for landscape in [false, true] {
                for duplex in [Duplex::Off, Duplex::LongEdge] {
                    let s = PrintSettings {
                        paper,
                        landscape,
                        duplex,
                        bleed_mm: 3.0,
                        ..Default::default()
                    };
                    let p = plan(&deck(n(20), s)).unwrap();
                    for pg in &p.pages {
                        for sl in &pg.slots {
                            let b = sl.bleed;
                            assert!(b.x >= -1e-9 && b.y >= -1e-9, "{paper:?}");
                            assert!(b.right() <= pg.width_mm + 1e-9, "{paper:?}");
                            assert!(b.bottom() <= pg.height_mm + 1e-9, "{paper:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn mirroring_twice_returns_to_place() {
        for (duplex, landscape) in [(Duplex::LongEdge, false), (Duplex::LongEdge, true)] {
            let s = PrintSettings {
                duplex,
                landscape,
                ..Default::default()
            };
            let p = plan(&deck(n(9), s.clone())).unwrap();
            let (w, _) = s.paper.oriented_mm(landscape);
            for (f, b) in p.pages[0].slots.iter().zip(&p.pages[1].slots) {
                let vuelta = RectMm {
                    x: w - b.trim.x - b.trim.w,
                    ..b.trim
                };
                assert!(near(vuelta.x, f.trim.x) && near(vuelta.y, f.trim.y));
            }
        }
    }

    // ── Tabla de modos DFC ──────────────────────────────────────────────

    #[test]
    fn dfc_without_duplex_prints_front_and_warns() {
        let p = plan(&deck(vec![dfc("x"), card("y")], PrintSettings::default())).unwrap();
        assert_eq!(p.placed, 2);
        assert_eq!(p.pages.len(), 1);
        assert!(p
            .warnings
            .contains(&PlanWarning::DfcWithoutBack { count: 1 }));
    }

    #[test]
    fn dfc_pairs_without_duplex_print_both_faces() {
        let s = PrintSettings {
            interleave_dfc: true,
            ..Default::default()
        };
        let p = plan(&deck(vec![dfc("x"), card("y")], s)).unwrap();
        let sl = &p.pages[0].slots;
        assert_eq!(sl.len(), 3);
        assert_eq!(
            (sl[0].face, sl[1].face, sl[2].face),
            (SlotFace::Front, SlotFace::DfcFace, SlotFace::Front)
        );
        assert_eq!(sl[1].image, Some(img("d")));
        assert!(!sl[1].apply_edits);
        assert!(p.warnings.is_empty());
    }

    #[test]
    fn duplex_dfc_puts_back_face_on_the_back() {
        let s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        let p = plan(&deck(vec![dfc("x"), card("y")], s)).unwrap();
        let dorsos = &p.pages[1].slots;
        assert_eq!(dorsos[0].image, Some(img("d")));
        assert_eq!(dorsos[1].image, Some(img("b")));
    }

    #[test]
    fn duplex_dfc_with_pairs_uses_deck_back_on_both() {
        let s = PrintSettings {
            duplex: Duplex::LongEdge,
            interleave_dfc: true,
            ..Default::default()
        };
        let p = plan(&deck(vec![dfc("x")], s)).unwrap();
        assert_eq!(p.pages[0].slots.len(), 2);
        let dorsos = &p.pages[1].slots;
        assert_eq!(dorsos.len(), 2);
        assert!(dorsos.iter().all(|d| d.image == Some(img("b"))));
    }

    #[test]
    fn hide_dfc_removes_them_from_plan() {
        let s = PrintSettings {
            dfc_filter: DfcFilter::HideDfc,
            ..Default::default()
        };
        let p = plan(&deck(vec![dfc("x"), card("y")], s)).unwrap();
        assert_eq!(p.placed, 1);
        assert_eq!(p.pages[0].slots[0].card_id, "y");
    }

    #[test]
    fn duplex_without_deck_back_warns_and_leaves_blank() {
        let s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        let mut d = deck(n(2), s);
        d.default_back = None;
        let p = plan(&d).unwrap();
        assert!(p
            .warnings
            .contains(&PlanWarning::MissingDefaultBack { count: 2 }));
        assert!(p.pages[1].slots.iter().all(|s| s.image.is_none()));
    }

    #[test]
    fn guides_only_on_front_and_inside_paper() {
        let mut s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        s.cut_guides.enabled = true;
        let p = plan(&deck(n(9), s)).unwrap();
        let g = &p.pages[0].guides;
        // 3 columnas × 2 bordes × (arriba + abajo) + 3 filas × 2 bordes × (izq + der)
        assert_eq!(g.len(), 12 + 12);
        assert!(p.pages[1].guides.is_empty());
        for l in g {
            assert!(l.x1 >= 0.0 && l.x2 <= 210.0 && l.y1 >= 0.0 && l.y2 <= 297.0);
        }
        // Las de arriba terminan justo encima del borde de la primera fila.
        assert!(g.iter().any(|l| near(l.y2, 14.5) && near(l.y1, 9.5)));
    }

    #[test]
    fn blank_slot_takes_a_cell_without_a_back() {
        let s = PrintSettings {
            duplex: Duplex::LongEdge,
            ..Default::default()
        };
        let mut cartas = n(2);
        cartas.insert(
            1,
            DeckCard {
                source: CardSource::Blank,
                front: None,
                ..card("hueco")
            },
        );
        let p = plan(&deck(cartas, s)).unwrap();
        assert_eq!(p.pages[0].slots.len(), 3);
        assert_eq!(p.pages[1].slots.len(), 2);
        assert!(p.warnings.is_empty());
    }

    fn flat_one(id: &str) -> DeckCard {
        let mut d = crate::diseno::modelo::tests::diseno_de_prueba();
        d.card.layout = "planar".into();
        d.card.oversized = true;
        DeckCard {
            design: Some(d),
            ..card(id)
        }
    }

    /// 60 cartas normales y 10 planos (paso 5.11): las hojas normales y
    /// después las de planos, con su medida exacta.
    #[test]
    fn big_cards_go_last_on_their_own_sheets() {
        let mut cartas: Vec<DeckCard> = (0..60).map(|i| card(&format!("n{i}"))).collect();
        // Mezcladas en el deck: el plan las saca al final igual.
        for i in 0..10 {
            cartas.insert(i * 6, flat_one(&format!("p{i}")));
        }
        let s = PrintSettings::default();
        let p = plan(&deck(cartas, s)).unwrap();
        let g2 = p.big_grid.clone().unwrap();
        assert_eq!((g2.cols, g2.rows), (2, 2), "A4: 4 planos por hoja");
        let normales: Vec<_> = p.pages.iter().filter(|x| !x.big).collect();
        let grandes: Vec<_> = p.pages.iter().filter(|x| x.big).collect();
        assert_eq!(normales.len(), 7, "60 cartas de 9 en 9");
        assert_eq!(grandes.len(), 3, "10 planos de 4 en 4");
        assert!(
            p.pages.iter().position(|x| x.big) == Some(7),
            "las grandes, al final"
        );
        for pg in &grandes {
            for sl in &pg.slots {
                assert!(sl.card_id.starts_with('p'));
                assert!((sl.trim.w - 88.9).abs() < 1e-9 && (sl.trim.h - 127.0).abs() < 1e-9);
            }
        }
        for pg in &normales {
            assert!(pg.slots.iter().all(|sl| sl.card_id.starts_with('n')));
        }
        assert_eq!(p.sheets, 10);
        assert_eq!(p.placed, 70);
    }

    /// Sin cartas grandes, el plan es exactamente el de antes.
    #[test]
    fn without_big_cards_plan_is_unchanged() {
        let cartas: Vec<DeckCard> = (0..20).map(|i| card(&format!("n{i}"))).collect();
        let p = plan(&deck(cartas, PrintSettings::default())).unwrap();
        assert!(p.big_grid.is_none() && p.big_cells.is_empty());
        assert!(p.pages.iter().all(|x| !x.big));
        assert_eq!(p.pages.len(), 3);
    }

    /// En un papel donde no cabe una carta grande, las normales salen igual.
    #[test]
    fn normal_cards_print_even_if_big_do_not_fit() {
        let s = PrintSettings {
            paper: PaperFormat::Photo4x6,
            landscape: true,
            ..Default::default()
        };
        let p = plan(&deck(vec![card("n0"), flat_one("p0")], s)).unwrap();
        assert!(p
            .warnings
            .contains(&PlanWarning::BigCardsDoNotFit { count: 1 }));
        assert_eq!(p.placed, 1);
        assert!(p.pages.iter().all(|x| !x.big));
    }
}
