//! What is read from Scryfall. Only the fields the app uses; the rest is ignored (and saved whole
//! in the cache as JSON).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageUris {
    pub png: Option<String>,
    pub large: Option<String>,
    pub normal: Option<String>,
    pub small: Option<String>,
    /// Only the art, cropped (for the card editor).
    #[serde(default)]
    pub art_crop: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardFace {
    #[serde(default)]
    pub name: String,
    pub image_uris: Option<ImageUris>,
    pub type_line: Option<String>,
    #[serde(default)]
    pub colors: Vec<String>,
    pub mana_cost: Option<String>,
    pub oracle_text: Option<String>,
    pub power: Option<String>,
    pub toughness: Option<String>,
    // For the card editor (all optional: the old cache does not have them).
    #[serde(default)]
    pub printed_name: Option<String>,
    #[serde(default)]
    pub printed_type_line: Option<String>,
    #[serde(default)]
    pub printed_text: Option<String>,
    #[serde(default)]
    pub flavor_text: Option<String>,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub loyalty: Option<String>,
    #[serde(default)]
    pub defense: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelatedPart {
    pub id: String,
    pub component: String,
    #[serde(default)]
    pub name: String,
    /// `None` = saved in the cache before the app read it: what it is is only known by asking for
    /// the card.
    #[serde(default)]
    pub type_line: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prices {
    pub eur: Option<String>,
    pub eur_foil: Option<String>,
    pub usd: Option<String>,
    pub usd_foil: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ScryCard {
    pub id: String,
    pub oracle_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub set: String,
    #[serde(default)]
    pub set_name: String,
    #[serde(default)]
    pub collector_number: String,
    #[serde(default)]
    pub layout: String,
    pub image_uris: Option<ImageUris>,
    #[serde(default)]
    pub card_faces: Vec<CardFace>,
    #[serde(default)]
    pub highres_image: bool,
    pub image_status: Option<String>,
    /// The ids of this printing (one per face) in Gatherer, the catalogue of Wizards: from there comes
    /// the sharp image of what Scryfall only has in low resolution (`scryfall::image`). `None` = saved
    /// in the cache before the app read them.
    pub multiverse_ids: Option<Vec<u64>>,
    #[serde(default)]
    pub all_parts: Vec<RelatedPart>,
    #[serde(default)]
    pub prices: Prices,
    pub cmc: Option<f64>,
    #[serde(default)]
    pub colors: Vec<String>,
    #[serde(default)]
    pub color_identity: Vec<String>,
    pub type_line: Option<String>,
    pub rarity: Option<String>,
    #[serde(default)]
    pub legalities: BTreeMap<String, String>,
    pub printed_name: Option<String>,
    pub released_at: Option<String>,
    /// The illustration (the same in all languages and reprints with the same art): "Identify by
    /// photo" compares each one once.
    pub illustration_id: Option<String>,
    // For the statistics.
    pub mana_cost: Option<String>,
    pub oracle_text: Option<String>,
    /// `None` = saved in the cache before the app read these fields (Scryfall always sends the
    /// list, even if empty): it has to be requested again.
    pub keywords: Option<Vec<String>>,
    #[serde(default)]
    pub produced_mana: Vec<String>,
    pub power: Option<String>,
    pub toughness: Option<String>,
    #[serde(default)]
    pub game_changer: bool,
    // For the card editor.
    #[serde(default)]
    pub printed_type_line: Option<String>,
    #[serde(default)]
    pub printed_text: Option<String>,
    #[serde(default)]
    pub flavor_text: Option<String>,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub loyalty: Option<String>,
    #[serde(default)]
    pub defense: Option<String>,
    /// `legendary`, `showcase`, `extendedart`… (Scryfall omits it if empty).
    #[serde(default)]
    pub frame_effects: Vec<String>,
    #[serde(default)]
    pub border_color: Option<String>,
    /// `None` = saved in the cache before the app read the editor fields (Scryfall always sends
    /// `full_art`): it has to be requested again.
    #[serde(default)]
    pub full_art: Option<bool>,
    /// Printed oversized (planes, schemes, Vanguard). `None` = from the cache from before oversized
    /// cards: it has to be requested again.
    #[serde(default)]
    pub oversized: Option<bool>,
    /// Vanguard: hand and life modifiers.
    #[serde(default)]
    pub hand_modifier: Option<String>,
    #[serde(default)]
    pub life_modifier: Option<String>,
    // For telling a collector printing (its price is for its look, not for the game).
    #[serde(default)]
    pub promo: bool,
    /// `serialized`, `textured`, `galaxyfoil`… (Scryfall omits it if empty).
    #[serde(default)]
    pub promo_types: Vec<String>,
    #[serde(default)]
    pub set_type: Option<String>,
}

impl ScryCard {
    /// Does it bring the fields the card editor needs? Those saved in the cache before 2.0 do not,
    /// and they are requested again.
    pub fn complete_for_design(&self) -> bool {
        self.full_art.is_some() && self.oversized.is_some()
    }

    /// Image of face `i` (0 = front). Single-faced cards have the `image_uris` on top; DFCs, in
    /// each `card_faces[i]`.
    pub fn face_uris(&self, i: usize) -> Option<&ImageUris> {
        if i == 0 {
            if let Some(u) = &self.image_uris {
                return Some(u);
            }
        }
        self.card_faces.get(i).and_then(|f| f.image_uris.as_ref())
    }

    /// Does it have two faces with their own image? (transform, modal_dfc, reversible…)
    pub fn is_dfc(&self) -> bool {
        self.image_uris.is_none()
            && self.card_faces.len() >= 2
            && self
                .card_faces
                .iter()
                .take(2)
                .all(|f| f.image_uris.is_some())
    }

    /// The best image for printing: the PNG (745×1040); otherwise, `large`.
    pub fn print_url(&self, face: usize) -> Option<(String, bool)> {
        let u = self.face_uris(face)?;
        u.png
            .clone()
            .map(|p| (p, true))
            .or_else(|| u.large.clone().map(|l| (l, false)))
    }

    pub fn has_good_image(&self) -> bool {
        !matches!(
            self.image_status.as_deref(),
            Some("missing") | Some("placeholder")
        ) && self.face_uris(0).is_some()
    }

    /// The rules text of all the faces.
    pub fn full_text(&self) -> String {
        match &self.oracle_text {
            Some(t) => t.clone(),
            None => self
                .card_faces
                .iter()
                .filter_map(|f| f.oracle_text.as_deref())
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }

    /// The cost of the front face (DFCs carry it on each face; split cards, both together on top).
    pub fn cost(&self) -> Option<String> {
        self.mana_cost
            .clone()
            .filter(|c| !c.is_empty())
            .or_else(|| self.card_faces.first().and_then(|f| f.mana_cost.clone()))
    }

    /// Does it answer to this name? (the full one, or that of any of its faces, case-insensitive).
    pub fn answers_to(&self, name: &str) -> bool {
        let n = name.trim().to_lowercase();
        self.name.to_lowercase() == n
            || self
                .printed_name
                .as_deref()
                .map(str::to_lowercase)
                .as_deref()
                == Some(n.as_str())
            || self.card_faces.iter().any(|f| f.name.to_lowercase() == n)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Collection {
    #[serde(default)]
    pub data: Vec<ScryCard>,
    #[serde(default)]
    pub not_found: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SearchPage {
    #[serde(default)]
    pub data: Vec<ScryCard>,
    #[serde(default)]
    pub has_more: bool,
    pub next_page: Option<String>,
    /// How many there are in total, not just on this page.
    #[serde(default)]
    pub total_cards: u32,
}

/// A ruling from `/cards/{id}/rulings`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Ruling {
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub comment: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Rulings {
    #[serde(default)]
    pub data: Vec<Ruling>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Catalog {
    #[serde(default)]
    pub data: Vec<String>,
}

/// A set, for the set browser.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SetInfo {
    pub code: String,
    pub name: String,
    pub set_type: String,
    pub released_at: Option<String>,
    pub card_count: u32,
}

/// A set as Scryfall sends it (in snake_case).
#[derive(Debug, Clone, Deserialize)]
pub struct SetRaw {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub set_type: String,
    pub released_at: Option<String>,
    #[serde(default)]
    pub card_count: u32,
}

impl From<SetRaw> for SetInfo {
    fn from(s: SetRaw) -> Self {
        SetInfo {
            code: s.code,
            name: s.name,
            set_type: s.set_type,
            released_at: s.released_at,
            card_count: s.card_count,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SetList {
    #[serde(default)]
    pub data: Vec<SetRaw>,
}

/// A way of asking `/cards/collection` for a card.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(untagged)]
pub enum Identifier {
    Id {
        id: String,
    },
    SetNumber {
        set: String,
        collector_number: String,
    },
    NameSet {
        name: String,
        set: String,
    },
    Name {
        name: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_dusk_dawn_has_editor_data() {
        let c: ScryCard = serde_json::from_str(include_str!("fixtures/dusk-dawn-es.json")).unwrap();
        assert_eq!(c.layout, "split");
        assert!(c.complete_for_design());
        assert_eq!(c.card_faces.len(), 2);
        let dawn = &c.card_faces[1];
        assert_eq!(dawn.printed_name.as_deref(), Some("Alba"));
        assert_eq!(dawn.printed_type_line.as_deref(), Some("Conjuro"));
        assert!(dawn
            .printed_text
            .as_deref()
            .unwrap()
            .starts_with("Secuela."));
        assert_eq!(dawn.artist.as_deref(), Some("Noah Bradley"));
        assert!(c.image_uris.unwrap().art_crop.is_some());
        // The old cache (without `full_art`) is requested again.
        let old_one: ScryCard = serde_json::from_str(r#"{"id":"x","name":"Sol Ring"}"#).unwrap();
        assert!(!old_one.complete_for_design());
        assert!(old_one.frame_effects.is_empty());
    }

    #[test]
    fn identifier_serializes_as_scryfall_expects() {
        let v = serde_json::to_value(Identifier::SetNumber {
            set: "cmm".into(),
            collector_number: "410".into(),
        })
        .unwrap();
        assert_eq!(v, serde_json::json!({"set":"cmm","collector_number":"410"}));
        let v = serde_json::to_value(Identifier::Name {
            name: "Sol Ring".into(),
        })
        .unwrap();
        assert_eq!(v, serde_json::json!({"name":"Sol Ring"}));
    }

    #[test]
    fn a_dfc_has_images_on_its_faces() {
        let c: ScryCard = serde_json::from_value(serde_json::json!({
            "id": "x", "name": "Delver of Secrets // Insectile Aberration", "layout": "transform",
            "card_faces": [
                {"name": "Delver of Secrets", "image_uris": {"png": "https://p/0.png"}},
                {"name": "Insectile Aberration", "image_uris": {"png": "https://p/1.png"}}
            ]
        }))
        .unwrap();
        assert!(c.is_dfc());
        assert_eq!(c.print_url(1), Some(("https://p/1.png".into(), true)));
        assert!(c.answers_to("delver of secrets"));
        assert!(c.answers_to("Delver of Secrets // Insectile Aberration"));
    }
}
