//! **Qué maquetación lleva cada carta** (Fase 5 del plan de la 2.0).
//!
//! Scryfall da un `layout` por carta, pero no basta: Secuela, Fusionar y
//! Habitación vienen como `split`, las batallas como `transform`, y los
//! planeswalkers, mazmorras y cartas con Estación como `normal`. Aquí se pasa
//! de `(layout, keywords, tipo, texto)` a una [`Maquetacion`] de la carta y a
//! un [`Cuerpo`] por cara (lo que va en su caja de reglas).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::model::{CardData, FaceData};

/// Cómo se compone la carta entera.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CardLayout {
    Normal,
    #[serde(rename = "ficha")]
    Token,
    Planeswalker,
    Saga,
    #[serde(rename = "clase")]
    Class,
    #[serde(rename = "caso")]
    Case,
    #[serde(rename = "partida")]
    Split,
    #[serde(rename = "fusionar")]
    Fuse,
    #[serde(rename = "secuela")]
    Aftermath,
    #[serde(rename = "habitacion")]
    Room,
    #[serde(rename = "aventura")]
    Adventure,
    /// Preparar: como la aventura, con el hechizo a la derecha.
    #[serde(rename = "preparar")]
    Prepare,
    Flip,
    #[serde(rename = "transformable")]
    Transform,
    Mdfc,
    #[serde(rename = "batalla")]
    Battle,
    Meld,
    Reversible,
    #[serde(rename = "fichaDosCaras")]
    DoubleFacedToken,
    Leveler,
    #[serde(rename = "prototipo")]
    Prototype,
    #[serde(rename = "mutar")]
    Mutate,
    #[serde(rename = "estacion")]
    Station,
    #[serde(rename = "emblema")]
    Emblem,
    #[serde(rename = "mazmorra")]
    Dungeon,
    #[serde(rename = "plano")]
    Plane,
    #[serde(rename = "plan")]
    Scheme,
    Vanguard,
}

/// Lo que va en la caja de reglas de una cara.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Body {
    /// Reglas y sabor, sin más.
    Text,
    /// Habilidades de lealtad con su escudo.
    Loyalty,
    /// Capítulos en vertical, con el arte a la derecha.
    Chapters,
    /// Niveles de una Clase.
    Levels,
    /// Resolver / Resuelto de un Caso.
    Case,
    /// Franjas de nivel con su fuerza/resistencia.
    Leveler,
    /// Umbrales de Estación.
    Station,
    /// El recuadro del Prototipo.
    Prototype,
    /// Salas de una mazmorra.
    Dungeon,
}

/// Cuántas caras impresas tiene (las de doble cara van con dorso propio).
impl CardLayout {
    pub fn printed_faces(self) -> usize {
        match self {
            CardLayout::Transform
            | CardLayout::Mdfc
            | CardLayout::Battle
            | CardLayout::Meld
            | CardLayout::Reversible
            | CardLayout::DoubleFacedToken => 2,
            _ => 1,
        }
    }

    /// Carta de tamaño grande (planos, planes y Vanguard impresos grandes).
    pub fn is_large(self) -> bool {
        matches!(
            self,
            CardLayout::Plane | CardLayout::Scheme | CardLayout::Vanguard
        )
    }

    /// Se compone de dos mitades en una sola cara.
    pub fn is_split(self) -> bool {
        matches!(
            self,
            CardLayout::Split | CardLayout::Fuse | CardLayout::Room
        )
    }
}

fn type_line_in(f: Option<&FaceData>) -> &str {
    f.map_or("", |f| f.type_line.en.as_str())
}

fn has_word(card_type: &str, word: &str) -> bool {
    card_type
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .any(|p| p == word)
}

fn has_station(c: &CardData) -> bool {
    c.keywords.iter().any(|k| k == "Station")
        || c.faces.iter().any(|f| {
            f.rules
                .en
                .lines()
                .any(|l| l.starts_with("Station (") || l.starts_with("Station."))
        })
}

/// Las caras impresas de una carta concreta: las de su maquetación, pero no
/// más de las que tiene (la carta fundida de un meld, diseñada sola, es una).
pub fn printed_faces(c: &CardData) -> usize {
    card_layout(c).0.printed_faces().min(c.faces.len()).max(1)
}

/// ¿La cara (o parte) `cara` del diseño se pinta con su propia
/// ilustración? Cada cara impresa, sí; además, las dos mitades de las
/// partidas, Fusionar, Habitaciones y Secuelas. La segunda parte de una
/// aventura, Preparar o flip enseña la de la primera, como las impresas.
pub fn has_own_art(c: &CardData, face: usize) -> bool {
    let (m, _) = card_layout(c);
    face < c.faces.len().max(1)
        && (face < printed_faces(c) || ((m.is_split() || m == CardLayout::Aftermath) && face < 2))
}

/// La maquetación de una carta. El `bool` dice si el layout no se conoce
/// (cae a `Normal` y se avisa).
pub fn card_layout(c: &CardData) -> (CardLayout, bool) {
    let first = c.faces.first();
    let card_type = type_line_in(first);
    let kw = |k: &str| c.keywords.iter().any(|x| x.eq_ignore_ascii_case(k));
    let m = match c.layout.as_str() {
        "split" => {
            if kw("Fuse") {
                CardLayout::Fuse
            } else if kw("Aftermath") {
                CardLayout::Aftermath
            } else if c.faces.iter().any(|f| has_word(&f.type_line.en, "Room")) {
                CardLayout::Room
            } else {
                CardLayout::Split
            }
        }
        "flip" => CardLayout::Flip,
        "adventure" => CardLayout::Adventure,
        "prepare" => CardLayout::Prepare,
        "transform" | "battle" if has_word(card_type, "Battle") => CardLayout::Battle,
        "transform" => CardLayout::Transform,
        "modal_dfc" => CardLayout::Mdfc,
        "meld" => CardLayout::Meld,
        "reversible_card" => CardLayout::Reversible,
        "double_faced_token" if has_word(card_type, "Dungeon") => CardLayout::Dungeon,
        "double_faced_token" => CardLayout::DoubleFacedToken,
        "leveler" => CardLayout::Leveler,
        "class" => CardLayout::Class,
        "case" => CardLayout::Case,
        "saga" => CardLayout::Saga,
        "prototype" => CardLayout::Prototype,
        "mutate" => CardLayout::Mutate,
        "emblem" => CardLayout::Emblem,
        "planar" => CardLayout::Plane,
        "scheme" => CardLayout::Scheme,
        "vanguard" => CardLayout::Vanguard,
        "token" => CardLayout::Token,
        "normal" => {
            if has_word(card_type, "Dungeon") {
                CardLayout::Dungeon
            } else if has_word(card_type, "Planeswalker") {
                CardLayout::Planeswalker
            } else if has_station(c) {
                CardLayout::Station
            } else if c.is_token() {
                CardLayout::Token
            } else {
                CardLayout::Normal
            }
        }
        _ => return (CardLayout::Normal, true),
    };
    (m, false)
}

/// El cuerpo de una cara: sale del tipo de esa cara (una transformable puede
/// tener una saga delante y un planeswalker detrás) y, si no, de la carta.
pub fn body_of(c: &CardData, face: usize) -> Body {
    let f = c.faces.get(face);
    let card_type = type_line_in(f);
    if has_word(card_type, "Planeswalker") {
        return Body::Loyalty;
    }
    if has_word(card_type, "Saga") {
        return Body::Chapters;
    }
    if has_word(card_type, "Class") {
        return Body::Levels;
    }
    if has_word(card_type, "Case") {
        return Body::Case;
    }
    if has_word(card_type, "Dungeon") {
        return Body::Dungeon;
    }
    match c.layout.as_str() {
        "leveler" => Body::Leveler,
        "prototype" => Body::Prototype,
        _ if face == 0 && has_station(c) => Body::Station,
        _ => Body::Text,
    }
}

/// Una parte del texto estructurado, para enseñarla en el editor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LayoutPart {
    /// La marca de la izquierda (`+1`, `I, II`, `2-6`, `8+`…).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(rename = "marca")]
    pub mark: Option<String>,
    /// La cabecera (`{1}{U}: Nivel 2`, `Resolver`…).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(rename = "cabecera")]
    pub header: Option<String>,
    #[serde(rename = "texto")]
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(rename = "fr")]
    pub pt: Option<String>,
}

/// Cómo se va a maquetar una cara, para el editor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LayoutSummary {
    #[serde(rename = "maquetacion")]
    pub card_layout: CardLayout,
    #[serde(rename = "carasImpresas")]
    pub printed_faces: u32,
    /// El texto partido en habilidades, capítulos, niveles… (vacío si es
    /// texto normal o no sigue el patrón).
    #[serde(rename = "partes")]
    pub parts: Vec<LayoutPart>,
    /// Si esta cara (o parte) lleva su propia ilustración; si no, enseña la
    /// de la primera (la segunda parte de una aventura o una flip).
    #[serde(rename = "artePropio")]
    pub own_art: bool,
}

/// El resumen de una cara de un diseño.
pub fn layout_summary(
    d: &super::model::CardDesign,
    face: usize,
    lang: super::model::DesignLang,
) -> LayoutSummary {
    use super::structure as es;
    let (m, _) = card_layout(&d.card);
    let rules = super::draft::effective_rules(d, face, lang);
    let spans = |t: Vec<es::Tier>| -> Vec<LayoutPart> {
        if t.len() < 2 {
            return Vec::new();
        }
        t.into_iter()
            .map(|x| LayoutPart {
                mark: None,
                header: x.header,
                text: x.text.join("\n"),
                pt: x.pt,
            })
            .collect()
    };
    let parts = match body_of(&d.card, face) {
        Body::Loyalty => {
            let h = es::planeswalker(&rules);
            if h.iter().all(|x| x.cost.is_none()) {
                Vec::new()
            } else {
                h.into_iter()
                    .map(|x| LayoutPart {
                        mark: x.cost,
                        header: None,
                        text: x.text,
                        pt: None,
                    })
                    .collect()
            }
        }
        Body::Chapters => es::saga(&rules)
            .chapters
            .into_iter()
            .map(|c| LayoutPart {
                mark: Some(
                    c.numbers
                        .iter()
                        .map(|n| es::to_roman(*n))
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
                header: None,
                text: c.text,
                pt: None,
            })
            .collect(),
        Body::Levels => spans(es::class_tiers(&rules)),
        Body::Case => spans(es::case_tiers(&rules)),
        Body::Leveler => spans(es::leveler(&rules))
            .into_iter()
            .map(|p| LayoutPart {
                mark: p.header,
                header: None,
                ..p
            })
            .collect(),
        Body::Station => spans(es::station_tiers(&rules))
            .into_iter()
            .map(|p| LayoutPart {
                mark: p.header,
                header: None,
                ..p
            })
            .collect(),
        Body::Prototype => es::prototype(&rules)
            .map(|p| {
                vec![LayoutPart {
                    mark: Some(p.cost),
                    header: None,
                    text: p.reminder.unwrap_or_default(),
                    pt: Some(p.pt),
                }]
            })
            .unwrap_or_default(),
        Body::Dungeon => es::dungeon(&rules)
            .into_iter()
            .map(|s| LayoutPart {
                mark: None,
                header: Some(s.name),
                text: s.text,
                pt: None,
            })
            .collect(),
        Body::Text => Vec::new(),
    };
    LayoutSummary {
        card_layout: m,
        printed_faces: printed_faces(&d.card) as u32,
        parts,
        own_art: has_own_art(&d.card, face),
    }
}

/// Las medidas de la carta impresa en mm (ancho × alto, en vertical).
pub fn large_size_mm() -> (f64, f64) {
    // Planos, planes y Vanguard: 3,5 × 5 pulgadas (88,9 × 127 mm).
    (88.9, 127.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::model::ByLang;

    fn face(card_type: &str, rules: &str) -> FaceData {
        FaceData {
            name: "X".into(),
            type_line: ByLang {
                es: card_type.into(),
                en: card_type.into(),
                others: Default::default(),
            },
            rules: ByLang {
                es: rules.into(),
                en: rules.into(),
                others: Default::default(),
            },
            ..FaceData::default()
        }
    }

    fn card(layout: &str, kw: &[&str], faces: Vec<FaceData>) -> CardData {
        CardData {
            layout: layout.into(),
            keywords: kw.iter().map(|s| s.to_string()).collect(),
            faces,
            ..CardData::default()
        }
    }

    /// La tabla de §2 del sub-plan de la Fase 5, fila a fila.
    #[test]
    fn the_layout_table() {
        use CardLayout as M;
        let cases: Vec<(CardData, M)> = vec![
            (
                card(
                    "normal",
                    &[],
                    vec![face("Legendary Planeswalker — Liliana", "+1: X")],
                ),
                M::Planeswalker,
            ),
            (
                card(
                    "saga",
                    &[],
                    vec![face("Enchantment Land — Urza's Saga", "")],
                ),
                M::Saga,
            ),
            (
                card("class", &[], vec![face("Enchantment — Class", "")]),
                M::Class,
            ),
            (
                card("case", &["Solved"], vec![face("Enchantment — Case", "")]),
                M::Case,
            ),
            (
                card("split", &[], vec![face("Instant", ""), face("Instant", "")]),
                M::Split,
            ),
            (
                card(
                    "split",
                    &["Fuse"],
                    vec![face("Instant", ""), face("Instant", "")],
                ),
                M::Fuse,
            ),
            (
                card(
                    "split",
                    &["Aftermath"],
                    vec![face("Sorcery", ""), face("Sorcery", "")],
                ),
                M::Aftermath,
            ),
            (
                card(
                    "split",
                    &[],
                    vec![
                        face("Enchantment — Room", ""),
                        face("Enchantment — Room", ""),
                    ],
                ),
                M::Room,
            ),
            (
                card(
                    "adventure",
                    &[],
                    vec![
                        face("Creature — Giant", ""),
                        face("Instant — Adventure", ""),
                    ],
                ),
                M::Adventure,
            ),
            (
                card(
                    "prepare",
                    &[],
                    vec![face("Creature — Human Wizard", ""), face("Instant", "")],
                ),
                M::Prepare,
            ),
            (
                card(
                    "flip",
                    &[],
                    vec![face("Creature", ""), face("Legendary Creature", "")],
                ),
                M::Flip,
            ),
            (
                card(
                    "transform",
                    &[],
                    vec![face("Creature — Human Wizard", ""), face("Creature", "")],
                ),
                M::Transform,
            ),
            (
                card(
                    "modal_dfc",
                    &[],
                    vec![face("Instant", ""), face("Land", "")],
                ),
                M::Mdfc,
            ),
            (
                card(
                    "transform",
                    &[],
                    vec![face("Battle — Siege", ""), face("Creature", "")],
                ),
                M::Battle,
            ),
            (
                card("meld", &[], vec![face("Legendary Creature — Angel", "")]),
                M::Meld,
            ),
            (
                card(
                    "reversible_card",
                    &[],
                    vec![face("Creature", ""), face("Creature", "")],
                ),
                M::Reversible,
            ),
            (
                card(
                    "double_faced_token",
                    &[],
                    vec![face("Token Creature — Angel", ""), face("Token", "")],
                ),
                M::DoubleFacedToken,
            ),
            (
                card("leveler", &["Level Up"], vec![face("Creature", "")]),
                M::Leveler,
            ),
            (
                card(
                    "prototype",
                    &["Prototype"],
                    vec![face("Artifact Creature", "")],
                ),
                M::Prototype,
            ),
            (
                card("mutate", &["Mutate"], vec![face("Creature — Beast", "")]),
                M::Mutate,
            ),
            (
                card(
                    "normal",
                    &[],
                    vec![face(
                        "Artifact — Spacecraft",
                        "Station (Tap another creature…)\n8+ | Flying",
                    )],
                ),
                M::Station,
            ),
            (
                card("emblem", &[], vec![face("Emblem — Ajani", "")]),
                M::Emblem,
            ),
            (card("normal", &[], vec![face("Dungeon", "")]), M::Dungeon),
            (
                card("planar", &[], vec![face("Plane — Zendikar", "")]),
                M::Plane,
            ),
            (card("scheme", &[], vec![face("Scheme", "")]), M::Scheme),
            (
                card("vanguard", &[], vec![face("Vanguard", "")]),
                M::Vanguard,
            ),
            (
                card("token", &[], vec![face("Token Creature — Goblin", "")]),
                M::Token,
            ),
            (
                card("normal", &[], vec![face("Creature — Bear", "")]),
                M::Normal,
            ),
        ];
        for (c, expected) in cases {
            assert_eq!(card_layout(&c), (expected, false), "{}", c.layout);
        }
    }

    #[test]
    fn made_up_layout_falls_back_to_normal_and_warns() {
        for l in ["augment", "host", "inventado_2031"] {
            let c = card(l, &[], vec![face("Creature", "")]);
            assert_eq!(card_layout(&c), (CardLayout::Normal, true));
        }
    }

    #[test]
    fn each_face_has_its_body() {
        let c = card(
            "transform",
            &[],
            vec![
                face("Enchantment — Saga", "I — X"),
                face("Legendary Planeswalker — Ajani", "+1: X"),
            ],
        );
        assert_eq!(body_of(&c, 0), Body::Chapters);
        assert_eq!(body_of(&c, 1), Body::Loyalty);
        assert_eq!(CardLayout::Transform.printed_faces(), 2);
        assert_eq!(CardLayout::Split.printed_faces(), 1);
    }
}
