//! **How fast a deck wins on its own**: a thousand games without opponents in the way (no blocks,
//! no removal), to say on which turn the first one and the whole table would be out.
//!
//! It is a guide and never decides the bracket. It plays its mana curve: lands, ramp, the cards that
//! draw or search, creatures that attack, and the combos the deck has. What it cannot follow (cards
//! whose power changes, combat tricks, engines of several cards) it says instead of guessing.
//!
//! 🛑 The same cards always give the same numbers, in whatever order they come: the randomness comes
//! from the list itself.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use sha2::{Digest, Sha256};
use ts_rs::TS;

use super::combos::{ComboOutcome, DeckCombos};
use super::roles::{self, Text};
use super::{is_land, main_type, mana, number, StatInput};

pub const GAMES: usize = 1000;
/// A game that has not been won by then is left there.
pub const MAX_TURNS: u32 = 15;

const LIFE: u32 = 40;
/// Three opponents.
const TABLE_LIFE: u32 = 3 * LIFE;
const COMMANDER_DAMAGE: u32 = 21;
const POISON: u32 = 10;
/// From this turn on, ramp that costs more than 2 is no longer played first.
const RAMP_UNTIL: u32 = 4;
/// An endless loop that does not win by itself (infinite mana) still needs somewhere to spend it: it
/// is taken to win this many turns later.
const LOOP_TAKES: u32 = 2;
/// A board bigger than this is already won: it keeps the numbers small.
const MAX_POWER: u32 = 500;

/// What wins the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum WinBy {
    Combat,
    CommanderDamage,
    Poison,
    Combo,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WinShare {
    pub by: WinBy,
    /// Of the games won (0 to 1).
    pub share: f64,
}

/// On which turn the deck wins, with nobody in the way.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Clock {
    /// The turn of the middle game; `None`: after `MAX_TURNS`.
    pub first_out: Option<u32>,
    pub table_out: Option<u32>,
    /// The fastest game out of every twenty.
    pub first_out_fast: Option<u32>,
    pub table_out_fast: Option<u32>,
    /// How far apart the middle half of the games are, in turns.
    pub spread: u32,
    /// Games without even the first opponent out (0 to 1).
    pub unfinished: f64,
    /// What takes the first opponent out, the most common first.
    pub wins_by: Vec<WinShare>,
    /// The turn an endless loop that does not win by itself is ready, in the middle game.
    pub loop_ready: Option<u32>,
    /// Cards whose power it does not know (`*`), counted as 0.
    pub unknown_power: u32,
    /// Cards without data, that did nothing.
    pub unknown_cards: u32,
}

/// Small, good enough to shuffle and the same everywhere.
struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.next()) * n as u128) >> 64) as usize
    }

    fn shuffle(&mut self, v: &mut [usize]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

/// What a card does in these games.
#[derive(Debug, Clone, Default)]
struct Card {
    commander: bool,
    land: bool,
    enters_tapped: bool,
    permanent: bool,
    creature: bool,
    cost: u32,
    pips: [u32; 5],
    /// The colors it can give (bits, WUBRG).
    gives: u8,
    /// How much mana it gives each turn.
    mana: u32,
    /// Lands it puts onto the battlefield.
    lands: u32,
    /// Treasures: mana for once.
    treasures: u32,
    power: u32,
    toughness: u32,
    defender: bool,
    /// With it, creatures hit with their toughness, also those with defender (Arcades, High Alert).
    by_toughness: bool,
    haste: bool,
    infect: bool,
    draws: u32,
    /// Draws one more card every turn.
    draws_each_turn: bool,
    /// Draws when another creature arrives (`true`: only those with defender).
    draws_on_creature: Option<bool>,
    tutor: Option<Finds>,
    /// What `tutor` has to match: the types of the card.
    types: u8,
    tokens: u32,
    token_power: u32,
    tokens_each_turn: bool,
    anthem: u32,
}

/// The types a tutor can look for (bits of `type_bits`), and whether it goes to the hand.
#[derive(Debug, Clone, Copy)]
struct Finds(u8);

const ANY_TYPE: u8 = u8::MAX;

fn type_bits(line: &str) -> u8 {
    [
        "creature",
        "artifact",
        "enchantment",
        "instant",
        "sorcery",
        "planeswalker",
        "land",
    ]
    .iter()
    .enumerate()
    .filter(|(_, t)| line.contains(**t))
    .fold(0, |bits, (i, _)| bits | (1 << i))
}

static ADDS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"add (?:((?:\{[wubrgc]\})+)|(two|three|x|an amount))").ok());
static TOKENS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"create (a|an|one|two|three|four|five|six|x|that many) (?:tapped )?(?:and attacking )?(\d+)/\d+",
    )
    .ok()
});
static TREASURES: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"create (a|an|one|two|three|four|five|six|x|that many) (?:tapped )?treasure").ok()
});
static DRAWS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"draws? (a|an|one|two|three|four|five|six|seven|x) cards?").ok());
static ON_CREATURE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"whenever [^.]*?creatures?[^.]*? enters?[^.]*?, (?:you may )?draw a card").ok()
});
static ANTHEM: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"creatures you control (?:get|have) \+(\d+)/").ok());
static SEARCH: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"search your library for ([^.]*)").ok());
static LANDS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"search your library for (?:up to )?(a|an|one|two|three|x)\b[^.]*?(?:land|forest|island|swamp|mountain|plains)[^.]*?onto the battlefield").ok()
});

fn amount(word: &str) -> u32 {
    match word {
        "two" => 2,
        "three" | "x" | "that many" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        _ => 1,
    }
}

/// The number the first group of a pattern says, if it is in the text.
fn how_many(pattern: &LazyLock<Option<Regex>>, text: &str) -> u32 {
    pattern
        .as_ref()
        .and_then(|r| r.captures(text))
        .and_then(|c| c.get(1))
        .map_or(0, |m| amount(m.as_str()))
}

const COLOR_WORDS: [&str; 5] = ["W", "U", "B", "R", "G"];

impl Card {
    fn read(c: &StatInput) -> Card {
        let line = c.type_line.as_deref().unwrap_or_default();
        let front = line.split("//").next().unwrap_or(line).to_lowercase();
        let text = roles::normalize(&c.oracle_text);
        let land = is_land(c);
        let kind = main_type(line);
        let permanent = !matches!(kind.as_str(), "Instant" | "Sorcery" | "Other");
        let keyword = |k: &str| c.keywords.iter().any(|w| w.eq_ignore_ascii_case(k));
        let does = roles::roles(&Text {
            oracle: &c.oracle_text,
            keywords: &c.keywords,
            produced_mana: &c.produced_mana,
            is_land: land,
        });
        // Of a split or two-faced card, the cost of its front face.
        let cost_text = c.mana_cost.as_deref().unwrap_or_default();
        let pips = mana::read(cost_text.split("//").next().unwrap_or_default()).pips;
        let gives = COLOR_WORDS
            .iter()
            .enumerate()
            .filter(|(_, w)| c.produced_mana.iter().any(|p| p == *w))
            .fold(0u8, |bits, (i, _)| bits | (1 << i));
        let each_turn = text.contains("at the beginning of your")
            || text.contains("at the beginning of each")
            || text.contains("at the beginning of combat on your turn");
        let treasures = how_many(&TREASURES, &text);
        let on_creature = ON_CREATURE
            .as_ref()
            .and_then(|r| r.find(&text))
            .filter(|_| permanent)
            .map(|m| m.as_str().contains("defender"));
        // Treasures are in «produced mana» too, but they are for once.
        let makes_mana = permanent && !c.produced_mana.is_empty() && text.contains("add ");
        let tokens = TOKENS.as_ref().and_then(|r| r.captures(&text));
        let group = |n: usize| {
            tokens
                .as_ref()
                .and_then(|c| c.get(n))
                .map(|m| m.as_str().to_string())
        };
        Card {
            commander: c.is_commander,
            land,
            enters_tapped: land
                && (text.contains("enters tapped.")
                    || text.contains("enters the battlefield tapped."))
                && !text.contains("unless"),
            permanent,
            creature: kind == "Creature",
            cost: c.cmc.unwrap_or(0.0).max(0.0).round() as u32,
            pips: [pips[0], pips[1], pips[2], pips[3], pips[4]],
            gives,
            mana: if makes_mana || land {
                mana_made(&text)
            } else {
                0
            },
            lands: if land { 0 } else { how_many(&LANDS, &text) },
            treasures,
            power: number(&c.power).unwrap_or(0.0).max(0.0) as u32,
            toughness: number(&c.toughness).unwrap_or(0.0).max(0.0) as u32,
            defender: keyword("Defender"),
            by_toughness: permanent
                && text.contains("equal to its toughness rather than its power"),
            haste: keyword("Haste"),
            infect: keyword("Infect") || keyword("Toxic"),
            draws: if on_creature.is_some() {
                0
            } else {
                how_many(&DRAWS, &text).min(4)
            },
            draws_on_creature: on_creature,
            draws_each_turn: permanent && each_turn && does.contains(&"draw"),
            tutor: does.contains(&"tutor").then(|| finds(&text)),
            types: type_bits(&front),
            tokens: group(1).map_or(0, |w| amount(&w)),
            token_power: group(2).and_then(|p| p.parse().ok()).unwrap_or(0),
            tokens_each_turn: permanent && each_turn,
            anthem: if permanent {
                ANTHEM
                    .as_ref()
                    .and_then(|r| r.captures(&text))
                    .and_then(|c| c.get(1))
                    .and_then(|m| m.as_str().parse().ok())
                    .unwrap_or(0)
            } else {
                0
            },
        }
    }
}

/// The mana of its first ability that gives some: `{C}{C}` is two, «one mana of any color» one.
fn mana_made(text: &str) -> u32 {
    let Some(m) = ADDS.as_ref().and_then(|r| r.captures(text)) else {
        return 1;
    };
    match (m.get(1), m.get(2)) {
        (Some(symbols), _) => symbols.as_str().matches('{').count() as u32,
        (_, Some(word)) if word.as_str() == "two" => 2,
        (_, Some(word)) if word.as_str() == "three" => 3,
        // «An amount of», «X mana»: it depends on the board.
        (_, Some(_)) => 2,
        _ => 1,
    }
}

fn finds(text: &str) -> Finds {
    let what = SEARCH
        .as_ref()
        .and_then(|r| r.captures(text))
        .and_then(|c| c.get(1))
        .map_or("", |m| m.as_str());
    match type_bits(what) {
        0 => Finds(ANY_TYPE),
        bits => Finds(bits),
    }
}

/// A combo, by the positions of its cards.
struct Plan {
    cards: Vec<usize>,
    mana: u32,
    /// It ends the game (or only takes one opponent out); otherwise it only loops.
    wins: bool,
    /// It loops with something that is enough by itself: it wins in a while.
    will_win: bool,
    whole_table: bool,
    /// All its cards stay on the battlefield: they can be played as they come.
    stays: bool,
}

fn plans(input: &[&StatInput], cards: &[Card], combos: &DeckCombos) -> Vec<Plan> {
    const DEADLY: [&str; 9] = [
        "win the game",
        "loses the game",
        "lose the game",
        "damage",
        "lifeloss",
        "infinite turns",
        "combat phases",
        "with haste",
        "infinite mill",
    ];
    let mut at: HashMap<&str, usize> = HashMap::new();
    for (i, c) in input.iter().enumerate() {
        if let Some(o) = c.oracle_id.as_deref() {
            at.entry(o).or_insert(i);
        }
    }
    combos
        .list
        .iter()
        .filter(|c| c.needs.is_empty() && c.pieces <= 4 && !combos.dismissed.contains(&c.id))
        .filter(|c| matches!(c.outcome(), ComboOutcome::Win | ComboOutcome::Loop))
        .filter_map(|c| {
            let places = c
                .cards
                .iter()
                .map(|o| at.get(o.as_str()).copied())
                .collect::<Option<Vec<usize>>>()?;
            let results: Vec<String> = c.results.iter().map(|r| r.name.to_lowercase()).collect();
            let deadly: Vec<&String> = results
                .iter()
                .filter(|n| DEADLY.iter().any(|d| n.contains(d)))
                .filter(|n| !n.contains("prevent") && !n.contains("triggers"))
                .collect();
            let only_one =
                |n: &&String| n.contains("target opponent") || n.contains("one opponent");
            Some(Plan {
                mana: c.mana,
                wins: !deadly.is_empty(),
                will_win: c.results.iter().any(|r| r.status == "S"),
                whole_table: deadly.iter().any(|n| !only_one(n)),
                stays: places.iter().all(|i| cards[*i].permanent),
                cards: places,
            })
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Library,
    Hand,
    /// The command zone: always at hand.
    Command,
    Battlefield,
    Gone,
}

struct Game<'a> {
    cards: &'a [Card],
    plans: &'a [Plan],
    place: Vec<Place>,
    library: Vec<usize>,
    /// The mana that can still be spent this turn.
    mana: u32,
    /// Mana per turn and how many sources give each color.
    income: u32,
    sources: [u32; 5],
    treasures: u32,
    /// Creatures that can attack and those that arrived this turn (power, infect).
    ready: u32,
    ready_infect: u32,
    ready_bodies: u32,
    /// What they add if creatures hit with their toughness.
    ready_extra: u32,
    fresh: u32,
    fresh_infect: u32,
    fresh_bodies: u32,
    fresh_extra: u32,
    anthem: u32,
    by_toughness: bool,
    draws_on_creature: u32,
    draws_on_wall: u32,
    /// Power of the commanders that can attack.
    leader: u32,
    fresh_leader: u32,
    engines: Vec<usize>,
    /// Played this turn: a creature with an ability has to wait.
    new: Vec<usize>,
}

struct Result_ {
    first: Option<(u32, WinBy)>,
    table: Option<u32>,
    loop_ready: Option<u32>,
}

impl Game<'_> {
    fn draw(&mut self, n: u32) {
        for _ in 0..n {
            if let Some(c) = self.library.pop() {
                self.place[c] = Place::Hand;
            }
        }
    }

    fn in_hand(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.cards.len()).filter(|i| self.place[*i] == Place::Hand)
    }

    fn can_pay(&self, c: &Card) -> bool {
        c.cost <= self.mana && (0..5).all(|k| c.pips[k] <= self.sources[k] + self.treasures)
    }

    fn add_source(&mut self, i: usize, mana: u32, ready: bool) {
        self.income += mana;
        for k in 0..5 {
            if self.cards[i].gives & (1 << k) != 0 {
                self.sources[k] += mana;
            }
        }
        if ready {
            self.mana += mana;
        }
    }

    fn play_land(&mut self) {
        let wanted: Vec<usize> = self.in_hand().filter(|i| !self.cards[*i].land).collect();
        // The one that gives a color that is missing, and then the one that can be used now.
        let best = self
            .in_hand()
            .filter(|i| self.cards[*i].land)
            .max_by_key(|i| {
                let c = &self.cards[*i];
                let missing = (0..5)
                    .filter(|k| {
                        c.gives & (1 << k) != 0
                            && wanted
                                .iter()
                                .any(|w| self.cards[*w].pips[*k] > self.sources[*k])
                    })
                    .count();
                (missing, !c.enters_tapped, c.mana, std::cmp::Reverse(*i))
            });
        if let Some(i) = best {
            self.place[i] = Place::Battlefield;
            let (mana, ready) = (self.cards[i].mana, !self.cards[i].enters_tapped);
            self.add_source(i, mana, ready);
        }
    }

    /// The combo that is closest: how many cards it misses (not in hand, on the battlefield or in
    /// the command zone).
    fn missing(&self, p: &Plan) -> Vec<usize> {
        p.cards
            .iter()
            .copied()
            .filter(|i| matches!(self.place[*i], Place::Library | Place::Gone))
            .collect()
    }

    fn closest(&self) -> Option<(&Plan, Vec<usize>)> {
        self.plans
            .iter()
            .map(|p| (p, self.missing(p)))
            .filter(|(_, m)| m.iter().all(|i| self.place[*i] == Place::Library))
            .min_by_key(|(p, m)| (!p.wins, m.len(), p.mana))
    }

    /// Can it go off now? Everything at hand and mana for what is left to play.
    fn goes_off(&self, p: &Plan) -> bool {
        if !self.missing(p).is_empty() {
            return false;
        }
        let to_play: Vec<&Card> = p
            .cards
            .iter()
            .filter(|i| self.place[**i] != Place::Battlefield)
            .map(|i| &self.cards[*i])
            .collect();
        let cost: u32 = to_play.iter().map(|c| c.cost).sum();
        let colors = (0..5).all(|k| {
            to_play
                .iter()
                .all(|c| c.pips[k] <= self.sources[k] + self.treasures)
        });
        // A creature that has just arrived cannot be tapped yet; in a loop it almost always has to.
        let waits = p.stays
            && p.cards.iter().any(|i| {
                let c = &self.cards[*i];
                c.creature
                    && !c.haste
                    && (self.new.contains(i) || self.place[*i] != Place::Battlefield)
            });
        colors && !waits && self.mana >= cost.max(p.mana)
    }

    fn priority(&self, i: usize, turn: u32) -> Option<u32> {
        let c = &self.cards[i];
        let piece = self
            .closest()
            .is_some_and(|(p, m)| p.stays && m.len() <= 1 && p.cards.contains(&i));
        if piece {
            return Some(1000);
        }
        // Something a combo needs in hand is not spent.
        let kept = self
            .plans
            .iter()
            .any(|p| p.wins && !p.stays && p.cards.contains(&i) && self.missing(p).len() <= 1);
        if kept {
            return None;
        }
        let ramps = c.lands > 0 || (c.mana > 0 && !c.land) || c.treasures > c.cost / 2;
        if ramps && (turn <= RAMP_UNTIL || c.cost <= 2) {
            return Some(900 - c.cost.min(50));
        }
        if c.tutor.is_some() && self.closest().is_some_and(|(_, m)| !m.is_empty()) {
            return Some(800);
        }
        if c.commander {
            return Some(700);
        }
        if c.by_toughness || c.draws_on_creature.is_some() {
            return Some(690);
        }
        if c.draws > 0 {
            return Some(600 + c.draws * 10 - c.cost.min(9));
        }
        let hits = if c.defender || self.by_toughness {
            c.toughness
        } else {
            c.power
        };
        let body = hits + c.tokens * c.token_power + c.anthem * 3;
        if body > 0 && c.permanent || c.tokens > 0 {
            return Some(300 + (body * 20) / c.cost.max(1) + c.cost);
        }
        // Answers stay in hand: there is nobody to answer to.
        ramps.then_some(200)
    }

    /// Creatures that arrive: how many, what they hit with and what they would add by toughness.
    fn arrive(&mut self, power: u32, bodies: u32, extra: u32, c: &Card) {
        let infect = if c.infect { power } else { 0 };
        if c.haste {
            self.ready += power;
            self.ready_bodies += bodies;
            self.ready_extra += extra;
            self.ready_infect += infect;
        } else {
            self.fresh += power;
            self.fresh_bodies += bodies;
            self.fresh_extra += extra;
            self.fresh_infect += infect;
        }
    }

    fn cast(&mut self, i: usize) {
        let c = self.cards[i].clone();
        self.mana -= c.cost;
        self.place[i] = if c.permanent {
            Place::Battlefield
        } else {
            Place::Gone
        };
        self.new.push(i);
        if c.creature {
            self.draw(self.draws_on_creature);
            if c.defender {
                // It only attacks with something that lets it.
                self.draw(self.draws_on_wall);
                self.arrive(0, 0, c.toughness, &c);
            } else {
                self.arrive(c.power, 1, c.toughness.saturating_sub(c.power), &c);
            }
            if c.commander {
                if c.haste {
                    self.leader += c.power;
                } else {
                    self.fresh_leader += c.power;
                }
            }
        }
        if c.permanent && c.mana > 0 {
            // A rock can be used at once; a creature, from the next turn.
            self.add_source(i, c.mana, !c.creature || c.haste);
        }
        if c.lands > 0 {
            for _ in 0..c.lands {
                let land = self.library.iter().rposition(|x| self.cards[*x].land);
                if let Some(p) = land {
                    let l = self.library.remove(p);
                    self.place[l] = Place::Battlefield;
                    self.add_source(l, 1, false);
                }
            }
        }
        self.treasures += c.treasures;
        self.mana += c.treasures;
        self.anthem += c.anthem;
        self.by_toughness |= c.by_toughness;
        match c.draws_on_creature {
            Some(true) => self.draws_on_wall += 1,
            Some(false) => self.draws_on_creature += 1,
            None => {}
        }
        if c.tokens > 0 && !c.tokens_each_turn {
            self.arrive(c.tokens * c.token_power, c.tokens, 0, &Card::default());
        }
        if let Some(f) = c.tutor {
            let target = self.closest().and_then(|(_, m)| {
                m.into_iter()
                    .find(|t| f.0 == ANY_TYPE || self.cards[*t].types & f.0 != 0)
            });
            match target {
                Some(t) => {
                    self.library.retain(|x| *x != t);
                    self.place[t] = Place::Hand;
                }
                None => self.draw(1),
            }
        }
        if c.draws_each_turn || (c.tokens > 0 && c.tokens_each_turn) {
            self.engines.push(i);
        } else {
            self.draw(c.draws);
        }
    }

    fn start_turn(&mut self) {
        self.ready += self.fresh;
        self.ready_bodies += self.fresh_bodies;
        self.ready_extra += self.fresh_extra;
        self.ready_infect += self.fresh_infect;
        self.leader += self.fresh_leader;
        (self.fresh, self.fresh_bodies, self.fresh_extra) = (0, 0, 0);
        (self.fresh_infect, self.fresh_leader) = (0, 0);
        self.new.clear();
        self.mana = self.income + self.treasures;
        self.draw(1);
        for e in self.engines.clone() {
            let c = self.cards[e].clone();
            if c.draws_each_turn {
                self.draw(1);
            }
            if c.tokens > 0 && c.tokens_each_turn {
                self.arrive(c.tokens * c.token_power, c.tokens, 0, &Card::default());
            }
        }
    }
}

/// Seven cards (the first mulligan is free, then one less each time, never under five): it is kept
/// with two to five lands.
fn opening(cards: &[Card], deck: &[usize], random: &mut SplitMix) -> (Vec<usize>, Vec<usize>) {
    let mut tries = 0;
    loop {
        let mut library = deck.to_vec();
        random.shuffle(&mut library);
        let mut hand = library.split_off(library.len().saturating_sub(7));
        let lands = hand.iter().filter(|i| cards[**i].land).count();
        let back = usize::from(tries > 1) + usize::from(tries > 2);
        if (2..=5).contains(&lands) || tries >= 3 {
            // Back to the bottom: the most expensive ones, or a land if there are too many.
            hand.sort_by_key(|i| {
                let c = &cards[*i];
                (
                    if c.land {
                        if lands > 4 {
                            20
                        } else {
                            0
                        }
                    } else {
                        c.cost
                    },
                    *i,
                )
            });
            for _ in 0..back {
                if let Some(c) = hand.pop() {
                    library.insert(0, c);
                }
            }
            return (hand, library);
        }
        tries += 1;
    }
}

fn play(cards: &[Card], plans: &[Plan], deck: &[usize], random: &mut SplitMix) -> Result_ {
    let (hand, library) = opening(cards, deck, random);
    let mut place = vec![Place::Library; cards.len()];
    for i in hand {
        place[i] = Place::Hand;
    }
    for (i, c) in cards.iter().enumerate() {
        if c.commander {
            place[i] = Place::Command;
        }
    }
    let mut g = Game {
        cards,
        plans,
        place,
        library,
        mana: 0,
        income: 0,
        sources: [0; 5],
        treasures: 0,
        ready: 0,
        ready_infect: 0,
        ready_bodies: 0,
        ready_extra: 0,
        fresh: 0,
        fresh_infect: 0,
        fresh_bodies: 0,
        fresh_extra: 0,
        anthem: 0,
        by_toughness: false,
        draws_on_creature: 0,
        draws_on_wall: 0,
        leader: 0,
        fresh_leader: 0,
        engines: Vec::new(),
        new: Vec::new(),
    };
    let mut out = Result_ {
        first: None,
        table: None,
        loop_ready: None,
    };
    let (mut damage, mut poison, mut leader) = (0u32, 0u32, 0u32);
    for turn in 1..=MAX_TURNS {
        g.start_turn();
        g.play_land();
        let mut done = false;
        if out.loop_ready.is_some_and(|t| turn >= t + LOOP_TAKES) {
            out.first.get_or_insert((turn, WinBy::Combo));
            out.table.get_or_insert(turn);
        }
        loop {
            for p in plans {
                if !g.goes_off(p) {
                    continue;
                }
                if !p.wins {
                    if p.will_win {
                        out.loop_ready.get_or_insert(turn);
                    }
                    continue;
                }
                out.first.get_or_insert((turn, WinBy::Combo));
                if p.whole_table {
                    out.table.get_or_insert(turn);
                    done = true;
                }
            }
            if done {
                break;
            }
            let next = (0..cards.len())
                .filter(|i| matches!(g.place[*i], Place::Hand | Place::Command))
                .filter(|i| !cards[*i].land && g.can_pay(&cards[*i]))
                .filter_map(|i| g.priority(i, turn).map(|p| (p, std::cmp::Reverse(i))))
                .max();
            match next {
                Some((_, std::cmp::Reverse(i))) => {
                    // A treasure spent is gone.
                    let from_lands = g.mana.saturating_sub(g.treasures);
                    let spent = cards[i].cost.saturating_sub(from_lands).min(g.treasures);
                    g.treasures -= spent;
                    g.cast(i);
                }
                None => break,
            }
        }
        // Everything that can attacks the same one until they are out.
        let extra = if g.by_toughness { g.ready_extra } else { 0 };
        let attack = (g.ready + extra + g.anthem * g.ready_bodies).min(MAX_POWER);
        damage += attack - g.ready_infect.min(attack);
        poison += g.ready_infect;
        leader += g.leader;
        let by = if poison >= POISON {
            Some(WinBy::Poison)
        } else if damage >= LIFE {
            Some(WinBy::Combat)
        } else if leader >= COMMANDER_DAMAGE {
            Some(WinBy::CommanderDamage)
        } else {
            None
        };
        if let Some(by) = by {
            out.first.get_or_insert((turn, by));
        }
        if damage >= TABLE_LIFE || poison >= 3 * POISON || leader >= 3 * COMMANDER_DAMAGE {
            out.table.get_or_insert(turn);
        }
        if out.table.is_some() {
            break;
        }
    }
    out
}

/// The value at `share` of the way through the sorted games (`None`: not by `MAX_TURNS`).
fn at_share(sorted: &[u32], share: f64) -> Option<u32> {
    let i = ((sorted.len() as f64 * share) as usize).min(sorted.len().saturating_sub(1));
    sorted.get(i).copied().filter(|t| *t <= MAX_TURNS)
}

/// Plays the deck a thousand times. `None` if there is no deck to play.
pub fn clock(input: &[StatInput], combos: &DeckCombos) -> Option<Clock> {
    let mut deck: Vec<&StatInput> = input.iter().filter(|c| !c.is_token).collect();
    if deck.len() < 40 {
        return None;
    }
    deck.sort_by(|a, b| {
        a.name
            .cmp(&b.name)
            .then(a.is_commander.cmp(&b.is_commander))
    });
    let mut hash = Sha256::new();
    for c in &deck {
        hash.update(c.name.as_bytes());
        hash.update([0, u8::from(c.is_commander)]);
    }
    let seed = hash
        .finalize()
        .iter()
        .take(8)
        .fold(0u64, |n, b| (n << 8) | u64::from(*b));
    let cards: Vec<Card> = deck.iter().map(|c| Card::read(c)).collect();
    let plans = plans(&deck, &cards, combos);
    let library: Vec<usize> = (0..cards.len()).filter(|i| !cards[*i].commander).collect();
    let mut random = SplitMix(seed);
    let mut first = Vec::with_capacity(GAMES);
    let mut table = Vec::with_capacity(GAMES);
    let mut loops = Vec::with_capacity(GAMES);
    let mut by: HashMap<WinBy, u32> = HashMap::new();
    for _ in 0..GAMES {
        let r = play(&cards, &plans, &library, &mut random);
        first.push(r.first.map_or(MAX_TURNS + 1, |(t, _)| t));
        table.push(r.table.unwrap_or(MAX_TURNS + 1));
        loops.push(r.loop_ready.unwrap_or(MAX_TURNS + 1));
        if let Some((_, w)) = r.first {
            *by.entry(w).or_default() += 1;
        }
    }
    for v in [&mut first, &mut table, &mut loops] {
        v.sort_unstable();
    }
    let won: u32 = by.values().sum();
    let mut wins_by: Vec<WinShare> = by
        .into_iter()
        .map(|(by, n)| WinShare {
            by,
            share: super::probability::round_off(f64::from(n) / f64::from(won.max(1))),
        })
        .collect();
    wins_by.sort_by(|a, b| b.share.total_cmp(&a.share).then(a.by.cmp(&b.by)));
    Some(Clock {
        first_out: at_share(&first, 0.5),
        table_out: at_share(&table, 0.5),
        first_out_fast: at_share(&first, 0.05),
        table_out_fast: at_share(&table, 0.05),
        spread: first[GAMES * 3 / 4] - first[GAMES / 4],
        unfinished: super::probability::round_off(1.0 - f64::from(won) / GAMES as f64),
        wins_by,
        loop_ready: at_share(&loops, 0.5),
        unknown_power: deck
            .iter()
            .zip(&cards)
            .filter(|(c, k)| k.creature && number(&c.power).is_none())
            .count() as u32,
        unknown_cards: deck
            .iter()
            .filter(|c| c.type_line.is_none() && c.cmc.is_none())
            .count() as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::combos::{ComboResult, CombosState, DeckCombo};

    fn card(name: &str, cost: f64, line: &str, text: &str) -> StatInput {
        StatInput {
            name: name.into(),
            oracle_id: Some(format!("o-{name}")),
            cmc: Some(cost),
            type_line: Some(line.into()),
            oracle_text: text.into(),
            ..StatInput::default()
        }
    }

    fn creature(name: &str, cost: f64, power: &str, toughness: &str) -> StatInput {
        StatInput {
            power: Some(power.into()),
            toughness: Some(toughness.into()),
            ..card(name, cost, "Creature — Bear", "")
        }
    }

    fn deck(spells: Vec<StatInput>, lands: usize) -> Vec<StatInput> {
        let land = StatInput {
            produced_mana: vec!["G".into()],
            ..card("Forest", 0.0, "Basic Land — Forest", "({T}: Add {G}.)")
        };
        spells
            .into_iter()
            .chain(std::iter::repeat_n(land, lands))
            .collect()
    }

    fn bears(n: usize, cost: f64, power: &str) -> Vec<StatInput> {
        (0..n)
            .map(|i| creature(&format!("Bear {i}"), cost, power, "2"))
            .collect()
    }

    fn combo(cards: &[&str], result: &str) -> DeckCombos {
        DeckCombos {
            state: CombosState::Fresh,
            list: vec![DeckCombo {
                id: "x".into(),
                cards: cards.iter().map(|c| format!("o-{c}")).collect(),
                pieces: cards.len() as u32,
                results: vec![ComboResult {
                    name: result.into(),
                    status: "S".into(),
                }],
                ..DeckCombo::default()
            }],
            ..DeckCombos::default()
        }
    }

    fn run(v: &[StatInput]) -> Clock {
        clock(v, &DeckCombos::default()).unwrap()
    }

    #[test]
    fn reads_what_a_card_does() {
        let read = |c: &StatInput| Card::read(c);
        let mut ring = card("Sol Ring", 1.0, "Artifact", "{T}: Add {C}{C}.");
        ring.produced_mana = vec!["C".into()];
        assert_eq!(read(&ring).mana, 2);
        let cultivate = read(&card(
            "Nature's Lore",
            2.0,
            "Sorcery",
            "Search your library for a Forest card, put that card onto the battlefield, then shuffle.",
        ));
        assert_eq!((cultivate.lands, cultivate.tutor.is_some()), (1, false));
        let tutor = read(&card(
            "Enlightened Tutor",
            1.0,
            "Instant",
            "Search your library for an artifact or enchantment card, reveal it, then shuffle and put that card on top.",
        ));
        assert_eq!(
            tutor.tutor.map(|f| f.0),
            Some(type_bits("artifact enchantment"))
        );
        let army = read(&card(
            "Army",
            4.0,
            "Enchantment",
            "At the beginning of combat on your turn, create two 2/2 green Bear creature tokens.",
        ));
        assert_eq!(
            (army.tokens, army.token_power, army.tokens_each_turn),
            (2, 2, true)
        );
        let mut arcades = creature("Arcades", 4.0, "3", "5");
        arcades.oracle_text = "Flying, vigilance\nWhenever a creature you control with defender enters, draw a card.\nEach creature you control with defender assigns combat damage equal to its toughness rather than its power and can attack as though it didn't have defender.".into();
        let a = read(&arcades);
        assert_eq!(
            (a.draws, a.draws_on_creature, a.by_toughness),
            (0, Some(true), true)
        );
        // A land that asks for something may enter untapped.
        let land = |t: &str| read(&card("L", 0.0, "Land", t)).enters_tapped;
        assert!(land("This land enters tapped.\n{T}: Add {G}."));
        assert!(!land(
            "This land enters tapped unless you control a Forest.\n{T}: Add {G}."
        ));
    }

    #[test]
    fn creatures_win_and_lands_do_not() {
        assert_eq!(run(&deck(Vec::new(), 99)).first_out, None);
        assert_eq!(run(&deck(Vec::new(), 99)).unfinished, 1.0);
        let slow = run(&deck(bears(62, 4.0, "3"), 37));
        let fast = run(&deck(bears(62, 2.0, "3"), 37));
        assert!(fast.first_out < slow.first_out, "{fast:?} {slow:?}");
        assert!(fast.first_out < fast.table_out);
        assert!(fast.first_out_fast <= fast.first_out);
        assert_eq!(fast.wins_by[0].by, WinBy::Combat);
    }

    #[test]
    fn walls_only_hit_with_something_that_lets_them() {
        let walls = |leader: bool| {
            let mut v: Vec<StatInput> = (0..61)
                .map(|i| StatInput {
                    keywords: vec!["Defender".into()],
                    ..creature(&format!("Wall {i}"), 2.0, "0", "5")
                })
                .collect();
            if leader {
                let mut a = creature("Arcades", 4.0, "3", "5");
                a.is_commander = true;
                a.oracle_text = "Each creature you control with defender assigns combat damage equal to its toughness rather than its power.".into();
                v.push(a);
            }
            run(&deck(v, 37))
        };
        assert_eq!(walls(false).first_out, None);
        assert!(walls(true).first_out.is_some_and(|t| t <= 7));
    }

    #[test]
    fn a_combo_wins_sooner_with_tutors() {
        let build = |tutors: usize| {
            let mut v = bears(60 - tutors, 5.0, "2");
            v.push(creature("Oracle", 2.0, "1", "3"));
            v.push(card("Consultation", 1.0, "Instant", ""));
            v.extend((0..tutors).map(|i| {
                card(
                    &format!("Tutor {i}"),
                    2.0,
                    "Sorcery",
                    "Search your library for a card, put that card into your hand, then shuffle.",
                )
            }));
            deck(v, 37)
        };
        let c = combo(&["Oracle", "Consultation"], "Win the game");
        let alone = clock(&build(0), &c).unwrap();
        let helped = clock(&build(15), &c).unwrap();
        assert_eq!(helped.wins_by[0].by, WinBy::Combo);
        assert!(helped.first_out < alone.first_out);
        // The whole table goes with it.
        assert!(helped.table_out.is_some() && alone.table_out.is_none());
        // Not meant: it is not played for.
        let mut not_meant = c.clone();
        not_meant.dismissed.insert("x".into());
        let without = clock(&build(15), &not_meant).unwrap();
        assert!(without.wins_by.iter().all(|w| w.by != WinBy::Combo));
        // A loop that does not win by itself takes a bit longer.
        let mana = clock(
            &build(15),
            &combo(&["Oracle", "Consultation"], "Infinite green mana"),
        )
        .unwrap();
        assert!(mana.loop_ready.is_some() && mana.first_out > helped.first_out);
    }
}
