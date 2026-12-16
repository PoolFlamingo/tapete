//! **The Commander bracket of a deck**: the lowest one its cards and combos allow, what decides it
//! and what would have to go to play in a lower one.
//!
//! The official limits, of 14 December 2026 (to be looked at again with each update):
//!
//! | Bracket | Game Changers | Fast mana among them | Extra turns | Land denial | Two-card combos |
//! |---|---|---|---|---|---|
//! | 1 and 2 | 0 | 0 | one card | no | no |
//! | 3 | 3 | 0 | one card | no | no |
//! | 4 | 6 | 3 | any | no | any |
//! | 5 | any | any | any | yes | any |
//!
//! Brackets 1 and 2 only differ in the deck's theme, so 1 is never given. Tutors do not count (the
//! strongest ones are Game Changers).

use std::collections::{BTreeSet, HashSet};

use serde::Serialize;
use ts_rs::TS;

use super::combos::{self, BracketCombo, ComboWeight, CombosState, DeckCombos};
use super::{CardCount, StatInput};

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

/// One of the things a bracket limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BracketRule {
    LandDenial,
    FastMana,
    GameChangers,
    ExtraTurns,
    Combos,
}

/// A rule that keeps the deck out of the bracket below.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BracketReason {
    pub rule: BracketRule,
    /// How many the bracket below admits.
    pub allowed: u32,
    pub cards: Vec<CardCount>,
}

/// What would have to go for the deck to be in a lower bracket.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BracketCut {
    pub level: u8,
    /// How many cards in all.
    pub total: u32,
    /// All of these.
    pub remove: Vec<CardCount>,
    /// And some of these, whichever.
    pub choose: Vec<CutChoice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CutChoice {
    pub rule: BracketRule,
    pub count: u32,
    pub from: Vec<CardCount>,
}

/// The bracket of a Commander deck.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Bracket {
    /// The minimum bracket the cards allow: 2 to 5.
    pub level: u8,
    /// Why not the one below (empty in 2).
    pub reasons: Vec<BracketReason>,
    /// The lower brackets, from the nearest down.
    pub cuts: Vec<BracketCut>,
    pub game_changers: Vec<CardCount>,
    /// Those of `game_changers` that are permanent fast mana.
    pub fast_mana: Vec<CardCount>,
    pub extra_turns: Vec<CardCount>,
    pub mass_land_denial: Vec<CardCount>,
    /// Those that count first, then the doubtful ones and then those of three cards or more.
    pub combos: Vec<BracketCombo>,
    pub combos_state: CombosState,
    /// When the data of the combos was made (ISO; the app fills it in, if known).
    pub combos_as_of: Option<String>,
    /// They are being asked for right now (the app fills it in).
    pub combos_pending: bool,
    /// The level if the doubtful combos counted too.
    pub level_with_doubtful: u8,
}

/// The cards of the deck each rule looks at.
#[derive(Debug, Clone, Default)]
pub(super) struct Found {
    pub game_changers: Vec<CardCount>,
    pub fast_mana: Vec<CardCount>,
    pub extra_turns: Vec<CardCount>,
    pub mass_land_denial: Vec<CardCount>,
}

struct Limits {
    game_changers: usize,
    fast_mana: usize,
    extra_turns: usize,
    land_denial: usize,
    combos: usize,
}

const ANY: usize = usize::MAX;

fn limits(level: u8) -> Limits {
    let (game_changers, fast_mana, extra_turns, land_denial, combos) = match level {
        0..=2 => (0, 0, 1, 0, 0),
        3 => (3, 0, 1, 0, 0),
        4 => (6, 3, ANY, 0, ANY),
        _ => (ANY, ANY, ANY, ANY, ANY),
    };
    Limits {
        game_changers,
        fast_mana,
        extra_turns,
        land_denial,
        combos,
    }
}

/// The names of the cards of each combo that counts.
type ComboCards = Vec<BTreeSet<String>>;

fn broken_rules(f: &Found, combos: &ComboCards, level: u8) -> Vec<(BracketRule, usize)> {
    let l = limits(level);
    [
        (
            BracketRule::LandDenial,
            f.mass_land_denial.len(),
            l.land_denial,
        ),
        (BracketRule::FastMana, f.fast_mana.len(), l.fast_mana),
        (
            BracketRule::GameChangers,
            f.game_changers.len(),
            l.game_changers,
        ),
        (BracketRule::ExtraTurns, f.extra_turns.len(), l.extra_turns),
        (BracketRule::Combos, combos.len(), l.combos),
    ]
    .into_iter()
    .filter(|(_, n, max)| n > max)
    .map(|(rule, _, max)| (rule, max))
    .collect()
}

fn level_of(f: &Found, combos: &ComboCards) -> u8 {
    (2..=5)
        .find(|l| broken_rules(f, combos, *l).is_empty())
        .unwrap_or(5)
}

fn combo_cards(combos: &[BracketCombo], counts: impl Fn(&BracketCombo) -> bool) -> ComboCards {
    combos
        .iter()
        .filter(|c| !c.dismissed && counts(c))
        .map(|c| c.cards.iter().map(|x| x.name.clone()).collect())
        .collect()
}

/// With more combos than these, the cards to take out are chosen one after another, the one in most
/// combos first, instead of looking at every way.
const EXACT_UP_TO: usize = 12;

/// The cheapest set of cards that breaks every combo.
fn cheapest_break(combos: &ComboCards, cost: &impl Fn(&str) -> u32) -> BTreeSet<String> {
    fn search<'a>(
        combos: &'a ComboCards,
        cost: &impl Fn(&str) -> u32,
        taken: &mut Vec<&'a str>,
        spent: u32,
        best: &mut Option<(u32, Vec<&'a str>)>,
    ) {
        if best.as_ref().is_some_and(|(b, _)| spent >= *b) {
            return;
        }
        let Some(whole) = combos
            .iter()
            .find(|c| !c.iter().any(|n| taken.contains(&n.as_str())))
        else {
            *best = Some((spent, taken.clone()));
            return;
        };
        for n in whole {
            taken.push(n);
            search(combos, cost, taken, spent + cost(n), best);
            taken.pop();
        }
    }
    if combos.len() <= EXACT_UP_TO {
        let mut best = None;
        search(combos, cost, &mut Vec::new(), 0, &mut best);
        return best
            .map(|(_, v)| v.into_iter().map(str::to_string).collect())
            .unwrap_or_default();
    }
    let mut out = BTreeSet::new();
    loop {
        let left: Vec<&BTreeSet<String>> = combos.iter().filter(|c| c.is_disjoint(&out)).collect();
        let names: BTreeSet<&String> = left.iter().flat_map(|c| c.iter()).collect();
        // The one that breaks most combos for what it costs.
        let next = names.into_iter().max_by(|a, b| {
            let worth = |n: &String| {
                let breaks = left.iter().filter(|c| c.contains(n)).count() as u32;
                f64::from(breaks) / f64::from(cost(n))
            };
            worth(a).total_cmp(&worth(b)).then_with(|| b.cmp(a))
        });
        match next {
            Some(n) => out.insert(n.clone()),
            None => return out,
        };
    }
}

/// What has to go for the deck to be in `level`.
fn cut(level: u8, f: &Found, combos: &ComboCards, leaders: &HashSet<String>) -> BracketCut {
    let l = limits(level);
    let mut all: Vec<CardCount> = Vec::new();
    let mut remove: BTreeSet<String> = BTreeSet::new();
    for list in [
        &f.mass_land_denial,
        &f.fast_mana,
        &f.game_changers,
        &f.extra_turns,
    ] {
        all.extend(list.iter().cloned());
    }
    // What the bracket admits none of.
    for (list, max) in [
        (&f.mass_land_denial, l.land_denial),
        (&f.fast_mana, l.fast_mana),
        (&f.game_changers, l.game_changers),
    ] {
        if max == 0 {
            remove.extend(list.iter().map(|c| c.name.clone()));
        }
    }
    let left = |list: &[CardCount], remove: &BTreeSet<String>| -> Vec<CardCount> {
        list.iter()
            .filter(|c| !remove.contains(&c.name))
            .cloned()
            .collect()
    };
    let mut choose = Vec::new();
    if l.combos == 0 {
        let whole: ComboCards = combos
            .iter()
            .filter(|c| c.is_disjoint(&remove))
            .cloned()
            .collect();
        // A card that has to go anyway for another rule comes cheaper; the commander, only if
        // there is no other way.
        let spare = left(&f.game_changers, &remove).len() > l.game_changers;
        let cost = |n: &str| {
            let helps = (spare && f.game_changers.iter().any(|c| c.name == n))
                || f.extra_turns.iter().any(|c| c.name == n);
            match (leaders.contains(n), helps) {
                (true, _) => 10_000,
                (false, true) => 9,
                (false, false) => 10,
            }
        };
        let breaking = cheapest_break(&whole, &cost);
        for n in breaking {
            let mine: Vec<&BTreeSet<String>> = whole.iter().filter(|c| c.contains(&n)).collect();
            // A combo apart from the others, with two cards that are the same to take out.
            let either = match mine.as_slice() {
                [only] => {
                    let apart = whole.iter().filter(|c| !c.is_disjoint(only)).count() == 1;
                    (apart && only.len() > 1 && only.iter().all(|x| cost(x) == cost(&n)))
                        .then_some(*only)
                }
                _ => None,
            };
            match either {
                Some(cards) => choose.push(CutChoice {
                    rule: BracketRule::Combos,
                    count: 1,
                    from: cards.iter().map(|n| named(n, &all)).collect(),
                }),
                None => {
                    remove.insert(n);
                }
            }
        }
    }
    // Of the rest, as many as there are over.
    let over = |have: usize, max: usize| have.saturating_sub(max) as u32;
    let fast = left(&f.fast_mana, &remove);
    let fast_over = over(fast.len(), l.fast_mana);
    if fast_over > 0 {
        choose.push(CutChoice {
            rule: BracketRule::FastMana,
            count: fast_over,
            from: fast.clone(),
        });
    }
    let changers = left(&f.game_changers, &remove);
    let changers_over = over(changers.len(), l.game_changers).saturating_sub(fast_over);
    if changers_over > 0 {
        choose.push(CutChoice {
            rule: BracketRule::GameChangers,
            count: changers_over,
            // Those of fast mana are chosen above.
            from: changers
                .into_iter()
                .filter(|c| fast_over == 0 || !fast.contains(c))
                .collect(),
        });
    }
    let turns = left(&f.extra_turns, &remove);
    let turns_over = over(turns.len(), l.extra_turns);
    if turns_over > 0 {
        choose.push(CutChoice {
            rule: BracketRule::ExtraTurns,
            count: turns_over,
            from: turns,
        });
    }
    BracketCut {
        level,
        total: remove.len() as u32 + choose.iter().map(|c| c.count).sum::<u32>(),
        remove: remove.iter().map(|n| named(n, &all)).collect(),
        choose,
    }
}

/// The card with its copies, if it is known (`with_ids` completes the others).
fn named(name: &str, known: &[CardCount]) -> CardCount {
    known
        .iter()
        .find(|c| c.name == name)
        .cloned()
        .unwrap_or_else(|| CardCount {
            name: name.to_string(),
            count: 1,
            ids: Vec::new(),
        })
}

pub(super) fn assess(f: Found, input: &[StatInput], known: &DeckCombos) -> Bracket {
    let combos = combos::describe(input, known);
    let counting = combo_cards(&combos, |c| c.weight == ComboWeight::Counts);
    let with_doubtful = combo_cards(&combos, |c| c.weight != ComboWeight::Larger);
    let level = level_of(&f, &counting);
    let in_combos: Vec<CardCount> = {
        let mut seen = HashSet::new();
        combos
            .iter()
            .filter(|c| !c.dismissed && c.weight == ComboWeight::Counts)
            .flat_map(|c| c.cards.iter())
            .filter(|c| seen.insert(c.name.clone()))
            .cloned()
            .collect()
    };
    let reasons = if level <= 2 {
        Vec::new()
    } else {
        broken_rules(&f, &counting, level - 1)
            .into_iter()
            .map(|(rule, allowed)| BracketReason {
                rule,
                allowed: u32::try_from(allowed).unwrap_or(u32::MAX),
                cards: match rule {
                    BracketRule::LandDenial => f.mass_land_denial.clone(),
                    BracketRule::FastMana => f.fast_mana.clone(),
                    BracketRule::GameChangers => f.game_changers.clone(),
                    BracketRule::ExtraTurns => f.extra_turns.clone(),
                    BracketRule::Combos => in_combos.clone(),
                },
            })
            .collect()
    };
    let leaders: HashSet<String> = input
        .iter()
        .filter(|c| c.is_commander)
        .map(|c| c.name.clone())
        .collect();
    let with_copies = |c: &mut CardCount| {
        if let Some(x) = in_combos.iter().find(|x| x.name == c.name) {
            *c = x.clone();
        }
    };
    let cuts = (2..level)
        .rev()
        .map(|l| {
            let mut c = cut(l, &f, &counting, &leaders);
            c.remove.iter_mut().for_each(with_copies);
            c.choose
                .iter_mut()
                .flat_map(|x| x.from.iter_mut())
                .for_each(with_copies);
            c
        })
        .collect();
    Bracket {
        level,
        reasons,
        cuts,
        level_with_doubtful: level_of(&f, &with_doubtful),
        game_changers: f.game_changers,
        fast_mana: f.fast_mana,
        extra_turns: f.extra_turns,
        mass_land_denial: f.mass_land_denial,
        combos,
        combos_state: known.state,
        combos_as_of: None,
        combos_pending: false,
    }
}

/// What a card imposes by itself on a Commander deck (see `CardBracket`).
pub(super) fn card_bracket(c: &StatInput) -> CardBracket {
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::stats::combos::{ComboResult, DeckCombo};
    use crate::stats::{stats, stats_with_combos, DeckKind};

    fn card(name: &str) -> StatInput {
        StatInput {
            id: format!("id-{name}"),
            name: name.into(),
            oracle_id: Some(format!("o-{name}")),
            cmc: Some(2.0),
            colors: vec!["U".into()],
            type_line: Some("Instant".into()),
            legalities: BTreeMap::from([("commander".to_string(), "legal".to_string())]),
            ..StatInput::default()
        }
    }

    fn deck() -> Vec<StatInput> {
        (0..100).map(|i| card(&format!("C{i}"))).collect()
    }

    /// A clear combo of the cards with these numbers.
    fn combo(cards: &[usize]) -> DeckCombo {
        DeckCombo {
            id: format!("{cards:?}"),
            cards: cards.iter().map(|i| format!("o-C{i}")).collect(),
            pieces: cards.len() as u32,
            results: vec![ComboResult {
                name: "Win the game".into(),
                status: "S".into(),
            }],
            ..DeckCombo::default()
        }
    }

    fn known(list: Vec<DeckCombo>) -> DeckCombos {
        DeckCombos {
            state: CombosState::Fresh,
            list,
            dismissed: HashSet::new(),
        }
    }

    fn bracket(v: &[StatInput], c: &DeckCombos) -> Bracket {
        stats_with_combos(v, Some(DeckKind::Commander), c)
            .bracket
            .unwrap()
    }

    fn names(v: &[CardCount]) -> Vec<&str> {
        v.iter().map(|c| c.name.as_str()).collect()
    }

    #[test]
    fn bracket_level() {
        let mut v: Vec<StatInput> = (0..100).map(|i| card(&format!("C{i}"))).collect();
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
        let mut v: Vec<StatInput> = (0..100).map(|i| card(&format!("C{i}"))).collect();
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
    fn a_combo_makes_it_four_and_says_what_to_take_out() {
        let mut v = deck();
        for c in v.iter_mut().take(3) {
            c.game_changer = true;
        }
        let k = known(vec![combo(&[10, 11])]);
        let b = bracket(&v, &k);
        assert_eq!(b.level, 4);
        assert_eq!(b.combos_state, CombosState::Fresh);
        assert_eq!(b.reasons.len(), 1);
        assert_eq!(b.reasons[0].rule, BracketRule::Combos);
        assert_eq!(names(&b.reasons[0].cards), ["C10", "C11"]);
        let three = &b.cuts[0];
        assert_eq!(
            (three.level, three.total, three.remove.len()),
            (3, 1, 0),
            "either of the two"
        );
        assert_eq!(names(&three.choose[0].from), ["C10", "C11"]);
        assert_eq!(three.choose[0].from[0].ids, ["id-C10"]);
        // To 2, the Game Changers go too.
        assert_eq!((b.cuts[1].level, b.cuts[1].total), (2, 4));

        // Not meant: it is shown and does not count.
        let mut not_meant = k.clone();
        not_meant.dismissed.insert(k.list[0].id.clone());
        let b = bracket(&v, &not_meant);
        assert_eq!((b.level, b.combos.len()), (3, 1));
        assert!(b.combos[0].dismissed);

        // Without the combos it is said, and the rest counts the same.
        let b = bracket(&v, &DeckCombos::default());
        assert_eq!((b.level, b.combos_state), (3, CombosState::Unchecked));
    }

    #[test]
    fn a_doubtful_one_is_told_without_raising_it() {
        let v = deck();
        let mut doubtful = combo(&[1, 2]);
        doubtful.results[0] = ComboResult {
            name: "Infinite creature ETB".into(),
            status: "H".into(),
        };
        let b = bracket(&v, &known(vec![combo(&[3, 4, 5]), doubtful]));
        assert_eq!((b.level, b.level_with_doubtful), (2, 4));
        let weights: Vec<ComboWeight> = b.combos.iter().map(|c| c.weight).collect();
        assert_eq!(weights, [ComboWeight::Doubtful, ComboWeight::Larger]);
        // A card that is no longer in the deck: that combo is not there.
        assert!(bracket(&v[5..], &known(vec![combo(&[1, 2])]))
            .combos
            .is_empty());
    }

    #[test]
    fn the_cuts_make_the_most_of_each_card() {
        let mut v = deck();
        for c in v.iter_mut().take(4) {
            c.game_changer = true;
        }
        // C0 is one Game Changer too many and half a combo.
        let b = bracket(&v, &known(vec![combo(&[0, 11])]));
        assert_eq!((names(&b.cuts[0].remove), b.cuts[0].total), (vec!["C0"], 1));
        // One card in three combos.
        let star = known(vec![combo(&[20, 21]), combo(&[20, 22]), combo(&[20, 23])]);
        let b = bracket(&deck(), &star);
        assert_eq!(names(&b.cuts[0].remove), ["C20"]);
        // Unless it is the commander: then the other three.
        let mut led = deck();
        led[20].is_commander = true;
        let b = bracket(&led, &star);
        assert_eq!(names(&b.cuts[0].remove), ["C21", "C22", "C23"]);
    }

    /// Whatever the deck is like, doing what a cut says leaves it in the promised bracket.
    #[test]
    fn a_cut_always_keeps_its_word() {
        let mut seed = 7u64;
        let mut random = |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) % n
        };
        let mut seen = HashSet::new();
        for _ in 0..200 {
            let mut v = deck();
            for _ in 0..random(2) * random(10) {
                let i = random(30) as usize;
                v[i].game_changer = true;
                v[i].fast_mana = random(3) == 0;
            }
            for _ in 0..random(2) * random(4) {
                v[random(30) as usize].extra_turn = true;
            }
            if random(6) == 0 {
                v[random(30) as usize].land_denial = true;
            }
            v[random(30) as usize].is_commander = true;
            let list = (0..random(2) * random(20))
                .map(|_| {
                    let a = random(30) as usize;
                    combo(&[a, (a + 1 + random(28) as usize) % 30])
                })
                .collect();
            let k = known(list);
            let b = bracket(&v, &k);
            seen.insert(b.level);
            assert_eq!(b.cuts.len(), usize::from(b.level) - 2);
            assert_eq!(b.reasons.is_empty(), b.level == 2);
            for c in &b.cuts {
                let mut gone: HashSet<&str> = c.remove.iter().map(|x| x.name.as_str()).collect();
                for x in &c.choose {
                    assert!(x.from.len() >= x.count as usize);
                    // The last ones: whichever have to do.
                    gone.extend(
                        x.from
                            .iter()
                            .rev()
                            .take(x.count as usize)
                            .map(|n| n.name.as_str()),
                    );
                }
                assert!(gone.len() <= c.total as usize);
                let left: Vec<StatInput> = v
                    .iter()
                    .filter(|x| !gone.contains(x.name.as_str()))
                    .cloned()
                    .collect();
                let after = bracket(&left, &k).level;
                assert!(after <= c.level, "{} promised, {after} left", c.level);
            }
        }
        assert_eq!(seen, HashSet::from([2, 3, 4, 5]));
    }
}
