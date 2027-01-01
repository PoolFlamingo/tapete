//! **What a card's rules text gives to others**, ready to link with one tap
//! (`CardInfo.offers`), and the rules it puts on the whole table that nobody applies but the
//! players (`CardInfo.table_rules`).
//!
//! 🛑 A sentence is understood whole or not at all: if any part of it is not known ("…except
//! Dragons", "for each time…"), nothing is offered. What fails is "it says nothing", never a
//! wrong effect; and what it says is only an offer: a person accepts it.
//!
//! The grammar is closed: subject + what it gets + how long + on what condition. The English
//! text is the one read, always (`oracle_text`), whatever the language of the printing.

use std::sync::LazyLock;

use regex::Regex;
use table_engine::combat::traits::Trait;
use table_engine::linked::{
    Amount, CardFilter, Condition, Count, EffectOffer, Gives, HoldKind, Lasts, OfferDoes,
    OfferWhen, Targets, Whose, MAX_OFFER_TEXT,
};
use table_engine::model::Zone;
use tapete_core::design::language_types::subtypes;

use super::combat_text::without_reminder;

/// What a card's text gives (the most, in case of a very long one).
const MAX_OFFERS: usize = 12;

/// The card itself, in the normalized text.
const ITSELF: &str = "~";

/// The keywords that the combat assistance does not know but a card may have.
pub(super) const KEYWORDS: [&str; 13] = [
    "Haste",
    "Hexproof",
    "Shroud",
    "Flash",
    "Ward",
    "Prowess",
    "Persist",
    "Undying",
    "Changeling",
    "Mentor",
    "Training",
    "Myriad",
    "Melee",
];

pub(super) fn regex(cell: &'static LazyLock<Option<Regex>>) -> Option<&'static Regex> {
    cell.as_ref()
}

macro_rules! patterns {
    ($($name:ident = $re:literal;)+) => {
        $(static $name: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new($re).ok());)+
    };
}

patterns! {
    // «{2}{G}: …», «{T}, Sacrifice this creature: …», «+1: …».
    COST = r#"^[^"“:]{1,90}: "#;
    // The chapters of a Saga and the rooms of a dungeon happen once, when they are reached.
    CHAPTER = r"^(?:[IVX]+(?:, [IVX]+)*) — ";
    LEVEL = r"^(?:\{[^:]*: )?level \d+$";
    // «Lieutenant — …», «I, II — …», «• …».
    ABILITY_WORD = r#"^(?:[^"“.:—]{1,40} — |• )"#;
    TRIGGER = r"^(?:when|whenever|at) ([^,]+(?:, [^,]+ or [^,]+)?), ";
    SIGNED = r"^([+-])(\d+|x)/([+-])(\d+|x)$";
    PER = r"^([+-]\d+/[+-]\d+) for each (.+)$";
    WHERE_X = r"^(.*), where x is (?:the number of )(.+)$";
    BASE = r"^(?:base power and toughness )(\d+)/(\d+)$";
    EQUAL = r"^~'s power and toughness are each equal to the number of (.+)$";
    AT_LEAST = r"^you control (?:at least )?(a|an|another|two|three|four|five|six|seven|eight|nine|ten|\d+)(?: or more)? (.+)$";
    POWER = r"^(power|toughness|power or toughness|toughness or power) (\d+) or (greater|less)$";
    EXILE = r"^(?:you may )?exile (?:(?:up to \w+ )?(?:other |another )?target .+|that card|it) until ~ leaves the battlefield$";
    EXILE_OLD = r"^(?:you may )?exile (?:(?:up to \w+ )?(?:other |another )?target [^.]+|that card)$";
    RETURN_OLD = r"^when ~ leaves the battlefield, return the exiled cards? to (?:the battlefield under (?:its|their) owner'?s'? control|its owner's hand)$";
    CONTROL = r"^(?:you may )?(?:gain control of (?:up to \w+ )?(?:other |another )?(?:target .+|that \w+)|untap target .+ and gain control of it)$";
    CONTROL_AURA = r"^you control enchanted \w+$";
    BECOMES = r"^(?:an? )?(?:[\w-]+ )*creature with base power and toughness (\d+)/(\d+)$";
    COUNTERS = r"^(?:~|it) has (\w+) or more ([\w+/-]+) counters on it$";
    // «Empower Jace 2», «you may empower Jace X, where X is the number of creatures you control».
    EMPOWER = r"^(?:you may )?empower (?:jace|~) (\w+)(?:, where x is .+)?$";
    // "That creature dives", "If you do, ~ dives", "You may have that creature dive".
    DIVES = r"^(?:if you do, )?(?:you may have )?(.+?) dives?$";
    // Soulbond: "As long as ~ is paired with another creature, both creatures have haste".
    PAIRED = r"^as long as ~ is paired with another creature, (?:both creatures|each of those creatures) (.+)$";
    THIS_CARD = r"\bthis (?:creature|artifact|enchantment|land|permanent|equipment|aura|vehicle|card|token)\b";
}

/// Everything read from a card.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkedText {
    pub offers: Vec<EffectOffer>,
    pub table_rules: Vec<String>,
    /// What it says of the creature it is paired with, if it has Soulbond.
    pub pair_text: Option<String>,
}

/// Reads the faces of a card: `(English name, rules text)`, with the type line of each one
/// (`"Creature — Elf // Land"`).
pub fn linked_text(faces: &[(String, String)], type_line: &str) -> LinkedText {
    let lines: Vec<&str> = type_line.split(" // ").collect();
    let mut out = LinkedText::default();
    for (i, (name, text)) in faces.iter().enumerate() {
        let kind = lines.get(i).or(lines.first()).unwrap_or(&"").to_lowercase();
        let spell = kind.contains("instant") || kind.contains("sorcery");
        let once = kind.contains("dungeon");
        read_face(i as u8, name, text, spell, once, &mut out);
        out.pair_text = out.pair_text.or_else(|| pair_text(text));
    }
    out.offers.retain(EffectOffer::is_sound);
    out.offers.truncate(MAX_OFFERS);
    out
}

/// The lines of a card with Soulbond that speak of its pair, as it says them; its keyword if none
/// does. They are read on both creatures: the abilities in quotes ("each of those creatures has
/// “{2}{U}: Untap this creature.”") are not something the table plays.
fn pair_text(text: &str) -> Option<String> {
    const KEYWORD: &str = "Soulbond";
    let lines: Vec<String> = text.lines().map(without_reminder).collect();
    let has_it = lines
        .iter()
        .flat_map(|l| l.split(','))
        .any(|k| k.trim().eq_ignore_ascii_case(KEYWORD));
    if !has_it {
        return None;
    }
    let of_the_pair: Vec<&str> = lines
        .iter()
        .map(String::as_str)
        .filter(|l| l.contains("paired with"))
        .collect();
    let said = if of_the_pair.is_empty() {
        KEYWORD.to_string()
    } else {
        of_the_pair.join(" ")
    };
    Some(said.chars().take(MAX_OFFER_TEXT).collect())
}

fn read_face(face: u8, name: &str, text: &str, spell: bool, once: bool, out: &mut LinkedText) {
    let whole: Vec<String> = text
        .lines()
        .map(|l| itself(&without_reminder(l), name))
        .collect();
    // The old wording of "until it leaves", in two lines (Oblivion Ring).
    let returns = whole
        .iter()
        .any(|l| regex(&RETURN_OLD).is_some_and(|r| r.is_match(&l.to_lowercase())));
    // What a Class says after "Level 2" is there only when that level is reached: from its menu.
    let mut later = false;
    for line in &whole {
        if regex(&LEVEL).is_some_and(|r| r.is_match(&line.to_lowercase())) {
            later = true;
            continue;
        }
        let (body, mut when) = without_cost(line, spell);
        // The options of a permanent's ability ("Choose one —").
        let option = line.starts_with('•') && !spell;
        if once || option || regex(&CHAPTER).is_some_and(|r| r.is_match(line)) {
            when = OfferWhen::Ability;
        }
        for raw in sentences(&body) {
            // The first sentence carries the trigger ("When it enters, …"); the ones after it
            // are part of the same ability.
            let (sentence, w) = without_trigger(&raw, when);
            when = w;
            if let Some(kind) = table_rule(&sentence, line, when) {
                if !out.table_rules.iter().any(|k| k == kind) {
                    out.table_rules.push(kind.to_string());
                }
            }
            for (does, choose_type) in understand(&sentence, when, line, returns) {
                let offer = EffectOffer {
                    text: raw
                        .replace(ITSELF, name)
                        .chars()
                        .take(MAX_OFFER_TEXT)
                        .collect(),
                    face,
                    when: if later { OfferWhen::Ability } else { when },
                    does,
                    choose_type,
                };
                if !out.offers.iter().any(|o| o.does == offer.does) {
                    out.offers.push(offer);
                }
            }
        }
    }
}

/// The card's own name (whole, or a legendary one's before the comma) and "this creature", as
/// `~`.
pub(super) fn itself(line: &str, name: &str) -> String {
    let mut s = line.replace('’', "'");
    let name = name.trim();
    if subtypes().contains(name) {
        // A Nightmare called Nightmare: only where it can be nothing else.
        s = s.replace(&format!("{name}'s"), "~'s");
    } else if !name.is_empty() {
        s = s.replace(name, ITSELF);
        let short = name
            .split_once(',')
            .or_else(|| name.split_once(" of "))
            .or_else(|| name.split_once(" the "))
            .map(|(short, _)| short.trim());
        // Only at the start or after a space, and never a common word ("The…").
        if let Some(short) = short.filter(|x| x.len() > 3 && !subtypes().contains(*x)) {
            s = s.replace(short, ITSELF);
        }
    }
    let lower = s.to_lowercase();
    let Some(r) = regex(&THIS_CARD) else { return s };
    // The case of the rest is kept: a subtype is told by its capital letter.
    if lower.len() != s.len() {
        return s;
    }
    let mut out = String::new();
    let mut from = 0;
    for m in r.find_iter(&lower) {
        out.push_str(s.get(from..m.start()).unwrap_or_default());
        out.push_str(ITSELF);
        from = m.end();
    }
    out.push_str(s.get(from..).unwrap_or_default());
    out
}

/// Without the ability word or the cost of an activated ability, and when it is offered.
fn without_cost(line: &str, spell: bool) -> (String, OfferWhen) {
    let mut s = line.to_string();
    if let Some(m) = regex(&ABILITY_WORD).and_then(|r| r.find(&s)) {
        s = s[m.end()..].to_string();
    }
    if let Some(m) = regex(&COST).and_then(|r| r.find(&s)) {
        return (s[m.end()..].to_string(), OfferWhen::Ability);
    }
    let when = if spell {
        OfferWhen::Spell
    } else {
        OfferWhen::Enters
    };
    (s, when)
}

/// Without "When it enters, …" (offered when it enters) or another trigger (from its menu).
fn without_trigger(sentence: &str, when: OfferWhen) -> (String, OfferWhen) {
    let lower = sentence.to_lowercase();
    let Some(c) = regex(&TRIGGER).and_then(|r| r.captures(&lower)) else {
        return (sentence.to_string(), when);
    };
    let (Some(all), Some(event)) = (c.get(0), c.get(1)) else {
        return (sentence.to_string(), when);
    };
    let rest = sentence.get(all.end()..).unwrap_or_default().to_string();
    let enters = matches!(event.as_str(), "~ enters" | "~ enters the battlefield")
        || event.as_str().starts_with("~ enters during ");
    (
        rest,
        if enters {
            OfferWhen::Enters
        } else {
            OfferWhen::Ability
        },
    )
}

/// The sentences of a line. A full stop inside quotes does not end one.
pub(super) fn sentences(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut now = String::new();
    let mut quoted = false;
    for c in body.chars() {
        match c {
            '"' | '“' | '”' => {
                quoted = !quoted;
                now.push(c);
            }
            '.' if !quoted => {
                out.push(std::mem::take(&mut now));
            }
            _ => now.push(c),
        }
    }
    out.push(now);
    out.into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Without the abilities in quotes ("and has “{T}: Add {G}.”"): the table does not play them,
/// and the rest of the sentence is still true. `None` if nothing else is left.
fn without_quotes(s: &str) -> String {
    let mut out = String::new();
    let mut quoted = false;
    for c in s.chars() {
        match c {
            '"' | '“' | '”' => quoted = !quoted,
            _ if !quoted => out.push(c),
            _ => {}
        }
    }
    let mut t = out.trim().to_string();
    loop {
        let before = t.len();
        for end in [
            " and has",
            " and have",
            " and gain",
            " and gains",
            " and",
            ",",
        ] {
            if let Some(x) = t.strip_suffix(end) {
                t = x.trim().to_string();
            }
        }
        if t.len() == before {
            return t;
        }
    }
}

type Read = (OfferDoes, bool);

fn understand(sentence: &str, when: OfferWhen, line: &str, returns: bool) -> Vec<Read> {
    let s = without_quotes(sentence);
    let lower = s.to_lowercase();
    if let Some(n) = empower(&lower) {
        return vec![(OfferDoes::Empower { n }, false)];
    }
    if let Some(h) = hold(&lower, returns) {
        return vec![(h, false)];
    }
    if let Some(r) = equal_to_count(&s) {
        return vec![(r, false)];
    }
    if let Some(r) = dives(&s, line) {
        return vec![r];
    }
    if let Some(r) = to_the_pair(&s) {
        return vec![(r, false)];
    }
    let mut out = Vec::new();
    if let Some(r) = effect(&s, when) {
        out.extend(r);
    } else if let Some(r) = attached_bonus(&s, line) {
        out.push(r);
    }
    out
}

/// How much «empower Jace» is, in lower case; `Some(None)` = an X that the player counts.
pub(super) fn empower(s: &str) -> Option<Option<u32>> {
    let n = regex(&EMPOWER)?.captures(s)?.get(1)?.as_str();
    match n {
        "x" => Some(None),
        n => n.parse().ok().filter(|n| (1..=100).contains(n)).map(Some),
    }
}

/// "Exile target creature an opponent controls until ~ leaves the battlefield", "Gain control
/// of target artifact for as long as you control ~".
fn hold(s: &str, returns: bool) -> Option<OfferDoes> {
    if regex(&EXILE)?.is_match(s) || (returns && regex(&EXILE_OLD)?.is_match(s)) {
        return Some(OfferDoes::Hold {
            kind: HoldKind::Exile,
            lasts: Lasts::WhileSource,
        });
    }
    if regex(&CONTROL_AURA)?.is_match(s) {
        return Some(OfferDoes::Hold {
            kind: HoldKind::Control,
            lasts: Lasts::WhileSource,
        });
    }
    let (body, lasts) = duration(s)?;
    let lasts = lasts?;
    regex(&CONTROL)?.is_match(&body).then_some(OfferDoes::Hold {
        kind: HoldKind::Control,
        lasts,
    })
}

/// "That creature dives" (Nauctis): it can't be blocked until it deals combat damage while
/// attacking. Who dives is understood; what has to happen first ("If you do") is up to whoever
/// takes the offer.
fn dives(s: &str, line: &str) -> Option<Read> {
    let lower = s.to_lowercase();
    let who = regex(&DIVES)?.captures(&lower)?.get(1)?;
    let subject = s.get(who.range())?;
    let gives = Gives {
        traits: vec![Trait::Diving.canonical()],
        ..Gives::default()
    };
    let lasts = Lasts::CombatDamage;
    let chosen = [
        "target ",
        "up to ",
        "another target ",
        "that creature",
        "those creatures",
    ];
    if chosen.iter().any(|x| who.as_str().starts_with(x)) {
        return Some((OfferDoes::Chosen { gives, lasts }, false));
    }
    let (to, choose_type) = match who.as_str() {
        ITSELF => (Targets::Source, false),
        // "When ~ enters, it dives": of another trigger, "it" may be anyone.
        "it" if line.to_lowercase().starts_with("when ~ ")
            || line.to_lowercase().starts_with("whenever ~ ") =>
        {
            (Targets::Source, false)
        }
        "equipped creature" | "enchanted creature" => (Targets::AttachedTo, false),
        _ => {
            let (filter, choose_type) = group(subject)?;
            let except = Vec::new();
            (Targets::Group { filter, except }, choose_type)
        }
    };
    let snapshot = matches!(to, Targets::Group { .. });
    Some((
        OfferDoes::Effect {
            gives,
            to,
            lasts,
            condition: None,
            snapshot,
        },
        choose_type,
    ))
}

/// "As long as ~ is paired with another creature, each of those creatures gets +2/+2": it comes
/// with the pair (`Action::Pair`), so it is never offered on its own.
fn to_the_pair(s: &str) -> Option<OfferDoes> {
    let lower = s.to_lowercase();
    let what = regex(&PAIRED)?.captures(&lower)?.get(1)?;
    let (gives, _) = predicate_gives(s.get(what.range())?, None)?;
    Some(OfferDoes::Effect {
        gives,
        to: Targets::Pair,
        lasts: Lasts::WhileSource,
        condition: None,
        snapshot: false,
    })
}

/// "~'s power and toughness are each equal to the number of creatures you control."
fn equal_to_count(s: &str) -> Option<OfferDoes> {
    let lower = s.to_lowercase();
    let c = regex(&EQUAL)?.captures(&lower)?;
    let m = c.get(1)?;
    let n = Amount::Per {
        each: 1,
        plus: 0,
        count: count(s.get(m.range())?)?,
    };
    Some(OfferDoes::Effect {
        gives: Gives {
            base: Some((n.clone(), n)),
            ..Gives::default()
        },
        to: Targets::Source,
        lasts: Lasts::WhileSource,
        condition: None,
        snapshot: false,
    })
}

/// How long, and the sentence without it. `Some((_, None))`: it says nothing; `None`: it says
/// something that is not understood.
fn duration(s: &str) -> Option<(String, Option<Lasts>)> {
    const KNOWN: [(&str, Lasts); 8] = [
        ("until end of turn", Lasts::EndOfTurn),
        ("this turn", Lasts::EndOfTurn),
        (
            "for as long as ~ remains on the battlefield",
            Lasts::WhileSource,
        ),
        ("until ~ leaves the battlefield", Lasts::WhileSource),
        ("for as long as you control ~", Lasts::WhileControlled),
        ("for as long as ~ remains tapped", Lasts::WhileSourceTapped),
        (
            "for as long as you control ~ and ~ remains tapped",
            Lasts::WhileSourceTapped,
        ),
        // The player is put on applying it: whoever does.
        (
            "until your next turn",
            Lasts::UntilTurnOf {
                player: table_engine::PlayerId(0),
            },
        ),
    ];
    let lower = s.to_lowercase();
    // "Until the end of your next turn" is longer than what the table knows how to count.
    if lower.contains("until the end of your next turn") {
        return None;
    }
    for (text, lasts) in KNOWN {
        if let Some(rest) = lower.strip_prefix(text) {
            let rest = rest.strip_prefix(',').unwrap_or(rest);
            return Some((
                s.get(s.len() - rest.len()..)?.trim().to_string(),
                Some(lasts),
            ));
        }
        if let Some(i) = lower.find(&format!(" {text}")) {
            let after = lower.get(i + 1 + text.len()..)?;
            // "…until end of turn, where X is…": what follows is put back.
            if after.is_empty() || after.starts_with(',') {
                return Some((
                    format!("{}{}", s.get(..i)?, s.get(i + 1 + text.len()..)?),
                    Some(lasts),
                ));
            }
            return None;
        }
    }
    if lower.contains("until ") || lower.contains("for as long as") {
        return None;
    }
    Some((s.to_string(), None))
}

/// "As long as…" and "During your turn", before or after. `None`: not understood.
fn condition(s: &str) -> Option<(String, Option<Condition>)> {
    let lower = s.to_lowercase();
    if let Some(rest) = lower.strip_prefix("during your turn, ") {
        return Some((
            s.get(s.len() - rest.len()..)?.to_string(),
            Some(Condition::MyTurn),
        ));
    }
    if let Some(rest) = lower.strip_prefix("as long as ") {
        let (c, _) = rest.split_once(", ")?;
        let at = "as long as ".len();
        let c = known_condition(s.get(at..at + c.len())?)?;
        let rest = s.get(at + rest.find(", ")? + 2..)?;
        return Some((rest.to_string(), Some(c)));
    }
    if let Some(i) = lower.find(" as long as ") {
        let c = known_condition(s.get(i + " as long as ".len()..)?)?;
        return Some((s.get(..i)?.to_string(), Some(c)));
    }
    if lower.contains(" if ") || lower.contains(" unless ") || lower.starts_with("if ") {
        return None;
    }
    Some((s.to_string(), None))
}

fn known_condition(s: &str) -> Option<Condition> {
    let lower = s.trim().to_lowercase();
    match lower.as_str() {
        "it's your turn" => return Some(Condition::MyTurn),
        "~ is tapped" | "it's tapped" => return Some(Condition::SourceTapped),
        "~ is untapped" | "it's untapped" => return Some(Condition::SourceUntapped),
        "you have the city's blessing" => return Some(Condition::Blessing),
        "you're the monarch" | "you are the monarch" => return Some(Condition::Monarch),
        "you control your commander" => return Some(Condition::CommanderInPlay),
        _ => {}
    }
    if let Some(c) = regex(&COUNTERS)?.captures(&lower) {
        return Some(Condition::SourceCounters {
            kind: c.get(2)?.as_str().to_string(),
            n: number(c.get(1)?.as_str())?,
        });
    }
    let c = regex(&AT_LEAST)?.captures(&lower)?;
    let word = c.get(1)?.as_str();
    let n = number(word)?;
    let what = c.get(2)?;
    let (mut filter, choose) = group(&format!("{} you control", s.trim().get(what.range())?))?;
    if choose {
        return None;
    }
    filter.other |= word == "another";
    Some(Condition::AtLeast { n, filter })
}

fn number(word: &str) -> Option<u32> {
    const WORDS: [&str; 10] = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    if matches!(word, "a" | "an" | "another") {
        return Some(1);
    }
    match WORDS.iter().position(|w| *w == word) {
        Some(i) => Some(i as u32 + 1),
        None => word.parse().ok(),
    }
}

/// A sentence that gives something: subject, what it gets, how long and on what condition. Two
/// if it speaks of two ("this creature gets +2/+2 and creatures you control have vigilance").
fn effect(s: &str, when: OfferWhen) -> Option<Vec<Read>> {
    let (s, x) = where_x(s)?;
    // «…can attack this turn as though it didn't have defender».
    let (now, always) = (" can attack this turn as ", " can attack as ");
    let s = if s.contains(now) {
        format!("{} this turn", s.replacen(now, always, 1))
    } else {
        s
    };
    let (s, lasts) = duration(&s)?;
    let (s, condition) = condition(&s)?;
    let one = |s: &str| single(s, when, x.as_ref(), lasts, condition.clone());
    if let Some(r) = one(&s) {
        return Some(vec![r]);
    }
    s.match_indices(" and ").find_map(|(i, sep)| {
        let (a, b) = (s.get(..i)?, s.get(i + sep.len()..)?);
        Some(vec![one(a)?, one(b)?])
    })
}

/// One subject and what it gets.
fn single(
    s: &str,
    when: OfferWhen,
    x: Option<&Count>,
    lasts: Option<Lasts>,
    condition: Option<Condition>,
) -> Option<Read> {
    let (subject, verb_at) = split_subject(s)?;
    let predicate = s.get(verb_at..)?.trim();
    let (gives, next_untap) = predicate_gives(predicate, x)?;
    let lower = subject.to_lowercase();
    let lasts = if next_untap {
        Some(Lasts::NextUntap)
    } else {
        lasts
    };

    // Chosen at that moment.
    let chosen = [
        "target ",
        "up to ",
        "another target ",
        "that creature",
        "those creatures",
    ]
    .iter()
    .any(|x| lower.starts_with(x))
        // "Tap target permanent. It doesn't untap…": only this can be said of an "it" that is
        // in another sentence.
        || (next_untap && matches!(lower.as_str(), "it" | "they"));
    if chosen {
        // Conditions of what is chosen are not kept.
        if condition.is_some() {
            return None;
        }
        return Some((
            OfferDoes::Chosen {
                gives,
                lasts: lasts?,
            },
            false,
        ));
    }
    let (to, choose_type) = match lower.as_str() {
        ITSELF => (Targets::Source, false),
        "equipped creature"
        | "enchanted creature"
        | "enchanted permanent"
        | "enchanted land"
        | "enchanted artifact"
        | "fortified land" => (Targets::AttachedTo, false),
        _ => {
            let (filter, choose_type) = group(subject)?;
            (
                Targets::Group {
                    filter,
                    except: Vec::new(),
                },
                choose_type,
            )
        }
    };
    // What a spell or an ability does reaches who is there at that moment; what a permanent
    // says of the present, whoever is there at each moment.
    let snapshot = lasts.is_some() && matches!(to, Targets::Group { .. });
    if lasts.is_none() && when != OfferWhen::Enters {
        return None;
    }
    if next_untap {
        return None;
    }
    Some((
        OfferDoes::Effect {
            gives,
            to,
            lasts: lasts.unwrap_or(Lasts::WhileSource),
            condition,
            snapshot,
        },
        choose_type,
    ))
}

/// The "+N/+N" of an Aura or Equipment whose sentence says something else that is not
/// understood ("and has all names…"): the number is still offered.
fn attached_bonus(s: &str, line: &str) -> Option<Read> {
    let lower = s.to_lowercase();
    if !(lower.starts_with("equipped creature") || lower.starts_with("enchanted creature")) {
        return None;
    }
    let (p, t) = super::setup::flat_bonus(line)?;
    Some((
        OfferDoes::Effect {
            gives: Gives {
                power: Some(Amount::fixed(p)),
                toughness: Some(Amount::fixed(t)),
                ..Gives::default()
            },
            to: Targets::AttachedTo,
            lasts: Lasts::WhileSource,
            condition: None,
            snapshot: false,
        },
        false,
    ))
}

/// "…, where X is the number of creatures you control": the sentence without it and what is
/// counted.
fn where_x(s: &str) -> Option<(String, Option<Count>)> {
    let lower = s.to_lowercase();
    if !lower.contains("where x is") {
        return Some((s.to_string(), None));
    }
    let c = regex(&WHERE_X)?.captures(&lower)?;
    let head = s.get(c.get(1)?.range())?.to_string();
    let count = count(s.get(c.get(2)?.range())?)?;
    Some((head, Some(count)))
}

const VERBS: [&str; 19] = [
    "is", "are", "gets", "get", "has", "have", "gains", "gain", "loses", "lose", "can't", "don't",
    "doesn't", "becomes", "become", "each", "assigns", "assign", "can",
];

/// What a creature does or can do in combat, after the verb and said of one.
const IN_COMBAT: [(&str, &str); 4] = [
    (
        "combat damage equal to its toughness rather than its power",
        "Damage by toughness",
    ),
    (
        "attack as though it didn't have defender",
        "Attacks despite defender",
    ),
    (
        "block an additional creature each combat",
        "Blocks an additional creature",
    ),
    ("block any number of creatures", "Blocks any number"),
];

/// Where the verb starts: the subject is what goes before.
fn split_subject(s: &str) -> Option<(&str, usize)> {
    let mut at = 0;
    for word in s.split(' ') {
        if at > 0 && VERBS.contains(&word.to_lowercase().as_str()) {
            // "Dwarves you control each get": the "each" is nothing.
            return Some((s.get(..at)?.trim(), at));
        }
        at += word.len() + 1;
    }
    None
}

/// What the predicate gives, and whether it is only about the next untap step.
fn predicate_gives(s: &str, x: Option<&Count>) -> Option<(Gives, bool)> {
    let mut g = Gives::default();
    let mut next_untap = false;
    for clause in clauses(s) {
        let (verb, rest) = clause.split_once(' ')?;
        let rest = rest.trim();
        match verb.to_lowercase().as_str() {
            "get" | "gets" => {
                let (p, t) = bonus(rest, x)?;
                g.power = Some(p);
                g.toughness = Some(t);
            }
            "have" | "has" | "gain" | "gains" => {
                let lower = rest.to_lowercase();
                if let Some(c) = regex(&BASE)?.captures(&lower) {
                    g.base = Some((
                        Amount::fixed(c.get(1)?.as_str().parse().ok()?),
                        Amount::fixed(c.get(2)?.as_str().parse().ok()?),
                    ));
                } else {
                    g.traits.extend(keywords(rest)?);
                }
            }
            // "…is a green Elk creature with base power and toughness 3/3": what it is called is
            // not kept; its numbers are.
            "is" | "are" | "become" | "becomes" => {
                let lower = rest.to_lowercase();
                let c = regex(&BECOMES)?.captures(&lower)?;
                g.base = Some((
                    Amount::fixed(c.get(1)?.as_str().parse().ok()?),
                    Amount::fixed(c.get(2)?.as_str().parse().ok()?),
                ));
            }
            "lose" | "loses" => {
                if rest.to_lowercase() != "all abilities" {
                    return None;
                }
                g.loses_abilities = true;
            }
            "can't" => {
                let t = match rest.to_lowercase().as_str() {
                    "be blocked" => vec!["Can't be blocked"],
                    "block" => vec!["Can't block"],
                    "attack" => vec!["Can't attack"],
                    "attack or block" => vec!["Can't attack", "Can't block"],
                    "be blocked by more than one creature" => vec!["Blocked by one at most"],
                    _ => return None,
                };
                g.traits.extend(t.into_iter().map(str::to_string));
            }
            "assign" | "assigns" | "can" => {
                let said = rest
                    .to_lowercase()
                    .replace("their ", "its ")
                    .replace("they ", "it ");
                let (_, mark) = IN_COMBAT.iter().find(|(text, _)| said == *text)?;
                g.traits.push((*mark).to_string());
            }
            "don't" | "doesn't" => {
                let r = rest.to_lowercase();
                let step = r.strip_prefix("untap during ")?;
                next_untap =
                    step.ends_with("next untap step") || step.ends_with("next untap steps");
                if !(step.ends_with("untap step") || step.ends_with("untap steps")) {
                    return None;
                }
                g.no_untap = true;
            }
            _ => return None,
        }
    }
    (!g.is_empty()).then_some((g, next_untap))
}

/// The clauses of a predicate: cut at the "and" (or comma) that a verb follows.
fn clauses(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    for (i, _) in s.match_indices(' ') {
        let rest = s.get(i + 1..).unwrap_or_default();
        let next = rest.strip_prefix("and ").unwrap_or(rest);
        let word = next.split(' ').next().unwrap_or_default().to_lowercase();
        let after_and = next.len() != rest.len();
        let after_comma = s.get(..i).is_some_and(|b| b.ends_with(','));
        if (after_and || after_comma) && VERBS.contains(&word.as_str()) && i > from {
            out.push(s.get(from..i).unwrap_or_default().trim_end_matches(','));
            from = i + 1 + (rest.len() - next.len());
        }
    }
    out.push(s.get(from..).unwrap_or_default().trim_end_matches(','));
    out
}

/// "+1/+1", "+1/+0 for each artifact you control", "+X/+X" (with what X is).
fn bonus(s: &str, x: Option<&Count>) -> Option<(Amount, Amount)> {
    let lower = s.to_lowercase();
    let (numbers, counted) = match regex(&PER)?.captures(&lower) {
        Some(c) => (
            c.get(1)?.as_str().to_string(),
            Some(count(s.get(c.get(2)?.range())?)?),
        ),
        None => (lower, None),
    };
    let c = regex(&SIGNED)?.captures(&numbers)?;
    let one = |sign: usize, n: usize| -> Option<Amount> {
        let sign = if c.get(sign)?.as_str() == "-" { -1 } else { 1 };
        let n = c.get(n)?.as_str();
        let per = |each: i32, count: &Count| Amount::Per {
            each,
            plus: 0,
            count: count.clone(),
        };
        if n == "x" {
            return x.map(|count| per(sign, count));
        }
        let n: i32 = n.parse::<i32>().ok()? * sign;
        Some(match &counted {
            Some(count) if n != 0 => per(n, count),
            _ => Amount::fixed(n),
        })
    };
    Some((one(1, 2)?, one(3, 4)?))
}

/// "flying, first strike, and lifelink": all of them known, or nothing.
fn keywords(s: &str) -> Option<Vec<String>> {
    // «protection from red and from blue».
    let mut s = s.to_string();
    for k in ["protection", "hexproof"] {
        if s.to_lowercase().contains(&format!("{k} from ")) {
            s = s.replace(" and from ", &format!(", {k} from "));
        }
    }
    s.split(',')
        .flat_map(|p| p.split(" and "))
        .map(|p| p.trim().trim_start_matches("and ").trim())
        .filter(|p| !p.is_empty())
        .map(|p| {
            if let Some(t) = Trait::parse(p) {
                return Some(t.canonical());
            }
            if let Some(k) = KEYWORDS.iter().find(|k| k.eq_ignore_ascii_case(p)) {
                return Some((*k).to_string());
            }
            // «ward {2}», «hexproof from black».
            let lower = p.to_lowercase();
            if lower.starts_with("ward {") || lower.starts_with("hexproof from ") {
                let mut c = p.chars();
                let first = c.next()?.to_uppercase().to_string();
                return Some(first + c.as_str()).filter(|t| t.chars().count() <= 29);
            }
            None
        })
        .collect()
}

/// "artifact you control", "card in your hand", "creature card in your graveyard", "charge
/// counter on ~".
fn count(s: &str) -> Option<Count> {
    let s = s.trim();
    let lower = s.to_lowercase();
    match lower.as_str() {
        "card in your hand" | "cards in your hand" => {
            return Some(Count::Hand { whose: Whose::Mine })
        }
        "card in your opponents' hands" | "cards in your opponents' hands" => {
            return Some(Count::Hand {
                whose: Whose::Opponents,
            })
        }
        _ => {}
    }
    for end in [
        " counter on ~",
        " counters on ~",
        " counter on it",
        " counters on it",
    ] {
        if let Some(kind) = lower.strip_suffix(end) {
            let kind = kind.trim();
            return (!kind.contains(' ')).then(|| Count::Counters { kind: kind.into() });
        }
    }
    for (end, whose) in [
        ("in your graveyard", Whose::Mine),
        ("in all graveyards", Whose::All),
        ("in your opponents' graveyards", Whose::Opponents),
    ] {
        let Some(head) = lower.strip_suffix(end) else {
            continue;
        };
        let head = s.get(..head.len())?.trim();
        let head = head
            .strip_suffix("cards")
            .or_else(|| head.strip_suffix("card"))?
            .trim();
        let mut filter = CardFilter {
            whose,
            ..CardFilter::default()
        };
        for w in head.split(' ').filter(|w| !w.is_empty()) {
            adjective(w, &mut filter)?;
        }
        return Some(Count::Cards {
            zone: Zone::Graveyard,
            filter,
        });
    }
    // «each other Sliver on the battlefield».
    let there = lower
        .strip_suffix(" on the battlefield")
        .map_or(Some(s), |x| s.get(..x.len()))?;
    let (filter, choose) = group(there)?;
    (!choose).then_some(Count::Cards {
        zone: Zone::Battlefield,
        filter,
    })
}

/// A group of cards of the battlefield ("Other Elf creatures you control", "Creatures you
/// control of the chosen type"), and whether its creature type has to be chosen.
fn group(s: &str) -> Option<(CardFilter, bool)> {
    let mut f = CardFilter {
        whose: Whose::All,
        ..CardFilter::default()
    };
    let mut choose = false;
    let mut s = s.trim().to_string();
    // «Skeletons you control and other Zombies you control».
    let twice = " you control and ";
    if s.to_lowercase().contains(twice) && s.to_lowercase().ends_with(" you control") {
        s = s.replacen(twice, " and ", 1);
    }
    for (text, whose) in [
        (" your opponents control", Whose::Opponents),
        (" an opponent controls", Whose::Opponents),
        (" opponents control", Whose::Opponents),
        (" you control", Whose::Mine),
    ] {
        let lower = s.to_lowercase();
        if let Some(i) = lower.find(text) {
            f.whose = whose;
            s = format!("{}{}", s.get(..i)?, s.get(i + text.len()..)?);
            break;
        }
    }
    let lower = s.to_lowercase();
    if let Some(i) = lower.find(" of the chosen type") {
        choose = true;
        s = format!(
            "{}{}",
            s.get(..i)?,
            s.get(i + " of the chosen type".len()..)?
        );
    }
    let lower = s.to_lowercase();
    if let Some(i) = lower.find(" with ") {
        with(lower.get(i + 6..)?.trim(), &mut f)?;
        s = s.get(..i)?.to_string();
    }
    let words: Vec<&str> = s.split(' ').filter(|w| !w.is_empty()).collect();
    if words.is_empty() || words.len() > 7 {
        return None;
    }
    // «Fungus and Saproling»: any of them.
    if let Some(i) = words
        .iter()
        .position(|w| matches!(*w, "and" | "or" | "and/or"))
    {
        let (a, b) = (words.get(..i)?, words.get(i + 1..)?);
        let skip = |w: &&&str| matches!(w.to_lowercase().as_str(), "each" | "all" | "other");
        f.other |= a.iter().any(|w| w.eq_ignore_ascii_case("other"));
        f.other |= b.iter().any(|w| w.eq_ignore_ascii_case("other"));
        let first: Vec<&&str> = a.iter().filter(|w| !skip(w)).collect();
        let second: Vec<&&str> = b.iter().filter(|w| !skip(w)).collect();
        let ([x], [y, tail @ ..]) = (first.as_slice(), second.as_slice()) else {
            return None;
        };
        f.any_type = vec![type_of(x)?, type_of(y)?];
        for w in tail {
            adjective(w, &mut f)?;
        }
        return Some((f, choose));
    }
    for w in words {
        adjective(w, &mut f)?;
    }
    // Something has to say what they are ("each", "other" alone is nothing).
    let says = !f.types.is_empty()
        || f.token.is_some()
        || f.commander
        || !f.not_types.is_empty()
        || s.to_lowercase().contains("permanent");
    says.then_some((f, choose))
}

/// "with defender", "with power 3 or greater", "with a counter on it".
fn with(s: &str, f: &mut CardFilter) -> Option<()> {
    if let Some(c) = regex(&POWER)?.captures(s) {
        let what = c.get(1)?.as_str();
        let n = c.get(2)?.as_str().parse().ok()?;
        let greater = c.get(3)?.as_str() == "greater";
        if what.contains("power") {
            *(if greater {
                &mut f.min_power
            } else {
                &mut f.max_power
            }) = Some(n);
        }
        if what.contains("toughness") {
            *(if greater {
                &mut f.min_toughness
            } else {
                &mut f.max_toughness
            }) = Some(n);
        }
        f.power_or_toughness = what.contains(" or ");
        return Some(());
    }
    if matches!(
        s,
        "a counter on it"
            | "a counter on them"
            | "counters on them"
            | "one or more counters on them"
    ) {
        f.with_counter = true;
        return Some(());
    }
    f.keyword = Some(Trait::parse(s)?.canonical());
    Some(())
}

/// A word of a group: a type, a colour, "nontoken"… `None` if it is not known.
fn adjective(word: &str, f: &mut CardFilter) -> Option<()> {
    match word.to_lowercase().as_str() {
        "each" | "all" | "every" | "permanent" | "permanents" => {}
        "other" | "another" => f.other = true,
        "nontoken" => f.token = Some(false),
        "token" | "tokens" => f.token = Some(true),
        "legendary" => f.legendary = true,
        "attacking" => f.attacking = true,
        "tapped" => f.tapped = Some(true),
        "untapped" => f.tapped = Some(false),
        "modified" => f.modified = true,
        "diving" => f.keyword = Some(Trait::Diving.canonical()),
        "commander" | "commanders" => f.commander = true,
        "colorless" => f.color = Some('C'),
        "white" => f.color = Some('W'),
        "blue" => f.color = Some('U'),
        "black" => f.color = Some('B'),
        "red" => f.color = Some('R'),
        "green" => f.color = Some('G'),
        w => {
            if let Some(no) = w.strip_prefix("non") {
                let no = no.trim_start_matches('-');
                f.not_types.push(card_type(no).or_else(|| subtype(no))?);
            } else {
                f.types.push(type_of(word)?);
            }
        }
    }
    Some(())
}

fn type_of(word: &str) -> Option<String> {
    card_type(word).or_else(|| subtype(word))
}

fn card_type(word: &str) -> Option<String> {
    let w = word.to_lowercase();
    let w = w.strip_suffix('s').unwrap_or(&w);
    [
        "Artifact",
        "Creature",
        "Enchantment",
        "Land",
        "Planeswalker",
        "Battle",
        "Snow",
        "Basic",
    ]
    .into_iter()
    .find(|t| t.eq_ignore_ascii_case(w))
    .map(str::to_string)
}

/// A known subtype, in singular (`Elves` → `Elf`, `Dwarves` → `Dwarf`, `Merfolk`).
fn subtype(word: &str) -> Option<String> {
    let known = |w: &str| {
        let mut c = w.chars();
        let capital: String = c.next()?.to_uppercase().chain(c).collect();
        subtypes().get(&capital).cloned()
    };
    let w = word.to_lowercase();
    known(&w)
        .or_else(|| known(&format!("{}f", w.strip_suffix("ves")?)))
        .or_else(|| known(&format!("{}fe", w.strip_suffix("ves")?)))
        .or_else(|| known(&format!("{}y", w.strip_suffix("ies")?)))
        .or_else(|| known(w.strip_suffix("es")?))
        .or_else(|| known(w.strip_suffix('s')?))
        .or_else(|| known(&format!("{}man", w.strip_suffix("men")?)))
        .or_else(|| (w == "mice").then(|| "Mouse".to_string()))
}

/// The kind of rule that a sentence of a permanent puts on the table: nobody applies it but the
/// players. Not what it says of itself ("This spell costs {1} less") nor what lasts a turn.
fn table_rule(sentence: &str, line: &str, when: OfferWhen) -> Option<&'static str> {
    // An ability or a spell is done and over; a trigger too.
    if when != OfferWhen::Enters || line.to_lowercase().starts_with("when") {
        return None;
    }
    let s = without_quotes(sentence).to_lowercase();
    if s.contains("this turn")
        || s.contains("until ")
        || s.starts_with(ITSELF)
        || s.starts_with("enchanted ")
        || s.starts_with("equipped ")
        || s.starts_with("this ")
    {
        return None;
    }
    if (s.contains(" cost ") || s.contains(" costs "))
        && (s.contains(" less") || s.contains(" more"))
        && !s.contains("equip")
        && !s.contains("kicker")
    {
        return Some("cost");
    }
    if s.contains("additional land") {
        return Some("landDrop");
    }
    if s.contains("maximum hand size") {
        return Some("handSize");
    }
    let everyone = [
        "players",
        "each player",
        "your opponents",
        "each opponent",
        "opponents",
    ]
    .iter()
    .any(|w| s.starts_with(w));
    if (everyone && s.contains(" can't "))
        || s.contains("creatures can't attack you")
        || s.contains("can't cast spells")
        || s.contains("can't cast more than")
        || s.contains("can't untap more than")
        || s.contains("can't be activated")
        || s.contains("can cast spells only")
        || s.contains("don't cause abilities")
        || (s.contains("no more than") && s.contains(" can "))
        || s.ends_with("without flying can't attack")
        || s.contains("can't win the game")
        || s.contains("can't lose the game")
    {
        return Some("forbids");
    }
    if s.ends_with("enter tapped") || s.ends_with("enter the battlefield tapped") {
        return Some("entersTapped");
    }
    if s.starts_with("if ") && s.contains(" would ") && !s.contains("~ would ") {
        return Some("replaces");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // Texts copied from Scryfall's `oracle_text`.
    fn read(name: &str, kind: &str, text: &str) -> LinkedText {
        linked_text(&[(name.into(), text.into())], kind)
    }

    fn one(name: &str, kind: &str, text: &str) -> EffectOffer {
        let mut o = read(name, kind, text).offers;
        assert_eq!(o.len(), 1, "{name}: {o:?}");
        o.remove(0)
    }

    /// The parts of an effect: what it gives, to whom, until when, condition, snapshot.
    fn effect_of(o: EffectOffer) -> (Gives, Targets, Lasts, Option<Condition>, bool) {
        match o.does {
            OfferDoes::Effect {
                gives,
                to,
                lasts,
                condition,
                snapshot,
            } => (gives, to, lasts, condition, snapshot),
            other => panic!("not an effect: {other:?}"),
        }
    }

    fn filter_of(to: Targets) -> CardFilter {
        match to {
            Targets::Group { filter, .. } => filter,
            other => panic!("not a group: {other:?}"),
        }
    }

    fn plus(p: i32, t: i32) -> (Option<Amount>, Option<Amount>) {
        (Some(Amount::fixed(p)), Some(Amount::fixed(t)))
    }

    fn mine(types: &[&str]) -> CardFilter {
        CardFilter {
            types: types.iter().map(|t| (*t).to_string()).collect(),
            ..CardFilter::default()
        }
    }

    #[test]
    fn a_lord_gives_to_its_living_group() {
        let o = one(
            "Elvish Archdruid",
            "Creature — Elf Druid",
            "Other Elf creatures you control get +1/+1.\n{T}: Add {G} for each Elf you control.",
        );
        assert_eq!(o.when, OfferWhen::Enters);
        let (g, to, lasts, _, snapshot) = effect_of(o);
        assert_eq!((g.power, g.toughness), plus(1, 1));
        assert_eq!((lasts, snapshot), (Lasts::WhileSource, false));
        assert_eq!(
            filter_of(to),
            CardFilter {
                other: true,
                ..mine(&["Elf", "Creature"])
            }
        );
    }

    #[test]
    fn who_dives_is_read_from_every_wording() {
        let diving = |g: &Gives| assert_eq!(g.traits, ["Diving"]);
        for (name, kind, text) in [
            (
                "Diluvian Gyreblade",
                "Artifact — Equipment",
                "When this Equipment enters, attach it to target Merfolk creature you control. That creature dives. (It can't be blocked until it deals combat damage while attacking.)\nWhenever equipped creature deals combat damage to a player, create that many 1/1 blue Merfolk creature tokens.\nEquip {2}",
            ),
            (
                "Tideturner Lyrist",
                "Creature — Merfolk Bard",
                "Flash\nWhen this creature enters during the declare attackers step, you may reselect which player or permanent target attacking creature is attacking. You may have that creature dive. (It can't attack its controller or their permanents. A diving creature can't be blocked until it deals combat damage while attacking.)",
            ),
        ] {
            let o = one(name, kind, text);
            assert_eq!(o.when, OfferWhen::Enters, "{name}");
            let OfferDoes::Chosen { gives, lasts } = o.does else {
                panic!("{name}")
            };
            diving(&gives);
            assert_eq!(lasts, Lasts::CombatDamage);
        }
        let o = one(
            "Seasoned Swordsmer",
            "Creature — Merfolk Knight",
            "At the beginning of combat on your turn, you may tap an untapped Merfolk you control. If you do, this creature dives. (It can't be blocked until it deals combat damage while attacking.)",
        );
        assert_eq!(o.when, OfferWhen::Ability);
        let (g, to, lasts, _, snapshot) = effect_of(o);
        diving(&g);
        assert_eq!(
            (to, lasts, snapshot),
            (Targets::Source, Lasts::CombatDamage, false)
        );
        let (_, to, _, _, snapshot) = effect_of(one("X", "Sorcery", "Merfolk you control dive."));
        assert!(snapshot);
        assert_eq!(filter_of(to).types, ["Merfolk"]);
        assert_eq!(
            effect_of(one("X", "Creature", "When this creature enters, it dives.")).1,
            Targets::Source
        );
        // Of the ones that are diving now.
        let (.., to, lasts, _, _) = effect_of(one(
            "X",
            "Enchantment",
            "Diving creatures you control have hexproof.",
        ));
        assert_eq!(lasts, Lasts::WhileSource);
        assert_eq!(filter_of(to).keyword.as_deref(), Some("Diving"));
        // Someone else's "it" is not known.
        assert!(
            read("X", "Enchantment", "Whenever a creature attacks, it dives.")
                .offers
                .is_empty()
        );
    }

    #[test]
    fn plurals_colors_and_whose() {
        let f = |text: &str| filter_of(effect_of(one("X", "Enchantment", text)).1);
        assert_eq!(f("Other Dwarves you control get +1/+0.").types, ["Dwarf"]);
        assert_eq!(f("Saprolings you control get +2/+2.").types, ["Saproling"]);
        let evincar = f("Other black creatures get +1/+1.");
        assert_eq!((evincar.whose, evincar.color), (Whose::All, Some('B')));
        assert_eq!(
            f("Colorless creatures you control get +2/+2.").color,
            Some('C')
        );
        assert_eq!(
            f("Creatures your opponents control get -2/-2.").whose,
            Whose::Opponents
        );
        assert_eq!(f("Creature tokens get -2/-2.").token, Some(true));
        assert_eq!(
            f("Nontoken creatures you control have haste.").token,
            Some(false)
        );
        let two = f(
            "Skeletons you control and other Zombies you control get +1/+1 and have deathtouch.",
        );
        assert_eq!(two.any_type, ["Skeleton", "Zombie"]);
        assert!(two.other);
        let meek = f(
            "Creatures with power 3 or greater don't untap during their controllers' untap steps.",
        );
        assert_eq!((meek.min_power, meek.whose), (Some(3), Whose::All));
        // Tetsuko Umezawa, Fugitive.
        let small = f("Creatures you control with power or toughness 1 or less can't be blocked.");
        assert_eq!(
            (small.max_power, small.max_toughness, small.whose),
            (Some(1), Some(1), Whose::Mine)
        );
        assert!(small.power_or_toughness);
        let tough = f("Creatures you control with toughness 4 or greater have vigilance.");
        assert_eq!((tough.min_power, tough.min_toughness), (None, Some(4)));
        assert!(!tough.power_or_toughness);
    }

    #[test]
    fn how_a_group_fights() {
        let what = |text: &str| {
            let (g, to, lasts, ..) = effect_of(one("Somebody", "Creature — Dragon", text));
            (g.traits, filter_of(to), lasts)
        };
        // Arcades, the Strategist.
        let (traits, to, lasts) = what("Flying, vigilance\nWhenever a creature you control with defender enters, draw a card.\nEach creature you control with defender assigns combat damage equal to its toughness rather than its power and can attack as though it didn't have defender.");
        assert_eq!(traits, ["Damage by toughness", "Attacks despite defender"]);
        assert_eq!(to.keyword.as_deref(), Some("Defender"));
        assert_eq!((to.whose, lasts), (Whose::Mine, Lasts::WhileSource));
        // High Alert, Doran, Rolling Stones and Wakestone Gargoyle.
        let (traits, ..) =
            what("Creatures you control can attack as though they didn't have defender.");
        assert_eq!(traits, ["Attacks despite defender"]);
        let (traits, to, _) = what(
            "Each creature assigns combat damage equal to its toughness rather than its power.",
        );
        assert_eq!((traits.len(), to.whose), (1, Whose::All));
        let (_, to, _) = what("Wall creatures can attack as though they didn't have defender.");
        assert_eq!(to.types, ["Wall", "Creature"]);
        let (traits, to, lasts) = what("{1}{W}: Creatures you control with defender can attack this turn as though they didn't have defender.");
        assert_eq!(traits, ["Attacks despite defender"]);
        assert_eq!(to.keyword.as_deref(), Some("Defender"));
        assert_eq!(lasts, Lasts::EndOfTurn);
    }

    #[test]
    fn what_an_equipment_gives_follows_it() {
        let (g, to, lasts, ..) = effect_of(one(
            "Behemoth Sledge",
            "Artifact — Equipment",
            "Equipped creature gets +2/+2 and has trample and lifelink.\nEquip {3}",
        ));
        assert_eq!((g.power, g.toughness), plus(2, 2));
        assert_eq!(g.traits, ["Trample", "Lifelink"]);
        assert_eq!((to, lasts), (Targets::AttachedTo, Lasts::WhileSource));
        let sword = effect_of(one(
            "Sword of Fire and Ice",
            "Artifact — Equipment",
            "Equipped creature gets +2/+2 and has protection from red and from blue.",
        ));
        assert_eq!(
            sword.0.traits,
            ["Protection from red", "Protection from blue"]
        );
        // What is not understood does not take the number away.
        let kit = effect_of(one(
            "Spy Kit",
            "Artifact — Equipment",
            "Equipped creature gets +1/+1 and has all names of nonlegendary creature cards in addition to its name.",
        ));
        assert_eq!((kit.0.power, kit.0.toughness), plus(1, 1));
        // The abilities in quotes are left out.
        let umbra = effect_of(one(
            "Snake Umbra",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature gets +1/+1 and has \"Whenever this creature deals damage to an opponent, you may draw a card.\"",
        ));
        assert!(umbra.0.traits.is_empty());
    }

    #[test]
    fn a_spell_or_an_ability_reaches_who_is_there() {
        let o = one(
            "Tower Defense",
            "Instant",
            "Creatures you control get +0/+5 and gain reach until end of turn.",
        );
        assert_eq!(o.when, OfferWhen::Spell);
        let (g, _, lasts, _, snapshot) = effect_of(o);
        assert_eq!(g.traits, ["Reach"]);
        assert_eq!((lasts, snapshot), (Lasts::EndOfTurn, true));
        let o = one(
            "Lathliss, Dragon Queen",
            "Legendary Creature — Dragon",
            "Flying\n{1}{R}: Dragons you control get +1/+0 until end of turn.",
        );
        assert_eq!(o.when, OfferWhen::Ability);
        let hoof = effect_of(one(
            "Craterhoof Behemoth",
            "Creature — Beast",
            "Haste\nWhen this creature enters, creatures you control gain trample and get +X/+X until end of turn, where X is the number of creatures you control.",
        ));
        assert!(matches!(
            hoof.0.power,
            Some(Amount::Per {
                each: 1,
                count: Count::Cards { .. },
                ..
            })
        ));
    }

    #[test]
    fn what_is_counted() {
        let per =
            |text: &str| effect_of(one("Storm-Kiln Artist", "Creature — Dwarf Shaman", text)).0;
        let g = per("Storm-Kiln Artist gets +1/+0 for each artifact you control.");
        assert_eq!(
            g.power,
            Some(Amount::Per {
                each: 1,
                plus: 0,
                count: Count::Cards {
                    zone: Zone::Battlefield,
                    filter: mine(&["Artifact"]),
                },
            })
        );
        assert_eq!(g.toughness, Some(Amount::fixed(0)));
        let tishana = effect_of(one(
            "Tishana, Voice of Thunder",
            "Legendary Creature — Merfolk Shaman",
            "Tishana's power and toughness are each equal to the number of cards in your hand.",
        ));
        let hand = Amount::Per {
            each: 1,
            plus: 0,
            count: Count::Hand { whose: Whose::Mine },
        };
        assert_eq!(tishana.0.base, Some((hand.clone(), hand)));
        // Its name is a creature type.
        let nightmare = one(
            "Nightmare",
            "Creature — Nightmare Horse",
            "Flying\nNightmare's power and toughness are each equal to the number of Swamps you control.",
        );
        assert_eq!(effect_of(nightmare).1, Targets::Source);
    }

    #[test]
    fn conditions() {
        let c = |name: &str, text: &str| effect_of(one(name, "Creature — Merfolk God", text)).3;
        assert_eq!(
            c(
                "Tendershoot Dryad",
                "Saprolings you control get +2/+2 as long as you have the city's blessing."
            ),
            Some(Condition::Blessing)
        );
        assert_eq!(
            c(
                "Dragonlord Ojutai",
                "Dragonlord Ojutai has hexproof as long as it's untapped."
            ),
            Some(Condition::SourceUntapped)
        );
        assert_eq!(
            c(
                "Svyelun of Sea and Sky",
                "Svyelun has indestructible as long as you control at least two other Merfolk."
            ),
            Some(Condition::AtLeast {
                n: 2,
                filter: CardFilter {
                    other: true,
                    ..mine(&["Merfolk"])
                },
            })
        );
        assert_eq!(
            c("Beastmaster Ascension", "As long as this enchantment has seven or more quest counters on it, creatures you control get +5/+5."),
            Some(Condition::SourceCounters {
                kind: "quest".into(),
                n: 7,
            })
        );
        // Two subjects under the same condition.
        let two = read(
            "Thunderfoot Baloth",
            "Creature — Beast",
            "Trample\nLieutenant — As long as you control your commander, this creature gets +2/+2 and other creatures you control get +2/+2 and have trample.",
        );
        assert_eq!(two.offers.len(), 2);
    }

    #[test]
    fn what_a_card_holds() {
        let h = |name: &str, kind: &str, text: &str| match one(name, kind, text).does {
            OfferDoes::Hold { kind, lasts } => (kind, lasts),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            h("Banishing Light", "Enchantment", "When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield."),
            (HoldKind::Exile, Lasts::WhileSource)
        );
        assert_eq!(
            h("Oblivion Ring", "Enchantment", "When this enchantment enters, exile another target nonland permanent.\nWhen this enchantment leaves the battlefield, return the exiled card to the battlefield under its owner's control."),
            (HoldKind::Exile, Lasts::WhileSource)
        );
        assert_eq!(
            h("Pyreswipe Hawk", "Creature — Bird", "Whenever you expend 6, gain control of up to one target artifact for as long as you control this creature."),
            (HoldKind::Control, Lasts::WhileControlled)
        );
        assert_eq!(
            h(
                "Control Magic",
                "Enchantment — Aura",
                "Enchant creature\nYou control enchanted creature."
            ),
            (HoldKind::Control, Lasts::WhileSource)
        );
    }

    #[test]
    fn what_happens_once_is_only_in_the_menu() {
        for (name, kind, text) in [
            ("History of Benalia", "Enchantment — Saga", "III — Knights you control get +2/+1 until end of turn."),
            ("Barbarian Class", "Enchantment — Class", "{2}{R}: Level 3\nCreatures you control have haste."),
            ("Umezawa's Jitte", "Legendary Artifact — Equipment", "Remove a charge counter from Umezawa's Jitte: Choose one —\n• Equipped creature gets +2/+2 until end of turn."),
            ("Lost Mine of Phandelver", "Dungeon", "Fungi Cavern — Target creature gets -4/-0 until your next turn."),
        ] {
            assert_eq!(one(name, kind, text).when, OfferWhen::Ability, "{name}");
        }
    }

    /// Whole or nothing.
    #[test]
    fn what_is_not_understood_offers_nothing() {
        for (name, text) in [
            ("Chromatic Lantern", "Lands you control have \"{T}: Add one mana of any color.\"\n{T}: Add one mana of any color."),
            ("Swords to Plowshares", "Exile target creature. Its controller gains life equal to its power."),
            ("Mirror Box", "Each nontoken creature you control gets +1/+1 for each other creature you control with the same name as that creature."),
            ("Toxic Deluge", "As an additional cost to cast this spell, pay X life.\nAll creatures get -X/-X until end of turn."),
            ("Zhulodok, Void Gorger", "Colorless spells you cast from your hand with mana value 7 or greater have \"Cascade, cascade.\""),
            ("Heliod, Sun-Crowned", "Indestructible\nAs long as your devotion to white is less than five, Heliod isn't a creature."),
            ("Coat of Arms", "Each creature gets +1/+1 for each other creature on the battlefield that shares at least one creature type with it."),
            ("Song of the Dryads", "Enchant permanent\nEnchanted permanent is a colorless Forest land."),
        ] {
            let r = read(name, "Enchantment", text);
            assert_eq!(r.offers, [], "{name}");
        }
    }

    #[test]
    fn rules_of_the_table() {
        let r = |name: &str, text: &str| read(name, "Creature", text).table_rules;
        assert_eq!(
            r(
                "Void Winnower",
                "Your opponents can't cast spells with even mana values."
            ),
            ["forbids"]
        );
        assert_eq!(
            r(
                "Sunscape Familiar",
                "Defender\nGreen spells and blue spells you cast cost {1} less to cast."
            ),
            ["cost"]
        );
        assert_eq!(
            r(
                "Reliquary Tower",
                "You have no maximum hand size.\n{T}: Add {C}."
            ),
            ["handSize"]
        );
        assert_eq!(
            r(
                "Dryad of the Ilysian Grove",
                "You may play an additional land on each of your turns."
            ),
            ["landDrop"]
        );
        assert_eq!(r("Doubling Season", "If an effect would create one or more tokens under your control, it creates twice that many of those tokens instead."), ["replaces"]);
        assert_eq!(
            r(
                "Authority of the Consuls",
                "Creatures your opponents control enter tapped."
            ),
            ["entersTapped"]
        );
        // Of itself, or for a turn: not a rule of the table.
        assert!(r("The Pride of Hull Clade", "This spell costs {X} less to cast, where X is the total toughness of creatures you control.").is_empty());
        assert!(r("Blightsteel Colossus", "If Blightsteel Colossus would be put into a graveyard from anywhere, reveal Blightsteel Colossus and shuffle it into its owner's library instead.").is_empty());
        assert!(r(
            "Abeyance",
            "Until end of turn, target player can't cast instant or sorcery spells."
        )
        .is_empty());
    }

    #[test]
    fn what_soulbond_gives_to_the_pair() {
        const SOULBOND: &str = "Soulbond (You may pair this creature with another unpaired creature when either enters. They remain paired for as long as you control both of them.)\n";
        let of =
            |name: &str, rest: &str| read(name, "Creature — Human", &format!("{SOULBOND}{rest}"));
        let given = |rest: &str| {
            let r = of("Trusted Forcemage", rest);
            assert!(
                r.pair_text
                    .as_deref()
                    .is_some_and(|t| t == rest.trim_end_matches('.')),
                "{rest}"
            );
            assert_eq!(r.offers.len(), 1, "{rest}");
            let (gives, to, lasts, condition, snapshot) = effect_of(r.offers[0].clone());
            assert_eq!(
                (to, lasts, condition, snapshot),
                (Targets::Pair, Lasts::WhileSource, None, false)
            );
            gives
        };
        let g = given("As long as this creature is paired with another creature, each of those creatures gets +4/+4.");
        assert_eq!((g.power, g.toughness), plus(4, 4));
        for (says, keyword) in [
            ("haste", "Haste"),
            ("first strike", "First strike"),
            ("double strike", "Double strike"),
            ("flying", "Flying"),
            ("vigilance", "Vigilance"),
            ("trample", "Trample"),
            ("deathtouch", "Deathtouch"),
            ("reach", "Reach"),
            ("hexproof", "Hexproof"),
            ("lifelink", "Lifelink"),
        ] {
            let g = given(&format!("As long as this creature is paired with another creature, both creatures have {says}."));
            assert_eq!(g.traits.len(), 1);
            assert!(g.traits[0].eq_ignore_ascii_case(keyword), "{:?}", g.traits);
        }
        // An ability in quotes is not linked, but it is read.
        let r = of("Galvanic Alchemist", "As long as this creature is paired with another creature, each of those creatures has \"{2}{U}: Untap this creature.\"");
        assert!(r.offers.is_empty());
        assert!(r.pair_text.unwrap().contains("Untap this creature"));
        // Nor what the table does not know (protection from a creature type).
        let r = of("Diregraf Escort", "As long as this creature is paired with another creature, both creatures have protection from Zombies.");
        assert!(r.offers.is_empty() && r.pair_text.is_some());
        // With the keyword among others, and one that only has a trigger.
        let r = read("Breathkeeper Seraph", "Creature — Angel", "Flying, soulbond (You may pair this creature…)\nAs long as Breathkeeper Seraph is paired with another creature, each of those creatures has \"When this creature dies, you may return it.\"");
        assert!(r.pair_text.is_some());
        let r = of("Donna Noble", "Whenever Donna Noble or a creature it's paired with is dealt damage, Donna Noble deals that much damage to target opponent.");
        assert!(r.offers.is_empty() && r.pair_text.is_some());
        assert_eq!(of("Nobody", "").pair_text.as_deref(), Some("Soulbond"));
        // It speaks of Soulbond, but it does not have it.
        let r = read("Flowering Lumberknot", "Creature — Treefolk", "Flowering Lumberknot can't attack or block unless it's paired with a creature with soulbond.");
        assert!(r.pair_text.is_none() && r.offers.is_empty());
    }
}
