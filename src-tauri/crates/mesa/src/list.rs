//! **Listas para jugar.** Un deck puede tener más cartas de las que se juegan
//! (variantes de diseño de una misma carta, alternativas para probar otras
//! sinergias…): una lista elige, de entre ellas, las que van a la partida. En
//! Commander, el comandante (una copia concreta: la variante de diseño que se
//! quiera) y las 99.
//!
//! Aquí solo el dato y su comprobación, puros: el tamaño del formato, las
//! copias de más (salvo las tierras básicas y las cartas que lo permiten) y la
//! identidad de color del comandante. La app junta los datos de cada carta
//! (de Scryfall o del diseño) y guarda las listas.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::format::Format;

/// Una lista para jugar de un deck. Los ids son los de las copias del deck
/// (`DeckCard.id`): así se elige qué variante de diseño se juega.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameList {
    pub id: String,
    #[serde(rename = "nombre")]
    pub name: String,
    /// Uno, o dos con compañero o trasfondo. Vacío fuera de Commander.
    #[serde(rename = "comandantes")]
    pub commanders: Vec<String>,
    /// Las demás cartas que se juegan (sin los comandantes).
    #[serde(rename = "cartas")]
    pub cards: Vec<String>,
}

/// Lo que hace falta saber de una copia del deck para elegirla y comprobar
/// la lista.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ListCard {
    /// El id de la copia en el deck.
    pub id: String,
    /// El nombre de la carta (en inglés: las copias se cuentan por él).
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(rename = "tipo")]
    pub kind: Option<String>,
    /// La identidad de color (`W`, `U`, `B`, `R`, `G`).
    #[serde(rename = "identidad")]
    pub color_identity: Vec<char>,
    /// Criatura legendaria, trasfondo o «can be your commander».
    #[serde(rename = "puedeSerComandante")]
    pub can_be_commander: bool,
    /// Compañero, «Friends forever», «Choose a Background», trasfondo o
    /// «Doctor's companion»: puede ir de comandante con otro.
    #[serde(rename = "conPareja")]
    pub with_partner: bool,
    /// Tierra básica o «A deck can have any number of cards named…».
    #[serde(rename = "sinLimite")]
    pub unlimited: bool,
    /// La huella de la miniatura de la copia (la pone la app; para pintarla).
    #[serde(rename = "imagen")]
    pub image: Option<String>,
    /// Si la copia está marcada en el deck (`variante`, `opcional`, `banquillo`).
    #[serde(rename = "marca")]
    pub mark: Option<String>,
}

/// Lo que puede estar mal en una lista. La pantalla lo escribe con `t()`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export)]
pub enum ListWarning {
    /// No son las cartas que pide el formato (`hasta`: `None` = sin máximo).
    #[serde(rename = "tamano")]
    Size {
        #[serde(rename = "hay")]
        has: u32,
        #[serde(rename = "desde")]
        from_side: u32,
        #[serde(rename = "hasta")]
        until: Option<u32>,
    },
    #[serde(rename = "sinComandante")]
    NoCommander,
    #[serde(rename = "demasiadosComandantes")]
    TooManyCommanders,
    #[serde(rename = "noPuedeSerComandante")]
    CannotBeCommander {
        #[serde(rename = "nombre")]
        name: String,
    },
    /// Dos comandantes y alguno sin compañero ni trasfondo.
    #[serde(rename = "sinPareja")]
    NoPartner,
    /// Más copias de las que deja el formato.
    #[serde(rename = "repetida")]
    Duplicate {
        #[serde(rename = "nombre")]
        name: String,
        #[serde(rename = "veces")]
        times: u32,
    },
    /// Fuera de la identidad de color del comandante.
    #[serde(rename = "fueraDeIdentidad")]
    OutsideColorIdentity {
        #[serde(rename = "nombre")]
        name: String,
    },
    /// Copias de la lista que ya no están en el deck (se ignoran).
    #[serde(rename = "yaNoEstan")]
    NoLongerThere { n: u32 },
}

impl ListWarning {
    /// Si impide empezar la partida. La identidad de color y la pareja de
    /// comandantes solo avisan: los datos pueden faltar (una carta propia
    /// sin vincular) y en casa se juega como se quiera.
    pub fn prevents(&self) -> bool {
        matches!(
            self,
            ListWarning::Size { .. }
                | ListWarning::NoCommander
                | ListWarning::TooManyCommanders
                | ListWarning::Duplicate { .. }
        )
    }
}

/// Las reglas de construcción de un formato que se comprueban.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeckRules {
    pub from_side: u32,
    pub until: Option<u32>,
    /// Copias de una misma carta (`None` = las que se quiera).
    pub copies: Option<u32>,
    pub commander: bool,
}

impl DeckRules {
    pub fn from(format: Format) -> Option<DeckRules> {
        match format {
            Format::Commander => Some(DeckRules {
                from_side: 100,
                until: Some(100),
                copies: Some(1),
                commander: true,
            }),
            Format::Constructed => Some(DeckRules {
                from_side: 60,
                until: None,
                copies: Some(4),
                commander: false,
            }),
            Format::Limited => Some(DeckRules {
                from_side: 40,
                until: None,
                copies: None,
                commander: false,
            }),
            Format::Free => None,
        }
    }

    /// Si un deck con `n` cartas que cuentan necesita una lista: tiene más
    /// de las que caben.
    pub fn requires_list(&self, n: u32) -> bool {
        self.until.is_some_and(|h| n > h)
    }
}

/// Comprueba una lista contra las cartas del deck y el formato.
pub fn check(cards: &[ListCard], list: &GameList, format: Format) -> Vec<ListWarning> {
    let mut notices = Vec::new();
    let by_id: BTreeMap<&str, &ListCard> = cards.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut missing = 0u32;
    let mut take = |ids: &[String]| -> Vec<&ListCard> {
        let mut views = BTreeSet::new();
        ids.iter()
            .filter(|id| views.insert(id.as_str()))
            .filter_map(|id| {
                let c = by_id.get(id.as_str()).copied();
                if c.is_none() {
                    missing += 1;
                }
                c
            })
            .collect()
    };
    let commanders = take(&list.commanders);
    let rest = take(&list.cards);
    if missing > 0 {
        notices.push(ListWarning::NoLongerThere { n: missing });
    }
    let Some(rules) = DeckRules::from(format) else {
        return notices;
    };

    // El tamaño.
    let has = (commanders.len() + rest.len()) as u32;
    if has < rules.from_side || rules.until.is_some_and(|h| has > h) {
        notices.push(ListWarning::Size {
            has,
            from_side: rules.from_side,
            until: rules.until,
        });
    }

    // Los comandantes.
    if rules.commander {
        match commanders.len() {
            0 => notices.push(ListWarning::NoCommander),
            1 | 2 => {}
            _ => notices.push(ListWarning::TooManyCommanders),
        }
        for c in &commanders {
            if !c.can_be_commander {
                notices.push(ListWarning::CannotBeCommander {
                    name: c.name.clone(),
                });
            }
        }
        if commanders.len() == 2 && commanders.iter().any(|c| !c.with_partner) {
            notices.push(ListWarning::NoPartner);
        }
    }

    // Las copias de más, por nombre (las variantes de diseño son la misma carta).
    if let Some(max) = rules.copies {
        let mut times: BTreeMap<&str, u32> = BTreeMap::new();
        for c in commanders.iter().chain(rest.iter()) {
            if !c.unlimited {
                *times.entry(c.name.as_str()).or_default() += 1;
            }
        }
        for (name, n) in times {
            if n > max {
                notices.push(ListWarning::Duplicate {
                    name: name.to_string(),
                    times: n,
                });
            }
        }
    }

    // La identidad de color.
    if rules.commander && !commanders.is_empty() {
        let color_identity: BTreeSet<char> = commanders
            .iter()
            .flat_map(|c| c.color_identity.iter().copied())
            .collect();
        let mut out = BTreeSet::new();
        for c in &rest {
            if c.color_identity.iter().any(|x| !color_identity.contains(x)) {
                out.insert(c.name.clone());
            }
        }
        notices.extend(
            out.into_iter()
                .map(|name| ListWarning::OutsideColorIdentity { name }),
        );
    }
    notices
}

/// Si el texto de reglas permite cualquier número de copias.
pub fn unlimited_by_text(oracle: &str) -> bool {
    let t = oracle.to_lowercase();
    t.contains("a deck can have any number of cards named") || t.contains("a deck can have up to")
}

/// Si una carta puede ir de comandante, y si puede ir con otro.
pub fn commander_by_text(kind: &str, oracle: &str, keywords: &[String]) -> (bool, bool) {
    let kind = kind.to_lowercase();
    let front = kind.split(" // ").next().unwrap_or(&kind);
    let t = oracle.to_lowercase();
    let background = front.contains("background");
    let can = (front.contains("legendary") && front.contains("creature"))
        || background
        || t.contains("can be your commander");
    let partner = background
        || keywords.iter().any(|k| {
            let k = k.to_lowercase();
            k.starts_with("partner") || k == "friends forever" || k == "doctor's companion"
        })
        || t.contains("partner")
        || t.contains("choose a background")
        || t.contains("friends forever")
        || t.contains("doctor's companion");
    (can, partner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str, name: &str, color_identity: &str) -> ListCard {
        ListCard {
            id: id.into(),
            name: name.into(),
            kind: Some("Creature".into()),
            color_identity: color_identity.chars().collect(),
            can_be_commander: false,
            with_partner: false,
            unlimited: false,
            image: None,
            mark: None,
        }
    }

    /// Un deck de 110: un comandante en dos variantes de diseño, 105 cartas
    /// distintas y 3 bosques.
    fn deck() -> Vec<ListCard> {
        let mut v = Vec::new();
        for (id, _) in [("cmd-a", 0), ("cmd-b", 1)] {
            let mut c = card(id, "Kruphix", "UG");
            c.can_be_commander = true;
            v.push(c);
        }
        for i in 0..105 {
            v.push(card(&format!("c{i}"), &format!("Carta {i}"), "G"));
        }
        for i in 0..3 {
            let mut c = card(&format!("b{i}"), "Forest", "");
            c.unlimited = true;
            v.push(c);
        }
        v
    }

    fn list(commanders: &[&str], cards: Vec<String>) -> GameList {
        GameList {
            id: "l".into(),
            name: "Prueba".into(),
            commanders: commanders.iter().map(|s| s.to_string()).collect(),
            cards,
        }
    }

    #[test]
    fn one_commander_variant_and_99_is_valid() {
        let mut cards: Vec<String> = (0..96).map(|i| format!("c{i}")).collect();
        cards.extend((0..3).map(|i| format!("b{i}")));
        let notices = check(&deck(), &list(&["cmd-b"], cards), Format::Commander);
        assert!(notices.is_empty(), "{notices:?}");
    }

    #[test]
    fn too_many_no_commander_and_duplicates() {
        let cards: Vec<String> = (0..105).map(|i| format!("c{i}")).collect();
        let notices = check(&deck(), &list(&[], cards), Format::Commander);
        assert!(notices.contains(&ListWarning::NoCommander));
        assert!(notices.contains(&ListWarning::Size {
            has: 105,
            from_side: 100,
            until: Some(100)
        }));
        // Las dos variantes del comandante son la misma carta.
        let mut cards: Vec<String> = (0..98).map(|i| format!("c{i}")).collect();
        cards.push("cmd-a".into());
        let notices = check(&deck(), &list(&["cmd-b"], cards), Format::Commander);
        assert_eq!(
            notices,
            vec![ListWarning::Duplicate {
                name: "Kruphix".into(),
                times: 2
            }]
        );
        assert!(notices.iter().all(ListWarning::prevents));
    }

    #[test]
    fn identity_only_warns() {
        let mut d = deck();
        d.push(card("roja", "Shock", "R"));
        let mut cards: Vec<String> = (0..98).map(|i| format!("c{i}")).collect();
        cards.push("roja".into());
        let notices = check(&d, &list(&["cmd-a"], cards), Format::Commander);
        assert_eq!(
            notices,
            vec![ListWarning::OutsideColorIdentity {
                name: "Shock".into()
            }]
        );
        assert!(!notices[0].prevents());
    }

    #[test]
    fn missing_cards_are_counted_apart() {
        let mut cards: Vec<String> = (0..99).map(|i| format!("c{i}")).collect();
        cards.push("borrada".into());
        let notices = check(&deck(), &list(&["cmd-a"], cards), Format::Commander);
        assert_eq!(notices, vec![ListWarning::NoLongerThere { n: 1 }]);
    }

    #[test]
    fn sixty_card_decks_allow_four_copies() {
        let mut d = deck();
        for i in 0..5 {
            d.push(card(&format!("bolt{i}"), "Lightning Bolt", "R"));
        }
        let mut cards: Vec<String> = (0..55).map(|i| format!("c{i}")).collect();
        cards.extend((0..5).map(|i| format!("bolt{i}")));
        let notices = check(&d, &list(&[], cards), Format::Constructed);
        assert_eq!(
            notices,
            vec![ListWarning::Duplicate {
                name: "Lightning Bolt".into(),
                times: 5
            }]
        );
    }

    #[test]
    fn who_can_be_commander() {
        assert_eq!(
            commander_by_text("Legendary Creature — God", "", &[]),
            (true, false)
        );
        assert_eq!(
            commander_by_text("Legendary Creature — Human", "Partner", &["Partner".into()]),
            (true, true)
        );
        assert_eq!(
            commander_by_text("Legendary Enchantment — Background", "", &[]),
            (true, true)
        );
        assert_eq!(
            commander_by_text(
                "Legendary Planeswalker — Teferi",
                "Teferi can be your commander.",
                &[]
            ),
            (true, false)
        );
        assert_eq!(commander_by_text("Creature — Elf", "", &[]), (false, false));
        assert!(unlimited_by_text(
            "A deck can have any number of cards named Relentless Rats."
        ));
        assert!(!DeckRules::from(Format::Commander).is_some_and(|c| c.requires_list(100)));
        assert!(DeckRules::from(Format::Commander).is_some_and(|c| c.requires_list(110)));
    }
}
