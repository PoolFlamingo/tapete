//! **The loyalty abilities of a planeswalker**, read from its rules text (`CardInfo.loyalty_text`):
//! what each one costs and what the table can do by itself when it is used. Also the ones a card
//! gives to the others ("Planeswalkers you control have "[+2]: …"").
//!
//! 🛑 The same rule as in `linked_text.rs`: a sentence is understood whole or not at all. What an
//! ability does is done in order, so it stops at the first thing that is not understood: from
//! there on it is `by_hand`, in the card's own words. The English text is the one read, always.

use std::sync::LazyLock;

use regex::Regex;
use table_engine::linked::{EffectOffer, OfferDoes, Targets, MAX_OFFER_TEXT};
use table_engine::loyalty::{LoyaltyAbility, LoyaltyStep, LoyaltyText, TokenSpec, MAX_STEPS};

use super::combat_text::without_reminder;
use super::linked_text::{empower, itself, regex, sentences, KEYWORDS};
use crate::scryfall::models::RelatedPart;

/// The most abilities of a card, counting its faces.
const MAX_ABILITIES: usize = 12;

macro_rules! patterns {
    ($($name:ident = $re:literal;)+) => {
        $(static $name: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new($re).ok());)+
    };
}

patterns! {
    // «+2: …», «−X: …», «[−3]: …», «0: …».
    ABILITY = r"^\[?([+-]?)(\d{1,2}|X)\]?: (.+)$";
    GIVES = r#"^planeswalkers you control have (["“].+)$"#;
    DRAW = r"^(?:you )?draw (\w+) cards?$";
    MILL = r"^(?:you )?mill (\w+) cards?$";
    GAIN = r"^(?:you )?gain (\w+) life$";
    LOSE = r"^(?:you )?lose (\w+) life$";
    DRAIN = r"^each opponent loses (\w+) life$";
    DAMAGE = r"^~ deals (\w+) damage to each opponent$";
    COUNTERS = r"^put (\w+) \+1/\+1 counters? on each creature you control$";
    SCRY = r"^scry (\w+)$";
    SURVEIL = r"^surveil (\w+)$";
    // «Create two tapped 2/2 black Zombie creature tokens», «create Voja, a legendary 2/2…».
    CREATURE = r"^(?:You )?[Cc]reate (?:([A-Z].*?), )?(\w+) (legendary )?(\d+)/(\d+) ((?:white|blue|black|red|green|colorless)(?:(?:,? and |, )(?:white|blue|black|red|green))*) ((?:[A-Z][\w'-]* )*)((?:artifact |enchantment |land )*)creature tokens?(?: named ([^\x22“]+?))?(?: with (.+))?$";
    NAMED = r"^(?:You )?[Cc]reate (\w+) colorless ([A-Z][\w'-]*) artifact tokens? named (.+)$";
    SIMPLE = r"^(?:You )?[Cc]reate (\w+) (Treasure|Food|Clue|Map|Blood|Gold|Powerstone|Junk|Incubator) tokens?$";
    EMBLEM = r"^(?:You )?[Gg]et an emblem with .+$";
}

/// Reads the faces of a card: `(English name, rules text)`. `offers` are the linked effects already
/// read from it and `parts` the cards that Scryfall relates to it (its tokens and emblems).
pub fn loyalty_text(
    faces: &[(String, String)],
    offers: &[EffectOffer],
    parts: &[RelatedPart],
) -> Option<LoyaltyText> {
    let mut out = LoyaltyText::default();
    for (i, (name, text)) in faces.iter().enumerate() {
        let face = Face {
            face: i as u8,
            name,
            offers,
            parts,
        };
        for line in text.lines() {
            let line = without_reminder(line).replace('−', "-");
            let line = line.trim();
            if let Some(a) = face.ability(line) {
                out.own.push(a);
                continue;
            }
            // «Planeswalkers you control have "…" and "…"»: each one in its quotes.
            let lower = line.to_lowercase();
            if regex(&GIVES).is_some_and(|r| r.is_match(&lower)) {
                out.given
                    .extend(quoted(line).iter().filter_map(|q| face.ability(q)));
            }
            out.survive_at_zero |= lower.starts_with("planeswalkers you control aren't put into")
                && lower.contains("for having 0 loyalty");
        }
    }
    out.own.truncate(MAX_ABILITIES);
    out.given.truncate(MAX_ABILITIES);
    (!out.is_empty()).then_some(out)
}

/// What goes in quotes, one by one.
fn quoted(line: &str) -> Vec<String> {
    line.split(['"', '“', '”'])
        .skip(1)
        .step_by(2)
        .map(|s| s.trim().to_string())
        .collect()
}

struct Face<'a> {
    face: u8,
    name: &'a str,
    offers: &'a [EffectOffer],
    parts: &'a [RelatedPart],
}

impl Face<'_> {
    fn ability(&self, line: &str) -> Option<LoyaltyAbility> {
        let c = regex(&ABILITY)?.captures(line)?;
        let (sign, n, text) = (c.get(1)?.as_str(), c.get(2)?.as_str(), c.get(3)?.as_str());
        let cost = match (sign, n) {
            ("-", "X") => None,
            (_, "X") => return None,
            ("-", n) => Some(-n.parse::<i32>().ok()?),
            // Without a sign only a 0 is one: «2: …» is something else.
            ("", n) if n != "0" => return None,
            (_, n) => Some(n.parse::<i32>().ok()?),
        };
        let (does, by_hand) = self.steps(text, cost.is_none());
        Some(LoyaltyAbility {
            face: self.face,
            cost,
            text: short(text),
            does,
            by_hand: by_hand.map(|s| short(&s)),
        })
    }

    /// What is understood, in order, and what is left from the first thing that is not.
    fn steps(&self, text: &str, x: bool) -> (Vec<LoyaltyStep>, Option<String>) {
        let mut does: Vec<LoyaltyStep> = Vec::new();
        let all = sentences(text);
        for (i, raw) in all.iter().enumerate() {
            let rest = |from: &str| {
                let mut s = vec![from.to_string()];
                s.extend(all.iter().skip(i + 1).cloned());
                Some(format!("{}.", s.join(". ")))
            };
            // «It has indestructible…»: what the token just created says, already on its card.
            if raw.starts_with("It has ")
                && matches!(does.last(), Some(LoyaltyStep::Token { token, .. }) if token.scryfall_id.is_some())
            {
                continue;
            }
            // Looking at the library is a dialog: nothing can be done by itself after it.
            if ends(&does) || does.len() >= MAX_STEPS {
                return (does, rest(raw));
            }
            if let Some(offer) = self.offer(raw) {
                does.push(offer);
                continue;
            }
            // «Draw a card, then discard a card»: what comes first is done.
            for (k, part) in raw.split(", then ").enumerate() {
                match self.clause(part, x).filter(|_| !ends(&does)) {
                    Some(steps) => does.extend(steps),
                    None => {
                        let from = raw
                            .split(", then ")
                            .skip(k)
                            .collect::<Vec<_>>()
                            .join(", then ");
                        return (does, rest(&from));
                    }
                }
            }
        }
        (does, None)
    }

    /// One thing or several joined with "and", all of them understood.
    fn clause(&self, raw: &str, x: bool) -> Option<Vec<LoyaltyStep>> {
        if let Some(one) = self.one(raw, x) {
            return Some(vec![one]);
        }
        raw.match_indices(" and ").find_map(|(i, sep)| {
            let first = self.one(raw.get(..i)?, x).filter(|s| !is_look(s))?;
            let mut all = vec![first];
            all.extend(self.clause(raw.get(i + sep.len()..)?, x)?);
            Some(all)
        })
    }

    fn one(&self, raw: &str, x: bool) -> Option<LoyaltyStep> {
        let s = itself(raw, self.name)
            .replace("This planeswalker", "~")
            .replace("this planeswalker", "~");
        let s = s.trim();
        let lower = s.to_lowercase();
        let number = |re: &'static LazyLock<Option<Regex>>| {
            let c = regex(re)?.captures(&lower)?;
            amount(c.get(1)?.as_str(), x)
        };
        if let Some(n) = number(&DRAW) {
            return Some(LoyaltyStep::Draw { n });
        }
        if let Some(n) = number(&MILL) {
            return Some(LoyaltyStep::Mill { n });
        }
        if let Some(n) = number(&GAIN) {
            return Some(LoyaltyStep::GainLife { n });
        }
        if let Some(n) = number(&LOSE) {
            return Some(LoyaltyStep::LoseLife { n });
        }
        if let Some(n) = number(&DRAIN).or_else(|| number(&DAMAGE)) {
            return Some(LoyaltyStep::OpponentsLose { n });
        }
        if let Some(n) = number(&COUNTERS) {
            return Some(LoyaltyStep::CountersOnMine { n });
        }
        if let Some(n) = number(&SCRY) {
            return Some(LoyaltyStep::Scry { n });
        }
        if let Some(n) = number(&SURVEIL) {
            return Some(LoyaltyStep::Surveil { n });
        }
        if let Some(n) = empower(&lower) {
            return Some(LoyaltyStep::Empower { n });
        }
        if lower == "take an extra turn after this one" {
            return Some(LoyaltyStep::ExtraTurn);
        }
        self.token(s, x)
    }

    fn token(&self, s: &str, x: bool) -> Option<LoyaltyStep> {
        if let Some(c) = regex(&CREATURE).and_then(|r| r.captures(s)) {
            let get = |i: usize| c.get(i).map(|m| m.as_str().trim()).unwrap_or_default();
            let n = amount(&get(2).to_lowercase(), x)?;
            let subs = get(7);
            let name = [get(1), get(9), subs].into_iter().find(|s| !s.is_empty())?;
            let types: String = get(8)
                .split_whitespace()
                .map(|t| capital(t) + " ")
                .collect();
            let legendary = if get(3).is_empty() { "" } else { "Legendary " };
            let keywords = match get(10) {
                "" => Vec::new(),
                with => abilities(with)?,
            };
            let kind = format!("Token {legendary}{types}Creature — {subs}");
            return Some(LoyaltyStep::Token {
                n,
                token: TokenSpec {
                    scryfall_id: self.part(name, false),
                    name: name.to_string(),
                    kind: kind.trim_end_matches(" — ").to_string(),
                    power: Some(get(4).to_string()),
                    toughness: Some(get(5).to_string()),
                    colors: colors(get(6)),
                    keywords,
                },
            });
        }
        let artifact = |name: &str, subtype: &str, n| LoyaltyStep::Token {
            n,
            token: TokenSpec {
                scryfall_id: self.part(name, false),
                name: name.to_string(),
                kind: format!("Token Artifact — {subtype}"),
                ..TokenSpec::default()
            },
        };
        if let Some(c) = regex(&NAMED).and_then(|r| r.captures(s)) {
            let n = amount(&c.get(1)?.as_str().to_lowercase(), x)?;
            return Some(artifact(c.get(3)?.as_str(), c.get(2)?.as_str(), n));
        }
        if let Some(c) = regex(&SIMPLE).and_then(|r| r.captures(s)) {
            let n = amount(&c.get(1)?.as_str().to_lowercase(), x)?;
            let name = c.get(2)?.as_str();
            return Some(artifact(name, name, n));
        }
        if regex(&EMBLEM).is_some_and(|r| r.is_match(s)) {
            // An emblem is only worth something with its text on it: without its card, by hand.
            let id = self.part("", true)?;
            let name = self.parts.iter().find(|p| p.id == id)?.name.clone();
            return Some(LoyaltyStep::Token {
                n: Some(1),
                token: TokenSpec {
                    name,
                    kind: "Emblem".to_string(),
                    scryfall_id: Some(id),
                    ..TokenSpec::default()
                },
            });
        }
        None
    }

    /// The card of a token with this name (or the emblem), if there is only one: two tokens of the
    /// same name are different ones, and which it is would be a guess.
    fn part(&self, name: &str, emblem: bool) -> Option<String> {
        let mut found = self.parts.iter().filter(|p| {
            let kind = p.type_line.as_deref().unwrap_or_default();
            if emblem {
                kind.starts_with("Emblem")
            } else {
                p.component == "token" && p.name == name && !kind.starts_with("Emblem")
            }
        });
        let one = found.next()?;
        found.next().is_none().then(|| one.id.clone())
    }

    /// «Creatures you control get +1/+1 until end of turn»: a linked effect on a whole group, that
    /// needs nothing chosen.
    fn offer(&self, raw: &str) -> Option<LoyaltyStep> {
        let text = itself(raw, self.name).replace("~", self.name);
        let i = self.offers.iter().position(|o| {
            o.face == self.face
                && !o.choose_type
                && (o.text == text || o.text == raw)
                && matches!(
                    &o.does,
                    OfferDoes::Effect {
                        to: Targets::Group { .. } | Targets::Nobody,
                        ..
                    }
                )
        })?;
        Some(LoyaltyStep::Offer { offer: i as u32 })
    }
}

fn is_look(s: &LoyaltyStep) -> bool {
    matches!(s, LoyaltyStep::Scry { .. } | LoyaltyStep::Surveil { .. })
}

fn ends(does: &[LoyaltyStep]) -> bool {
    does.last().is_some_and(is_look)
}

fn short(s: &str) -> String {
    s.chars().take(MAX_OFFER_TEXT).collect()
}

/// A number as the cards write it; `Some(None)` = the X of the cost, only if it has one.
fn amount(s: &str, x: bool) -> Option<Option<u32>> {
    const WORDS: [&str; 11] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    match s {
        "x" => x.then_some(None),
        "a" | "an" => Some(Some(1)),
        _ => s
            .parse()
            .ok()
            .or_else(|| WORDS.iter().position(|w| *w == s).map(|n| n as u32))
            .filter(|n| (1..=100).contains(n))
            .map(Some),
    }
}

fn colors(s: &str) -> Vec<char> {
    [
        ("white", 'W'),
        ("blue", 'U'),
        ("black", 'B'),
        ("red", 'R'),
        ("green", 'G'),
    ]
    .iter()
    .filter(|(name, _)| s.contains(name))
    .map(|(_, c)| *c)
    .collect()
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// The keywords of a token; what it says in quotes is on its card. `None` if there is anything else
/// ("with power equal to…").
fn abilities(with: &str) -> Option<Vec<String>> {
    let bare: String = with
        .split(['"', '“', '”'])
        .step_by(2)
        .collect::<Vec<_>>()
        .join(" ");
    let mut out = Vec::new();
    for w in bare.split(',').flat_map(|s| s.split(" and ")) {
        let w = w.trim().trim_start_matches("and ").trim();
        if w.is_empty() || w == "and" {
            continue;
        }
        let k = capital(w);
        let known = KEYWORDS.contains(&k.as_str())
            || table_engine::combat::traits::Trait::parse(&k).is_some();
        if !known {
            return None;
        }
        out.push(k);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::super::linked_text::linked_text;
    use super::*;

    fn read(name: &str, text: &str, parts: &[(&str, &str, &str)]) -> LoyaltyText {
        let faces = vec![(name.to_string(), text.to_string())];
        let parts: Vec<RelatedPart> = parts
            .iter()
            .map(|(id, name, kind)| RelatedPart {
                id: id.to_string(),
                component: "token".into(),
                name: name.to_string(),
                type_line: Some(kind.to_string()),
            })
            .collect();
        let offers = linked_text(&faces, "Legendary Planeswalker").offers;
        loyalty_text(&faces, &offers, &parts).unwrap_or_default()
    }

    fn one(text: &str) -> LoyaltyAbility {
        read("Somebody, the Tested", text, &[]).own.remove(0)
    }

    #[test]
    fn empower_jace_is_read_wherever_it_is() {
        use table_engine::linked::OfferWhen;
        let offers = |name: &str, text: &str, kind: &str| {
            linked_text(&[(name.to_string(), text.to_string())], kind)
                .offers
                .into_iter()
                .filter_map(|o| match o.does {
                    OfferDoes::Empower { n } => Some((n, o.when)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let lurker = "When this creature enters, empower Jace 1.\n\
            Planeswalkers you control have \"[+2]: This planeswalker deals 1 damage to each opponent and you gain 1 life.\"";
        assert_eq!(
            offers("Sanctum Lurker", lurker, "Creature — Horror"),
            [(Some(1), OfferWhen::Enters)]
        );
        let reminder = "Empower Jace 6. (Put six loyalty counters on a Jace token you control. If you don't control one, first create a blue Jace planeswalker token with \"[−1]: Surveil 1\" and \"[−3]: Draw a card.\")\nDraw a card.";
        assert_eq!(
            offers("Protege's Awakening", reminder, "Sorcery"),
            [(Some(6), OfferWhen::Spell)]
        );
        for (text, n) in [
            ("{2}{U}, {T}: Empower Jace 2.", Some(2)),
            ("Landfall — Whenever a land you control enters, empower Jace 2.", Some(2)),
            ("III — Empower Jace 3.", Some(3)),
            ("Whenever this creature attacks, empower Jace X, where X is the number of creatures you control.", None),
        ] {
            assert_eq!(offers("Something", text, "Creature"), [(n, OfferWhen::Ability)], "{text}");
        }
        // What it depends on is not known: nothing is offered.
        let echoes = "If excess damage was dealt to that permanent this way, empower Jace X, where X is that excess damage.";
        assert!(offers("Violent Echoes", echoes, "Instant").is_empty());
        // And as the ability of a planeswalker called Jace too.
        let t = read(
            "Jace, Reality Sculptor",
            "+1: Empower Jace X, where X is the number of Islands you control.",
            &[],
        );
        assert_eq!(t.own[0].does, [LoyaltyStep::Empower { n: None }]);
        assert_eq!(t.own[0].by_hand, None);
    }

    #[test]
    fn the_jace_token_knows_its_abilities_without_its_card() {
        let plain = TokenSpec::with_loyalty(TokenSpec::jace().plain(), 2);
        assert_eq!(plain.info.loyalty.as_deref(), Some("2"));
        let printed = read(
            "Jace",
            "−1: Surveil 1. (Look at the top card of your library.)\n−3: Draw a card.",
            &[],
        );
        assert_eq!(plain.info.loyalty_text, Some(printed));
        assert!(TokenSpec::jace().is(&plain));
    }

    #[test]
    fn nahiri_creates_her_soldiers() {
        let t = read(
            "Nahiri, the Lithomancer",
            "+2: Create a 1/1 white Kor Soldier creature token. You may attach an Equipment you control to it.\n\
             −2: You may put an Equipment card from your hand or graveyard onto the battlefield.\n\
             −10: Create a colorless Equipment artifact token named Stoneforged Blade. It has indestructible, \"Equipped creature gets +5/+5 and has double strike,\" and equip {0}.\n\
             Nahiri, the Lithomancer can be your commander.",
            &[
                ("blade", "Stoneforged Blade", "Token Artifact — Equipment"),
                ("kor", "Kor Soldier", "Token Creature — Kor Soldier"),
            ],
        );
        assert_eq!(
            t.own.iter().map(|a| a.cost).collect::<Vec<_>>(),
            [Some(2), Some(-2), Some(-10)]
        );
        let [LoyaltyStep::Token { n: Some(1), token }] = &t.own[0].does[..] else {
            panic!("{:?}", t.own[0]);
        };
        assert_eq!(token.kind, "Token Creature — Kor Soldier");
        assert_eq!(
            (token.power.as_deref(), token.toughness.as_deref()),
            (Some("1"), Some("1"))
        );
        assert_eq!(token.colors, ['W']);
        assert_eq!(token.scryfall_id.as_deref(), Some("kor"));
        assert_eq!(
            t.own[0].by_hand.as_deref(),
            Some("You may attach an Equipment you control to it.")
        );
        // What is not understood is still an ability, with everything by hand.
        assert!(t.own[1].does.is_empty() && t.own[1].by_hand.is_some());
        // «It has…» is on the card of the token.
        assert_eq!((t.own[2].does.len(), &t.own[2].by_hand), (1, &None));
    }

    #[test]
    fn a_creature_gives_an_ability_to_every_planeswalker() {
        let t = read(
            "Sanctum Lurker",
            "When this creature enters, empower Jace 1.\n\
             Planeswalkers you control aren't put into their owners' graveyards for having 0 loyalty.\n\
             Planeswalkers you control have \"[+2]: This planeswalker deals 1 damage to each opponent and you gain 1 life.\"",
            &[],
        );
        assert!(t.own.is_empty() && t.survive_at_zero);
        assert_eq!(t.given.len(), 1);
        assert_eq!(t.given[0].cost, Some(2));
        assert_eq!(
            t.given[0].does,
            [
                LoyaltyStep::OpponentsLose { n: Some(1) },
                LoyaltyStep::GainLife { n: Some(1) }
            ]
        );
        assert_eq!(t.given[0].by_hand, None);
        let t = read(
            "Ichormoon Gauntlet",
            "Planeswalkers you control have \"[0]: Proliferate\" and \"[−12]: Take an extra turn after this one.\"",
            &[],
        );
        assert_eq!(
            t.given.iter().map(|a| a.cost).collect::<Vec<_>>(),
            [Some(0), Some(-12)]
        );
        assert_eq!(t.given[1].does, [LoyaltyStep::ExtraTurn]);
    }

    #[test]
    fn the_jace_token_only_loses_loyalty() {
        let t = read("Jace", "[−1]: Surveil 1.\n[−3]: Draw a card.", &[]);
        assert_eq!(
            t.own.iter().map(|a| a.cost).collect::<Vec<_>>(),
            [Some(-1), Some(-3)]
        );
        assert_eq!(t.own[0].does, [LoyaltyStep::Surveil { n: Some(1) }]);
        assert_eq!(t.own[1].does, [LoyaltyStep::Draw { n: Some(1) }]);
    }

    #[test]
    fn it_stops_at_the_first_thing_it_does_not_understand() {
        let a = one("+1: Draw a card, then discard a card. You gain 2 life.");
        assert_eq!(a.does, [LoyaltyStep::Draw { n: Some(1) }]);
        assert_eq!(
            a.by_hand.as_deref(),
            Some("discard a card. You gain 2 life.")
        );
        // After looking at the library nothing else can be done by itself.
        let a = one("+1: Scry 2, then draw a card.");
        assert_eq!(a.does, [LoyaltyStep::Scry { n: Some(2) }]);
        assert_eq!(a.by_hand.as_deref(), Some("draw a card."));
        // Half a sentence is nothing.
        for text in [
            "+1: Each opponent discards a card and you draw a card.",
            "+1: Draw cards equal to the greatest power among creatures you control.",
            "−6: Create a 6/6 green Wurm creature token for each land you control.",
            "−8: Create X 2/2 white Cat creature tokens, where X is your life total.",
            "+1: You gain 1 life for each creature you control.",
            "+1: Target player draws two cards.",
        ] {
            assert!(one(text).does.is_empty(), "{text}");
        }
    }

    #[test]
    fn the_x_is_only_that_of_the_cost() {
        let a = one("−X: Create X 1/1 colorless Thopter artifact creature tokens with flying.");
        assert_eq!(a.cost, None);
        let [LoyaltyStep::Token { n: None, token }] = &a.does[..] else {
            panic!("{a:?}");
        };
        assert_eq!(token.kind, "Token Artifact Creature — Thopter");
        assert_eq!(token.keywords, ["Flying"]);
        assert!(one("+1: Draw X cards.").does.is_empty());
    }

    #[test]
    fn a_group_effect_is_the_offer_already_read() {
        let a = one("+1: Creatures you control get +1/+0 and gain haste until end of turn.");
        assert_eq!(a.does, [LoyaltyStep::Offer { offer: 0 }]);
    }

    #[test]
    fn two_tokens_of_the_same_name_are_not_guessed() {
        let t = read(
            "Garruk",
            "0: Create a 3/3 green Beast creature token.\n−2: You get an emblem with \"Nothing.\"",
            &[
                ("a", "Beast", "Token Creature — Beast"),
                ("b", "Beast", "Token Creature — Beast"),
                ("e", "Garruk Emblem", "Emblem — Garruk"),
            ],
        );
        let LoyaltyStep::Token { token, .. } = &t.own[0].does[0] else {
            panic!();
        };
        assert_eq!(token.scryfall_id, None);
        let LoyaltyStep::Token { token, .. } = &t.own[1].does[0] else {
            panic!();
        };
        assert_eq!(token.scryfall_id.as_deref(), Some("e"));
    }

    #[test]
    fn a_card_without_loyalty_abilities_has_nothing() {
        let faces = vec![(
            "Llanowar Elves".to_string(),
            "{T}: Add {G}.\n2: Nothing.".to_string(),
        )];
        assert_eq!(loyalty_text(&faces, &[], &[]), None);
    }
}
