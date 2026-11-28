//! **Las cartas del fantasma**: unas 120 cartas reales de interacción de
//! Commander (`assets/sparring/cartas.json`), cada una con lo que hace, a
//! qué tipos de carta puede responder y lo que cuesta. Van por nombre: la
//! app busca la imagen en Scryfall al enseñarla.

use std::sync::OnceLock;

use serde::Deserialize;

use super::threat::{types, Types};
use super::ReactionKind;
use crate::model::CardInfo;

/// A qué responde una carta del fantasma.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    #[serde(rename = "criatura")]
    Creature,
    #[serde(rename = "artefacto")]
    Artifact,
    #[serde(rename = "encantamiento")]
    Enchantment,
    Planeswalker,
    #[serde(rename = "batalla")]
    Battle,
    #[serde(rename = "instantaneo")]
    Instant,
    #[serde(rename = "conjuro")]
    Sorcery,
    /// Cualquier permanente que no sea tierra.
    #[serde(rename = "permanente")]
    Permanent,
    /// Cualquier hechizo que no sea de criatura.
    #[serde(rename = "noCriatura")]
    NonCreature,
    /// Cualquier hechizo.
    #[serde(rename = "todo")]
    Everything,
    /// Cualquier tierra (las que se quitan: las fuertes).
    #[serde(rename = "tierra")]
    Land,
    /// Una tierra que no es básica.
    #[serde(rename = "tierraNoBasica")]
    NonBasicLand,
}

impl Category {
    fn includes(self, t: &Types) -> bool {
        match self {
            Category::Creature => t.creature,
            Category::Artifact => t.artifact,
            Category::Enchantment => t.enchantment,
            Category::Planeswalker => t.planeswalker,
            Category::Battle => t.battle,
            Category::Instant => t.instant,
            Category::Sorcery => t.sorcery,
            Category::Permanent => !t.land && !t.instant && !t.sorcery,
            Category::NonCreature => !t.creature,
            Category::Everything => true,
            Category::Land => t.land,
            Category::NonBasicLand => t.land && !t.basic,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GhostCard {
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(rename = "coste")]
    pub cost: String,
    /// El valor de maná.
    #[serde(rename = "mv")]
    pub mana_value: u16,
    #[serde(rename = "tipo")]
    pub kind: ReactionKind,
    #[serde(rename = "responde")]
    pub responds: Vec<Category>,
    /// Lo que quita va al exilio (si no, al cementerio).
    #[serde(default)]
    #[serde(rename = "exilia")]
    pub exiles: bool,
    /// Se puede lanzar sin pagar su coste (Force of Will, Deadly Rollick).
    #[serde(default)]
    #[serde(rename = "gratis")]
    pub free: bool,
    /// No apunta (sacrificios, Council's Judgment): el antimaleficio no la para.
    #[serde(default)]
    #[serde(rename = "noApunta")]
    pub not_logged: bool,
    /// Solo cartas de un color (Vanishing Verse).
    #[serde(default)]
    #[serde(rename = "monocolor")]
    pub monocolored: bool,
    /// Valor de maná mínimo o máximo de lo que puede quitar (Despark, Abrupt Decay).
    #[serde(default)]
    #[serde(rename = "mvMin")]
    pub min_mana_value: Option<u16>,
    #[serde(default)]
    #[serde(rename = "mvMax")]
    pub max_mana_value: Option<u16>,
    /// Lo que de verdad paga si se abarata sola (Blasphemous Act).
    #[serde(default)]
    #[serde(rename = "paga")]
    pub pays: Option<u16>,
    /// Un barrido de daño (Anger of the Gods, Blasphemous Act): cuánto hace a
    /// cada criatura. Solo caen las de resistencia conocida que no lo
    /// aguantan; las demás (resistencia `*`) las resuelve el jugador.
    #[serde(default)]
    #[serde(rename = "dano")]
    pub damage: Option<i32>,
}

impl GhostCard {
    /// En la ronda N el fantasma tiene N manás (las gratis, siempre).
    pub fn can_pay(&self, round: u32) -> bool {
        self.free || u32::from(self.pays.unwrap_or(self.mana_value)) <= round
    }

    /// Si puede responder a esta carta (por sus tipos, su coste y sus colores).
    pub fn valid_for(&self, info: &CardInfo) -> bool {
        let t = types(info);
        let mana_value = info.cmc();
        self.responds.iter().any(|c| c.includes(&t))
            && self.min_mana_value.is_none_or(|m| mana_value >= m)
            && self.max_mana_value.is_none_or(|m| mana_value <= m)
            && (!self.monocolored || info.colors.len() == 1)
    }
}

/// Todas las cartas del fantasma. Si el JSON no se pudiera leer, ninguna (y
/// el fantasma se calla): nunca un pánico por un dato.
pub fn all() -> &'static [GhostCard] {
    static CARDS: OnceLock<Vec<GhostCard>> = OnceLock::new();
    CARDS.get_or_init(|| {
        serde_json::from_str(include_str!("../../assets/sparring/cartas.json")).unwrap_or_default()
    })
}

pub fn by_name(name: &str) -> Option<&'static GhostCard> {
    all().iter().find(|c| c.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_reads_fully_without_duplicates() {
        let v = all();
        assert!(v.len() >= 110, "{} cartas", v.len());
        let mut names: Vec<&str> = v.iter().map(|c| c.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), v.len());
        for kind in [
            ReactionKind::Eliminate,
            ReactionKind::CounterSpell,
            ReactionKind::Wipe,
            ReactionKind::Bounce,
            ReactionKind::Sacrifice,
        ] {
            assert!(v.iter().any(|c| c.kind == kind), "{kind:?}");
        }
        // Los sacrificios nunca apuntan.
        assert!(v
            .iter()
            .filter(|c| c.kind == ReactionKind::Sacrifice)
            .all(|c| c.not_logged));
    }
}
