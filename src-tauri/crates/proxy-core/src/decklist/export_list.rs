//! **La lista del deck en texto**, para llevarla a otra web o al cliente:
//! los formatos de «Export» de Moxfield (para Moxfield, Arena, MTGO y texto
//! plano).
//!
//! Sale de las cartas del deck (lo que se imprime), juntando las copias de la
//! misma impresión. Las secciones (comandante, compañero, banquillo) no las
//! guarda cada carta: se sacan de la lista que escribió el usuario, por el
//! nombre. Las fichas y los huecos en blanco no van.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{parse, LineKind, Section};
use crate::model::{counted, CardMarker, CardSource, Deck, DeckCard};

/// A qué se exporta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ListFormat {
    /// `1 Sol Ring (CMM) 410`; el banquillo tras `SIDEBOARD:`.
    Moxfield,
    /// Con las cabeceras de Arena (`Commander`, `Deck`, `Sideboard`…).
    Arena,
    /// `1 Sol Ring`; el banquillo (y el comandante) tras una línea en blanco.
    Mtgo,
    /// `1 Sol Ring`, todo seguido salvo el banquillo.
    #[serde(rename = "texto")]
    Text,
}

/// Una línea de la lista: copias de la misma impresión en la misma sección.
#[derive(Debug, Clone, PartialEq)]
struct TextLine {
    section: Section,
    name: String,
    /// La cara de delante, para las de dos caras (Arena y MTGO la piden así).
    front: String,
    set: Option<String>,
    number: Option<String>,
    copies: u32,
}

/// La lista del deck en ese formato (con salto de línea al final).
pub fn export_list(deck: &Deck, formato: ListFormat) -> String {
    let lineas = merge(deck);
    let de = |s: &[Section]| -> Vec<&TextLine> {
        lineas.iter().filter(|l| s.contains(&l.section)).collect()
    };
    let arriba = de(&[Section::Commander, Section::Companion]);
    let mazo = de(&[Section::Main]);
    let banquillo = de(&[Section::Sideboard]);
    let mut out = String::new();
    let mut bloque = |cabecera: Option<&str>, ls: &[&TextLine], f: &dyn Fn(&TextLine) -> String| {
        if ls.is_empty() {
            return;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        if let Some(c) = cabecera {
            out.push_str(c);
            out.push('\n');
        }
        for l in ls {
            out.push_str(&f(l));
            out.push('\n');
        }
    };
    match formato {
        ListFormat::Moxfield => {
            let mut principal = arriba.clone();
            principal.extend(&mazo);
            bloque(None, &principal, &|l| with_printing(l, &l.name));
            bloque(Some("SIDEBOARD:"), &banquillo, &|l| {
                with_printing(l, &l.name)
            });
        }
        ListFormat::Arena => {
            let comandante = de(&[Section::Commander]);
            let companero = de(&[Section::Companion]);
            bloque(Some("Commander"), &comandante, &|l| {
                with_printing(l, &l.front)
            });
            bloque(Some("Companion"), &companero, &|l| {
                with_printing(l, &l.front)
            });
            bloque(Some("Deck"), &mazo, &|l| with_printing(l, &l.front));
            bloque(Some("Sideboard"), &banquillo, &|l| {
                with_printing(l, &l.front)
            });
        }
        ListFormat::Mtgo => {
            // En MTGO el comandante va en el banquillo.
            let mut fuera = arriba.clone();
            fuera.extend(&banquillo);
            bloque(None, &mazo, &|l| format!("{} {}", l.copies, l.front));
            bloque(None, &fuera, &|l| format!("{} {}", l.copies, l.front));
        }
        ListFormat::Text => {
            let mut principal = arriba.clone();
            principal.extend(&mazo);
            bloque(None, &principal, &|l| format!("{} {}", l.copies, l.name));
            bloque(None, &banquillo, &|l| format!("{} {}", l.copies, l.name));
        }
    }
    out
}

fn with_printing(l: &TextLine, nombre: &str) -> String {
    match (&l.set, &l.number) {
        (Some(s), Some(n)) => format!("{} {nombre} ({}) {n}", l.copies, s.to_uppercase()),
        (Some(s), None) => format!("{} {nombre} ({})", l.copies, s.to_uppercase()),
        _ => format!("{} {nombre}", l.copies),
    }
}

/// Las cartas del deck en líneas, en el orden en que aparecen.
fn merge(deck: &Deck) -> Vec<TextLine> {
    let secciones = sections_of(&deck.decklist_text);
    // Por las marcas: sin las opcionales ni las variantes de más; las del
    // banquillo, al banquillo.
    let (dentro, _) = counted(&deck.cards);
    let mut out: Vec<TextLine> = Vec::new();
    for c in &deck.cards {
        let banquillo = c.mark == Some(CardMarker::Sideboard);
        if !goes_in_list(c) || (!banquillo && !dentro.iter().any(|d| std::ptr::eq(*d, c))) {
            continue;
        }
        let nombre = c.meta.name.trim();
        if nombre.is_empty() {
            continue;
        }
        let seccion = if banquillo {
            Section::Sideboard
        } else {
            section_of(&secciones, nombre)
        };
        if matches!(seccion, Section::Tokens | Section::Maybeboard) {
            continue;
        }
        let set = c.meta.set.clone().filter(|s| !s.is_empty());
        let numero = c.meta.collector_number.clone().filter(|n| !n.is_empty());
        match out.iter_mut().find(|l| {
            l.section == seccion && l.name == nombre && l.set == set && l.number == numero
        }) {
            Some(l) => l.copies += 1,
            None => out.push(TextLine {
                section: seccion,
                name: nombre.to_string(),
                front: if c.meta.is_dfc {
                    nombre.split(" // ").next().unwrap_or(nombre).to_string()
                } else {
                    nombre.to_string()
                },
                set,
                number: numero,
                copies: 1,
            }),
        }
    }
    out
}

/// Las fichas y los huecos no son cartas del mazo.
fn goes_in_list(c: &DeckCard) -> bool {
    match &c.source {
        CardSource::Token { .. } | CardSource::Blank => false,
        // Una propia vinculada a una ficha de otra fuente (Cockatrice) es una
        // ficha; las demás propias, por su tipo si lo tienen.
        CardSource::Custom {
            external: externa, ..
        } => externa.is_none() && !is_token(c.meta.type_line.as_deref()),
        CardSource::Scryfall { .. } => !is_token(c.meta.type_line.as_deref()),
    }
}

fn is_token(tipo: Option<&str>) -> bool {
    tipo.is_some_and(|t| {
        let t = t.to_lowercase();
        t.starts_with("token") || t.contains(" token") || t.starts_with("emblem")
    })
}

/// La sección de cada nombre según la lista escrita (la primera vez que
/// sale). Con las dos caras, también por la de delante.
pub fn sections_of(texto: &str) -> Vec<(String, Section)> {
    let mut v: Vec<(String, Section)> = Vec::new();
    for l in parse(texto).lines {
        if l.kind != LineKind::Card {
            continue;
        }
        let n = l.name.to_lowercase();
        if !v.iter().any(|(k, _)| *k == n) {
            v.push((n, l.section));
        }
    }
    v
}

pub fn section_of(secciones: &[(String, Section)], nombre: &str) -> Section {
    let n = nombre.to_lowercase();
    let delante = n.split(" // ").next().unwrap_or(&n).to_string();
    secciones
        .iter()
        .find(|(k, _)| *k == n || *k == delante || k.split(" // ").next() == Some(&delante))
        .map_or(Section::Main, |(_, s)| *s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BackSpec, CardEdits, CardMeta, PrintSettings};

    fn card(nombre: &str, set: &str, num: &str) -> DeckCard {
        DeckCard {
            id: format!("{nombre}-{set}-{num}"),
            source: CardSource::Scryfall {
                scryfall_id: "x".into(),
            },
            front: None,
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta {
                name: nombre.into(),
                set: Some(set.into()),
                collector_number: Some(num.into()),
                type_line: Some("Creature".into()),
                ..CardMeta::default()
            },
            design: None,
            mark: None,
        }
    }

    fn deck() -> Deck {
        let mut ficha = card("Treasure", "tmh2", "21");
        ficha.source = CardSource::Token {
            scryfall_id: "t".into(),
        };
        let mut delver = card("Delver of Secrets // Insectile Aberration", "isd", "51");
        delver.meta.is_dfc = true;
        let mut propia = card("Kelp", "", "");
        propia.source = CardSource::Custom {
            scryfall_id: None,
            external: Some(crate::model::ExternalRef {
                source: crate::model::CardSourceKind::Cockatrice,
                id: "kelp".into(),
            }),
        };
        Deck {
            id: "d".into(),
            name: "Yusri".into(),
            decklist_text: "Commander\n1 Yusri, Fortune's Flame\n\nDeck\n2 Sol Ring\n1 Delver of Secrets\n\nSideboard\n1 Pyroblast\n".into(),
            cards: vec![
                card("Yusri, Fortune's Flame", "mh2", "218"),
                card("Sol Ring", "cmm", "410"),
                card("Sol Ring", "cmm", "410"),
                delver,
                card("Pyroblast", "ice", "213"),
                ficha,
                propia,
                DeckCard {
                    source: CardSource::Blank,
                    ..card("", "", "")
                },
            ],
            settings: PrintSettings::default(),
            default_back: None,
            schema_version: 1,
        }
    }

    #[test]
    fn for_moxfield() {
        assert_eq!(
            export_list(&deck(), ListFormat::Moxfield),
            "1 Yusri, Fortune's Flame (MH2) 218\n2 Sol Ring (CMM) 410\n1 Delver of Secrets // Insectile Aberration (ISD) 51\n\nSIDEBOARD:\n1 Pyroblast (ICE) 213\n"
        );
    }

    #[test]
    fn for_arena() {
        assert_eq!(
            export_list(&deck(), ListFormat::Arena),
            "Commander\n1 Yusri, Fortune's Flame (MH2) 218\n\nDeck\n2 Sol Ring (CMM) 410\n1 Delver of Secrets (ISD) 51\n\nSideboard\n1 Pyroblast (ICE) 213\n"
        );
    }

    #[test]
    fn mtgo_puts_commander_in_sideboard() {
        assert_eq!(
            export_list(&deck(), ListFormat::Mtgo),
            "2 Sol Ring\n1 Delver of Secrets\n\n1 Yusri, Fortune's Flame\n1 Pyroblast\n"
        );
    }

    #[test]
    fn as_plain_text() {
        assert_eq!(
            export_list(&deck(), ListFormat::Text),
            "1 Yusri, Fortune's Flame\n2 Sol Ring\n1 Delver of Secrets // Insectile Aberration\n\n1 Pyroblast\n"
        );
    }

    #[test]
    fn a_card_not_in_list_goes_to_deck() {
        let mut d = deck();
        d.decklist_text.clear();
        let t = export_list(&d, ListFormat::Arena);
        assert!(
            t.starts_with("Deck\n1 Yusri, Fortune's Flame (MH2) 218\n"),
            "{t}"
        );
        assert!(!t.contains("Sideboard"));
    }

    #[test]
    fn marks_take_precedence() {
        let mut d = deck();
        // Una variante de Sol Ring (que ya está sin marcar), un opcional y
        // uno del banquillo.
        let mut variante = card("Sol Ring", "sld", "1011");
        variante.mark = Some(CardMarker::Variant);
        let mut opcional = card("Counterspell", "mh2", "267");
        opcional.mark = Some(CardMarker::Optional);
        let mut fuera = card("Blasphemous Act", "cm2", "85");
        fuera.mark = Some(CardMarker::Sideboard);
        d.cards.extend([variante, opcional, fuera]);
        assert_eq!(
            export_list(&d, ListFormat::Arena),
            "Commander\n1 Yusri, Fortune's Flame (MH2) 218\n\nDeck\n2 Sol Ring (CMM) 410\n1 Delver of Secrets (ISD) 51\n\nSideboard\n1 Pyroblast (ICE) 213\n1 Blasphemous Act (CM2) 85\n"
        );
    }

    #[test]
    fn different_printings_go_on_separate_lines() {
        let mut d = deck();
        d.cards[2].meta.collector_number = Some("411".into());
        let t = export_list(&d, ListFormat::Moxfield);
        assert!(
            t.contains("1 Sol Ring (CMM) 410\n1 Sol Ring (CMM) 411\n"),
            "{t}"
        );
    }
}
