//! **Which layout each card takes** (Phase 5 of the 2.0 plan).
//!
//! Scryfall gives a `layout` per card, but it is not enough: Aftermath, Fuse and
//! Room come as `split`, battles as `transform`, and planeswalkers,
//! dungeons and cards with Station as `normal`. Here we go
//! from `(layout, keywords, type, text)` to a [`CardLayout`] of the card and
//! a [`Body`] per face (what goes in its rules box).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::model::{CardData, FaceData};

/// How the whole card is composed.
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
    /// Prepare: like adventure, with the spell on the right.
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

/// What goes in the rules box of a face.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Body {
    /// Rules and flavor, nothing else.
    Text,
    /// Loyalty abilities with their shield.
    Loyalty,
    /// Vertical chapters, with the art on the right.
    Chapters,
    /// Levels of a Class.
    Levels,
    /// To solve / Solved of a Case.
    Case,
    /// Level bands with their power/toughness.
    Leveler,
    /// Station thresholds.
    Station,
    /// The Prototype box.
    Prototype,
    /// Rooms of a dungeon.
    Dungeon,
}

/// How many printed faces it has (double-faced ones have their own back).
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

    /// Large-size card (planes, schemes and Vanguard printed large).
    pub fn is_large(self) -> bool {
        matches!(
            self,
            CardLayout::Plane | CardLayout::Scheme | CardLayout::Vanguard
        )
    }

    /// Composed of two halves on a single face.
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

/// The printed faces of a particular card: those of its layout, but no
/// more than it has (the melded card of a meld, designed alone, is one).
pub fn printed_faces(c: &CardData) -> usize {
    card_layout(c).0.printed_faces().min(c.faces.len()).max(1)
}

/// Is face (or part) `face` of the design painted with its own
/// art? Each printed face, yes; also both halves of split,
/// Fuse, Room and Aftermath cards. The second part of an
/// adventure, Prepare or flip shows that of the first, as printed ones do.
pub fn has_own_art(c: &CardData, face: usize) -> bool {
    let (m, _) = card_layout(c);
    face < c.faces.len().max(1)
        && (face < printed_faces(c) || ((m.is_split() || m == CardLayout::Aftermath) && face < 2))
}

/// The layout of a card. The `bool` says whether the layout is unknown
/// (it falls back to `Normal` and a warning is given).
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

/// The body of a face: it comes from the type of that face (a transform card may
/// have a saga in front and a planeswalker behind) and, if not, from the card.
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

/// A part of the structured text, to show it in the editor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LayoutPart {
    /// The mark on the left (`+1`, `I, II`, `2-6`, `8+`…).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(rename = "marca")]
    pub mark: Option<String>,
    /// The header (`{1}{U}: Nivel 2`, `Resolver`…).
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

/// How a face is going to be laid out, for the editor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LayoutSummary {
    #[serde(rename = "maquetacion")]
    pub card_layout: CardLayout,
    #[serde(rename = "carasImpresas")]
    pub printed_faces: u32,
    /// The text split into abilities, chapters, levels… (empty if it is
    /// normal text or does not follow the pattern).
    #[serde(rename = "partes")]
    pub parts: Vec<LayoutPart>,
    /// Whether this face (or part) has its own art; if not, it shows that of
    /// the first one (the second part of an adventure or a flip).
    #[serde(rename = "artePropio")]
    pub own_art: bool,
}

/// The summary of a face of a design.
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

/// The size of the printed card in mm (width × height, in portrait).
pub fn large_size_mm() -> (f64, f64) {
    // Planes, schemes and Vanguard: 3.5 × 5 inches (88.9 × 127 mm).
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

    /// The table of §2 of the Phase 5 sub-plan, row by row.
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
