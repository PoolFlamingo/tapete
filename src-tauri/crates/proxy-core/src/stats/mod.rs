//! **Estadísticas del deck**: curva de maná (por tipo y permanentes frente a
//! hechizos), símbolos de maná frente a fuentes, tipos, subtipos, habilidades,
//! funciones (rampa, robo, eliminación…), probabilidades de robo, precios,
//! sets, legalidad, problemas de construcción y, en Commander, una estimación
//! del bracket. La app le pasa una entrada por copia con los datos de Scryfall
//! que tenga; aquí solo se cuenta.

pub mod mana;
pub mod probability;
pub mod roles;

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use mana::COLORS;
use roles::{Text, ROLES};

/// Una copia del deck con lo que hace falta para contarla.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatInput {
    /// El id de la copia en el deck (para seleccionarla desde las estadísticas).
    pub id: String,
    pub name: String,
    pub cmc: Option<f64>,
    /// El coste (`{2}{W}{U}`); en las de dos caras, el de la cara de delante.
    pub mana_cost: Option<String>,
    pub colors: Vec<String>,
    pub color_identity: Vec<String>,
    pub type_line: Option<String>,
    /// El texto de reglas en inglés (todas las caras).
    pub oracle_text: String,
    pub keywords: Vec<String>,
    /// Los colores de maná que puede producir (`W`, `U`, …, `C`).
    pub produced_mana: Vec<String>,
    pub power: Option<String>,
    pub toughness: Option<String>,
    pub rarity: Option<String>,
    pub set: Option<String>,
    pub set_name: Option<String>,
    pub released_at: Option<String>,
    /// Precios de Scryfall (texto, `"1.23"`).
    pub price_eur: Option<String>,
    pub price_usd: Option<String>,
    pub legalities: BTreeMap<String, String>,
    /// En la lista de Game Changers de Commander.
    pub game_changer: bool,
    pub is_token: bool,
}

/// Qué clase de mazo es: cambia las reglas de copias, el tamaño esperado y la
/// fórmula de tierras.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DeckKind {
    Commander,
    Constructed,
    Limited,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Counter {
    pub key: String,
    pub count: u32,
}

/// Una carta del deck con cuántas copias tiene y los ids de esas copias.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardCount {
    pub name: String,
    pub count: u32,
    pub ids: Vec<String>,
}

/// Un coste de la curva (0 a 7; el 7 es «7 o más»).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CurveBucket {
    pub cmc: u32,
    pub total: u32,
    /// Por tipo principal, en el orden de `TIPOS_CURVA` (con ceros).
    pub by_type: Vec<Counter>,
    pub permanents: u32,
    pub spells: u32,
}

/// Un color: cuántas cartas lo son, cuántos símbolos piden los costes y
/// cuántas cartas lo producen.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ManaColor {
    pub color: String,
    /// Cartas que no son tierra de ese color.
    pub cards: u32,
    pub pips: u32,
    pub land_sources: u32,
    pub other_sources: u32,
}

/// Una función (rampa, robo…) con las cartas que la cumplen.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Role {
    pub key: String,
    pub count: u32,
    pub cards: Vec<CardCount>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardPrice {
    pub name: String,
    pub count: u32,
    /// Precio de una copia.
    pub eur: Option<f64>,
    pub usd: Option<f64>,
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TypePrice {
    pub key: String,
    pub eur: f64,
    pub usd: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Prices {
    pub total_eur: f64,
    pub total_usd: f64,
    /// Copias sin precio en cada moneda.
    pub without_eur: u32,
    pub without_usd: u32,
    /// Todas las cartas con precio, de la más cara a la más barata (por el
    /// total de sus copias, en euros y si no en dólares).
    pub cards: Vec<CardPrice>,
    pub by_type: Vec<TypePrice>,
    /// Copias por tramo de precio en euros: `<1`, `1-5`, `5-20`, `20-50`, `50+`.
    pub buckets: Vec<Counter>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SetCount {
    pub code: String,
    pub name: String,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Creatures {
    pub count: u32,
    pub average_power: Option<f64>,
    pub average_toughness: Option<f64>,
    /// Criaturas por fuerza, de 0 a 7+ (sin las de fuerza variable).
    pub power: Vec<u32>,
}

/// La probabilidad de haber visto al menos una copia de algo.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardOdds {
    /// El nombre de la carta o la clave de la función.
    pub key: String,
    pub copies: u32,
    /// Con 7, 8, 9… cartas vistas (la mano inicial y cada robo).
    pub by_seen: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LandDrop {
    pub turn: u32,
    /// P(tener al menos `turn` tierras en ese turno) yendo primero y segundo.
    pub play: f64,
    pub draw: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Odds {
    pub deck_size: u32,
    pub lands: u32,
    /// P(exactamente k tierras en la mano inicial), k = 0..=7.
    pub opening_lands: Vec<f64>,
    /// Tierras que se esperan en la mano inicial.
    pub expected_lands: f64,
    pub land_drops: Vec<LandDrop>,
    pub cards: Vec<CardOdds>,
    pub roles: Vec<CardOdds>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Legality {
    pub format: String,
    pub legal: bool,
    /// Las cartas que lo impiden (sin repetir).
    pub offenders: Vec<String>,
}

/// Un problema de construcción según la clase de mazo.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Problem {
    /// `copies` (demasiadas copias de una carta) o `size` (tamaño).
    pub code: String,
    pub cards: Vec<CardCount>,
    pub expected: Option<u32>,
    #[serde(rename = "actual")]
    pub current: Option<u32>,
}

/// Estimación del bracket de Commander por lo que se puede ver en las
/// cartas (no detecta combos).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Bracket {
    /// El bracket mínimo que permiten las cartas: 2, 3 o 4.
    pub level: u8,
    pub game_changers: Vec<CardCount>,
    pub tutors: Vec<CardCount>,
    pub extra_turns: Vec<CardCount>,
    pub mass_land_denial: Vec<CardCount>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeckStats {
    pub kind: DeckKind,
    /// Las copias que no cuentan por su marca (variantes de diseño de más,
    /// opcionales y banquillo): no están en nada de lo de abajo.
    pub set_aside: crate::model::SetAside,
    /// La que se deduce del deck (la elegida puede ser otra).
    pub detected_kind: DeckKind,
    /// Copias con datos, sin tokens.
    pub cards: u32,
    /// Todas las copias que no son token (también las que no tienen datos).
    pub deck_size: u32,
    pub lands: u32,
    pub nonlands: u32,
    pub tokens: u32,
    /// Copias sin datos de Scryfall (propias sin vincular, sin caché…).
    pub unknown: u32,
    pub unknown_cards: Vec<CardCount>,
    pub token_cards: Vec<CardCount>,
    /// Coste medio sin tierras.
    pub average_cmc: f64,
    pub average_cmc_with_lands: f64,
    pub median_cmc: f64,
    pub total_mana_value: f64,
    /// Curva de 0 a 7+, sin tierras.
    pub curve: Vec<CurveBucket>,
    /// W, U, B, R, G y C.
    pub colors: Vec<ManaColor>,
    pub color_identity: Vec<String>,
    /// Cartas que no son tierra con 0, 1, … 5 colores.
    pub color_count: Vec<u32>,
    /// Cartas con `{X}` en el coste.
    pub x_spells: u32,
    pub types: Vec<Counter>,
    pub supertypes: Vec<Counter>,
    pub subtypes: Vec<Counter>,
    pub keywords: Vec<Counter>,
    pub creatures: Creatures,
    pub rarity: Vec<Counter>,
    pub sets: Vec<SetCount>,
    pub oldest: Option<String>,
    pub newest: Option<String>,
    pub roles: Vec<Role>,
    pub prices: Prices,
    pub probability: Odds,
    /// Tierras que recomienda la fórmula de Frank Karsten para esta curva.
    pub recommended_lands: f64,
    /// Rampa y robo de coste 2 o menos (lo que la fórmula descuenta).
    pub cheap_ramp_draw: u32,
    pub legality: Vec<Legality>,
    pub problems: Vec<Problem>,
    pub bracket: Option<Bracket>,
}

/// Formatos que se enseñan, en este orden.
pub const FORMATS: [&str; 9] = [
    "standard",
    "pioneer",
    "modern",
    "legacy",
    "vintage",
    "commander",
    "pauper",
    "historic",
    "brawl",
];

const TYPES: [&str; 8] = [
    "Creature",
    "Planeswalker",
    "Battle",
    "Instant",
    "Sorcery",
    "Artifact",
    "Enchantment",
    "Land",
];

/// Los tipos que se apilan en la curva (las tierras no van en ella).
pub const CURVE_TYPES: [&str; 8] = [
    "Creature",
    "Planeswalker",
    "Battle",
    "Instant",
    "Sorcery",
    "Artifact",
    "Enchantment",
    "Other",
];

const SUPERTYPES: [&str; 5] = ["Legendary", "Basic", "Snow", "World", "Ongoing"];

/// Cuántos subtipos y habilidades se devuelven como mucho.
const MAX_LIST: usize = 30;

/// El tipo principal de una línea de tipo (`Legendary Artifact Creature — …` → `Creature`).
fn main_type(text_line: &str) -> String {
    let before = text_line.split('—').next().unwrap_or(text_line);
    // De la cara frontal en las DFC (`A // B`).
    let front_face = before.split("//").next().unwrap_or(before);
    TYPES
        .iter()
        .find(|t| front_face.split_whitespace().any(|w| w == **t))
        .map(|t| (*t).to_string())
        .unwrap_or_else(|| "Other".into())
}

/// Los subtipos de la cara de delante (lo que va tras la raya).
fn subtypes_count(text_line: &str) -> Vec<String> {
    let front_face = text_line.split("//").next().unwrap_or(text_line);
    front_face
        .split('—')
        .nth(1)
        .map(|s| s.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default()
}

fn is_land(c: &StatInput) -> bool {
    c.type_line
        .as_deref()
        .map(|l| main_type(l) == "Land")
        .unwrap_or(false)
}

fn is_permanent(card_type: &str) -> bool {
    !matches!(card_type, "Instant" | "Sorcery")
}

fn is_basic(c: &StatInput) -> bool {
    c.type_line
        .as_deref()
        .is_some_and(|l| l.contains("Basic") && l.contains("Land"))
}

fn price(p: &Option<String>) -> Option<f64> {
    p.as_deref().and_then(|p| p.parse::<f64>().ok())
}

fn cents(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

fn number(s: &Option<String>) -> Option<f64> {
    s.as_deref().and_then(|s| s.trim().parse::<f64>().ok())
}

/// Agrupa copias por nombre, en el orden en que aparecen.
#[derive(Default, Clone)]
struct Groups {
    order: Vec<String>,
    map: HashMap<String, CardCount>,
}

impl Groups {
    fn add_up(&mut self, c: &StatInput) {
        let e = self.map.entry(c.name.clone()).or_insert_with(|| {
            self.order.push(c.name.clone());
            CardCount {
                name: c.name.clone(),
                count: 0,
                ids: Vec::new(),
            }
        });
        e.count += 1;
        if !c.id.is_empty() {
            e.ids.push(c.id.clone());
        }
    }

    fn total(&self) -> u32 {
        self.map.values().map(|c| c.count).sum()
    }

    /// Las cartas, de más copias a menos y, a igualdad, por orden de aparición.
    fn list(mut self) -> Vec<CardCount> {
        let mut v: Vec<CardCount> = self
            .order
            .iter()
            .filter_map(|n| self.map.remove(n))
            .collect();
        v.sort_by_key(|c| std::cmp::Reverse(c.count));
        v
    }
}

fn counter(m: BTreeMap<String, u32>, max: usize) -> Vec<Counter> {
    let mut v: Vec<Counter> = m
        .into_iter()
        .map(|(key, count)| Counter { key, count })
        .collect();
    v.sort_by(|a, b| b.count.cmp(&a.count).then(a.key.cmp(&b.key)));
    v.truncate(max);
    v
}

/// La clase de mazo que parece: 90 cartas o más casi sin repetir (salvo básicas)
/// es Commander; menos de 50, limitado; si no, construido.
///
/// Sin tope por arriba: un deck de Commander con sus alternativas (variantes de
/// diseño, cartas para cambiar según la mesa, que se eligen con una lista para
/// jugar) pasa de 100 y sigue siendo de Commander. Lo que lo distingue de un
/// construido grande es que es singleton: un construido lleva varias copias de
/// casi todo.
pub fn deduce(input: &[StatInput]) -> DeckKind {
    let main_deck: Vec<&StatInput> = input.iter().filter(|c| !c.is_token).collect();
    let n = main_deck.len();
    if n < 50 {
        return DeckKind::Limited;
    }
    if n >= 90 {
        let mut copies: HashMap<&str, u32> = HashMap::new();
        for c in &main_deck {
            if !is_basic(c) && !roles::no_copy_limit(&c.oracle_text) {
                *copies.entry(c.name.as_str()).or_default() += 1;
            }
        }
        // Alguna repetida se perdona (una propia duplicada sin querer), y algo
        // más cuanto más grande es el deck.
        let forgiven = 2.max(n / 50);
        if copies.values().filter(|n| **n > 1).count() <= forgiven {
            return DeckKind::Commander;
        }
    }
    DeckKind::Constructed
}

/// Las tierras que recomienda Frank Karsten («How Many Lands Do You Need…»):
/// 31,42 + 3,13 × coste medio − 0,28 × rampa y robo baratos en Commander;
/// 19,59 + 1,90 × coste medio − 0,28 × … en 60 cartas; y esa misma escalada a
/// 40 en limitado (aproximado).
pub fn recommended_land_count(kind: DeckKind, average_cost: f64, cheap: u32) -> f64 {
    let b = f64::from(cheap);
    let r = match kind {
        DeckKind::Commander => 31.42 + 3.13 * average_cost - 0.28 * b,
        DeckKind::Constructed => 19.59 + 1.90 * average_cost - 0.28 * b,
        DeckKind::Limited => (19.59 + 1.90 * average_cost - 0.28 * b) * 40.0 / 60.0,
    };
    (r.max(0.0) * 10.0).round() / 10.0
}

pub fn stats(input: &[StatInput], kind: Option<DeckKind>) -> DeckStats {
    let detected = deduce(input);
    let kind = kind.unwrap_or(detected);

    let mut curve: Vec<CurveBucket> = (0..8)
        .map(|cmc| CurveBucket {
            cmc,
            total: 0,
            by_type: CURVE_TYPES
                .iter()
                .map(|t| Counter {
                    key: (*t).to_string(),
                    count: 0,
                })
                .collect(),
            permanents: 0,
            spells: 0,
        })
        .collect();
    let mut colors: Vec<ManaColor> = COLORS
        .iter()
        .map(|c| ManaColor {
            color: (*c).to_string(),
            cards: 0,
            pips: 0,
            land_sources: 0,
            other_sources: 0,
        })
        .collect();
    let mut color_identity: Vec<String> = Vec::new();
    let mut color_count_value = vec![0u32; 6];
    let mut x_spells = 0;
    let mut types: BTreeMap<String, u32> = BTreeMap::new();
    let mut supertype_counts: BTreeMap<String, u32> = BTreeMap::new();
    let mut subtypes_map: BTreeMap<String, u32> = BTreeMap::new();
    let mut words: BTreeMap<String, u32> = BTreeMap::new();
    let mut rarity: BTreeMap<String, u32> = BTreeMap::new();
    let mut sets: BTreeMap<String, (String, u32)> = BTreeMap::new();
    let (mut oldest, mut newest): (Option<String>, Option<String>) = (None, None);
    let mut roles: BTreeMap<&'static str, Groups> =
        ROLES.iter().map(|f| (*f, Groups::default())).collect();
    let mut tutor_count = Groups::default();
    let mut game_changers = Groups::default();
    let mut unknown = Groups::default();
    let mut tokens = Groups::default();
    let mut all = Groups::default();
    let mut copies_by_name: HashMap<String, (bool, Groups)> = HashMap::new();
    let mut costs: Vec<f64> = Vec::new();
    let (mut cards, mut lands, mut size) = (0u32, 0u32, 0u32);
    let mut land_cmc_sum = 0.0;
    let mut cheap = 0;
    let (mut cr_n, mut powers, mut toughnesses) = (0u32, Vec::new(), Vec::new());
    let mut by_power = vec![0u32; 8];
    // Precios.
    let (mut total_eur, mut total_usd, mut without_eur, mut without_usd) = (0.0, 0.0, 0u32, 0u32);
    let mut card_price: HashMap<String, (Option<f64>, Option<f64>)> = HashMap::new();
    let mut by_type: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    let mut runs = [0u32; 5];
    let mut legality: BTreeMap<&str, Vec<String>> =
        FORMATS.iter().map(|f| (*f, Vec::new())).collect();

    for c in input {
        if c.is_token {
            tokens.add_up(c);
            continue;
        }
        size += 1;
        all.add_up(c);
        if c.type_line.is_none() && c.cmc.is_none() {
            unknown.add_up(c);
            continue;
        }
        cards += 1;
        let land = is_land(c);
        let card_type = c
            .type_line
            .as_deref()
            .map(main_type)
            .unwrap_or_else(|| "Other".into());
        *types.entry(card_type.clone()).or_default() += 1;
        if let Some(l) = &c.type_line {
            let front_face = l.split("//").next().unwrap_or(l);
            let before = front_face.split('—').next().unwrap_or(front_face);
            for s in SUPERTYPES {
                if before.split_whitespace().any(|w| w == s) {
                    *supertype_counts.entry(s.to_string()).or_default() += 1;
                }
            }
            for s in subtypes_count(l) {
                *subtypes_map.entry(s).or_default() += 1;
            }
        }
        for k in &c.keywords {
            *words.entry(k.clone()).or_default() += 1;
        }
        if let Some(r) = &c.rarity {
            *rarity.entry(r.clone()).or_default() += 1;
        }
        if let Some(code) = &c.set {
            let e = sets
                .entry(code.to_lowercase())
                .or_insert_with(|| (c.set_name.clone().unwrap_or_default(), 0));
            e.1 += 1;
        }
        if let Some(f) = &c.released_at {
            if oldest.as_ref().is_none_or(|v| f < v) {
                oldest = Some(f.clone());
            }
            if newest.as_ref().is_none_or(|v| f > v) {
                newest = Some(f.clone());
            }
        }

        // Curva y costes.
        let cost = c.mana_cost.as_deref().map(mana::read).unwrap_or_default();
        if land {
            lands += 1;
            land_cmc_sum += c.cmc.unwrap_or(0.0);
        } else if let Some(cmc) = c.cmc {
            let i = (cmc.max(0.0).floor() as usize).min(7);
            let stretch_run = &mut curve[i];
            stretch_run.total += 1;
            let map_key = if CURVE_TYPES.contains(&card_type.as_str()) {
                card_type.as_str()
            } else {
                "Other"
            };
            if let Some(t) = stretch_run.by_type.iter_mut().find(|t| t.key == map_key) {
                t.count += 1;
            }
            if is_permanent(&card_type) {
                stretch_run.permanents += 1;
            } else {
                stretch_run.spells += 1;
            }
            costs.push(cmc);
        }
        if cost.x {
            x_spells += 1;
        }
        for (k, n) in cost.pips.iter().enumerate() {
            colors[k].pips += n;
        }

        // Colores de la carta y maná que produce.
        if !land {
            let n = c
                .colors
                .iter()
                .filter(|col| COLORS[..5].contains(&col.as_str()))
                .count();
            color_count_value[n.min(5)] += 1;
            if n == 0 {
                colors[5].cards += 1;
            }
            for col in &c.colors {
                if let Some(k) = COLORS[..5].iter().position(|k| k == col) {
                    colors[k].cards += 1;
                }
            }
        }
        for col in &c.produced_mana {
            if let Some(k) = COLORS.iter().position(|k| k == col) {
                if land {
                    colors[k].land_sources += 1;
                } else {
                    colors[k].other_sources += 1;
                }
            }
        }
        for col in &c.color_identity {
            if !color_identity.contains(col) {
                color_identity.push(col.clone());
            }
        }

        // Criaturas.
        if card_type == "Creature" {
            cr_n += 1;
            if let Some(p) = number(&c.power) {
                powers.push(p);
                by_power[(p.max(0.0).floor() as usize).min(7)] += 1;
            }
            if let Some(t) = number(&c.toughness) {
                toughnesses.push(t);
            }
        }

        // Funciones.
        let f = roles::roles(&Text {
            oracle: &c.oracle_text,
            keywords: &c.keywords,
            produced_mana: &c.produced_mana,
            is_land: land,
        });
        for k in &f {
            if let Some(g) = roles.get_mut(k) {
                g.add_up(c);
            }
        }
        if f.contains(&"tutor") {
            tutor_count.add_up(c);
        }
        if !land && c.cmc.unwrap_or(9.0) <= 2.0 && (f.contains(&"ramp") || f.contains(&"draw")) {
            cheap += 1;
        }
        if c.game_changer {
            game_changers.add_up(c);
        }

        // Copias.
        let free = is_basic(c) || roles::no_copy_limit(&c.oracle_text);
        copies_by_name
            .entry(c.name.clone())
            .or_insert_with(|| (free, Groups::default()))
            .1
            .add_up(c);

        // Precios.
        let (eur, usd) = (price(&c.price_eur), price(&c.price_usd));
        card_price.entry(c.name.clone()).or_insert((eur, usd));
        match eur {
            Some(p) => {
                total_eur += p;
                let i = match p {
                    p if p < 1.0 => 0,
                    p if p < 5.0 => 1,
                    p if p < 20.0 => 2,
                    p if p < 50.0 => 3,
                    _ => 4,
                };
                runs[i] += 1;
            }
            None => without_eur += 1,
        }
        match usd {
            Some(p) => total_usd += p,
            None => without_usd += 1,
        }
        let e = by_type.entry(card_type.clone()).or_default();
        e.0 += eur.unwrap_or(0.0);
        e.1 += usd.unwrap_or(0.0);

        for (format, bad_ones) in legality.iter_mut() {
            let state = c.legalities.get(*format).map(String::as_str);
            if !matches!(state, Some("legal" | "restricted")) && !bad_ones.contains(&c.name) {
                bad_ones.push(c.name.clone());
            }
        }
    }

    let order = ["W", "U", "B", "R", "G"];
    color_identity.sort_by_key(|c| order.iter().position(|o| o == c).unwrap_or(9));

    let nonland_cards = costs.len() as u32;
    let cmc_sum: f64 = costs.iter().sum();
    let average = if nonland_cards > 0 {
        cmc_sum / f64::from(nonland_cards)
    } else {
        0.0
    };
    costs.sort_by(|a, b| a.total_cmp(b));
    let median = match costs.len() {
        0 => 0.0,
        n if n % 2 == 1 => costs[n / 2],
        n => (costs[n / 2 - 1] + costs[n / 2]) / 2.0,
    };
    let media_f = |v: &[f64]| -> Option<f64> {
        (!v.is_empty()).then(|| cents(v.iter().sum::<f64>() / v.len() as f64))
    };

    // Precios: todas las cartas, de la más cara a la más barata.
    let mut with_price: Vec<CardPrice> = all
        .order
        .iter()
        .filter_map(|n| {
            let g = all.map.get(n)?;
            let (eur, usd) = card_price.get(n).copied().unwrap_or((None, None));
            (eur.is_some() || usd.is_some()).then(|| CardPrice {
                name: n.clone(),
                count: g.count,
                eur,
                usd,
                ids: g.ids.clone(),
            })
        })
        .collect();
    let price_key = |c: &CardPrice| f64::from(c.count) * c.eur.or(c.usd).unwrap_or(0.0);
    with_price.sort_by(|a, b| price_key(b).total_cmp(&price_key(a)));
    let mut by_type_v: Vec<TypePrice> = by_type
        .into_iter()
        .map(|(key, (eur, usd))| TypePrice {
            key,
            eur: cents(eur),
            usd: cents(usd),
        })
        .collect();
    by_type_v.sort_by(|a, b| b.eur.total_cmp(&a.eur));

    // Probabilidades.
    let mut card_odds: Vec<CardOdds> = all
        .order
        .iter()
        .filter_map(|n| all.map.get(n))
        .map(|g| CardOdds {
            key: g.name.clone(),
            copies: g.count,
            by_seen: probability::by_views(size, g.count),
        })
        .collect();
    card_odds.sort_by(|a, b| a.key.cmp(&b.key));
    let role_odds: Vec<CardOdds> = ROLES
        .iter()
        .filter_map(|k| {
            let n = roles.get(k)?.total();
            (n > 0).then(|| CardOdds {
                key: (*k).to_string(),
                copies: n,
                by_seen: probability::by_views(size, n),
            })
        })
        .collect();
    let odds = Odds {
        deck_size: size,
        lands,
        opening_lands: (0..=probability::HAND)
            .map(|k| {
                probability::round_off(probability::exact_one(size, lands, probability::HAND, k))
            })
            .collect(),
        expected_lands: if size > 0 {
            cents(f64::from(probability::HAND.min(size)) * f64::from(lands) / f64::from(size))
        } else {
            0.0
        },
        land_drops: (1..=8)
            .map(|t| LandDrop {
                turn: t,
                play: probability::round_off(probability::at_least(
                    size,
                    lands,
                    probability::HAND + t - 1,
                    t,
                )),
                draw: probability::round_off(probability::at_least(
                    size,
                    lands,
                    probability::HAND + t,
                    t,
                )),
            })
            .collect(),
        cards: card_odds,
        roles: role_odds,
    };

    // Problemas de construcción.
    let mut problems = Vec::new();
    let max_copies = match kind {
        DeckKind::Commander => Some(1),
        DeckKind::Constructed => Some(4),
        DeckKind::Limited => None,
    };
    if let Some(max) = max_copies {
        let mut too_many: Vec<CardCount> = copies_by_name
            .into_values()
            .filter(|(free, g)| !free && g.total() > max)
            .flat_map(|(_, g)| g.list())
            .collect();
        too_many.sort_by(|a, b| a.name.cmp(&b.name));
        if !too_many.is_empty() {
            problems.push(Problem {
                code: "copies".into(),
                cards: too_many,
                expected: Some(max),
                current: None,
            });
        }
    }
    let (minimum, exact) = match kind {
        DeckKind::Commander => (100, true),
        DeckKind::Constructed => (60, false),
        DeckKind::Limited => (40, false),
    };
    if size > 0 && (size < minimum || (exact && size != minimum)) {
        problems.push(Problem {
            code: "size".into(),
            cards: Vec::new(),
            expected: Some(minimum),
            current: Some(size),
        });
    }

    let bracket = (kind == DeckKind::Commander).then(|| {
        let gc = game_changers.list();
        let turns = roles.get("extraTurn").cloned().unwrap_or_default().list();
        let mld = roles.get("landDenial").cloned().unwrap_or_default().list();
        let tut = tutor_count.list();
        let level = if !mld.is_empty() || gc.len() > 3 {
            4
        } else if !gc.is_empty() || turns.len() >= 2 || tut.len() > 3 {
            3
        } else {
            2
        };
        Bracket {
            level,
            game_changers: gc,
            tutors: tut,
            extra_turns: turns,
            mass_land_denial: mld,
        }
    });

    let roles_v: Vec<Role> = ROLES
        .iter()
        .map(|k| {
            let g = roles.remove(k).unwrap_or_default();
            Role {
                key: (*k).to_string(),
                count: g.total(),
                cards: g.list(),
            }
        })
        .collect();

    let mut sets_v: Vec<SetCount> = sets
        .into_iter()
        .map(|(code, (name, count))| SetCount { code, name, count })
        .collect();
    sets_v.sort_by(|a, b| b.count.cmp(&a.count).then(a.code.cmp(&b.code)));

    DeckStats {
        set_aside: crate::model::SetAside::default(),
        kind,
        detected_kind: detected,
        cards,
        deck_size: size,
        lands,
        nonlands: nonland_cards,
        tokens: tokens.total(),
        unknown: unknown.total(),
        unknown_cards: unknown.list(),
        token_cards: tokens.list(),
        average_cmc: cents(average),
        average_cmc_with_lands: if nonland_cards + lands > 0 {
            cents((cmc_sum + land_cmc_sum) / f64::from(nonland_cards + lands))
        } else {
            0.0
        },
        median_cmc: median,
        total_mana_value: cents(cmc_sum),
        curve,
        colors,
        color_identity,
        color_count: color_count_value,
        x_spells,
        types: counter(types, usize::MAX),
        supertypes: counter(supertype_counts, usize::MAX),
        subtypes: counter(subtypes_map, MAX_LIST),
        keywords: counter(words, MAX_LIST),
        creatures: Creatures {
            count: cr_n,
            average_power: media_f(&powers),
            average_toughness: media_f(&toughnesses),
            power: by_power,
        },
        rarity: counter(rarity, usize::MAX),
        sets: sets_v,
        oldest,
        newest,
        roles: roles_v,
        prices: Prices {
            total_eur: cents(total_eur),
            total_usd: cents(total_usd),
            without_eur,
            without_usd,
            cards: with_price,
            by_type: by_type_v,
            buckets: ["<1", "1-5", "5-20", "20-50", "50+"]
                .iter()
                .zip(runs)
                .map(|(k, count)| Counter {
                    key: (*k).to_string(),
                    count,
                })
                .collect(),
        },
        probability: odds,
        recommended_lands: recommended_land_count(kind, average, cheap),
        cheap_ramp_draw: cheap,
        legality: FORMATS
            .iter()
            .map(|f| {
                let bad_ones = legality.remove(f).unwrap_or_default();
                Legality {
                    format: (*f).to_string(),
                    legal: cards > 0 && bad_ones.is_empty(),
                    offenders: bad_ones,
                }
            })
            .collect(),
        problems,
        bracket,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(
        name: &str,
        cmc: f64,
        card_type: &str,
        colors: &[&str],
        eur: Option<&str>,
    ) -> StatInput {
        StatInput {
            id: format!("id-{name}"),
            name: name.into(),
            cmc: Some(cmc),
            colors: colors.iter().map(|c| (*c).to_string()).collect(),
            color_identity: colors.iter().map(|c| (*c).to_string()).collect(),
            type_line: Some(card_type.into()),
            rarity: Some("common".into()),
            price_eur: eur.map(Into::into),
            legalities: FORMATS
                .iter()
                .map(|f| ((*f).to_string(), "legal".to_string()))
                .collect(),
            ..StatInput::default()
        }
    }

    fn deck() -> Vec<StatInput> {
        let mut expensive = card("Sol Ring", 1.0, "Artifact", &[], Some("2.50"));
        expensive
            .legalities
            .insert("modern".into(), "not_legal".into());
        expensive.produced_mana = vec!["C".into()];
        expensive.oracle_text = "{T}: Add {C}{C}.".into();
        expensive.game_changer = true;
        let mut ray = card("Lightning Bolt", 1.0, "Instant", &["R"], Some("0.80"));
        ray.mana_cost = Some("{R}".into());
        ray.oracle_text = "Lightning Bolt deals 3 damage to any target.".into();
        let mut island = card("Island", 0.0, "Basic Land — Island", &[], None);
        island.produced_mana = vec!["U".into()];
        let mut titan = card("Grave Titan", 6.0, "Creature — Giant", &["B"], Some("3"));
        titan.mana_cost = Some("{4}{B}{B}".into());
        titan.power = Some("6".into());
        titan.toughness = Some("6".into());
        titan.keywords = vec!["Deathtouch".into()];
        vec![
            ray.clone(),
            ray,
            island,
            titan,
            card(
                "Emrakul",
                15.0,
                "Legendary Creature — Eldrazi",
                &[],
                Some("10"),
            ),
            expensive,
            StatInput {
                name: "Treasure".into(),
                is_token: true,
                ..StatInput::default()
            },
            StatInput {
                id: "x".into(),
                name: "Propia".into(),
                ..StatInput::default()
            },
        ]
    }

    #[test]
    fn counts_curve_colors_types_and_price() {
        let s = stats(&deck(), None);
        assert_eq!(s.cards, 6);
        assert_eq!(s.deck_size, 7);
        assert_eq!(s.lands, 1);
        assert_eq!(s.nonlands, 5);
        assert_eq!(s.tokens, 1);
        assert_eq!(s.unknown, 1);
        assert_eq!(s.unknown_cards[0].ids, vec!["x"]);
        let totals: Vec<u32> = s.curve.iter().map(|t| t.total).collect();
        assert_eq!(totals, vec![0, 3, 0, 0, 0, 0, 1, 1]);
        let one = &s.curve[1];
        assert_eq!((one.permanents, one.spells), (1, 2));
        let inst = one.by_type.iter().find(|t| t.key == "Instant").unwrap();
        assert_eq!(inst.count, 2);
        assert_eq!(s.prices.total_eur, 17.1);
        assert_eq!(s.prices.without_eur, 1);
        assert_eq!(s.prices.cards[0].name, "Emrakul");
        assert_eq!(s.color_identity, vec!["B", "R"]);
        let r = s.colors.iter().find(|c| c.color == "R").unwrap();
        assert_eq!((r.cards, r.pips), (2, 2));
        let b = s.colors.iter().find(|c| c.color == "B").unwrap();
        assert_eq!(b.pips, 2);
        let u = s.colors.iter().find(|c| c.color == "U").unwrap();
        assert_eq!(u.land_sources, 1);
        let c = s.colors.iter().find(|c| c.color == "C").unwrap();
        assert_eq!((c.cards, c.other_sources), (2, 1), "Emrakul y Sol Ring");
        assert_eq!(s.types[0].key, "Creature");
        assert_eq!(s.creatures.count, 2);
        assert_eq!(s.creatures.average_power, Some(6.0));
        assert_eq!(s.keywords[0].key, "Deathtouch");
        assert!(s.subtypes.iter().any(|t| t.key == "Giant"));
        assert!(s.supertypes.iter().any(|t| t.key == "Legendary"));
        let modern = s.legality.iter().find(|l| l.format == "modern").unwrap();
        assert!(!modern.legal);
        assert_eq!(modern.offenders, vec!["Sol Ring"]);
        let ramp = s.roles.iter().find(|r| r.key == "ramp").unwrap();
        assert_eq!(ramp.cards[0].name, "Sol Ring");
        let removal = s.roles.iter().find(|r| r.key == "removal").unwrap();
        assert_eq!(removal.count, 2);
        assert_eq!(removal.cards[0].ids.len(), 2);
        assert_eq!(s.cheap_ramp_draw, 1);
        assert_eq!(s.token_cards[0].name, "Treasure");
    }

    #[test]
    fn deck_odds() {
        let s = stats(&deck(), None);
        let p = &s.probability;
        assert_eq!(p.deck_size, 7);
        // Con 7 cartas vistas de 7, la tierra sale seguro.
        assert_eq!(p.opening_lands[1], 1.0);
        let bolt = p.cards.iter().find(|c| c.key == "Lightning Bolt").unwrap();
        assert_eq!(bolt.copies, 2);
        assert_eq!(bolt.by_seen[0], 1.0);
        assert!(p.roles.iter().any(|r| r.key == "removal"));
    }

    #[test]
    fn deck_kind_and_its_problems() {
        let mut hundred: Vec<StatInput> = (0..60)
            .map(|i| card(&format!("C{i}"), 2.0, "Creature — Elf", &["G"], None))
            .collect();
        hundred.extend((0..40).map(|_| card("Forest", 0.0, "Basic Land — Forest", &[], None)));
        assert_eq!(deduce(&hundred), DeckKind::Commander);
        let s = stats(&hundred, None);
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        assert!(s.bracket.is_some());
        assert_eq!(s.bracket.as_ref().unwrap().level, 2);

        // Como construido, 100 cartas valen y las copias de Forest son libres.
        let s = stats(&hundred, Some(DeckKind::Constructed));
        assert!(s.problems.is_empty());
        assert!(s.bracket.is_none());

        // Dos copias de una no básica en Commander.
        hundred[1].name = "C0".into();
        let s = stats(&hundred, Some(DeckKind::Commander));
        assert_eq!(s.problems[0].code, "copies");
        assert_eq!(s.problems[0].cards[0].name, "C0");

        // Con alternativas pasa de 110 y sigue siendo Commander (singleton).
        let mut with_alternates = hundred.clone();
        with_alternates
            .extend((0..12).map(|i| card(&format!("Alt{i}"), 3.0, "Creature — Elf", &["G"], None)));
        assert_eq!(deduce(&with_alternates), DeckKind::Commander);
        // Un construido grande lleva copias de casi todo: no lo es.
        let mut built: Vec<StatInput> = (0..30)
            .flat_map(|i| {
                (0..4).map(move |_| card(&format!("K{i}"), 2.0, "Creature — Elf", &["G"], None))
            })
            .collect();
        assert_eq!(built.len(), 120);
        assert_eq!(deduce(&built), DeckKind::Constructed);
        built.truncate(92);
        assert_eq!(deduce(&built), DeckKind::Constructed);

        // 61 cartas → construido; 40 → limitado; 99 en Commander → falta una.
        assert_eq!(deduce(&hundred[..61]), DeckKind::Constructed);
        assert_eq!(deduce(&hundred[..40]), DeckKind::Limited);
        let s = stats(&hundred[..99], Some(DeckKind::Commander));
        assert!(s
            .problems
            .iter()
            .any(|p| p.code == "size" && p.current == Some(99)));
    }

    #[test]
    fn bracket_level() {
        let mut v: Vec<StatInput> = (0..100)
            .map(|i| card(&format!("C{i}"), 2.0, "Instant", &["U"], None))
            .collect();
        v[0].game_changer = true;
        assert_eq!(stats(&v, None).bracket.unwrap().level, 3);
        for c in v.iter_mut().take(4) {
            c.game_changer = true;
        }
        assert_eq!(stats(&v, None).bracket.unwrap().level, 4);
        for c in v.iter_mut().take(4) {
            c.game_changer = false;
        }
        v[5].oracle_text = "Destroy all lands.".into();
        let b = stats(&v, None).bracket.unwrap();
        assert_eq!(b.level, 4);
        assert_eq!(b.mass_land_denial[0].name, "C5");
    }

    #[test]
    fn karsten_lands() {
        assert_eq!(recommended_land_count(DeckKind::Commander, 3.0, 10), 38.0);
        assert_eq!(recommended_land_count(DeckKind::Constructed, 2.0, 0), 23.4);
    }

    #[test]
    fn the_main_type() {
        assert_eq!(main_type("Legendary Artifact Creature — Golem"), "Creature");
        assert_eq!(main_type("Artifact — Equipment"), "Artifact");
        assert_eq!(main_type("Instant // Sorcery"), "Instant");
        assert_eq!(main_type("Tribal Kindred"), "Other");
        assert_eq!(
            subtypes_count("Creature — Human Wizard // Land"),
            vec!["Human", "Wizard"]
        );
    }

    #[test]
    fn empty_deck_is_legal_nowhere() {
        let s = stats(&[], None);
        assert!(s.legality.iter().all(|l| !l.legal));
        assert_eq!(s.average_cmc, 0.0);
        assert!(s.problems.is_empty());
        assert_eq!(s.probability.deck_size, 0);
    }
}
