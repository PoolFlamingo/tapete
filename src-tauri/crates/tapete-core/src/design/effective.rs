//! **The effective design**: the card's one with the collection applied and the
//! factory values where neither says anything. It is what the engine paints
//! and what goes into a render's fingerprint (so changing the collection
//! changes the fingerprint and an old render is never served).
//!
//! Order: the card overrides the collection and the collection overrides the factory.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::model::*;
use crate::model::FaceImage;

/// Factory footer template (two lines): that of Pablo's cards.
pub const DEFAULT_FOOTER: &str = "{num}\t{rarity}\t{original}\n{set} • {lang}\t{brush} {artist}";

/// The footer, already resolved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectiveFooter {
    pub number: String,
    /// The rarity letter ("S", "C", "M"…).
    pub rarity: String,
    pub set_code: String,
    pub artist: String,
    pub credit: String,
    pub universe: String,
    pub year: String,
    pub template: ByLang<String>,
}

/// Weights asked for by the collection (`None` = the pack's).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Weights {
    #[serde(alias = "titulo")]
    pub title: Option<f64>,
    #[serde(rename = "cardType", alias = "tipo")]
    pub card_type: Option<f64>,
    #[serde(alias = "reglas")]
    pub rules: Option<f64>,
}

/// What the engine paints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectiveDesign {
    pub design: CardDesign,
    pub frame: FrameOptions,
    pub emblem: Option<FaceImage>,
    /// Never `Auto`.
    pub original_name: OriginalName,
    #[serde(alias = "pie")]
    pub footer: EffectiveFooter,
    pub font_title: Option<String>,
    pub font_rules: Option<String>,
    pub squeeze_min: f64,
    /// Squeeze that the title and the type always have (1 = none).
    pub squeeze_base: f64,
    #[serde(alias = "pesos")]
    pub weights: Weights,
    #[serde(rename = "fineTuning", alias = "retoques")]
    pub fine_tuning: FineTuning,
    /// The requested collection does not exist (it was deleted): the factory is used and a
    /// warning given.
    #[serde(rename = "collectionLost", alias = "coleccion_perdida")]
    pub collection_lost: bool,
    /// The card has a different frame pack from its collection's: the
    /// collection's fonts and weights were chosen for the other one, and a pack
    /// with its own fonts (Balatro) paints with its own. Not written if false,
    /// because of the fingerprint of earlier designs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[serde(rename = "otherPack", alias = "otro_pack")]
    pub other_pack: bool,
    /// The effective design of the faces with their own settings (one entry per
    /// face; empty if none has them). Not written if empty, because of the
    /// fingerprint of earlier designs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(alias = "caras")]
    pub faces: Vec<Option<Box<EffectiveDesign>>>,
}

impl EffectiveDesign {
    /// What face `face` paints: its own if it has its own settings and, if not,
    /// the card's.
    pub fn for_face(&self, face: usize) -> &EffectiveDesign {
        self.faces
            .get(face)
            .and_then(|c| c.as_deref())
            .unwrap_or(self)
    }
}

/// Scryfall's rarity letter.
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

/// Applies the collection (if there is one and it exists) and the factory. On cards with two
/// printed faces, also what each face with its own settings has.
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
        // Each language on its own: the one left empty uses the factory one.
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
    // The minimum never exceeds the limit (never narrower than it).
    let squeeze_base = d
        .options
        .title_squeeze_base
        .or_else(|| c.map(|c| c.title_squeeze_base))
        .unwrap_or(DEFAULT_SQUEEZE_BASE)
        .clamp(squeeze_min, 1.0);
    // What does not change the pixels does not go into the fingerprint.
    let mut design = d.clone();
    design.thumb_key = None;
    design.status = DesignStatus::Draft;
    // Each face's settings go separately (`faces`): changing one face's does not
    // repaint the others.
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

/// The design without the texts of the languages that are not painted: this way, editing
/// the English does not change the fingerprint (or repaint) the Spanish view, and vice versa.
/// Of the manual rules only whether there are any counts (composites look at it in
/// both languages). The English type line stays: it decides things
/// (creature, room…) in all of them.
///
/// 🛑 In Spanish and English the result is the same as before there were more languages
/// (the others are not stored in the fingerprint): their cards are not repainted.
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
            // What belongs to the painted language (or the English fallback, if it does not
            // have it yet) stays in place; the rest, out.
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

/// The fingerprint of a render: the effective design, the language and the fingerprints of
/// the resources (fonts, pack, symbols) and the engine version.
///
/// If any text has emoji, also the emoji font: this way, when switching from
/// Twemoji to Noto only the cards with emoji are repainted, not all of them
/// (as would happen by raising `ENGINE_VERSION`).
pub fn fingerprint(e: &EffectiveDesign, lang: DesignLang, face: usize, resources: &str) -> String {
    let mut h = Sha256::new();
    // Only what belongs to this face counts: without the others' own settings.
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
    // The tokens of a pack without a token frame come out with the pack's style
    // (before, with the house one): only they are repainted.
    if e.design.card.is_token() {
        h.update("|ficha-estilo-del-pack");
    }
    // On image frames, a two-color card in automatic also gets the drawn
    // pieces in gold (the original name ribbon):
    // only they are repainted (without this, the cache served the old one).
    if super::render::is_auto_two_color(e, face) {
        h.update("|piezas-en-oro");
    }
    // An MDFC of two Lands no longer has the "▶ Tierra" tab: only they are
    // repainted.
    let card = &e.design.card;
    if super::layout_engine::card_layout(card).0 == super::layout_engine::CardLayout::Mdfc
        && super::compose::redundant_tab(card, lang, face)
    {
        h.update("|mdfc-sin-pestana");
    }
    // Tiers with P/T (leveler, station, prototype) have the pack's box
    // and the leveler its base P/T in the first band: only they are
    // repainted.
    use super::layout_engine::Body;
    if matches!(
        super::layout_engine::body_of(card, face),
        Body::Leveler | Body::Station | Body::Prototype
    ) {
        h.update("|tramos-del-pack");
    }
    // Rules that name another face, or with a printed name Scryfall left in English, came
    // out with the wrong name: only they are repainted.
    if super::draft::names_depend_on_face(&e.design, lang) {
        h.update("|names-by-face");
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
        // The card overrides.
        d.footer.artist = Some("Pablo".into());
        d.options.title_squeeze_min = Some(0.9); // clamped to the range
        d.emblem = EmblemChoice::None;
        let e = effective(&d, Some(&c));
        assert_eq!(e.footer.artist, "Pablo");
        assert_eq!(e.squeeze_min, SQUEEZE_MIN_CEILING);
        assert!(e.emblem.is_none());
        // Without a collection, the factory.
        let e = effective(&d, None);
        assert!(e.collection_lost); // it asked for "c1" and it is not there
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
        // Not written: the fingerprint of earlier designs does not change.
        assert!(!serde_json::to_string(&e).unwrap().contains("otherPack"));
        // Own frame with the same pack: not either.
        d.frame = Some(c.frame.clone());
        assert!(!effective(&d, Some(&c)).other_pack);
        // With another pack, yes (the collection's fonts were for its own).
        d.frame = Some(FrameOptions {
            pack: format!("{}-otro", c.frame.pack),
            ..c.frame.clone()
        });
        assert!(effective(&d, Some(&c)).other_pack);
    }

    /// 🛑 The fingerprint of a card in Spanish or English does not change by adding
    /// languages (or anything it does not have): it is not repainted. (They changed
    /// once, with the names of 4.1.2: those cards were repainted once.)
    #[test]
    fn spanish_and_english_fingerprints_are_unchanged() {
        let d = test_design();
        let c = collection();
        let h = |c: Option<&Collection>, l, face| fingerprint(&effective(&d, c), l, face, "r");
        assert_eq!(
            h(None, DesignLang::Es, 0),
            "6fe5cd19b5248430d0b982e5f76f6efb12731cfab5a491efde05c84ee80421b2"
        );
        assert_eq!(
            h(None, DesignLang::Es, 1),
            "954efb5927abf105c84ea4ea5a6d9c308e543a7bac5215be10491d58c5988ee5"
        );
        assert_eq!(
            h(None, DesignLang::En, 0),
            "346d0807e0856b284f63d6b96ce0eb14a3a0a85e102d3d316eab0eed0dad85f1"
        );
        assert_eq!(
            h(None, DesignLang::En, 1),
            "851b99f21322a6bbc56eb7279558c5c9026672b50c33a646c884f66d54c4dca0"
        );
        assert_eq!(
            h(Some(&c), DesignLang::Es, 0),
            "ba0ca6cc09a885d3f5bc15eefd0d68acafd02115ed9a87604614958b28fe1f7b"
        );
        assert_eq!(
            h(Some(&c), DesignLang::En, 0),
            "5a8efd65a58c45ceb40e26afee05ac19535c4fed2a900a7545c1153ab98eb9f5"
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
        // Manual rules in the other language: what counts is that there are some, not what they say.
        en.faces[0].texts.en.rules_override = Some("A".into());
        let a = h(&en, DesignLang::Es);
        assert_ne!(h(&d, DesignLang::Es), a);
        en.faces[0].texts.en.rules_override = Some("B".into());
        assert_eq!(a, h(&en, DesignLang::Es));
    }
}
