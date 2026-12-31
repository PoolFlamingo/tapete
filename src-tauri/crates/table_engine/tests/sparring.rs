//! Sparring with simulated games: a script of plays (one land per round, the spells the
//! mana allows, pass the turn) and the ghost reacting at each intensity.

mod common;

use common::origin;
use table_engine::action::{Destination, DestinationZone, MoveStyle, Position};
use table_engine::format::{Format, Options, Variants};
use table_engine::model::{CardInfo, Game, Pos, SharedZone, Zone, ZoneRef};
use table_engine::setup::{initialize, Config, NewPlayer, TableCard, TableDeck, TableSection};
use table_engine::sparring::cards::by_name;
use table_engine::sparring::threat::{protected, types, weight};
use table_engine::sparring::{react, Decision, Intensity, ReactionKind, SparringReaction};
use table_engine::{Action, CardId, Change, Intent, Log, PlayerId, Rng, UndoMode};

const J: PlayerId = PlayerId(0);
const ROUNDS: u32 = 10;
const GAMES: u64 = 500;

fn card(name: &str, kind: &str, cmc: u16, extra: impl Fn(&mut CardInfo)) -> TableCard {
    let mut o = origin(name, kind, cmc);
    extra(&mut o.info);
    TableCard {
        deck_card: format!("deck-{name}"),
        section: TableSection::Deck,
        origin: o,
    }
}

/// A Commander deck of 99 + commander, with a curve and a bit of everything: rocks and
/// elves (which are not removed), a creature with hexproof and another indestructible.
fn deck() -> TableDeck {
    let mut c = Vec::new();
    // A very strong legendary land, which can be removed.
    c.push(card("Gaea's Cradle", "Legendary Land", 0, |inf| {
        inf.is_legendary = true
    }));
    for i in 0..36 {
        c.push(card(
            &format!("Island {i}"),
            "Basic Land — Island",
            0,
            |_| {},
        ));
    }
    for (k, (cmc, n)) in [(1u16, 4), (2, 8), (3, 7), (4, 5), (5, 4), (6, 2)]
        .into_iter()
        .enumerate()
    {
        for i in 0..n {
            c.push(card(
                &format!("Criatura {k}-{i}"),
                "Creature — Beast",
                cmc,
                |inf| {
                    if i % 3 == 0 {
                        inf.roles = vec!["draw".into()];
                    }
                },
            ));
        }
    }
    for i in 0..3 {
        c.push(card(
            &format!("Elfo {i}"),
            "Creature — Elf Druid",
            1,
            |inf| inf.roles = vec!["ramp".into()],
        ));
        c.push(card(&format!("Roca {i}"), "Artifact", 2, |inf| {
            inf.roles = vec!["ramp".into()]
        }));
    }
    for i in 0..4 {
        c.push(card(&format!("Artefacto {i}"), "Artifact", 2 + i, |_| {}));
        c.push(card(
            &format!("Encantamiento {i}"),
            "Enchantment",
            2 + i,
            |_| {},
        ));
    }
    for i in 0..10 {
        c.push(card(
            &format!("Instantáneo {i}"),
            "Instant",
            1 + i % 3,
            |inf| inf.roles = vec![if i % 2 == 0 { "removal" } else { "draw" }.into()],
        ));
    }
    for i in 0..8 {
        c.push(card(&format!("Conjuro {i}"), "Sorcery", 2 + i % 4, |inf| {
            if i % 4 == 0 {
                inf.roles = vec!["tutor".into()]
            }
        }));
    }
    c.push(card(
        "Planeswalker",
        "Legendary Planeswalker — Jace",
        4,
        |_| {},
    ));
    c.push(card("Invisible", "Creature — Faerie", 3, |inf| {
        inf.keywords = vec!["Hexproof".into()]
    }));
    c.push(card("Eterno", "Creature — God", 4, |inf| {
        inf.keywords = vec!["Indestructible".into()]
    }));
    let mut boss = card("Jefe", "Legendary Creature — Human", 4, |inf| {
        inf.is_commander = true;
        inf.roles = vec!["draw".into()];
    });
    boss.section = TableSection::Commander;
    c.push(boss);
    TableDeck {
        name: "Prueba".into(),
        cards: c,
        playmat: None,
        back: table_engine::model::ImageRef::Generic,
    }
}

fn game(seed: u64) -> Game {
    let variants = Variants::default();
    let config = Config {
        extra_ghosts: None,
        format: Format::Commander,
        options: Options::factory_default(Format::Commander, &variants, 1),
        variants,
        players: vec![NewPlayer {
            name: "Yo".into(),
            color: "#e11d48".into(),
            team: None,
            player_deck: deck(),
        }],
        teams: Vec::new(),
        first: Some(J),
    };
    initialize("p".into(), config, seed, 0).unwrap()
}

fn destination(zone: DestinationZone) -> Destination {
    Destination {
        zone,
        player: Some(J),
        position: match zone {
            DestinationZone::Owned(Zone::Battlefield) => {
                Position::OnBattlefield(Pos::is_new(5_000, 5_000))
            }
            _ => Position::Top,
        },
    }
}

fn move_card(id: CardId, z: DestinationZone, how: Option<MoveStyle>) -> Action {
    Action::Move {
        cards: vec![id],
        to: destination(z),
        how,
    }
}

const STACK: DestinationZone = DestinationZone::Common(SharedZone::Stack);
const BATTLEFIELD: DestinationZone = DestinationZone::Owned(Zone::Battlefield);
const GRAVEYARD: DestinationZone = DestinationZone::Owned(Zone::Graveyard);

struct Harness {
    r: Log,
    random: Rng,
    ghost: Rng,
    reactions: Vec<SparringReaction>,
}

impl Harness {
    fn new_card(seed: u64, intensity: Intensity) -> Self {
        let mut j = Harness {
            r: Log::new_card(game(seed), UndoMode::Unlimited),
            random: Rng::new(seed ^ 0xa5a5),
            ghost: Rng::new(seed.wrapping_mul(31).wrapping_add(7)),
            reactions: Vec::new(),
        };
        j.perform(Action::KeepHand { to_bottom: vec![] });
        j.perform(Action::SparringIntensity { intensity });
        j
    }

    fn p(&self) -> &Game {
        self.r.game()
    }

    /// Makes a play and, if the ghost reacts, resolves it.
    fn perform(&mut self, action: Action) {
        let before = self.p().clone();
        let Ok(h) = self
            .r
            .process(&Intent { actor: J, action }, &mut self.random, 0)
        else {
            return;
        };
        let Some(re) = react(&before, self.r.game(), &h.event, &mut self.ghost) else {
            return;
        };
        check(self.p(), &re);
        self.r
            .from_table(
                Change::Sparring {
                    reaction: re.clone(),
                },
                0,
            )
            .unwrap();
        let choice = (re.kind == ReactionKind::Sacrifice).then(|| {
            self.p()
                .zone(&ZoneRef::from(J, Zone::Battlefield))
                .iter()
                .copied()
                .find(|c| types(&self.p().cards[c].origin.info).creature)
                .unwrap()
        });
        self.r
            .process(
                &Intent {
                    actor: J,
                    action: Action::DecideSparring {
                        reaction: re.id,
                        decision: Decision::Accept,
                        choice,
                    },
                },
                &mut self.random,
                0,
            )
            .unwrap();
        self.reactions.push(re);
    }

    fn within(&self, z: Zone) -> Vec<CardId> {
        self.p().zone(&ZoneRef::from(J, z)).to_vec()
    }

    fn info(&self, id: CardId) -> &CardInfo {
        &self.p().cards[&id].origin.info
    }

    /// Casts a card and, if it is still on the stack, resolves it.
    fn cast(&mut self, id: CardId, how: Option<MoveStyle>) {
        self.perform(move_card(id, STACK, how));
        let stack = ZoneRef::common(SharedZone::Stack);
        if !self.p().zone(&stack).contains(&id) {
            return;
        }
        let t = types(self.info(id));
        self.perform(move_card(
            id,
            if t.instant || t.sorcery {
                GRAVEYARD
            } else {
                BATTLEFIELD
            },
            None,
        ));
    }

    /// A round of the script.
    fn round(&mut self) {
        let round = self.p().turn.round;
        if let Some(t) = self
            .within(Zone::Hand)
            .into_iter()
            .find(|c| self.info(*c).is_land)
        {
            self.perform(move_card(t, BATTLEFIELD, None));
        }
        let mut mana = u32::try_from(
            self.within(Zone::Battlefield)
                .iter()
                .filter(|c| self.info(**c).is_land)
                .count(),
        )
        .unwrap();
        if round >= 4 && mana >= 4 {
            if let Some(&boss) = self.within(Zone::Command).first() {
                self.cast(boss, Some(MoveStyle::Cast));
                mana -= 4;
            }
        }
        let mut hand = self.within(Zone::Hand);
        hand.sort_by_key(|c| std::cmp::Reverse(self.info(*c).cmc()));
        for c in hand {
            let cmc = u32::from(self.info(c).cmc());
            if !self.info(c).is_land && cmc <= mana {
                mana -= cmc;
                self.cast(c, None);
            }
        }
        self.perform(Action::PassTurn);
    }
}

/// The ghost's limits, on each reaction.
fn check(p: &Game, re: &SparringReaction) {
    let f = by_name(&re.card.name).expect("a card from the list");
    assert_eq!(f.kind, re.kind);
    assert!(
        f.can_pay(p.turn.round),
        "{} in round {}",
        f.name,
        p.turn.round
    );
    let battlefield = ZoneRef::from(J, Zone::Battlefield);
    let stack = ZoneRef::common(SharedZone::Stack);
    for id in &re.target {
        let c = &p.cards[id];
        let info = &c.origin.info;
        assert!(
            !types(info).land || weight(info, &c.origin.name, false) > 0.0,
            "among lands, only the strong ones"
        );
        assert!(!c.origin.name.starts_with("Island"), "never a basic one");
        let (z, _) = p.location(*id).expect("is at the table");
        match re.kind {
            ReactionKind::CounterSpell => assert!(z == stack || z == battlefield),
            _ => assert_eq!(z, battlefield, "what it removes is on the battlefield"),
        }
        if matches!(re.kind, ReactionKind::Eliminate | ReactionKind::Bounce) {
            assert!(
                !protected(info, Some(c)) || f.non_targeting,
                "respects hexproof"
            );
            assert!(f.valid_for(info));
        }
    }
    if re.kind == ReactionKind::Sacrifice {
        assert!(re.target.is_empty());
    }
}

fn play(seed: u64, intensity: Intensity) -> Vec<SparringReaction> {
    let mut j = Harness::new_card(seed, intensity);
    for _ in 0..ROUNDS {
        j.round();
    }
    j.reactions
}

struct Summary {
    average: f64,
    spread: [f64; 5],
}

fn summary(intensity: Intensity) -> Summary {
    let mut n = [0u32; 5];
    let mut total = 0u32;
    for s in 0..GAMES {
        for re in play(1_000 + s, intensity) {
            let i = match re.kind {
                ReactionKind::Eliminate => 0,
                ReactionKind::CounterSpell => 1,
                ReactionKind::Wipe => 2,
                ReactionKind::Bounce => 3,
                ReactionKind::Sacrifice => 4,
            };
            n[i] += 1;
            total += 1;
        }
    }
    let t = f64::from(total.max(1));
    Summary {
        average: f64::from(total) / GAMES as f64,
        spread: n.map(|x| f64::from(x) * 100.0 / t),
    }
}

/// The bands of reactions per game (10 rounds) of each intensity.
const BANDS: [(Intensity, f64, f64); 3] = [
    (Intensity::Gentle, 1.0, 3.0),
    (Intensity::Realistic, 2.5, 5.0),
    (Intensity::Ruthless, 4.5, 8.5),
];
const PLAYGROUP: [f64; 5] = [58.0, 19.0, 13.0, 7.0, 3.0];

#[test]
fn each_intensity_stays_in_band_with_playgroup_spread() {
    let everyone: Vec<_> = BANDS.iter().map(|b| (b, summary(b.0))).collect();
    for ((intensity, _, _), r) in &everyone {
        eprintln!(
            "{intensity:?}: {:.2} per game, spread {:?}",
            r.average,
            r.spread.map(|x| (x * 10.0).round() / 10.0)
        );
    }
    for (&(intensity, min, max), r) in everyone {
        assert!(
            (min..=max).contains(&r.average),
            "{intensity:?}: {:.2} reactions per game",
            r.average
        );
        for (k, (actual, target)) in r.spread.iter().zip(PLAYGROUP).enumerate() {
            assert!(
                (actual - target).abs() <= 5.0,
                "{intensity:?}: kind {k} at {actual:.1} % (Playgroup, {target} %)"
            );
        }
    }
}

#[test]
fn off_never_reacts() {
    for s in 0..50 {
        assert!(play(s, Intensity::Off).is_empty());
    }
}

#[test]
fn same_seed_gives_same_reactions() {
    for s in 0..20 {
        assert_eq!(play(s, Intensity::Ruthless), play(s, Intensity::Ruthless));
    }
}

#[test]
fn resolving_a_reaction_then_undo_restores_all() {
    // Until a "Ruthless" game brings a removal.
    for s in 0..200 {
        let mut j = Harness::new_card(s, Intensity::Ruthless);
        for _ in 0..ROUNDS {
            let ya = j.reactions.len();
            j.round();
            let Some(re) = j.reactions.get(ya).cloned() else {
                continue;
            };
            if re.kind != ReactionKind::Eliminate {
                continue;
            }
            // Once resolved, the card is no longer on the battlefield.
            let id = re.target[0];
            let (z, _) = j.p().location(id).unwrap();
            assert_ne!(z, ZoneRef::from(J, Zone::Battlefield));
            // Undoing to before the reaction leaves it as it was.
            j.r.process(
                &Intent {
                    actor: J,
                    action: Action::Undo { until: Some(re.id) },
                },
                &mut j.random,
                0,
            )
            .unwrap();
            assert!(j
                .p()
                .sparring
                .reactions
                .iter()
                .all(|r| r.reaction.id != re.id));
            assert_eq!(
                j.p().location(id).map(|(z, _)| z),
                Some(ZoneRef::from(J, Zone::Battlefield))
            );
            return;
        }
    }
    panic!("no removal in 200 games");
}

/// The reaction of the table is undone and done again like any other play.
#[test]
fn an_undone_reaction_can_be_done_again() {
    for s in 0..200 {
        let mut j = Harness::new_card(s, Intensity::Ruthless);
        for _ in 0..ROUNDS {
            let before = j.reactions.len();
            j.round();
            let Some(re) = j.reactions.get(before).cloned() else {
                continue;
            };
            let ask = |j: &mut Harness, action| {
                j.r.process(&Intent { actor: J, action }, &mut j.random, 0)
            };
            ask(&mut j, Action::Undo { until: Some(re.id) }).unwrap();
            ask(&mut j, Action::Redo).unwrap();
            let last = j.p().sparring.reactions.last().unwrap().reaction.clone();
            assert_eq!(last.id, j.p().seq, "it is named by its new event");
            assert_eq!((last.kind, last.target), (re.kind, re.target));
            return;
        }
    }
    panic!("no reaction in 200 games");
}

#[test]
fn removes_strong_lands_but_never_basics() {
    let mut cradle = 0;
    for s in 0..200 {
        let mut j = Harness::new_card(s, Intensity::Ruthless);
        for _ in 0..ROUNDS {
            j.round();
        }
        for re in &j.reactions {
            for id in &re.target {
                let name = &j.p().cards[id].origin.name;
                assert!(!name.starts_with("Island"));
                if name == "Gaea's Cradle" {
                    cradle += 1;
                }
            }
        }
    }
    assert!(cradle > 0, "Gaea's Cradle was never targeted");
}

/// More ghosts do not bring more reactions: they are only more trackers.
#[test]
fn more_ghosts_do_not_change_reactions() {
    let mut there_was = 0;
    for seed in 0..20 {
        let only = play(seed, Intensity::Realistic);
        let mut j = Harness::new_card(seed, Intensity::Realistic);
        for _ in 0..4 {
            // With separate randomness: adding them must not move the game's.
            j.r.process(
                &Intent {
                    actor: J,
                    action: Action::AddGhost,
                },
                &mut Rng::new(0),
                0,
            )
            .unwrap();
        }
        assert_eq!(j.p().extra_ghosts.len(), 4);
        for _ in 0..ROUNDS {
            j.round();
        }
        // The same ones, except their `id`: it is the event's `seq`, and adding them was one more event.
        let without_id = |v: Vec<SparringReaction>| {
            v.into_iter()
                .map(|r| SparringReaction { id: 0, ..r })
                .collect::<Vec<_>>()
        };
        there_was += only.len();
        assert_eq!(without_id(only), without_id(j.reactions), "seed {seed}");
    }
    assert!(there_was > 0, "without reactions nothing has been checked");
}

#[test]
fn wipes_lose_no_cards_and_damage_wipes_check_toughness() {
    let (mut wipes, mut of_damage) = (0, 0);
    for s in 0..300 {
        let mut j = Harness::new_card(s, Intensity::Ruthless);
        for _ in 0..ROUNDS {
            let ya = j.reactions.len();
            j.round();
            for re in &j.reactions[ya..] {
                if re.kind != ReactionKind::Wipe {
                    continue;
                }
                wipes += 1;
                let f = by_name(&re.card.name).unwrap();
                assert_eq!(
                    re.reason.params.get("damage").cloned(),
                    f.damage.map(|n| n.to_string())
                );
                for id in &re.target {
                    // Once resolved, every card is still at the table (in the graveyard or exile).
                    let (z, _) = j.p().location(*id).expect("the card is still in the game");
                    assert_eq!(
                        z,
                        ZoneRef::from(
                            J,
                            if re.exiles {
                                Zone::Exile
                            } else {
                                Zone::Graveyard
                            }
                        )
                    );
                    if let Some(n) = f.damage {
                        of_damage += 1;
                        let r: i32 = j.info(*id).toughness.as_deref().unwrap().parse().unwrap();
                        assert!(r <= n, "{} does not kill one with toughness {r}", f.name);
                    }
                }
            }
        }
    }
    assert!(
        wipes > 0 && of_damage > 0,
        "{wipes} wipes, {of_damage} of damage"
    );
}

#[test]
fn toughness_of_a_battlefield_card() {
    use table_engine::sparring::threat::toughness;
    let p = game(1);
    let mut c = p
        .cards
        .values()
        .find(|c| c.origin.info.is_creature)
        .unwrap()
        .clone();
    assert_eq!(toughness(&c), Some(2));
    c.counters.insert("+1/+1".into(), 2);
    c.counters.insert("~-0/-1".into(), 1);
    c.counters.insert("carga".into(), 7);
    c.pt.until_end_of_turn = (0, 3);
    assert_eq!(toughness(&c), Some(2 + 2 - 1 + 3));
    c.pt.fixed = Some((1, 1));
    assert_eq!(toughness(&c), Some(1));
    c.pt.fixed = None;
    c.counters.clear();
    c.pt.until_end_of_turn = (0, 0);
    c.origin.info.toughness = Some("*".into());
    assert_eq!(toughness(&c), None, "a * toughness is not known");
    c.origin.info.toughness = Some("1+*".into());
    assert_eq!(toughness(&c), None);
    c.face_down = true;
    assert_eq!(toughness(&c), Some(2), "face down, 2/2");
}
