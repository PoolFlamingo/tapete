//! **El diseño efectivo**: el de la carta con la colección aplicada y los
//! valores de fábrica donde ninguno de los dos dice nada. Es lo que pinta el
//! motor y lo que entra en la huella de un render (así, cambiar la colección
//! cambia la huella y nunca se sirve un render viejo).
//!
//! Orden: la carta pisa a la colección y la colección pisa a la fábrica.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::model::*;
use crate::model::FaceImage;

/// Plantilla del pie de fábrica (dos líneas): la de las cartas de Pablo.
pub const DEFAULT_FOOTER: &str = "{num}\t{rarity}\t{original}\n{set} • {lang}\t{brush} {artist}";

/// El pie ya resuelto.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectiveFooter {
    pub number: String,
    /// La letra de rareza («S», «C», «M»…).
    pub rarity: String,
    pub set_code: String,
    pub artist: String,
    pub credit: String,
    pub universe: String,
    pub year: String,
    pub template: ByLang<String>,
}

/// Grosores pedidos por la colección (`None` = el del pack).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Weights {
    #[serde(rename = "titulo")]
    pub title: Option<f64>,
    #[serde(rename = "tipo")]
    pub card_type: Option<f64>,
    #[serde(rename = "reglas")]
    pub rules: Option<f64>,
}

/// Lo que pinta el motor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectiveDesign {
    pub design: CardDesign,
    pub frame: FrameOptions,
    pub emblem: Option<FaceImage>,
    /// Nunca `Auto`.
    pub original_name: OriginalName,
    #[serde(rename = "pie")]
    pub footer: EffectiveFooter,
    pub font_title: Option<String>,
    pub font_rules: Option<String>,
    pub squeeze_min: f64,
    /// Estrechado que llevan siempre el título y el tipo (1 = ninguno).
    pub squeeze_base: f64,
    #[serde(rename = "pesos")]
    pub weights: Weights,
    #[serde(rename = "retoques")]
    pub fine_tuning: FineTuning,
    /// La colección pedida no existe (se borró): se usa la fábrica y se avisa.
    #[serde(rename = "coleccion_perdida")]
    pub collection_lost: bool,
    /// La carta lleva un pack de marcos distinto del de su colección: las
    /// letras y grosores de la colección se eligieron para el otro, y un pack
    /// con letras propias (Balatro) pinta con las suyas. Sin escribirse si no,
    /// por la huella de los diseños de antes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[serde(rename = "otro_pack")]
    pub other_pack: bool,
    /// El diseño efectivo de las caras con ajustes propios (una entrada por
    /// cara; vacío si ninguna los tiene). Sin escribirse si está vacío, por la
    /// huella de los diseños de antes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "caras")]
    pub faces: Vec<Option<Box<EffectiveDesign>>>,
}

impl EffectiveDesign {
    /// Lo que pinta la cara `cara`: lo suyo si tiene ajustes propios y, si no,
    /// lo de la carta.
    pub fn for_face(&self, face: usize) -> &EffectiveDesign {
        self.faces
            .get(face)
            .and_then(|c| c.as_deref())
            .unwrap_or(self)
    }
}

/// La letra de rareza de Scryfall.
pub fn rarity_letter(rarity: &str) -> &'static str {
    match rarity {
        "common" => "C",
        "uncommon" => "U",
        "rare" => "R",
        "mythic" => "M",
        "bonus" => "B",
        _ => "S",
    }
}

fn o(a: &Option<String>, b: Option<&Option<String>>, fallback: &str) -> String {
    a.clone()
        .or_else(|| b.and_then(|x| x.clone()))
        .unwrap_or_else(|| fallback.to_string())
}

/// Aplica la colección (si la hay y existe) y la fábrica. En las cartas de dos
/// caras impresas, también lo de cada cara que tenga ajustes propios.
pub fn effective(d: &CardDesign, collection: Option<&Collection>) -> EffectiveDesign {
    let mut e = card_effective(d, collection);
    if super::layout_engine::printed_faces(&d.card) > 1
        && d.faces.iter().any(|f| f.settings.is_some())
    {
        e.faces = d
            .faces
            .iter()
            .enumerate()
            .map(|(i, f)| {
                f.settings
                    .as_ref()
                    .map(|_| Box::new(card_effective(&d.for_face(i), collection)))
            })
            .collect();
    }
    e
}

fn card_effective(d: &CardDesign, collection: Option<&Collection>) -> EffectiveDesign {
    let c = collection.filter(|c| d.collection.as_deref() == Some(c.id.as_str()));
    let lost = d.collection.is_some() && c.is_none();
    let frame = d
        .frame
        .clone()
        .or_else(|| c.map(|c| c.frame.clone()))
        .unwrap_or_default();
    let emblem = match &d.emblem {
        EmblemChoice::None => None,
        EmblemChoice::Own { image } => Some(image.clone()),
        EmblemChoice::Inherit => c.and_then(|c| c.emblem.clone()),
    };
    let original_name = match d.options.original_name {
        OriginalName::Auto => match c.map(|c| c.original_name) {
            Some(OriginalName::Auto) | None => OriginalName::Footer,
            Some(x) => x,
        },
        x => x,
    };
    let f = &d.footer;
    let footer = EffectiveFooter {
        number: f.number.clone(),
        rarity: f
            .rarity
            .clone()
            .or_else(|| c.and_then(|c| c.rarity_letter.clone()))
            .unwrap_or_else(|| rarity_letter(&d.card.rarity).to_string()),
        set_code: f
            .set_code
            .clone()
            .or_else(|| c.map(|c| c.set_code.clone()).filter(|s| !s.is_empty()))
            .unwrap_or_else(|| d.card.set.to_uppercase()),
        artist: o(
            &f.artist,
            c.map(|c| &c.artist),
            d.card.artist.as_deref().unwrap_or(""),
        ),
        credit: o(&f.credit, c.map(|c| &c.credit), ""),
        universe: o(&f.universe, c.map(|c| &c.universe), ""),
        year: o(&f.year, c.map(|c| &c.year), ""),
        // Cada idioma por su lado: el que se deja vacío usa el de fábrica.
        template: {
            let template = |t: Option<&String>| match t {
                Some(t) if !t.trim().is_empty() => t.clone(),
                _ => DEFAULT_FOOTER.into(),
            };
            ByLang {
                es: template(c.map(|c| &c.footer_template.es)),
                en: template(c.map(|c| &c.footer_template.en)),
                others: c
                    .map(|c| {
                        c.footer_template
                            .others
                            .iter()
                            .map(|(l, t)| (*l, template(Some(t))))
                            .collect()
                    })
                    .unwrap_or_default(),
            }
        },
    };
    let squeeze_min = d
        .options
        .title_squeeze_min
        .or_else(|| c.map(|c| c.title_squeeze_min))
        .unwrap_or(DEFAULT_SQUEEZE_MIN)
        .clamp(SQUEEZE_MIN_FLOOR, SQUEEZE_MIN_CEILING);
    // El mínimo nunca pasa del límite (nunca más estrecho que él).
    let squeeze_base = d
        .options
        .title_squeeze_base
        .or_else(|| c.map(|c| c.title_squeeze_base))
        .unwrap_or(DEFAULT_SQUEEZE_BASE)
        .clamp(squeeze_min, 1.0);
    // Lo que no cambia los píxeles no entra en la huella.
    let mut design = d.clone();
    design.thumb_key = None;
    design.status = DesignStatus::Draft;
    // Los ajustes de cada cara van aparte (`caras`): cambiar los de una no
    // repinta las demás.
    for f in &mut design.faces {
        f.settings = None;
    }
    EffectiveDesign {
        design,
        frame,
        emblem,
        original_name,
        footer,
        font_title: c.and_then(|c| c.font_title.clone()),
        font_rules: c.and_then(|c| c.font_rules.clone()),
        squeeze_min,
        squeeze_base,
        weights: Weights {
            title: c
                .and_then(|c| c.weight_title)
                .map(|p| p.clamp(100.0, 900.0)),
            card_type: c.and_then(|c| c.weight_type).map(|p| p.clamp(100.0, 900.0)),
            rules: c
                .and_then(|c| c.weight_rules)
                .map(|p| p.clamp(100.0, 900.0)),
        },
        fine_tuning: d
            .options
            .fine_tuning
            .or_else(|| c.and_then(|c| c.fine_tuning))
            .unwrap_or_default()
            .clamped(),
        collection_lost: lost,
        other_pack: match (&d.frame, c) {
            (Some(f), Some(c)) => f.pack != c.frame.pack,
            _ => false,
        },
        faces: Vec::new(),
    }
}

/// El diseño sin los textos de los idiomas que no se pintan: así, editar el
/// inglés no cambia la huella (ni repinta) la vista en español, y al revés.
/// De las reglas a mano solo cuenta si las hay (las compuestas lo miran en
/// los dos idiomas). La línea de tipo inglesa se queda: decide cosas
/// (criatura, sala…) en todos.
///
/// 🛑 En español e inglés el resultado es el de antes de haber más idiomas
/// (los demás no se guardan en la huella): sus cartas no se vuelven a pintar.
fn own_language_only(e: &EffectiveDesign, lang: DesignLang) -> EffectiveDesign {
    let mut e = e.clone();
    match lang {
        DesignLang::Es | DesignLang::En => {
            let other = if lang == DesignLang::Es {
                DesignLang::En
            } else {
                DesignLang::Es
            };
            for f in &mut e.design.faces {
                let t = f.texts.get_mut(other);
                *t = FaceTexts {
                    rules_override: t.rules_override.as_ref().map(|_| String::new()),
                    ..FaceTexts::default()
                };
                f.texts.others.clear();
            }
            for f in &mut e.design.card.faces {
                f.rules.get_mut(other).clear();
                f.rules.others.clear();
                f.type_line.others.clear();
                f.printed_names.clear();
            }
            e.design.card.textless.clear();
            e.footer.template.get_mut(other).clear();
            e.footer.template.others.clear();
        }
        _ => {
            // Lo del idioma pintado (o lo inglés de respaldo, si aún no lo
            // tiene) se queda en su sitio; lo demás, fuera.
            for f in &mut e.design.faces {
                let own = f.texts.others.remove(&lang);
                let manual_rules = f.has_manual_rules();
                f.texts = ByLang {
                    es: FaceTexts {
                        rules_override: manual_rules.then(String::new),
                        ..FaceTexts::default()
                    },
                    ..ByLang::default()
                };
                if let Some(t) = own {
                    f.texts.others.insert(lang, t);
                }
            }
            for f in &mut e.design.card.faces {
                let rules = f.rules.get(lang).clone();
                let card_type = f.type_line.get(lang).clone();
                let name = f.printed_name(lang).map(str::to_string);
                f.rules = ByLang {
                    others: [(lang, rules)].into(),
                    ..ByLang::default()
                };
                f.type_line.es.clear();
                f.type_line.others = [(lang, card_type)].into();
                f.printed_name_es = None;
                f.printed_names.clear();
                f.set_printed_name(lang, name);
            }
            let without = e.design.card.is_textless_in(lang);
            e.design.card.textless_es = false;
            e.design.card.textless.clear();
            e.design.card.set_textless(lang, without);
            let template = e.footer.template.get(lang).clone();
            e.footer.template = ByLang {
                others: [(lang, template)].into(),
                ..ByLang::default()
            };
        }
    }
    e
}

/// La huella de un render: el diseño efectivo, el idioma y las huellas de
/// los recursos (letras, pack, símbolos) y la versión del motor.
///
/// Si algún texto lleva emoji, además la letra de emoji: así, al cambiar de
/// Twemoji a Noto solo se vuelven a pintar las cartas con emoji, y no todas
/// (como pasaría subiendo `VERSION_MOTOR`).
pub fn fingerprint(e: &EffectiveDesign, lang: DesignLang, face: usize, resources: &str) -> String {
    let mut h = Sha256::new();
    // Solo cuenta lo de esta cara: sin los ajustes propios de las demás.
    let mut e = e.for_face(face).clone();
    e.faces = Vec::new();
    let e = &e;
    let json = serde_json::to_string(&own_language_only(e, lang)).unwrap_or_default();
    h.update(json.as_bytes());
    h.update(format!(
        "|{lang:?}|{face}|{resources}|{}",
        super::ENGINE_VERSION
    ));
    if json.chars().any(super::emoji::is_emoji) {
        h.update("|emoji-noto");
    }
    // Las fichas de un pack sin marco de ficha salen con el estilo del pack
    // (antes, con el de la casa): solo ellas se vuelven a pintar.
    if e.design.card.is_token() {
        h.update("|ficha-estilo-del-pack");
    }
    // En los marcos de imagen, una carta de dos colores en automático lleva
    // también en oro las piezas dibujadas (la cinta del nombre original):
    // solo ellas se vuelven a pintar (sin esto, la caché daba la vieja).
    if super::render::is_auto_two_color(e, face) {
        h.update("|piezas-en-oro");
    }
    // Una MDFC de dos Tierras ya no lleva la pestaña «▶ Tierra»: solo ellas se
    // vuelven a pintar.
    let card = &e.design.card;
    if super::layout_engine::card_layout(card).0 == super::layout_engine::CardLayout::Mdfc
        && super::compose::redundant_tab(card, lang, face)
    {
        h.update("|mdfc-sin-pestana");
    }
    // Los tramos con F/R (leveler, estación, prototipo) llevan la caja del
    // pack y el leveler su F/R de base en la primera franja: solo ellas se
    // vuelven a pintar.
    use super::layout_engine::Body;
    if matches!(
        super::layout_engine::body_of(card, face),
        Body::Leveler | Body::Station | Body::Prototype
    ) {
        h.update("|tramos-del-pack");
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::model::tests::{image, test_design};

    fn collection() -> Collection {
        Collection {
            id: "c1".into(),
            name: "Tensura 2".into(),
            default_style: DesignStyle::Borderless,
            default_pack_style: None,
            frame: FrameOptions {
                color: FrameColor::Palette {
                    palette: Palette::Gold,
                },
                ..FrameOptions::default()
            },
            emblem: Some(image("9")),
            set_code: "RTS".into(),
            rarity_letter: Some("S".into()),
            year: None,
            artist: Some("S.J.".into()),
            credit: None,
            universe: None,
            original_name: OriginalName::Footer,
            footer_template: ByLang::default(),
            font_title: None,
            font_rules: None,
            title_squeeze_min: 0.6,
            title_squeeze_base: DEFAULT_SQUEEZE_BASE,
            weight_title: None,
            weight_type: None,
            weight_rules: None,
            fine_tuning: None,
        }
    }

    #[test]
    fn card_overrides_collection_and_collection_overrides_factory() {
        let mut d = test_design();
        d.emblem = EmblemChoice::Inherit;
        let c = collection();
        let e = effective(&d, Some(&c));
        assert_eq!(e.frame, c.frame);
        assert_eq!(e.emblem, c.emblem);
        assert_eq!(e.footer.set_code, "RTS");
        assert_eq!(e.footer.rarity, "S");
        assert_eq!(e.footer.artist, "S.J.");
        assert_eq!(e.squeeze_min, 0.6);
        assert_eq!(e.footer.template.es, DEFAULT_FOOTER);
        // La carta pisa.
        d.footer.artist = Some("Pablo".into());
        d.options.title_squeeze_min = Some(0.9); // se recorta al rango
        d.emblem = EmblemChoice::None;
        let e = effective(&d, Some(&c));
        assert_eq!(e.footer.artist, "Pablo");
        assert_eq!(e.squeeze_min, SQUEEZE_MIN_CEILING);
        assert!(e.emblem.is_none());
        // Sin colección, la fábrica.
        let e = effective(&d, None);
        assert!(e.collection_lost); // pedía «c1» y no está
        assert_eq!(e.frame, FrameOptions::default());
        assert_eq!(e.footer.set_code, "AKH");
        assert_eq!(e.footer.rarity, "R");
        assert_eq!(e.original_name, OriginalName::Footer);
    }

    #[test]
    fn pack_other_than_collection_is_recorded_else_omitted() {
        let mut d = test_design();
        let c = collection();
        let e = effective(&d, Some(&c));
        assert!(!e.other_pack);
        // Sin escribirse: la huella de los diseños de antes no cambia.
        assert!(!serde_json::to_string(&e).unwrap().contains("otro_pack"));
        // Marco propio con el mismo pack: tampoco.
        d.frame = Some(c.frame.clone());
        assert!(!effective(&d, Some(&c)).other_pack);
        // Con otro pack, sí (las letras de la colección eran para el suyo).
        d.frame = Some(FrameOptions {
            pack: format!("{}-otro", c.frame.pack),
            ..c.frame.clone()
        });
        assert!(effective(&d, Some(&c)).other_pack);
    }

    /// 🛑 Las huellas de la 2.5.9 (calculadas antes de los idiomas nuevos):
    /// una carta en español o inglés de antes no se vuelve a pintar ni cambia.
    #[test]
    fn spanish_and_english_fingerprints_are_unchanged() {
        let d = test_design();
        let c = collection();
        let h = |c: Option<&Collection>, l, face| fingerprint(&effective(&d, c), l, face, "r");
        assert_eq!(
            h(None, DesignLang::Es, 0),
            "86a126e8ad16c7f75fc082c8d1b650d79c6baf6c30c58f046e2337e56a218df8"
        );
        assert_eq!(
            h(None, DesignLang::Es, 1),
            "c5722df8bcd52b26a4216543c73b6b6265d57d4483aed3175f1782c8aa996b97"
        );
        assert_eq!(
            h(None, DesignLang::En, 0),
            "a72dfae88af9007735357f2b81d11b8ede00e8098e7fee737aa67a145c574c9a"
        );
        assert_eq!(
            h(None, DesignLang::En, 1),
            "7a151574de87a6572b1a0817b23a6bdba95c4c1c8f7f166941dc954100bdd103"
        );
        assert_eq!(
            h(Some(&c), DesignLang::Es, 0),
            "0d9e033b8987919a222ede3d46b53bc4642097e8e53d5cfb4f57aac3effea19a"
        );
        assert_eq!(
            h(Some(&c), DesignLang::En, 0),
            "dc973db2ab8aab3618d85a6ce2278ad70d73337c3521e306fe3246c9b0e7c580"
        );
    }

    #[test]
    fn changing_collection_changes_fingerprint() {
        let d = test_design();
        let mut c = collection();
        let a = fingerprint(&effective(&d, Some(&c)), DesignLang::Es, 0, "r");
        assert_eq!(
            a,
            fingerprint(&effective(&d, Some(&c)), DesignLang::Es, 0, "r")
        );
        c.set_code = "RT2".into();
        assert_ne!(
            a,
            fingerprint(&effective(&d, Some(&c)), DesignLang::Es, 0, "r")
        );
        assert_ne!(
            a,
            fingerprint(&effective(&d, Some(&collection())), DesignLang::En, 0, "r")
        );
        assert_ne!(
            a,
            fingerprint(&effective(&d, Some(&collection())), DesignLang::Es, 0, "s")
        );
    }

    #[test]
    fn other_language_texts_do_not_change_fingerprint() {
        let c = collection();
        let d = test_design();
        let h = |d: &CardDesign, l| fingerprint(&effective(d, Some(&c)), l, 0, "r");
        let mut en = d.clone();
        en.faces[0].texts.en.name = "Other".into();
        en.faces[0].texts.en.flavor = "Flavor".into();
        assert_eq!(h(&d, DesignLang::Es), h(&en, DesignLang::Es));
        assert_ne!(h(&d, DesignLang::En), h(&en, DesignLang::En));
        // Reglas a mano en el otro idioma: cuenta que las haya, no qué dicen.
        en.faces[0].texts.en.rules_override = Some("A".into());
        let a = h(&en, DesignLang::Es);
        assert_ne!(h(&d, DesignLang::Es), a);
        en.faces[0].texts.en.rules_override = Some("B".into());
        assert_eq!(a, h(&en, DesignLang::Es));
    }
}
