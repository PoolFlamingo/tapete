//! **The structure of the rules text** of the special layouts: the
//! abilities of a planeswalker, the chapters of a saga, the levels of a
//! class… Everything comes from the official text (Oracle or Spanish printing), which
//! follows fixed patterns. If a text does not follow them, it stays as normal text.

use std::sync::LazyLock;

use regex::Regex;

/// Removes what is not card text: the marks Scryfall leaves on
/// some printings (`//Level_2//`, `//PRT-Prototype_Mech//`).
pub fn clean(text: &str) -> String {
    text.lines()
        .filter(|l| {
            let t = l.trim();
            !(t.len() > 4 && t.starts_with("//") && t.ends_with("//"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A loyalty ability (or static, without cost).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ability {
    /// `+1`, `−2`, `0`, `+X`… with the typographic minus sign.
    pub cost: Option<String>,
    pub text: String,
}

static LOYALTY: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)]
    Regex::new(r"^([+−\-–]?(?:\d+|X)):\s*(.*)$").unwrap()
});

/// The abilities of a planeswalker, one per line.
pub fn planeswalker(rules: &str) -> Vec<Ability> {
    clean(rules)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| match LOYALTY.captures(l) {
            Some(c) => Ability {
                cost: Some(c[1].replace(['-', '–'], "−")),
                text: c[2].to_string(),
            },
            None => Ability {
                cost: None,
                text: l.to_string(),
            },
        })
        .collect()
}

/// A chapter of a saga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    /// The chapter numbers (`I, II —` gives `[1, 2]`).
    pub numbers: Vec<u32>,
    pub text: String,
}

/// A saga: the reminder at the top and the chapters.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Saga {
    pub intro: Vec<String>,
    pub chapters: Vec<Chapter>,
}

static CHAPTER: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)]
    Regex::new(r"^((?:[IVX]+)(?:\s*,\s*[IVX]+)*)\s*[—–-]\s*(.*)$").unwrap()
});

fn roman(s: &str) -> Option<u32> {
    let v = |c| match c {
        'I' => Some(1),
        'V' => Some(5),
        'X' => Some(10),
        _ => None,
    };
    let mut total = 0i64;
    let cs: Vec<u32> = s.chars().map(v).collect::<Option<_>>()?;
    for (i, &n) in cs.iter().enumerate() {
        if cs.get(i + 1).is_some_and(|&s| s > n) {
            total -= i64::from(n);
        } else {
            total += i64::from(n);
        }
    }
    u32::try_from(total).ok().filter(|n| *n > 0)
}

/// `1` → `I`, `4` → `IV`.
pub fn to_roman(mut n: u32) -> String {
    let mut s = String::new();
    for (v, r) in [(10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

/// The chapters of a saga.
pub fn saga(rules: &str) -> Saga {
    let mut s = Saga::default();
    for l in clean(rules)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        let cap = CHAPTER.captures(l).and_then(|c| {
            let numbers: Option<Vec<u32>> = c[1].split(',').map(|n| roman(n.trim())).collect();
            numbers.map(|numbers| Chapter {
                numbers,
                text: c[2].to_string(),
            })
        });
        match cap {
            Some(c) => s.chapters.push(c),
            // What comes after a chapter without a number stays in it.
            None => match s.chapters.last_mut() {
                Some(last) => {
                    last.text.push('\n');
                    last.text.push_str(l);
                }
                None => s.intro.push(l.to_string()),
            },
        }
    }
    s
}

/// A tier with a header: a class level, a station threshold, a case's
/// "To solve", a level range…
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tier {
    /// The header (`{1}{U}: Nivel 2`, `8+`, `NIVEL 2-6`…), if there is one.
    pub header: Option<String>,
    /// Power/toughness of the tier (leveler, station).
    pub pt: Option<String>,
    pub text: Vec<String>,
}

/// The header of a class level (`{2}{U}: Nivel 2`), in any
/// language: from *Wizard Class* (AFR) in each one; Korean puts the number
/// first ("2레벨") and Japanese, full-width digits.
static CLASS_LEVEL: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)]
    Regex::new(
        r"^((?:\{[^}]+\})+)\s*[:：]\s*(?:(?:Level|Nivel|Niveau|Stufe|Livello|Nível|Уровень|Рівень|Poziom|レベル|等级|等級)\s*[\d０-９]+|[\d０-９]+\s*레벨)\s*$",
    )
    .unwrap()
});

/// The levels of a class: the first one without a header.
pub fn class_tiers(rules: &str) -> Vec<Tier> {
    let mut t = vec![Tier::default()];
    for l in clean(rules)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        if CLASS_LEVEL.is_match(l) {
            t.push(Tier {
                header: Some(l.to_string()),
                ..Tier::default()
            });
        } else if let Some(u) = t.last_mut() {
            u.text.push(l.to_string());
        }
    }
    t
}

/// A case: the usual, "To solve —" and "Solved —".
pub fn case_tiers(rules: &str) -> Vec<Tier> {
    let mut t = vec![Tier::default()];
    for l in clean(rules)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        // From *Case of the Shattered Pact* (MKM) in each language.
        let head = [
            "To solve",
            "Solved",
            "Resolver",
            "Para resolver",
            "Para resolverlo",
            "Resuelto",
            "À résoudre",
            "Résolue",
            "Lösen",
            "Gelöst",
            "Risolvere",
            "Risolto",
            "Para Solucionar",
            "Solucionado",
            "解明条件",
            "解明完了",
            "侦办",
            "侦结",
            "偵辦",
            "偵結",
        ]
        .iter()
        .find_map(|p| {
            let rest = l.strip_prefix(p)?;
            let rest = rest.trim_start();
            let rest = rest
                .strip_prefix('—')
                .or_else(|| rest.strip_prefix('–'))
                .or_else(|| rest.strip_prefix('-'))
                .or_else(|| rest.strip_prefix('～'))?;
            Some((p.to_string(), rest.trim().to_string()))
        });
        match head {
            Some((c, rest)) => t.push(Tier {
                header: Some(c),
                pt: None,
                text: vec![rest],
            }),
            None => {
                if let Some(u) = t.last_mut() {
                    u.text.push(l.to_string());
                }
            }
        }
    }
    t.retain(|x| x.header.is_some() || !x.text.is_empty());
    t
}

/// A level range ("NIVEL 2-6", "等级2-6", "레벨 3 -7") with the word of
/// any language (`engine_texts::level_word`).
static LEVEL_RANGE: LazyLock<Regex> = LazyLock::new(|| {
    let words: Vec<String> = super::engine_texts::level_words()
        .into_iter()
        .map(regex::escape)
        .collect();
    #[allow(clippy::unwrap_used)]
    Regex::new(&format!(
        r"^({})\s*(\d+\s*[-–]\s*\d+|\d+\+)\s*$",
        words.join("|")
    ))
    .unwrap()
});
static PT_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)]
    Regex::new(r"^[*\d+X−\-]+/[*\d+X−\-]+$").unwrap()
});

/// A leveler: what is at the top ("Level up {W}") and the level ranges with
/// their power/toughness.
pub fn leveler(rules: &str) -> Vec<Tier> {
    let mut t = vec![Tier::default()];
    for l in clean(rules)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        if let Some(c) = LEVEL_RANGE.captures(l) {
            t.push(Tier {
                header: Some(c[2].replace(' ', "")),
                ..Tier::default()
            });
        } else if PT_PATTERN.is_match(l) && t.len() > 1 {
            if let Some(u) = t.last_mut() {
                u.pt = Some(l.to_string());
            }
        } else if let Some(u) = t.last_mut() {
            u.text.push(l.to_string());
        }
    }
    t
}

static THRESHOLD: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)]
    Regex::new(r"^(\d+\+)\s*\|\s*(.*)$").unwrap()
});

/// A card with Station: what is at the top and the thresholds (`8+ | Volar`). A
/// lone power/toughness in a threshold goes separately.
pub fn station_tiers(rules: &str) -> Vec<Tier> {
    let mut t = vec![Tier::default()];
    for l in clean(rules)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        if let Some(c) = THRESHOLD.captures(l) {
            let rest = c[2].trim().to_string();
            let mut tier = Tier {
                header: Some(c[1].to_string()),
                ..Tier::default()
            };
            if PT_PATTERN.is_match(&rest) {
                tier.pt = Some(rest);
            } else {
                tier.text.push(rest);
            }
            t.push(tier);
        } else if PT_PATTERN.is_match(l) && t.len() > 1 {
            if let Some(u) = t.last_mut() {
                u.pt = Some(l.to_string());
            }
        } else if let Some(u) = t.last_mut() {
            u.text.push(l.to_string());
        }
    }
    t
}

/// The prototype: alternate cost and power/toughness, and the rest.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prototype {
    pub cost: String,
    pub pt: String,
    /// The reminder (goes in italics inside the box).
    pub reminder: Option<String>,
    pub rest: Vec<String>,
}

static PROTO_LINE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)]
    Regex::new(r"^(?:Prototype|Prototipo)\s*((?:\{[^}]+\})+)\s*[—–-]\s*(\S+/\S+)\s*(\(.*\))?\s*$")
        .unwrap()
});
static BARE_COST: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)]
    Regex::new(r"^(?:\{[^}]+\})+$").unwrap()
});

/// Reads the prototype in English (`Prototype {1}{B}{B} — 3/3 (…)`) or as the
/// Spanish printing brings it (cost, "Prototipo. (…)" and the P/T on separate
/// lines).
pub fn prototype(rules: &str) -> Option<Prototype> {
    let lines: Vec<String> = clean(rules)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    let mut p = Prototype::default();
    let mut found = false;
    let mut i = 0;
    while i < lines.len() {
        let l = &lines[i];
        if let Some(c) = PROTO_LINE.captures(l) {
            p.cost = c[1].to_string();
            p.pt = c[2].to_string();
            p.reminder = c.get(3).map(|m| m.as_str().to_string());
            found = true;
        } else if BARE_COST.is_match(l)
            && lines
                .get(i + 1)
                .is_some_and(|s| s.starts_with("Prototipo") || s.starts_with("Prototype"))
        {
            p.cost = l.clone();
            let next_line = &lines[i + 1];
            p.reminder = next_line.find('(').map(|j| next_line[j..].to_string());
            i += 1;
            if lines.get(i + 1).is_some_and(|s| PT_PATTERN.is_match(s)) {
                p.pt = lines[i + 1].clone();
                i += 1;
            }
            found = true;
        } else {
            p.rest.push(l.clone());
        }
        i += 1;
    }
    found.then_some(p)
}

/// A room of a dungeon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
    pub name: String,
    pub text: String,
    /// Which rooms it leads to (by name).
    pub leads_to: Vec<String>,
}

static ROOM: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)]
    Regex::new(r"^(.+?)\s+[—–]\s+(.*?)\s*(?:\((?:Leads to|Lleva a):\s*([^)]*)\))?\s*$").unwrap()
});

/// The rooms of a dungeon, with where each one leads.
pub fn dungeon(rules: &str) -> Vec<Room> {
    clean(rules)
        .lines()
        .map(str::trim)
        .filter_map(|l| {
            let c = ROOM.captures(l)?;
            Some(Room {
                name: c[1].to_string(),
                text: c[2].to_string(),
                leads_to: c
                    .get(3)
                    .map(|m| {
                        m.as_str()
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect()
                    })
                    .unwrap_or_default(),
            })
        })
        .collect()
}

/// The lines of a dungeon that are not rooms (Undercity's: "You can't
/// enter this dungeon unless…"). They go above the floor plan.
pub fn dungeon_note(rules: &str) -> Vec<String> {
    clean(rules)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !ROOM.is_match(l))
        .map(str::to_string)
        .collect()
}

/// Where a room goes on the floor plan: from which row to which row (both included)
/// and which stretch of the width it occupies (fractions from 0 to 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomSpot {
    pub first_row: usize,
    pub last_row: usize,
    pub x0: f32,
    pub x1: f32,
}

/// A door: in the wall below row `row`, at `x` of the width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Door {
    pub row: usize,
    pub x: f32,
}

/// The floor plan of a dungeon as on printed cards: rooms joined by
/// rows, without gaps between them, and a door on each wall that is crossed.
#[derive(Debug, Clone, PartialEq)]
pub struct FloorPlan {
    pub rows: usize,
    /// One per room, in the order of the text.
    pub spots: Vec<RoomSpot>,
    pub doors: Vec<Door>,
}

/// Builds the floor plan. Each room goes in the row of its longest path from the
/// first and goes down to the row above its first destination (the Oubliette
/// of Tomb of Annihilation takes up two rows, next to the two rooms on its
/// left); the last one reaches the bottom. In each row, the new rooms
/// share equally the width left free by those coming from
/// above, each as close as possible to the rooms it comes from. Without
/// any "Leads to" (Baldur's Gate Wilderness), a grid without doors.
pub fn dungeon_floor_plan(rooms: &[Room]) -> FloorPlan {
    let n = rooms.len();
    let destinations: Vec<Vec<usize>> = rooms
        .iter()
        .enumerate()
        .map(|(i, s)| {
            s.leads_to
                .iter()
                .filter_map(|d| rooms.iter().position(|x| &x.name == d))
                .filter(|&j| j != i)
                .collect()
        })
        .collect();
    if destinations.iter().all(Vec::is_empty) {
        return grid(n);
    }
    // The longest path; repeated relaxation, at most n rounds (the
    // official dungeons are acyclic graphs).
    let mut level = vec![0usize; n];
    for _ in 0..n {
        let mut change = false;
        for (i, ds) in destinations.iter().enumerate() {
            for &j in ds {
                if level[j] < level[i] + 1 {
                    level[j] = level[i] + 1;
                    change = true;
                }
            }
        }
        if !change {
            break;
        }
    }
    let rows = level.iter().copied().max().map_or(0, |m| m + 1);
    let mut end: Vec<usize> = (0..n)
        .map(|i| match destinations[i].iter().map(|&j| level[j]).min() {
            Some(m) => m.saturating_sub(1).max(level[i]),
            None => rows - 1,
        })
        .collect();
    let parents: Vec<Vec<usize>> = (0..n)
        .map(|j| (0..n).filter(|&i| destinations[i].contains(&j)).collect())
        .collect();
    let mut x = vec![(0.0f32, 1.0f32); n];
    for r in 0..rows {
        let new_ones: Vec<usize> = (0..n).filter(|&i| level[i] == r).collect();
        if new_ones.is_empty() {
            continue;
        }
        let continuing: Vec<usize> = (0..n).filter(|&i| level[i] < r && end[i] >= r).collect();
        let mut gaps = free_spans(&continuing.iter().map(|&i| x[i]).collect::<Vec<_>>());
        if gaps.is_empty() {
            // No room left: those coming from above end here.
            for &i in &continuing {
                end[i] = r - 1;
            }
            gaps = vec![(0.0, 1.0)];
        }
        let center = |j: usize, x: &[(f32, f32)]| {
            let p = &parents[j];
            if p.is_empty() {
                0.5
            } else {
                p.iter().map(|&i| (x[i].0 + x[i].1) / 2.0).sum::<f32>() / p.len() as f32
            }
        };
        let mut per_gap: Vec<Vec<(f32, usize)>> = vec![Vec::new(); gaps.len()];
        for &j in &new_ones {
            let c = center(j, &x);
            let distance = |&(a, b): &(f32, f32)| {
                if c < a {
                    a - c
                } else if c > b {
                    c - b
                } else {
                    0.0
                }
            };
            let k = (0..gaps.len())
                .min_by(|&p, &q| distance(&gaps[p]).total_cmp(&distance(&gaps[q])))
                .unwrap_or(0);
            per_gap[k].push((c, j));
        }
        for (k, mut v) in per_gap.into_iter().enumerate() {
            if v.is_empty() {
                continue;
            }
            v.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.cmp(&q.1)));
            let (a, b) = gaps[k];
            let w = (b - a) / v.len() as f32;
            for (m, &(_, j)) in v.iter().enumerate() {
                x[j] = (a + w * m as f32, a + w * (m + 1) as f32);
            }
        }
    }
    // One door per step from a room to the one below: in the middle of the
    // stretch they share or, if they share none, at the nearest edge.
    let mut doors: Vec<Door> = Vec::new();
    for (i, ds) in destinations.iter().enumerate() {
        for &j in ds {
            if end[i] + 1 != level[j] {
                continue;
            }
            let (a, b) = (x[i].0.max(x[j].0), x[i].1.min(x[j].1));
            let px = if b > a {
                (a + b) / 2.0
            } else {
                let m = ((x[i].1 - x[i].0) * 0.2).min(0.05);
                ((x[j].0 + x[j].1) / 2.0).clamp(x[i].0 + m, x[i].1 - m)
            };
            let p = Door { row: end[i], x: px };
            if !doors
                .iter()
                .any(|q| q.row == p.row && (q.x - p.x).abs() < 0.01)
            {
                doors.push(p);
            }
        }
    }
    FloorPlan {
        rows,
        spots: (0..n)
            .map(|i| RoomSpot {
                first_row: level[i],
                last_row: end[i],
                x0: x[i].0,
                x1: x[i].1,
            })
            .collect(),
        doors,
    }
}

/// The stretches from 0 to 1 not covered by the given ones.
pub fn free_spans(taken: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut o = taken.to_vec();
    o.sort_by(|p, q| p.0.total_cmp(&q.0));
    let mut out = Vec::new();
    let mut from = 0.0f32;
    for (a, b) in o {
        if a - from > 0.001 {
            out.push((from, a));
        }
        from = from.max(b);
    }
    if 1.0 - from > 0.001 {
        out.push((from, 1.0));
    }
    out
}

/// Rooms without connections, in rows of three (of two with three or four
/// rooms); the last row shares the whole width.
fn grid(n: usize) -> FloorPlan {
    let cols = match n {
        0..=2 => 1,
        3..=4 => 2,
        _ => 3,
    };
    let rows = n.div_ceil(cols);
    let spots = (0..n)
        .map(|i| {
            let row = i / cols;
            let in_row = (n - row * cols).min(cols);
            let k = (i % cols) as f32;
            let w = 1.0 / in_row as f32;
            RoomSpot {
                first_row: row,
                last_row: row,
                x0: k * w,
                x1: (k + 1.0) * w,
            }
        })
        .collect();
    FloorPlan {
        rows,
        spots,
        doors: Vec::new(),
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn classes_and_cases_in_other_languages() {
        // From Wizard Class in French, Korean and Japanese.
        for (rules, n) in [
            ("Il n'y a pas de limite.\n{2}{U} : Niveau 2\nQuand…\n{4}{U} : Niveau 3\nÀ chaque fois…", 3),
            ("손 제한이 없다.\n{2}{U}: 2레벨\n이 직업이…\n{4}{U}: 3레벨\n당신이…", 3),
            ("手札の上限はなくなる。\n{2}{U}：レベル２\nこのクラスが…\n{4}{U}：レベル３\nあなたが…", 3),
            ("你的手牌数量没有上限。\n{2}{U}：等级2\n当此职业…", 2),
        ] {
            assert_eq!(class_tiers(rules).len(), n, "{rules}");
        }
        // Case of the Shattered Pact in French and Simplified Chinese.
        let pt = case_tiers("Quand cette affaire…\nÀ résoudre — Il y a cinq couleurs.\nRésolue — Au début du combat…");
        assert_eq!(pt.len(), 3);
        assert_eq!(pt[1].header.as_deref(), Some("À résoudre"));
        let zh =
            case_tiers("当此案件进战场时…\n侦办～由你操控之永久物…\n侦结～在你回合的战斗开始时…");
        assert_eq!(zh.len(), 3);
        assert_eq!(zh[2].header.as_deref(), Some("侦结"));
    }
    use super::*;

    #[test]
    fn lilianas_abilities() {
        let h = planeswalker(
            "+1: Cada jugador descarta una carta.\n−2: El jugador objetivo sacrifica una criatura.\n-6: Separa todo.",
        );
        let costs: Vec<_> = h
            .iter()
            .map(|x| x.cost.clone().unwrap_or_default())
            .collect();
        assert_eq!(costs, ["+1", "−2", "−6"]);
        assert_eq!(h[1].text, "El jugador objetivo sacrifica una criatura.");
        let static_ability = planeswalker("Each creature gets +1/+0.\n0: Draw a card.");
        assert_eq!(static_ability[0].cost, None);
        assert_eq!(static_ability[1].cost.as_deref(), Some("0"));
    }

    #[test]
    fn chapters_of_urzas_saga() {
        let s = saga(
            "(En cuanto esta Saga entre…)\nI — La Saga de Urza gana \"{T}: Agrega {C}\".\nII — Otra cosa.\nIII — Busca en tu biblioteca.",
        );
        assert_eq!(s.intro.len(), 1);
        assert_eq!(s.chapters.len(), 3);
        assert_eq!(s.chapters[2].numbers, [3]);
        let double = saga("I, II — Roba una carta.\nIII — Fin.");
        assert_eq!(double.chapters[0].numbers, [1, 2]);
        assert_eq!(to_roman(4), "IV");
    }

    #[test]
    fn class_levels_and_scryfall_markup() {
        let t = class_tiers(
            "(Gana un nivel…)\nTe cuesta {1} menos.\n{1}{U}: Nivel 2\n//Level_2//\nCuando esta Clase alcance el nivel 2…\n{5}{U}: Nivel 3\nAl comienzo…",
        );
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].header, None);
        assert_eq!(t[0].text.len(), 2);
        assert_eq!(t[1].header.as_deref(), Some("{1}{U}: Nivel 2"));
        assert_eq!(t[1].text.len(), 1, "without the //Level_2// mark");
    }

    #[test]
    fn case_in_english_and_spanish() {
        let en = case_tiers("You may play an additional land.\nTo solve — You control seven lands. (If unsolved…)\nSolved — You may look…");
        assert_eq!(en.len(), 3);
        assert_eq!(en[1].header.as_deref(), Some("To solve"));
        let es = case_tiers("Puedes jugar una tierra adicional.\nResolver — Controlas siete tierras.\nResuelto — Puedes mirar…");
        assert_eq!(es[2].header.as_deref(), Some("Resuelto"));
        assert_eq!(es[2].text[0], "Puedes mirar…");
    }

    #[test]
    fn student_of_warfare_ranges() {
        let t = leveler(
            "Subir de nivel {W}. ({W}: Pon un contador…)\nNIVEL 2-6\n3/3\nDaña primero.\nNIVEL 7+\n4/4\nDaña dos veces.",
        );
        assert_eq!(t.len(), 3);
        assert_eq!(t[1].header.as_deref(), Some("2-6"));
        assert_eq!(t[1].pt.as_deref(), Some("3/3"));
        assert_eq!(t[2].text, ["Daña dos veces."]);
    }

    #[test]
    fn station_thresholds() {
        let t = station_tiers(
            "When this enters…\nStation (Tap another creature…)\n8+ | Flying, trample\n12+ | 5/5",
        );
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].text.len(), 2);
        assert_eq!(t[1].header.as_deref(), Some("8+"));
        assert_eq!(t[2].pt.as_deref(), Some("5/5"));
    }

    #[test]
    fn prototype_in_english_and_spanish() {
        let en = prototype("Prototype {1}{B}{B} — 3/3 (You may cast…)\nMenace, lifelink").unwrap();
        assert_eq!((en.cost.as_str(), en.pt.as_str()), ("{1}{B}{B}", "3/3"));
        assert_eq!(en.rest, ["Menace, lifelink"]);
        let es = prototype(
            "Amenaza, vínculo vital.\n//PRT-Prototype_Mech//\n{1}{B}{B}\nPrototipo. (Puedes lanzar…)\n3/3",
        )
        .unwrap();
        assert_eq!((es.cost.as_str(), es.pt.as_str()), ("{1}{B}{B}", "3/3"));
        assert_eq!(es.rest, ["Amenaza, vínculo vital."]);
        assert!(prototype("Flying").is_none());
    }

    #[test]
    fn mad_mage_dungeon_by_rows() {
        let s = dungeon(
            "Yawning Portal — You gain 1 life. (Leads to: Dungeon Level)\n\
             Dungeon Level — Scry 1. (Leads to: Goblin Bazaar, Twisted Caverns)\n\
             Goblin Bazaar — Create a Treasure token. (Leads to: Lost Level)\n\
             Twisted Caverns — Target creature can't attack. (Leads to: Lost Level)\n\
             Lost Level — Scry 2. (Leads to: Runestone Caverns, Muiral's Graveyard)\n\
             Runestone Caverns — Exile. (Leads to: Deep Mines)\n\
             Muiral's Graveyard — Create two tokens. (Leads to: Deep Mines)\n\
             Deep Mines — Scry 3. (Leads to: Mad Wizard's Lair)\n\
             Mad Wizard's Lair — Draw three cards.",
        );
        assert_eq!(s.len(), 9);
        assert_eq!(s[1].leads_to, ["Goblin Bazaar", "Twisted Caverns"]);
        let p = dungeon_floor_plan(&s);
        assert_eq!(p.rows, 7);
        let rows: Vec<(usize, usize)> = p.spots.iter().map(|x| (x.first_row, x.last_row)).collect();
        assert_eq!(
            rows,
            [
                (0, 0),
                (1, 1),
                (2, 2),
                (2, 2),
                (3, 3),
                (4, 4),
                (4, 4),
                (5, 5),
                (6, 6)
            ]
        );
        // The two middle rooms, each in its half.
        assert_eq!((p.spots[2].x0, p.spots[2].x1), (0.0, 0.5));
        assert_eq!((p.spots[3].x0, p.spots[3].x1), (0.5, 1.0));
        // Dungeon Level opens two doors, at one quarter and at three
        // quarters; Goblin Bazaar and Twisted Caverns, one each to Lost Level.
        let en = |row: usize| -> Vec<f32> {
            p.doors
                .iter()
                .filter(|q| q.row == row)
                .map(|q| q.x)
                .collect()
        };
        assert_eq!(en(0), [0.5]);
        assert_eq!(en(1), [0.25, 0.75]);
        assert_eq!(en(2), [0.25, 0.75]);
        assert_eq!(en(5), [0.5]);
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn oubliette_spans_two_rows_like_the_card() {
        let s = dungeon(
            "Trapped Entry — Each player loses 1 life. (Leads to: Veils of Fear, Oubliette)\n\
             Veils of Fear — Each player loses 2 life. (Leads to: Sandfall Cell)\n\
             Sandfall Cell — Each player loses 2 life. (Leads to: Cradle of the Death God)\n\
             Oubliette — Discard a card. (Leads to: Cradle of the Death God)\n\
             Cradle of the Death God — Create The Atropal.",
        );
        let p = dungeon_floor_plan(&s);
        assert_eq!(p.rows, 4);
        let o = p.spots[3];
        assert_eq!((o.first_row, o.last_row, o.x0, o.x1), (1, 2, 0.5, 1.0));
        // Sandfall Cell, below Veils of Fear, in the place that is left.
        let c = p.spots[2];
        assert_eq!((c.first_row, c.last_row, c.x0, c.x1), (2, 2, 0.0, 0.5));
        // The door from the Oubliette to the Cradle is under row 2.
        assert!(p.doors.iter().any(|q| q.row == 2 && near(q.x, 0.75)));
        assert!(p.doors.iter().any(|q| q.row == 1 && near(q.x, 0.25)));
    }

    #[test]
    fn phandelver_rooms_open_where_they_touch() {
        let s = dungeon(
            "Cave Entrance — Scry 1. (Leads to: Goblin Lair, Mine Tunnels)\n\
             Goblin Lair — Create a Goblin. (Leads to: Storeroom, Dark Pool)\n\
             Mine Tunnels — Create a Treasure token. (Leads to: Dark Pool, Fungi Cavern)\n\
             Storeroom — Put a counter. (Leads to: Temple of Dumathoin)\n\
             Dark Pool — Each opponent loses 1 life. (Leads to: Temple of Dumathoin)\n\
             Fungi Cavern — Target creature gets -4/-0. (Leads to: Temple of Dumathoin)\n\
             Temple of Dumathoin — Draw a card.",
        );
        let p = dungeon_floor_plan(&s);
        let third = |i: usize| (p.spots[i].x0 * 3.0).round() as u32;
        assert_eq!([third(3), third(4), third(5)], [0, 1, 2]);
        // Goblin Lair (the left half) leads to the Storeroom and to the Dark Pool in
        // the middle of what they share; the same for Mine Tunnels.
        let row_one: Vec<f32> = p.doors.iter().filter(|q| q.row == 1).map(|q| q.x).collect();
        assert_eq!(row_one.len(), 4);
        for (a, b) in row_one
            .iter()
            .zip([1.0 / 6.0, 5.0 / 12.0, 7.0 / 12.0, 5.0 / 6.0])
        {
            assert!(near(*a, b), "{row_one:?}");
        }
    }

    #[test]
    fn undercity_has_its_note_outside_the_rooms() {
        let rules = "You can't enter this dungeon unless you \"venture into Undercity.\"\n\
             Secret Entrance — Search your library. (Leads to: Forge, Lost Well)\n\
             Forge — Put two counters. (Leads to: Trap!, Arena)\n\
             Lost Well — Scry 2. (Leads to: Arena, Stash)\n\
             Trap! — Target player loses 5 life. (Leads to: Archives)\n\
             Arena — Goad target creature. (Leads to: Archives, Catacombs)\n\
             Stash — Create a Treasure token. (Leads to: Catacombs)\n\
             Archives — Draw a card. (Leads to: Throne of the Dead Three)\n\
             Catacombs — Create a Skeleton. (Leads to: Throne of the Dead Three)\n\
             Throne of the Dead Three — Reveal the top ten cards.";
        assert_eq!(dungeon_note(rules).len(), 1);
        let s = dungeon(rules);
        assert_eq!(s.len(), 9);
        let p = dungeon_floor_plan(&s);
        assert_eq!(p.rows, 5);
        // Archives on the left and Catacombs on the right.
        assert!(p.spots[6].x1 <= p.spots[7].x0 + 0.001);
        // No door falls outside the two rooms it joins.
        assert_eq!(p.doors.iter().filter(|q| q.row == 2).count(), 4);
    }

    #[test]
    fn rooms_without_links_go_in_a_grid() {
        let text: Vec<String> = (0..19)
            .map(|i| format!("Room {i} — Draw a card."))
            .collect();
        let p = dungeon_floor_plan(&dungeon(&text.join("\n")));
        assert_eq!(p.rows, 7);
        assert!(p.doors.is_empty());
        let last = p.spots[18];
        assert_eq!((last.first_row, last.x0, last.x1), (6, 0.0, 1.0));
    }
}
