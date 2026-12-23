//! **The contract of a card's design** (§3.2 of the 2.0 plan): what is
//! stored in `DeckCard.design`, what travels to the screen (`ts-rs`) and what
//! the engine paints.
//!
//! 🛑 The mechanical part (`card`) is a **snapshot** from Scryfall: cost, type,
//! rules, power/toughness, rarity and original name always come from
//! there and the form does not edit them (§3.7). The only things the user puts in are
//! the themed ones: name, flavor, art, frame and footer.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::{BackSpec, CardEdits, CardSource, FaceImage};

/// Version of the `CardDesign` format.
pub const DESIGN_VERSION: u32 = 1;

/// Default squeeze limit of the title and its range (§3.7).
pub const DEFAULT_SQUEEZE_MIN: f64 = 0.65;
pub const SQUEEZE_MIN_FLOOR: f64 = 0.55;
pub const SQUEEZE_MIN_CEILING: f64 = 0.75;
/// Minimum squeeze (the one always applied to the title and the type, whether they fit or
/// not): 1 = no squeezing, as until now.
pub const DEFAULT_SQUEEZE_BASE: f64 = 1.0;
/// How far each text moves with the fine tuning (mm, up or down).
pub const MAX_NUDGE_MM: f64 = 3.0;

/// Which language a design comes out in. The codes are Scryfall's (`pt`,
/// `zhs`, `zht`), the same as the interface's (`src/lib/languages.ts`). The order
/// is that of that table and is not changed: it decides the order of the keys when
/// saving a `ByLang`.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS,
)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DesignLang {
    #[default]
    Es,
    En,
    Fr,
    De,
    It,
    Pt,
    Ro,
    Pl,
    Nl,
    Ru,
    Uk,
    Ja,
    Ko,
    Zhs,
    Zht,
}

/// The writing system of a language: it decides which fonts are needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WritingSystem {
    Latin,
    Cyrillic,
    Japanese,
    Korean,
    SimplifiedChinese,
    TraditionalChinese,
}

impl DesignLang {
    pub const ALL: [DesignLang; 15] = [
        DesignLang::Es,
        DesignLang::En,
        DesignLang::Fr,
        DesignLang::De,
        DesignLang::It,
        DesignLang::Pt,
        DesignLang::Ro,
        DesignLang::Pl,
        DesignLang::Nl,
        DesignLang::Ru,
        DesignLang::Uk,
        DesignLang::Ja,
        DesignLang::Ko,
        DesignLang::Zhs,
        DesignLang::Zht,
    ];

    /// The Scryfall (and interface) code.
    pub fn code(self) -> &'static str {
        match self {
            DesignLang::Es => "es",
            DesignLang::En => "en",
            DesignLang::Fr => "fr",
            DesignLang::De => "de",
            DesignLang::It => "it",
            DesignLang::Pt => "pt",
            DesignLang::Ro => "ro",
            DesignLang::Pl => "pl",
            DesignLang::Nl => "nl",
            DesignLang::Ru => "ru",
            DesignLang::Uk => "uk",
            DesignLang::Ja => "ja",
            DesignLang::Ko => "ko",
            DesignLang::Zhs => "zhs",
            DesignLang::Zht => "zht",
        }
    }

    pub fn from_code(code: &str) -> Option<DesignLang> {
        DesignLang::ALL.into_iter().find(|l| l.code() == code)
    }

    /// Whether Scryfall has printed cards in this language (if not, the rules
    /// text comes from the English Oracle).
    pub fn has_printed_cards(self) -> bool {
        !matches!(
            self,
            DesignLang::Ro | DesignLang::Pl | DesignLang::Nl | DesignLang::Uk
        )
    }

    pub fn writing_system(self) -> WritingSystem {
        match self {
            DesignLang::Ru | DesignLang::Uk => WritingSystem::Cyrillic,
            DesignLang::Ja => WritingSystem::Japanese,
            DesignLang::Ko => WritingSystem::Korean,
            DesignLang::Zhs => WritingSystem::SimplifiedChinese,
            DesignLang::Zht => WritingSystem::TraditionalChinese,
            _ => WritingSystem::Latin,
        }
    }

    /// BCP-47: picks between the Japanese and Chinese forms of an ideograph.
    pub fn locale(self) -> &'static str {
        match self {
            DesignLang::Es => "es-ES",
            DesignLang::En => "en-GB",
            DesignLang::Fr => "fr-FR",
            DesignLang::De => "de-DE",
            DesignLang::It => "it-IT",
            DesignLang::Pt => "pt-BR",
            DesignLang::Ro => "ro-RO",
            DesignLang::Pl => "pl-PL",
            DesignLang::Nl => "nl-NL",
            DesignLang::Ru => "ru-RU",
            DesignLang::Uk => "uk-UA",
            DesignLang::Ja => "ja-JP",
            DesignLang::Ko => "ko-KR",
            DesignLang::Zhs => "zh-Hans-CN",
            DesignLang::Zht => "zh-Hant-TW",
        }
    }
}

/// One value per language. Saved as `{ "es": …, "en": …, "fr": … }`: `es`
/// and `en` **always** and first (2.5.x requires them and ignores the rest), and the
/// others only if they exist. This way a design that only uses Spanish and English is
/// saved the same, byte for byte, as before there were more languages.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ByLang<T> {
    pub es: T,
    pub en: T,
    /// The other languages (never `es` or `en`). `ts-rs` cannot flatten a
    /// generic map: on the screen they are read and written with
    /// `src/lib/by-language.ts`.
    #[serde(flatten)]
    #[ts(skip)]
    pub others: std::collections::BTreeMap<DesignLang, T>,
}

/// Read by hand to be tolerant: without `es` or `en`, empty; a key that
/// is not of any known language (from a newer version) is ignored.
impl<'de, T: Deserialize<'de> + Default> Deserialize<'de> for ByLang<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut r = ByLang::default();
        for (k, v) in std::collections::BTreeMap::<String, T>::deserialize(d)? {
            match DesignLang::from_code(&k) {
                Some(DesignLang::Es) => r.es = v,
                Some(DesignLang::En) => r.en = v,
                Some(l) => {
                    r.others.insert(l, v);
                }
                None => {}
            }
        }
        Ok(r)
    }
}

impl<T> ByLang<T> {
    /// The value of `lang`; if it is a language without its own value, the English one.
    pub fn get(&self, lang: DesignLang) -> &T {
        match lang {
            DesignLang::Es => &self.es,
            DesignLang::En => &self.en,
            other => self.others.get(&other).unwrap_or(&self.en),
        }
    }

    /// Whether `lang` has its own value (`es` and `en` always have one).
    pub fn has(&self, lang: DesignLang) -> bool {
        matches!(lang, DesignLang::Es | DesignLang::En) || self.others.contains_key(&lang)
    }
}

impl<T: Default> ByLang<T> {
    /// The value of `lang` to change it; if it did not have one, it is created empty.
    pub fn get_mut(&mut self, lang: DesignLang) -> &mut T {
        match lang {
            DesignLang::Es => &mut self.es,
            DesignLang::En => &mut self.en,
            other => self.others.entry(other).or_default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DesignStatus {
    #[default]
    Draft,
    Ready,
}

/// The base styles. "Token" is not a style but a layout that each style
/// knows how to paint.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DesignStyle {
    /// Borderless: the art takes up the whole card (Pablo's 01–04).
    #[default]
    Borderless,
    /// Extended frame: full-bleed art on top and an opaque box below (09).
    Extended,
    /// Classic frame: art window and full frame (05–08).
    Classic,
    /// Landscape: basic lands with the whole art and a band below (13–14).
    FullArt,
}

/// One of the stock frame palettes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Palette {
    W,
    U,
    B,
    R,
    G,
    #[serde(rename = "gold")]
    Gold,
    #[serde(rename = "artifact")]
    Artifact,
    #[serde(rename = "land")]
    Land,
    #[serde(rename = "colorless")]
    Colorless,
}

/// The frame color.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum FrameColor {
    /// According to the card: one color, its own; two, a gradient; three or more, gold.
    #[default]
    Auto,
    Palette {
        palette: Palette,
    },
    Gradient {
        a: Palette,
        b: Palette,
    },
    /// Custom color (`#rrggbb`).
    Custom {
        hex: String,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OnOffAuto {
    #[default]
    Auto,
    On,
    Off,
}

/// The rules box (in styles with art behind).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum RulesBox {
    /// Tinted with the card's color.
    #[default]
    Auto,
    Dark,
    Light,
    Tint {
        hex: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FrameOptions {
    /// `builtin` or the id of an imported pack.
    pub pack: String,
    pub color: FrameColor,
    pub crown: OnOffAuto,
    pub rules_box: RulesBox,
}

impl Default for FrameOptions {
    fn default() -> Self {
        FrameOptions {
            pack: "builtin".into(),
            color: FrameColor::Auto,
            crown: OnOffAuto::Auto,
            rules_box: RulesBox::Auto,
        }
    }
}

/// Where the art came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum ArtSource {
    Upload,
    ScryfallArtCrop {
        url: String,
    },
    /// Cropped from an already made card (that card's blob).
    CardCrop {
        blob: String,
    },
}

/// The framing of the art in its slot: zoom ≥ 1, offset in
/// [-1, 1] and free rotation in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArtFraming {
    pub zoom: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub rotation: f64,
}

impl Default for ArtFraming {
    fn default() -> Self {
        ArtFraming {
            zoom: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            rotation: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArtRef {
    pub image: FaceImage,
    pub source: ArtSource,
    pub framing: ArtFraming,
}

/// What the user writes for a face, in one language.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FaceTexts {
    /// The themed name.
    pub name: String,
    pub flavor: String,
    /// Handwritten rules (errata, adjustments). If present, they take precedence and the card
    /// comes out marked as "edited by hand".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rules_override: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FaceDesign {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub art: Option<ArtRef>,
    pub texts: ByLang<FaceTexts>,
    /// Style and settings of this face, different from the card's
    /// (only on those with two printed faces). Not written if there are none, because of the
    /// fingerprint of earlier designs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "ajustes")]
    pub settings: Option<FaceSettings>,
}

/// What a face has on its own instead of the card's: the style
/// (stock or pack, with its variant), the frame, the emblem and the
/// options (rules, flavor, squeeze, fine tuning). Each field works as
/// on the card: a `None` follows the collection and the factory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FaceSettings {
    pub style: DesignStyle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "estiloPack")]
    pub pack_style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "variantePack")]
    pub pack_variant: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub frame: Option<FrameOptions>,
    pub emblem: EmblemChoice,
    pub options: DesignOptions,
}

impl FaceDesign {
    /// The face's texts in `lang`. Languages other than Spanish and
    /// English take nothing from English: without texts of their own, the name is
    /// the printed one and the rules the official ones (when choosing a language, the app
    /// copies the themed name into it, if there is one).
    pub fn texts(&self, lang: DesignLang) -> &FaceTexts {
        static EMPTY_TEXTS: std::sync::LazyLock<FaceTexts> =
            std::sync::LazyLock::new(FaceTexts::default);
        match lang {
            DesignLang::Es => &self.texts.es,
            DesignLang::En => &self.texts.en,
            l => self.texts.others.get(&l).unwrap_or(&EMPTY_TEXTS),
        }
    }

    /// Whether some version of the face has handwritten rules.
    pub fn has_manual_rules(&self) -> bool {
        self.texts.es.rules_override.is_some()
            || self.texts.en.rules_override.is_some()
            || self
                .texts
                .others
                .values()
                .any(|t| t.rules_override.is_some())
    }
}

/// The mechanical part of a face (or half), as it came from Scryfall.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FaceData {
    /// English name (the original).
    pub name: String,
    pub mana_cost: String,
    /// Type line and rules per language: `en` from the Oracle; the others, from the
    /// printing in that language (or the Oracle if there is none, with a warning). A language
    /// not downloaded yet falls back to English (`ByLang::get`).
    pub type_line: ByLang<String>,
    pub rules: ByLang<String>,
    /// Name printed in Spanish (to substitute it in the rules).
    #[serde(default)]
    pub printed_name_es: Option<String>,
    /// Printed name in the other languages, by their code (neither `es`, which goes
    /// above and is still read that way by 2.5.x, nor `en`, which is `name`).
    /// Better read it with `printed_name`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub printed_names: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub colors: Vec<String>,
    #[serde(default)]
    pub power: Option<String>,
    #[serde(default)]
    pub toughness: Option<String>,
    #[serde(default)]
    pub loyalty: Option<String>,
    #[serde(default)]
    pub defense: Option<String>,
}

/// The mechanical snapshot of the card.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardData {
    pub scryfall_id: String,
    #[serde(default)]
    pub oracle_id: Option<String>,
    /// Scryfall's `layout`.
    pub layout: String,
    #[serde(default)]
    pub keywords: Vec<String>,
    /// Scryfall rarity (`common`, `uncommon`, `rare`, `mythic`, `special`…).
    pub rarity: String,
    #[serde(default)]
    pub frame_effects: Vec<String>,
    #[serde(default)]
    pub colors: Vec<String>,
    #[serde(default)]
    pub color_identity: Vec<String>,
    pub cmc: f64,
    pub set: String,
    pub collector_number: String,
    #[serde(default)]
    pub artist: Option<String>,
    pub faces: Vec<FaceData>,
    /// There is no Spanish printing: the `es` text is the English Oracle.
    #[serde(default)]
    #[serde(alias = "sinTextoEs")]
    pub textless_es: bool,
    /// The codes of the other languages without a printing (their text is the
    /// English Oracle). Better read it with `is_textless_in`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(alias = "sinTexto")]
    pub textless: Vec<String>,
    /// Printed in large size (planes, schemes, Vanguard).
    #[serde(default)]
    pub oversized: bool,
    /// Hand and life modifiers of a Vanguard (`+1`, `-3`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hand_modifier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub life_modifier: Option<String>,
    /// Meld: the melded card goes as the second face and here which half of it
    /// this card has on its back (`true`, the top one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "meldArriba")]
    pub meld_top: Option<bool>,
    /// A card Scryfall does not have (a Cockatrice token): where the data
    /// comes from. Then `scryfall_id` is empty. Without it, it is not
    /// written, so the usual designs do not change fingerprint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "externa")]
    pub external: Option<crate::model::ExternalRef>,
    /// When the snapshot was taken (ms since 1970).
    #[ts(type = "number")]
    pub fetched_at: i64,
}

impl FaceData {
    /// The printed name in `lang` (in English, none: it is `name`).
    pub fn printed_name(&self, lang: DesignLang) -> Option<&str> {
        match lang {
            DesignLang::Es => self.printed_name_es.as_deref(),
            DesignLang::En => None,
            l => self.printed_names.get(l.code()).map(String::as_str),
        }
    }

    pub fn set_printed_name(&mut self, lang: DesignLang, name: Option<String>) {
        match lang {
            DesignLang::Es => self.printed_name_es = name,
            DesignLang::En => {}
            l => match name {
                Some(n) => {
                    self.printed_names.insert(l.code().to_string(), n);
                }
                None => {
                    self.printed_names.remove(l.code());
                }
            },
        }
    }
}

impl CardData {
    /// Which card it is, to group the copies: the Scryfall id or, if it
    /// does not have one, that of its source (`cockatrice:<id>`).
    pub fn key(&self) -> String {
        match &self.external {
            Some(r) if self.scryfall_id.is_empty() => format!("{}:{}", r.source.code(), r.id),
            None if self.is_own() => format!("own:{}", self.name().to_lowercase()),
            _ => self.scryfall_id.clone(),
        }
    }

    /// Written by the person (`own_card`): a card nobody has yet.
    pub fn is_own(&self) -> bool {
        self.scryfall_id.is_empty() && self.external.is_none()
    }

    /// Its English name, with those of all its faces ("Dusk // Dawn").
    pub fn name(&self) -> String {
        self.join_faces(|f| &f.name, " // ")
    }

    /// Its English type line, with those of all its faces; `None` if none has one.
    pub fn type_line(&self) -> Option<String> {
        self.faces
            .iter()
            .any(|f| !f.type_line.en.is_empty())
            .then(|| self.join_faces(|f| &f.type_line.en, " // "))
    }

    /// The English rules of all its faces.
    pub fn oracle(&self) -> String {
        self.join_faces(|f| &f.rules.en, "\n")
    }

    fn join_faces<'a>(&'a self, f: impl Fn(&'a FaceData) -> &'a str, sep: &str) -> String {
        self.faces.iter().map(f).collect::<Vec<_>>().join(sep)
    }

    /// Whether the `lang` text is the English Oracle because there is no printing
    /// in that language (or it has not been downloaded yet).
    pub fn is_textless_in(&self, lang: DesignLang) -> bool {
        match lang {
            DesignLang::Es => self.textless_es,
            DesignLang::En => false,
            l => {
                self.textless.iter().any(|c| c == l.code())
                    || self.faces.iter().any(|f| !f.rules.has(l))
            }
        }
    }

    pub fn set_textless(&mut self, lang: DesignLang, without: bool) {
        match lang {
            DesignLang::Es => self.textless_es = without,
            DesignLang::En => {}
            l => {
                self.textless.retain(|x| x != l.code());
                if without {
                    self.textless.push(l.code().to_string());
                    self.textless
                        .sort_by_key(|c| DesignLang::from_code(c).unwrap_or_default());
                }
            }
        }
    }

    /// Whether it already has the `lang` data (the printing, or knowing there is none).
    pub fn has_language(&self, lang: DesignLang) -> bool {
        matches!(lang, DesignLang::Es | DesignLang::En)
            || self.textless.iter().any(|c| c == lang.code())
            || self.faces.iter().all(|f| f.rules.has(lang))
    }

    pub fn is_legendary(&self) -> bool {
        self.frame_effects.iter().any(|f| f == "legendary")
            || self
                .faces
                .first()
                .is_some_and(|f| f.type_line.en.starts_with("Legendary"))
    }
    pub fn is_token(&self) -> bool {
        self.layout == "token"
            || self.layout == "double_faced_token"
            || self
                .faces
                .first()
                .is_some_and(|f| f.type_line.en.contains("Token"))
    }
}

/// How the card is restored when the design is removed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BeforeDesign {
    pub source: CardSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub front: Option<FaceImage>,
    pub back: BackSpec,
    pub edits: CardEdits,
}

/// What the card changes over the collection's footer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FooterOptions {
    /// Collector number ("0002", "T001"). Assigned when the design is created and
    /// saved; "Renumber" recalculates it if it is not manual.
    pub number: String,
    pub number_manual: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rarity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub set_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub credit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub universe: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub year: Option<String>,
}

/// Where the original name goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OriginalName {
    /// Whatever the collection says (and if not, the footer).
    #[default]
    Auto,
    Ribbon,
    Footer,
    Hidden,
}

/// The ornament to the right of the type line.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum EmblemChoice {
    /// The collection's one.
    #[default]
    Inherit,
    None,
    Own {
        image: FaceImage,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DesignOptions {
    pub original_name: OriginalName,
    /// Manual rules size in points (`None` = automatic).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rules_size_pt: Option<f64>,
    pub show_flavor: bool,
    /// Title squeeze limit (`None` = the collection's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title_squeeze_min: Option<f64>,
    /// Minimum squeeze of the title and the type (`None` = the collection's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title_squeeze_base: Option<f64>,
    /// Fine tuning of this card (`None` = the collection's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fine_tuning: Option<FineTuning>,
}

/// Fine tuning of the card: how far each text or symbol is lowered (mm;
/// negative, raised), how opaque the background of the rules box is and the radius
/// of the corners of the art and of the card. All at zero, as it comes
/// in the frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct FineTuning {
    pub title: f64,
    pub cost: f64,
    pub type_line: f64,
    pub emblem: f64,
    pub rules: f64,
    pub pt: f64,
    pub footer: f64,
    /// How much more opaque the background of the rules box: 0 = the frame's,
    /// 1 = fully opaque.
    pub rules_box_opacity: f64,
    /// Radius (mm) of the corners of the art window (`None` =
    /// the frame's). Only on frames that draw it (borderless).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub art_radius: Option<f64>,
    /// Radius (mm) of the card corners (`None` = rounded on
    /// screen and square when printing). With it, the same in both.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub card_radius: Option<f64>,
    /// How much (mm) the bottom edge of the art fades to black
    /// (`None` = the frame's: the style's `artFade`; 0 = nothing).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub art_fade: Option<f64>,
    /// How much (mm) the art continues below its window, fading away
    /// (the fade ends there). It shows where the frame does not cover it: on the
    /// extended one, at the sides of the box and below it. `None` = nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub art_fade_extension: Option<f64>,
    /// How much (mm) taller the rules box: it grows upwards (and the
    /// art gets shorter); negative, shorter. `None` = the frame's.
    /// On image frames that bring the box painted and fixed (Balatro)
    /// it does not change.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rules_box_height: Option<f64>,
    /// Does the rules box fit its height to the text? `None` = like the frame:
    /// yes on the house borderless (from its minimum height to the maximum according to the
    /// text, so tokens with little text are left clear) and not on those
    /// with a fixed box (house classic and extended) or those of the
    /// Original pack (`fixedByDefault`). `true` = on these too: the box shortens
    /// by whatever is left over (up to 10 mm on the house fixed ones). `false` = always
    /// at the frame's maximum height.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rules_box_dynamic: Option<bool>,
    /// Size of each text in proportion to the frame's (`None` = 1, the
    /// frame's). On the rules, `None` is "automatic": on boxes that
    /// grow, the font shrinks a bit before eating the art; with a value,
    /// the font is that one and the box grows as much as needed (and only shrinks if not
    /// even at maximum it fits). The title and the type are squeezed as always.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title_size: Option<f64>,
    /// Size of the mana cost symbols (`None` = 1, the frame's):
    /// smaller ones leave more room for the title.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cost_size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub type_size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rules_size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pt_size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub footer_size: Option<f64>,
    /// Line spacing of the rules and the footer, in proportion to the frame's
    /// (`None` = 1).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rules_line_spacing: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub footer_line_spacing: Option<f64>,
}

/// The most the bottom edge of the art can fade to black (mm).
pub const MAX_FADE_MM: f64 = 25.0;
/// The most the art can continue below its window (mm).
pub const MAX_FADE_EXTENSION_MM: f64 = 35.0;
/// The most the top edge of the rules box can be moved up or down (mm).
pub const MAX_BOX_HEIGHT_MM: f64 = 10.0;
/// How much each text can be enlarged or reduced.
pub const MIN_TEXT_SCALE: f64 = 0.5;
pub const MAX_TEXT_SCALE: f64 = 1.6;
/// How much the line spacing can be tightened or loosened.
pub const MIN_LINE_SPACING: f64 = 0.7;
pub const MAX_LINE_SPACING: f64 = 1.6;

impl FineTuning {
    /// Within the limits.
    pub fn clamped(self) -> FineTuning {
        let m = |v: f64| v.clamp(-MAX_NUDGE_MM, MAX_NUDGE_MM);
        let size = |v: Option<f64>| v.map(|v| v.clamp(MIN_TEXT_SCALE, MAX_TEXT_SCALE));
        let clamp_spacing = |v: Option<f64>| v.map(|v| v.clamp(MIN_LINE_SPACING, MAX_LINE_SPACING));
        FineTuning {
            title: m(self.title),
            cost: m(self.cost),
            type_line: m(self.type_line),
            emblem: m(self.emblem),
            rules: m(self.rules),
            pt: m(self.pt),
            footer: m(self.footer),
            rules_box_opacity: self.rules_box_opacity.clamp(0.0, 1.0),
            art_radius: self.art_radius.map(|r| r.clamp(0.0, 20.0)),
            card_radius: self.card_radius.map(|r| r.clamp(0.0, 6.0)),
            art_fade: self.art_fade.map(|r| r.clamp(0.0, MAX_FADE_MM)),
            art_fade_extension: self
                .art_fade_extension
                .map(|r| r.clamp(0.0, MAX_FADE_EXTENSION_MM)),
            rules_box_height: self
                .rules_box_height
                .map(|r| r.clamp(-MAX_BOX_HEIGHT_MM, MAX_BOX_HEIGHT_MM)),
            rules_box_dynamic: self.rules_box_dynamic,
            title_size: size(self.title_size),
            cost_size: size(self.cost_size),
            type_size: size(self.type_size),
            rules_size: size(self.rules_size),
            pt_size: size(self.pt_size),
            footer_size: size(self.footer_size),
            rules_line_spacing: clamp_spacing(self.rules_line_spacing),
            footer_line_spacing: clamp_spacing(self.footer_line_spacing),
        }
    }
}

/// The design of a card.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardDesign {
    pub version: u32,
    pub status: DesignStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub collection: Option<String>,
    pub style: DesignStyle,
    /// A style of the frame pack's own (not one of the stock ones): its id in
    /// the pack ("tarot"). `style` is then the stock one it inherits from, which
    /// it falls back to if the pack does not have it. Without `skip_serializing_if` it would change
    /// the fingerprint of every earlier design.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "estiloPack")]
    pub pack_style: Option<String>,
    /// The chosen variant of the style (the pack's `variants`). Like
    /// `pack_style`, not written if there is none, because of the fingerprint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "variantePack")]
    pub pack_variant: Option<String>,
    /// The own frame of this card; `None` = the collection's (and if there is
    /// none, the factory one). This way, changing the collection changes its cards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub frame: Option<FrameOptions>,
    /// One per face or half (1 on normal ones).
    pub faces: Vec<FaceDesign>,
    pub before: BeforeDesign,
    pub card: CardData,
    pub footer: FooterOptions,
    pub options: DesignOptions,
    pub emblem: EmblemChoice,
    /// The fingerprint the card's `front` thumbnail was painted with. If the
    /// current one is different (the collection, a font, the pack… changed), the
    /// thumbnail is stale and gets redone (`design_rerender`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub thumb_key: Option<String>,
}

impl CardDesign {
    /// The design as face `face` is painted: with that face's own settings
    /// (if it has them) in place of the card's. No face
    /// of the result has its own settings.
    pub fn for_face(&self, face: usize) -> CardDesign {
        let mut d = self.clone();
        if let Some(a) = self.faces.get(face).and_then(|f| f.settings.clone()) {
            d.style = a.style;
            d.pack_style = a.pack_style;
            d.pack_variant = a.pack_variant;
            d.frame = a.frame;
            d.emblem = a.emblem;
            d.options = a.options;
        }
        for f in &mut d.faces {
            f.settings = None;
        }
        d
    }

    /// All the images of the design (for `blob_refs` and packages): the
    /// art of each face, the custom emblem and what was there before.
    pub fn blobs(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self
            .faces
            .iter()
            .filter_map(|f| f.art.as_ref())
            .flat_map(|a| {
                let mut x = vec![a.image.blob.as_str()];
                if let ArtSource::CardCrop { blob } = &a.source {
                    x.push(blob.as_str());
                }
                x
            })
            .collect();
        if let EmblemChoice::Own { image } = &self.emblem {
            v.push(&image.blob);
        }
        for f in &self.faces {
            if let Some(FaceSettings {
                emblem: EmblemChoice::Own { image },
                ..
            }) = &f.settings
            {
                v.push(&image.blob);
            }
        }
        if let Some(f) = &self.before.front {
            v.push(&f.blob);
        }
        match &self.before.back {
            BackSpec::Dfc { image } | BackSpec::Custom { image } => v.push(&image.blob),
            BackSpec::DeckDefault => {}
        }
        v.sort_unstable();
        v.dedup();
        v
    }
}

/// A warning about a design. Rust never writes prose: the screen
/// translates it by its `kind`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum DesignWarning {
    /// There is no printing in the design language: its rules are the English
    /// Oracle.
    #[serde(alias = "sinTextoOficial")]
    NoOfficialText,
    /// The text does not fit even at the minimum font (`excess` in mm).
    #[serde(alias = "textoNoCabe")]
    TextDoesNotFit {
        #[serde(alias = "hueco")]
        slot: String,
        #[serde(alias = "sobra")]
        excess: f64,
    },
    /// The title or the type did not fit even squeezed and the font was shrunk.
    #[serde(alias = "tituloReducido")]
    TitleShrunk {
        #[serde(alias = "hueco")]
        slot: String,
    },
    /// Handwritten rules on that face and language.
    #[serde(alias = "reglasEditadas")]
    RulesEdited {
        #[serde(alias = "cara")]
        face: u32,
        lang: DesignLang,
    },
    /// The themed name is missing in a language.
    #[serde(alias = "faltaNombre")]
    MissingName {
        #[serde(alias = "cara")]
        face: u32,
        lang: DesignLang,
    },
    #[serde(alias = "letraNoEncontrada")]
    FontNotFound {
        #[serde(alias = "familia")]
        family: String,
    },
    #[serde(alias = "faltanSimbolos")]
    MissingSymbols {
        #[serde(alias = "simbolos")]
        symbols: Vec<String>,
    },
    #[serde(alias = "packSinLayout")]
    PackWithoutLayout { layout: String },
    /// The card's own style is not in the frame pack (the pack was changed
    /// or it is not downloaded): its stock style is used.
    #[serde(alias = "estiloNoEnElPack")]
    StyleNotInPack {
        #[serde(alias = "estilo")]
        style: String,
    },
    #[serde(alias = "layoutDesconocido")]
    UnknownLayout { layout: String },
    /// The design's collection no longer exists: the factory values are used.
    #[serde(alias = "coleccionPerdida")]
    CollectionLost,
    /// The original name was asked for in a ribbon, but this style's frame
    /// does not have one: it goes in the footer.
    #[serde(alias = "sinCinta")]
    NoRibbon,
    /// The design language is written with fonts not downloaded yet
    /// (Japanese, Korean, Chinese): without them boxes come out.
    #[serde(alias = "faltanLetras")]
    MissingFonts { lang: DesignLang },
}

/// What a draft returns: the design and its warnings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DesignDraft {
    pub design: CardDesign,
    #[serde(alias = "avisos")]
    pub warnings: Vec<DesignWarning>,
}

/// A collection: what a group of designs shares (frame, emblem,
/// footer…). Stored in `presets` with `kind = collection`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub default_style: DesignStyle,
    /// The pack's own style for new cards (with `default_style`
    /// as its base).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "estiloPackDefecto")]
    pub default_pack_style: Option<String>,
    pub frame: FrameOptions,
    /// The emblem of the deck or the series (Pablo's slime).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub emblem: Option<FaceImage>,
    pub set_code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rarity_letter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub year: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub credit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub universe: Option<String>,
    pub original_name: OriginalName,
    /// Footer templates with placeholders:
    /// `{num} {rarity} {original}` / `{set}{sep}{lang} {brush} {artist}`…
    pub footer_template: ByLang<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub font_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub font_rules: Option<String>,
    pub title_squeeze_min: f64,
    /// Minimum squeeze: the title and the type are always at least this
    /// narrow (1 = no squeezing). It does not go below the limit above.
    #[serde(default = "default_squeeze_base")]
    pub title_squeeze_base: f64,
    /// Weight (100–900) of the title, the type line and the rules. `None` =
    /// the pack's (bold on the title and the type, normal on the rules):
    /// a font that is already heavy can go without bold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub weight_title: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub weight_type: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub weight_rules: Option<f64>,
    /// Fine tuning of its cards (position of the texts, box, radii).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fine_tuning: Option<FineTuning>,
}

fn default_squeeze_base() -> f64 {
    DEFAULT_SQUEEZE_BASE
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn sizes_and_line_spacings_have_limits() {
        let f = FineTuning {
            rules_size: Some(0.1),
            title_size: Some(9.0),
            cost_size: Some(0.1),
            rules_line_spacing: Some(0.2),
            footer_line_spacing: Some(3.0),
            ..FineTuning::default()
        }
        .clamped();
        assert_eq!(f.rules_size, Some(MIN_TEXT_SCALE));
        assert_eq!(f.title_size, Some(MAX_TEXT_SCALE));
        assert_eq!(f.cost_size, Some(MIN_TEXT_SCALE));
        assert_eq!(f.rules_line_spacing, Some(MIN_LINE_SPACING));
        assert_eq!(f.footer_line_spacing, Some(MAX_LINE_SPACING));
        assert_eq!(f.type_size, None);
    }
    use crate::model::{DeckCard, ImageOrigin};

    pub(crate) fn image(h: &str) -> FaceImage {
        FaceImage {
            blob: h.repeat(64 / h.len()),
            width: 10,
            height: 10,
            origin: ImageOrigin::Upload,
        }
    }

    pub(crate) fn test_design() -> CardDesign {
        let face = |n: &str| FaceData {
            name: n.into(),
            mana_cost: "{2}{W}{W}".into(),
            type_line: ByLang {
                es: "Conjuro".into(),
                en: "Sorcery".into(),
                others: Default::default(),
            },
            rules: ByLang {
                es: "Destruye todas las criaturas con fuerza de 3 o más.".into(),
                en: "Destroy all creatures with power 3 or greater.".into(),
                others: Default::default(),
            },
            printed_name_es: Some("Ocaso".into()),
            ..FaceData::default()
        };
        CardDesign {
            version: DESIGN_VERSION,
            status: DesignStatus::Draft,
            collection: Some("c1".into()),
            style: DesignStyle::Borderless,
            pack_style: None,
            pack_variant: None,
            frame: None,
            faces: vec![
                FaceDesign {
                    art: Some(ArtRef {
                        image: image("a"),
                        source: ArtSource::CardCrop {
                            blob: "c".repeat(64),
                        },
                        framing: ArtFraming::default(),
                    }),
                    texts: ByLang {
                        es: FaceTexts {
                            name: "Crepúsculo de Veldora".into(),
                            ..FaceTexts::default()
                        },
                        en: FaceTexts::default(),
                        others: Default::default(),
                    },
                    settings: None,
                },
                FaceDesign::default(),
            ],
            before: BeforeDesign {
                source: CardSource::Scryfall {
                    scryfall_id: "x".into(),
                },
                front: Some(image("b")),
                back: BackSpec::DeckDefault,
                edits: CardEdits::default(),
            },
            card: CardData {
                scryfall_id: "x".into(),
                layout: "split".into(),
                rarity: "rare".into(),
                cmc: 9.0,
                set: "akh".into(),
                collector_number: "210".into(),
                faces: vec![face("Dusk"), face("Dawn")],
                ..CardData::default()
            },
            footer: FooterOptions {
                number: "0002".into(),
                ..FooterOptions::default()
            },
            options: DesignOptions::default(),
            emblem: EmblemChoice::Own { image: image("e") },
            thumb_key: None,
        }
    }

    #[test]
    fn two_faced_design_round_trips() {
        let d = test_design();
        let json = serde_json::to_string(&d).unwrap();
        let roundtrip: CardDesign = serde_json::from_str(&json).unwrap();
        assert_eq!(roundtrip, d);
        assert!(json.contains("\"style\":\"borderless\""));
        assert!(json.contains("\"kind\":\"cardCrop\""));
        // All the images that must be protected from cleanup.
        let b = d.blobs();
        assert_eq!(b.len(), 4);
        assert!(b.contains(&"c".repeat(64).as_str()));
    }

    #[test]
    fn a_1x_card_reads_the_same_and_writes_no_design() {
        let json = r#"{"id":"1","source":{"kind":"blank"},"front":null,"back":{"kind":"deckDefault"},
            "edits":{"rotation":"r0","crop":{"zoom":1.0,"offsetX":0.0,"offsetY":0.0},
            "adjust":{"brightness":0,"exposure":0,"contrast":0,"saturation":0,"warmth":0,"vibrance":0,
            "sharpness":0,"clarity":0,"noiseReduction":0,"vignette":0,"fade":0}},
            "locked":false,"meta":{"name":"","set":null,"collectorNumber":null,"lang":null,
            "langFallback":false,"layout":null,"isDfc":false,"imageStatus":null,"highres":false,"typeLine":null}}"#;
        let c: DeckCard = serde_json::from_str(json).unwrap();
        assert!(c.design.is_none());
        assert!(!serde_json::to_string(&c).unwrap().contains("design"));
    }

    #[test]
    fn legendary_and_token() {
        let mut d = test_design().card;
        assert!(!d.is_legendary());
        d.frame_effects.push("legendary".into());
        assert!(d.is_legendary());
        assert!(!d.is_token());
        d.layout = "token".into();
        assert!(d.is_token());
    }

    /// R-8: what a deck of 108 designed cards takes up (ES + EN).
    #[test]
    fn size_of_a_designed_deck() {
        let mut d = test_design();
        d.faces.truncate(1);
        d.card.faces.truncate(1);
        let long_text = "Siempre que una criatura con defensor entre al campo de batalla bajo tu control, roba una carta. ".repeat(4);
        d.card.faces[0].rules = ByLang {
            es: long_text.clone(),
            en: long_text.clone(),
            ..ByLang::default()
        };
        d.faces[0].texts.es.flavor = "“Te daré mi destrucción y la llamaré una bendición.”".into();
        d.faces[0].texts.en.flavor = d.faces[0].texts.es.flavor.clone();
        let one = serde_json::to_string(&d).unwrap().len();
        let total = one * 108;
        assert!(total < 2_000_000, "{total} bytes");
    }

    // ── Languages: compatibility with what 2.5.x saved ─────────────────────

    #[test]
    fn each_language_is_saved_with_its_code() {
        for l in DesignLang::ALL {
            assert_eq!(
                serde_json::to_string(&l).unwrap(),
                format!("\"{}\"", l.code())
            );
            assert_eq!(DesignLang::from_code(l.code()), Some(l));
        }
        assert_eq!(
            DesignLang::ALL
                .iter()
                .filter(|l| l.has_printed_cards())
                .count(),
            11
        );
        let mut v = serde_json::to_value(crate::model::PrintSettings::default()).unwrap();
        v["designLang"] = "es".into();
        let p: crate::model::PrintSettings = serde_json::from_value(v).unwrap();
        assert_eq!(p.design_lang, DesignLang::Es);
    }

    /// 🛑 A design saved by 2.5.9 is read and written back with everything it
    /// had, byte for byte but for the names that changed in 4.2.
    #[test]
    fn old_design_rewrites_with_only_new_names() {
        let json = include_str!("../../tests/compatibility/design-2.5.9.json").trim();
        let d: CardDesign = serde_json::from_str(json).unwrap();
        assert_eq!(
            serde_json::to_string(&d).unwrap(),
            json.replace("\"sinTextoEs\":", "\"textlessEs\":")
        );
        assert_eq!(d.card.faces[0].printed_name(DesignLang::Es), Some("Ocaso"));
        assert!(!d.card.is_textless_in(DesignLang::Es));
        // Without French data: it falls back to English and counts as textless.
        assert_eq!(
            d.card.faces[0].rules.get(DesignLang::Fr),
            &d.card.faces[0].rules.en
        );
        assert!(d.card.is_textless_in(DesignLang::Fr));
        assert!(!d.card.has_language(DesignLang::Fr));
    }

    #[test]
    fn other_language_saves_after_es_and_en_and_old_version_reads_it() {
        let mut b = ByLang {
            es: "Tierra".to_string(),
            en: "Land".to_string(),
            ..ByLang::default()
        };
        *b.get_mut(DesignLang::Fr) = "Terrain".into();
        let json = serde_json::to_string(&b).unwrap();
        assert_eq!(json, r#"{"es":"Tierra","en":"Land","fr":"Terrain"}"#);
        // What 2.5.x had: two fields, nothing more.
        #[derive(Deserialize)]
        #[allow(dead_code)]
        struct OldByLang {
            es: String,
            en: String,
        }
        let a: OldByLang = serde_json::from_str(&json).unwrap();
        assert_eq!(a.en, "Land");
        // And a key of a language this version does not know is ignored.
        let b2: ByLang<String> =
            serde_json::from_str(r#"{"es":"a","en":"b","xx":"c","ja":"d"}"#).unwrap();
        assert_eq!(b2.get(DesignLang::Ja), "d");
        assert_eq!(b2.others.len(), 1);
        assert!(b2.has(DesignLang::Ja) && !b2.has(DesignLang::De));
        assert_eq!(b2.get(DesignLang::De), "b");
    }

    #[test]
    fn printed_names_and_textless_per_language() {
        let mut d = test_design().card;
        d.faces[0].set_printed_name(DesignLang::Fr, Some("Crépuscule".into()));
        assert_eq!(d.faces[0].printed_name(DesignLang::Fr), Some("Crépuscule"));
        assert_eq!(d.faces[0].printed_name(DesignLang::En), None);
        d.set_textless(DesignLang::Pl, true);
        d.set_textless(DesignLang::De, true);
        assert_eq!(d.textless, ["de", "pl"]);
        assert!(d.has_language(DesignLang::Pl));
        d.set_textless(DesignLang::Pl, false);
        assert_eq!(d.textless, ["de"]);
    }
}
