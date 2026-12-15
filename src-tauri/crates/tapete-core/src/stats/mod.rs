//! **Deck statistics**: mana curve (by type and permanents versus spells), mana symbols
//! versus sources, types, subtypes, keywords, roles (ramp, draw, removal…), draw
//! probabilities, prices, sets, legality, construction problems and, in Commander, a
//! bracket estimate. The app passes it one entry per copy with whatever Scryfall data it
//! has; here it is only counted.

pub mod mana;
pub mod probability;
pub mod roles;

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use mana::COLORS;
use roles::{Text, ROLES};

/// A deck copy with what is needed to count it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatInput {
    /// The copy's id in the deck (to select it from the statistics).
    pub id: String,
    pub name: String,
    pub cmc: Option<f64>,
    /// The cost (`{2}{W}{U}`); in double-faced ones, that of the front face.
    pub mana_cost: Option<String>,
    pub colors: Vec<String>,
    pub color_identity: Vec<String>,
    pub type_line: Option<String>,
    /// The rules text in English (all faces).
    pub oracle_text: String,
    pub keywords: Vec<String>,
    /// The mana colors it can produce (`W`, `U`, …, `C`).
    pub produced_mana: Vec<String>,
    pub power: Option<String>,
    pub toughness: Option<String>,
    pub rarity: Option<String>,
    pub set: Option<String>,
    pub set_name: Option<String>,
    pub released_at: Option<String>,
    /// Scryfall prices (text, `"1.23"`).
    pub price_eur: Option<String>,
    pub price_usd: Option<String>,
    /// Which printing each price is from, and why (to say it next to the price).
    pub eur_from: Option<PriceFrom>,
    pub usd_from: Option<PriceFrom>,
    /// Its price on another printing is still being asked for (it counts meanwhile with what
    /// there is).
    pub price_pending: bool,
    /// The price of the printing its custom image shows (read in its footer): only shown, never
    /// added (what counts is what it costs to play the card).
    pub image_price: Option<ImagePrice>,
    pub legalities: BTreeMap<String, String>,
    /// On the Commander Game Changers list.
    pub game_changer: bool,
    /// A Game Changer of the «Permanent Fast Mana» category, which has its own limits.
    pub fast_mana: bool,
    /// It denies lands en masse or gives extra turns: from lists, like the Game Changers (the rules
    /// text is not enough to tell them).
    pub land_denial: bool,
    pub extra_turn: bool,
    pub is_token: bool,
}

/// Which printing a price is from and why that one: the person compares totals, and a price that
/// does not come from the printing they expect has to say so.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PriceFrom {
    /// Set code of the printing (`sds`).
    pub set: String,
    pub why: PriceWhy,
    /// The foil price: that printing has no normal one.
    pub foil: bool,
    /// A collector printing (borderless, showcase, promo, special foil…): its price is for its
    /// look and scarcity, not for what it does in a game.
    pub collector: bool,
}

/// What the printing a custom image shows costs: its look's price (aesthetic or collector), apart
/// from what the card costs to play.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ImagePrice {
    pub set: String,
    pub eur: Option<f64>,
    pub usd: Option<f64>,
    /// A collector printing (borderless, showcase, promo, special foil…).
    pub collector: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PriceWhy {
    /// The printing the deck has.
    Chosen,
    /// The English one of the deck's printing (Scryfall gives no price to other languages).
    English,
    /// The cheapest printing.
    Cheapest,
    /// The most expensive printing.
    Highest,
    /// The deck's printing has no price: the cheapest printing's, so it does not count as 0.
    ChosenHasNone,
}

/// What class of deck it is: it changes the copy rules, the expected size and the land
/// formula.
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

/// A deck card with how many copies it has and the ids of those copies.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardCount {
    pub name: String,
    pub count: u32,
    pub ids: Vec<String>,
}

/// A curve cost (0 to 7; 7 is "7 or more").
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CurveBucket {
    pub cmc: u32,
    pub total: u32,
    /// By main type, in the order of `CURVE_TYPES` (with zeros).
    pub by_type: Vec<Counter>,
    pub permanents: u32,
    pub spells: u32,
}

/// A color: how many cards are of it, how many symbols the costs ask for and how many
/// cards produce it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ManaColor {
    pub color: String,
    /// Nonland cards of that color.
    pub cards: u32,
    pub pips: u32,
    pub land_sources: u32,
    pub other_sources: u32,
}

/// A role (ramp, draw…) with the cards that fulfil it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Role {
    pub key: String,
    pub count: u32,
    pub cards: Vec<CardCount>,
}

/// The lowest Commander bracket a card lets its deck be in. The official brackets are the
/// deck's, not the card's: this is what the card imposes by itself, with the same rules as
/// `Bracket` (which also counts what several cards add up to: more Game Changers than fit, two
/// extra turns).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardBracket {
    /// 1 to 5; `None` if it cannot be played in Commander.
    pub level: Option<u8>,
    pub why: BracketWhy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BracketWhy {
    /// Nothing in it raises the bracket.
    Nothing,
    /// One fits in any bracket; what counts is having several.
    ExtraTurn,
    GameChanger,
    FastMana,
    LandDenial,
    /// Banned or not legal in Commander.
    NotLegal,
}

/// The state of a card in a format, as Scryfall says it (`legal`, `not_legal`, `banned`,
/// `restricted`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardLegality {
    pub format: String,
    pub status: String,
}

/// A card of the price table: what it costs and, next to it, its bracket and legal formats.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardPrice {
    pub name: String,
    pub count: u32,
    /// Price of one copy.
    pub eur: Option<f64>,
    pub usd: Option<f64>,
    /// Which printing each price is from (that of the first copy, like the price).
    pub eur_from: Option<PriceFrom>,
    pub usd_from: Option<PriceFrom>,
    /// What the printing of its custom image costs (the first copy with one): not in the totals.
    pub image_price: Option<ImagePrice>,
    /// Only in a Commander deck.
    pub bracket: Option<CardBracket>,
    /// In the order of `CARD_FORMATS` (empty without data).
    pub legalities: Vec<CardLegality>,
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
    /// Copies without a price in each currency.
    pub without_eur: u32,
    pub without_usd: u32,
    /// Copies whose price on another printing is still being asked for (they count meanwhile with
    /// their own printing's).
    pub pending: u32,
    /// When the oldest price counted was got (ms since 1970; the app fills it in): prices are not
    /// asked for again by themselves, so the person sees how old they are.
    #[ts(type = "number | null")]
    pub as_of: Option<i64>,
    /// All cards with data, from most to least expensive (by the total of their copies, in
    /// euros and otherwise in dollars); those without a price, at the end.
    pub cards: Vec<CardPrice>,
    pub by_type: Vec<TypePrice>,
    /// Copies by price bracket in euros: `<1`, `1-5`, `5-20`, `20-50`, `50+`.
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
    /// Creatures by power, from 0 to 7+ (without variable-power ones).
    pub power: Vec<u32>,
}

/// The probability of having seen at least one copy of something.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardOdds {
    /// The card name or the role key.
    pub key: String,
    pub copies: u32,
    /// With 7, 8, 9… cards seen (the opening hand and each draw).
    pub by_seen: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LandDrop {
    pub turn: u32,
    /// P(having at least `turn` lands on that turn) going first and second.
    pub play: f64,
    pub draw: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Odds {
    pub deck_size: u32,
    pub lands: u32,
    /// P(exactly k lands in the opening hand), k = 0..=7.
    pub opening_lands: Vec<f64>,
    /// Lands expected in the opening hand.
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
    /// The cards that prevent it (without repeats).
    pub offenders: Vec<String>,
}

/// A construction problem according to the deck class.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Problem {
    /// `copies` (too many copies of a card) or `size` (size).
    pub code: String,
    pub cards: Vec<CardCount>,
    pub expected: Option<u32>,
    pub current: Option<u32>,
}

/// Commander bracket estimate from what can be seen in the cards (it does not detect
/// combos), with the official limits of 14 December 2026:
///
/// | Bracket | Game Changers | Fast mana among them | Extra turns | Mass land denial |
/// |---|---|---|---|---|
/// | 1 and 2 | 0 | 0 | one card | no |
/// | 3 | 3 | 0 | one card | no |
/// | 4 | 6 | 3 | any | no |
/// | 5 | any | any | any | yes |
///
/// Brackets 1 and 2 only differ in the deck's theme, so 1 is never given. Tutors do not count
/// (the strongest ones are Game Changers).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Bracket {
    /// The minimum bracket the cards allow: 2 to 5.
    pub level: u8,
    pub game_changers: Vec<CardCount>,
    /// Those of `game_changers` that are permanent fast mana.
    pub fast_mana: Vec<CardCount>,
    pub extra_turns: Vec<CardCount>,
    pub mass_land_denial: Vec<CardCount>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeckStats {
    pub kind: DeckKind,
    /// The copies that do not count because of their mark (extra design variants, optional
    /// and sideboard): they are in nothing below.
    pub set_aside: crate::model::SetAside,
    /// The one deduced from the deck (the chosen one may be another).
    pub detected_kind: DeckKind,
    /// Copies with data, without tokens.
    pub cards: u32,
    /// All copies that are not a token (also those without data).
    pub deck_size: u32,
    pub lands: u32,
    pub nonlands: u32,
    pub tokens: u32,
    /// Copies without Scryfall data (unlinked custom ones, no cache…).
    pub unknown: u32,
    pub unknown_cards: Vec<CardCount>,
    pub token_cards: Vec<CardCount>,
    /// Average cost without lands.
    pub average_cmc: f64,
    pub average_cmc_with_lands: f64,
    pub median_cmc: f64,
    pub total_mana_value: f64,
    /// Curve from 0 to 7+, without lands.
    pub curve: Vec<CurveBucket>,
    /// W, U, B, R, G and C.
    pub colors: Vec<ManaColor>,
    pub color_identity: Vec<String>,
    /// Nonland cards with 0, 1, … 5 colors.
    pub color_count: Vec<u32>,
    /// Cards with `{X}` in the cost.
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
    /// Lands recommended by Frank Karsten's formula for this curve.
    pub recommended_lands: f64,
    /// Ramp and draw of cost 2 or less (what the formula discounts).
    pub cheap_ramp_draw: u32,
    pub legality: Vec<Legality>,
    pub problems: Vec<Problem>,
    pub bracket: Option<Bracket>,
}

/// Formats that are shown, in this order.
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

/// The formats shown for each card, in this order (Scryfall gives some more).
pub const CARD_FORMATS: [&str; 14] = [
    "standard",
    "pioneer",
    "modern",
    "legacy",
    "vintage",
    "commander",
    "oathbreaker",
    "alchemy",
    "historic",
    "brawl",
    "competitivebrawl",
    "timeless",
    "pauper",
    "penny",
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

/// The types that are stacked in the curve (lands do not go in it).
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

/// How many subtypes and keywords are returned at most.
const MAX_LIST: usize = 30;

/// The main type of a type line (`Legendary Artifact Creature — …` → `Creature`).
fn main_type(text_line: &str) -> String {
    let before = text_line.split('—').next().unwrap_or(text_line);
    // Of the front face in DFCs (`A // B`).
    let front_face = before.split("//").next().unwrap_or(before);
    TYPES
        .iter()
        .find(|t| front_face.split_whitespace().any(|w| w == **t))
        .map(|t| (*t).to_string())
        .unwrap_or_else(|| "Other".into())
}

/// The subtypes of the front face (what goes after the dash).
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

/// What a card imposes by itself on a Commander deck (see `CardBracket`).
fn card_bracket(c: &StatInput) -> CardBracket {
    let legal = c.legalities.get("commander").map(String::as_str);
    let (level, why) = if matches!(legal, Some("not_legal" | "banned")) {
        (None, BracketWhy::NotLegal)
    } else if c.land_denial {
        (Some(5), BracketWhy::LandDenial)
    } else if c.fast_mana {
        (Some(4), BracketWhy::FastMana)
    } else if c.game_changer {
        (Some(3), BracketWhy::GameChanger)
    } else if c.extra_turn {
        (Some(1), BracketWhy::ExtraTurn)
    } else {
        (Some(1), BracketWhy::Nothing)
    };
    CardBracket { level, why }
}

fn card_legalities(c: &StatInput) -> Vec<CardLegality> {
    CARD_FORMATS
        .iter()
        .filter_map(|f| {
            c.legalities.get(*f).map(|s| CardLegality {
                format: (*f).to_string(),
                status: s.clone(),
            })
        })
        .collect()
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

/// Groups copies by name, in the order they appear.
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

    /// The cards, from most to fewest copies and, on a tie, by order of appearance.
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

/// The deck class it looks like: 90 cards or more almost without repeats (except basics)
/// is Commander; fewer than 50, limited; otherwise, constructed.
///
/// No upper cap: a Commander deck with its alternatives (design variants, cards to swap
/// according to the table, chosen with a game list) goes over 100 and is still a
/// Commander one. What sets it apart from a large constructed one is that it is
/// singleton: a constructed deck has several copies of almost everything.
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
        // Some repeat is forgiven (a custom one duplicated by accident), and somewhat more the
        // larger the deck.
        let forgiven = 2.max(n / 50);
        if copies.values().filter(|n| **n > 1).count() <= forgiven {
            return DeckKind::Commander;
        }
    }
    DeckKind::Constructed
}

/// The lands Frank Karsten recommends ("How Many Lands Do You Need…"):
/// 31.42 + 3.13 × average cost − 0.28 × cheap ramp and draw in Commander;
/// 19.59 + 1.90 × average cost − 0.28 × … in 60 cards; and that same one scaled to 40
/// in limited (approximate).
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
    let mut fast_mana = Groups::default();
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
    // Prices.
    let (mut total_eur, mut total_usd, mut without_eur, mut without_usd) = (0.0, 0.0, 0u32, 0u32);
    type PriceRow = (
        Option<f64>,
        Option<f64>,
        Option<PriceFrom>,
        Option<PriceFrom>,
    );
    let mut card_price: HashMap<String, PriceRow> = HashMap::new();
    let mut card_brackets: HashMap<String, (CardBracket, Vec<CardLegality>)> = HashMap::new();
    let mut pending = 0u32;
    let mut image_prices: HashMap<String, ImagePrice> = HashMap::new();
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

        // Curve and costs.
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

        // Card colors and mana produced.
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

        // Creatures.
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

        // Roles.
        let mut f = roles::roles(&Text {
            oracle: &c.oracle_text,
            keywords: &c.keywords,
            produced_mana: &c.produced_mana,
            is_land: land,
        });
        // These two, from the lists: the patterns miss most of the cards that deny lands.
        f.retain(|k| !matches!(*k, "extraTurn" | "landDenial"));
        if c.extra_turn {
            f.push("extraTurn");
        }
        if c.land_denial {
            f.push("landDenial");
        }
        for k in &f {
            if let Some(g) = roles.get_mut(k) {
                g.add_up(c);
            }
        }
        if !land && c.cmc.unwrap_or(9.0) <= 2.0 && (f.contains(&"ramp") || f.contains(&"draw")) {
            cheap += 1;
        }
        if c.game_changer {
            game_changers.add_up(c);
        }
        if c.fast_mana {
            fast_mana.add_up(c);
        }
        card_brackets
            .entry(c.name.clone())
            .or_insert_with(|| (card_bracket(c), card_legalities(c)));

        // Copies.
        let free = is_basic(c) || roles::no_copy_limit(&c.oracle_text);
        copies_by_name
            .entry(c.name.clone())
            .or_insert_with(|| (free, Groups::default()))
            .1
            .add_up(c);

        // Prices.
        let (eur, usd) = (price(&c.price_eur), price(&c.price_usd));
        card_price.entry(c.name.clone()).or_insert_with(|| {
            (
                eur,
                usd,
                eur.and(c.eur_from.clone()),
                usd.and(c.usd_from.clone()),
            )
        });
        if c.price_pending {
            pending += 1;
        }
        if let Some(p) = &c.image_price {
            image_prices
                .entry(c.name.clone())
                .or_insert_with(|| p.clone());
        }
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

    // Prices: all cards with data, from most to least expensive.
    let mut with_price: Vec<CardPrice> = all
        .order
        .iter()
        .filter_map(|n| {
            let g = all.map.get(n)?;
            let (eur, usd, eur_from, usd_from) = card_price.get(n).cloned()?;
            let (bracket, legalities) = card_brackets.remove(n)?;
            Some(CardPrice {
                name: n.clone(),
                count: g.count,
                eur,
                usd,
                eur_from,
                usd_from,
                image_price: image_prices.get(n).cloned(),
                bracket: (kind == DeckKind::Commander).then_some(bracket),
                legalities,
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

    // Probabilities.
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

    // Construction problems.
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
        let fast = fast_mana.list();
        let level = if !mld.is_empty() || gc.len() > 6 || fast.len() > 3 {
            5
        } else if gc.len() > 3 || !fast.is_empty() || turns.len() >= 2 {
            4
        } else if !gc.is_empty() {
            3
        } else {
            2
        };
        Bracket {
            level,
            game_changers: gc,
            fast_mana: fast,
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
            pending,
            as_of: None,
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
        assert_eq!((c.cards, c.other_sources), (2, 1), "Emrakul and Sol Ring");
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
        // With 7 cards seen out of 7, the land shows up for sure.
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

        // As constructed, 100 cards are fine and Forest copies are unlimited.
        let s = stats(&hundred, Some(DeckKind::Constructed));
        assert!(s.problems.is_empty());
        assert!(s.bracket.is_none());

        // Two copies of a nonbasic in Commander.
        hundred[1].name = "C0".into();
        let s = stats(&hundred, Some(DeckKind::Commander));
        assert_eq!(s.problems[0].code, "copies");
        assert_eq!(s.problems[0].cards[0].name, "C0");

        // With alternatives it goes over 110 and is still Commander (singleton).
        let mut with_alternates = hundred.clone();
        with_alternates
            .extend((0..12).map(|i| card(&format!("Alt{i}"), 3.0, "Creature — Elf", &["G"], None)));
        assert_eq!(deduce(&with_alternates), DeckKind::Commander);
        // A large constructed deck has copies of almost everything: it is not.
        let mut built: Vec<StatInput> = (0..30)
            .flat_map(|i| {
                (0..4).map(move |_| card(&format!("K{i}"), 2.0, "Creature — Elf", &["G"], None))
            })
            .collect();
        assert_eq!(built.len(), 120);
        assert_eq!(deduce(&built), DeckKind::Constructed);
        built.truncate(92);
        assert_eq!(deduce(&built), DeckKind::Constructed);

        // 61 cards → constructed; 40 → limited; 99 in Commander → one is missing.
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
        let level = |v: &[StatInput]| stats(v, None).bracket.unwrap().level;
        // Up to three Game Changers in 3 and up to six in 4.
        for (n, expected) in [(0, 2), (1, 3), (3, 3), (4, 4), (6, 4), (7, 5)] {
            for (i, c) in v.iter_mut().enumerate() {
                c.game_changer = i < n;
            }
            assert_eq!(level(&v), expected, "{n} Game Changers");
        }
        // Fast mana ones: none in 3, up to three in 4.
        for (n, expected) in [(1, 4), (3, 4), (4, 5)] {
            for (i, c) in v.iter_mut().enumerate() {
                c.game_changer = i < n;
                c.fast_mana = i < n;
            }
            assert_eq!(level(&v), expected, "{n} of fast mana");
        }
        for c in &mut v {
            c.game_changer = false;
            c.fast_mana = false;
        }
        // One extra turn fits anywhere; two do not.
        v[7].extra_turn = true;
        assert_eq!(level(&v), 2);
        v[8].extra_turn = true;
        assert_eq!(level(&v), 4);
        // Tutors do not count.
        let mut tutors = v.clone();
        tutors[7].extra_turn = false;
        tutors[8].extra_turn = false;
        for c in tutors.iter_mut().take(10) {
            c.oracle_text = "Search your library for a card, put it into your hand.".into();
        }
        assert_eq!(level(&tutors), 2);
        v[5].land_denial = true;
        let b = stats(&v, None).bracket.unwrap();
        assert_eq!(b.level, 5);
        assert_eq!(b.mass_land_denial[0].name, "C5");
    }

    #[test]
    fn each_card_says_its_bracket_and_formats() {
        let mut v: Vec<StatInput> = (0..100)
            .map(|i| card(&format!("C{i}"), 2.0, "Instant", &["U"], None))
            .collect();
        v[0].game_changer = true;
        v[1].land_denial = true;
        v[2].extra_turn = true;
        v[6].game_changer = true;
        v[6].fast_mana = true;
        // Like Teyo, Aegis Adept: only on Arena. It has no price either, and it is listed.
        v[3].legalities = BTreeMap::from([
            ("commander".to_string(), "not_legal".to_string()),
            ("historic".to_string(), "legal".to_string()),
            ("future".to_string(), "legal".to_string()),
        ]);
        // Banned rules over what it does.
        v[4].game_changer = true;
        v[4].legalities = BTreeMap::from([("commander".to_string(), "banned".to_string())]);
        let s = stats(&v, None);
        let of = |n: &str| s.prices.cards.iter().find(|c| c.name == n).unwrap();
        let bracket = |n: &str| of(n).bracket.map(|b| (b.level, b.why)).unwrap();
        assert_eq!(bracket("C0"), (Some(3), BracketWhy::GameChanger));
        assert_eq!(bracket("C1"), (Some(5), BracketWhy::LandDenial));
        assert_eq!(bracket("C2"), (Some(1), BracketWhy::ExtraTurn));
        assert_eq!(bracket("C6"), (Some(4), BracketWhy::FastMana));
        assert_eq!(bracket("C3"), (None, BracketWhy::NotLegal));
        assert_eq!(bracket("C4"), (None, BracketWhy::NotLegal));
        assert_eq!(bracket("C5"), (Some(1), BracketWhy::Nothing));
        // Only the shown formats, in their order.
        let formats: Vec<_> = of("C3")
            .legalities
            .iter()
            .map(|l| (l.format.as_str(), l.status.as_str()))
            .collect();
        assert_eq!(formats, [("commander", "not_legal"), ("historic", "legal")]);
        // The brackets are Commander's.
        let s = stats(&v, Some(DeckKind::Constructed));
        assert!(s.prices.cards.iter().all(|c| c.bracket.is_none()));
        assert!(s.prices.cards.iter().any(|c| !c.legalities.is_empty()));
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
