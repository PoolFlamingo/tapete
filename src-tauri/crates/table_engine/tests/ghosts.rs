//! **The ghosts that fight** (catalogue 18): their curve in whole games, their battlefield (what
//! can be done to a card of theirs), what they block with and what they attack with.

mod common;

use common::*;
use table_engine::action::{
    Action, Change, Destination, DestinationZone, Intent, Position, TokenSource,
};
use table_engine::combat::propose::CombatWarning;
use table_engine::ghosts::{
    self, AttackReason, BlockReason, GhostCreature, GhostRules, GhostsDo, Pressure,
};
use table_engine::linked::{Amount, CardFilter, Gives, HoldKind, Lasts, NewEffect, Targets, Whose};
use table_engine::model::{ArrowKind, Endpoint, Game, Zone, ZoneRef};
use table_engine::setup::{initialize, TableCard, TableSection};
use table_engine::sparring::{Decision, Intensity};
use table_engine::view::view;
use table_engine::{fingerprint, CardId, Log, PlayerId, Rejection, Rng, UndoMode, Viewer};

const ME: PlayerId = PlayerId(0);
const SEAT: PlayerId = PlayerId(200);

struct T {
    r: Log,
    random: Rng,
    t: u64,
}

fn rules(pressure: Pressure) -> GhostRules {
    GhostRules {
        pressure,
        ..GhostRules::default()
    }
}

fn table(pressure: Pressure, extra: u8, seed: u64, mine: Vec<TableCard>) -> T {
    let mut c = config(1);
    c.extra_ghosts = Some(extra);
    c.variants.ghosts = Some(rules(pressure));
    c.players[0].player_deck.cards.extend(mine);
    let game = initialize("g".into(), c, seed, 1_000).unwrap();
    let (r, random) = started_with(game, 1, UndoMode::Unlimited);
    T {
        r,
        random,
        t: 3_000,
    }
}

/// A creature of mine: `name`, body and combat traits.
fn mine(name: &str, p: i32, t: i32, traits: &[&str]) -> TableCard {
    let mut o = origin(name, "Creature — Test", ((p + t) / 2) as u16);
    o.info.power = Some(p.to_string());
    o.info.toughness = Some(t.to_string());
    if !traits.is_empty() {
        o.info.combat_traits = vec![traits.iter().map(|t| (*t).to_string()).collect()];
    }
    TableCard {
        deck_card: format!("deck-{name}"),
        section: TableSection::Deck,
        origin: o,
    }
}

fn theirs(name: &str, p: u8, t: u8, keyword: Option<&str>) -> GhostCreature {
    GhostCreature {
        name: name.into(),
        cost: ((p + t) / 2).clamp(1, 7),
        power: p,
        toughness: t,
        color: Some('G'),
        keyword: keyword.map(Into::into),
        mana: false,
    }
}

impl T {
    fn p(&self) -> &Game {
        self.r.game()
    }

    fn act(&mut self, action: Action) -> Result<Change, Rejection> {
        self.t += 1;
        self.r
            .process(&Intent { actor: ME, action }, &mut self.random, self.t)
            .map(|d| d.event.change)
    }

    fn ok(&mut self, action: Action) -> Change {
        let what = format!("{action:?}");
        self.act(action).unwrap_or_else(|e| panic!("{what}: {e:?}"))
    }

    fn id(&self, name: &str) -> CardId {
        self.p()
            .cards
            .values()
            .find(|c| c.origin.name == name)
            .unwrap_or_else(|| panic!("there is no {name}"))
            .id
    }

    fn move_to(&mut self, id: CardId, zone: Zone, player: Option<PlayerId>) {
        self.ok(Action::Move {
            cards: vec![id],
            to: Destination {
                zone: DestinationZone::Owned(zone),
                player,
                position: Position::Top,
            },
            how: None,
        });
    }

    fn play(&mut self, name: &str) -> CardId {
        let id = self.id(name);
        self.move_to(id, Zone::Battlefield, None);
        id
    }

    /// A ghost's turn that plays exactly that, as an event would say it.
    fn ghost_plays(&mut self, creatures: Vec<GhostCreature>) {
        self.plays_at(SEAT, creatures);
    }

    fn plays_at(&mut self, seat: PlayerId, creatures: Vec<GhostCreature>) {
        let mut p = self.p().clone();
        let b = ghosts::all(&p)
            .filter_map(|(_, g)| g.board.clone())
            .find(|b| b.seat == seat)
            .unwrap();
        let ev = table_engine::Event {
            seq: p.seq + 1,
            actor: table_engine::action::Actor::Player(ME),
            t_ms: self.t,
            change: Change::Action {
                action: Action::PassTurn,
                random: None,
                dealt_damage: Vec::new(),
                ghosts: Some(Box::new(GhostsDo::Turn {
                    turns: vec![ghosts::GhostTurn {
                        seat,
                        out: false,
                        land: true,
                        rocks: 0,
                        spent: 0,
                        hand: b.hand,
                        library: b.library,
                        creatures,
                        tapped: Vec::new(),
                    }],
                    attacks: Vec::new(),
                    clashes: Vec::new(),
                    tapped: Vec::new(),
                })),
            },
        };
        table_engine::apply(&mut p, &ev).unwrap();
        self.r.receive(ev).unwrap();
    }

    /// Until the player's next turn, whatever the ghosts do in between.
    fn pass(&mut self) {
        self.ok(Action::PassTurn);
        if self.p().turn.ghosts.is_some() {
            self.ok(Action::PassTurn);
        }
    }

    /// Who attacks the player now, by name.
    fn attacks(&self) -> Vec<(String, Endpoint, AttackReason)> {
        let step = self.p().turn.ghosts.clone().unwrap_or_default();
        step.attacks
            .iter()
            .map(|a| (self.p().cards[&a.card].origin.name.clone(), a.to, a.why))
            .collect()
    }

    fn proposal(&self) -> table_engine::combat::Fight {
        view(self.p(), Viewer::Player(ME))
            .general
            .combat
            .expect("nobody attacks")
            .fights[0]
            .clone()
    }

    fn confirm(&mut self) {
        let f = self.proposal();
        self.ok(Action::ResolveCombat {
            against: f.defender,
            outcome: f.outcome,
        });
    }

    fn life(&self) -> i32 {
        self.p().player(ME).unwrap().life
    }

    fn attack(&mut self, id: CardId) {
        self.ok(Action::Arrow {
            from: Endpoint::Card(id),
            to: Endpoint::Ghost,
            kind: ArrowKind::Attack,
        });
    }

    fn blocks(&mut self) -> Vec<ghosts::GhostBlock> {
        let Change::Action { ghosts, .. } = self.ok(Action::GhostBlocks {
            ghost: Endpoint::Ghost,
        }) else {
            panic!("not an action");
        };
        match ghosts.map(|g| *g) {
            Some(GhostsDo::Blocks { blocks }) => blocks,
            x => panic!("{x:?}"),
        }
    }

    fn zone(&self, id: CardId) -> ZoneRef {
        self.p().location(id).unwrap().0
    }

    fn board(&self) -> &ghosts::GhostBoard {
        self.p().ghost.as_ref().unwrap().board.as_ref().unwrap()
    }

    fn on_battlefield(&self, seat: PlayerId) -> usize {
        self.p().zone(&ZoneRef::from(seat, Zone::Battlefield)).len()
    }
}

// ── The curve ──

fn do_it(p: &mut Game, random: &mut Rng, action: Action) {
    let i = Intent { actor: ME, action };
    let ev = table_engine::resolve(p, &i, random, 1).unwrap();
    table_engine::apply(p, &ev).unwrap();
}

fn pass(p: &mut Game, random: &mut Rng) {
    do_it(p, random, Action::PassTurn);
}

/// Lands, rocks, creatures on the battlefield and creatures played so far (the dead ones too).
type Curve = (u8, u8, usize, usize);

/// Whole curves without a game of cards in between: only the player passing.
fn lands_by_turn(pressure: Pressure, seed: u64, turns: usize) -> Vec<Curve> {
    curves(pressure, seed, turns, 9)
}

fn curves(pressure: Pressure, seed: u64, turns: usize, many: u8) -> Vec<Curve> {
    let mut c = config(1);
    // Small decks: what is measured is the ghost.
    c.players[0].player_deck.cards.truncate(1);
    c.variants.ghosts = Some(rules(pressure));
    c.extra_ghosts = Some(many - 1);
    let mut p = initialize("g".into(), c, seed, 0).unwrap();
    p.mulligan = None;
    p.turn.number = 1;
    p.turn.round = 1;
    p.options.assists.draw_at_start = false;
    let mut random = Rng::new(1);
    let mut out = Vec::new();
    for _ in 0..turns {
        // Nobody blocks nor counts what they do.
        while p.turn.ghosts.is_some() {
            pass(&mut p, &mut random);
        }
        let round = p.turn.round;
        let before: Vec<u8> = ghosts::all(&p)
            .map(|(_, g)| g.board.as_ref().unwrap().lands)
            .collect();
        pass(&mut p, &mut random);
        for ((_, g), was) in ghosts::all(&p).zip(before) {
            let b = g.board.as_ref().unwrap();
            // The others may have finished it: what it had is gone.
            if ghosts::is_out(&p, g) {
                out.push((b.lands, b.rocks, 0, 0));
                continue;
            }
            assert!(u32::from(b.lands) <= round, "more lands than turns");
            assert!(b.lands - was <= 1, "two lands in a turn");
            let theirs = p.zone(&ZoneRef::from(b.seat, Zone::Battlefield));
            let makes = theirs
                .iter()
                .filter(|id| !p.cards[id].origin.info.mana.is_empty())
                .count();
            // What makes mana the turn it enters is only the rocks.
            assert!(usize::from(b.spent) <= usize::from(b.lands + b.rocks) + makes);
            assert!(b.hand.total() <= 7);
            let died = p.zone(&ZoneRef::from(b.seat, Zone::Graveyard)).len();
            out.push((b.lands, b.rocks, theirs.len(), theirs.len() + died));
        }
    }
    out
}

#[test]
fn lands_never_pass_the_round_and_the_average_is_that_of_a_table() {
    // Nine ghosts per game: enough curves for the average not to move.
    let mean = |pressure: Pressure| {
        let (mut lands, mut creatures, mut n) = (0.0, 0.0, 0.0);
        for seed in 0..150 {
            let turns = lands_by_turn(pressure, seed, 6);
            for (l, _, _, c) in turns.iter().rev().take(9) {
                lands += f64::from(*l);
                creatures += *c as f64;
                n += 1.0;
            }
        }
        (lands / n, creatures / n)
    };
    let gentle = mean(Pressure::Gentle);
    let realistic = mean(Pressure::Realistic);
    let ruthless = mean(Pressure::Ruthless);
    eprintln!("turn 6: gentle {gentle:?}, realistic {realistic:?}, ruthless {ruthless:?}");
    assert!((4.5..6.0).contains(&realistic.0), "{realistic:?}");
    assert!(gentle.1 < realistic.1 && realistic.1 < ruthless.1);
    assert!((1.5..4.0).contains(&realistic.1), "{realistic:?}");
}

#[test]
fn the_same_game_gives_the_same_ghosts_also_after_undoing() {
    assert_eq!(
        lands_by_turn(Pressure::Realistic, 5, 8),
        lands_by_turn(Pressure::Realistic, 5, 8)
    );
    let mut t = table(Pressure::Realistic, 2, 9, vec![]);
    for _ in 0..5 {
        t.ok(Action::PassTurn);
    }
    let seq = t.p().seq;
    let after = {
        let mut p = t.p().clone();
        p.seq = 0;
        p.turn.since_ms = 0;
        fingerprint(&p)
    };
    t.ok_undo();
    assert!(t.p().seq > seq);
    t.act(Action::Redo).unwrap();
    let mut p = t.p().clone();
    p.seq = 0;
    p.turn.since_ms = 0;
    assert_eq!(after, fingerprint(&p), "redoing gave other ghosts");
}

impl T {
    fn ok_undo(&mut self) {
        self.act(Action::Undo { until: None }).unwrap();
    }
}

#[test]
fn the_ghosts_only_fight_alone_and_turn_on_the_combat_account() {
    let mut c = config(2);
    c.variants.ghosts = Some(GhostRules::default());
    let p = initialize("g".into(), c, 1, 0).unwrap();
    assert_eq!(p.variants.ghosts, None);
    assert!(!p.variants.combat);
    let t = table(Pressure::Realistic, 3, 1, vec![]);
    assert!(t.p().variants.combat);
    assert_eq!(ghosts::seats(t.p()).count(), 4);
    // The same seed deals the same game with them or without.
    let with = t.p().zone(&ZoneRef::from(ME, Zone::Library)).to_vec();
    let mut c = config(1);
    c.extra_ghosts = Some(3);
    let p = initialize("g".into(), c, 1, 1_000).unwrap();
    let (r, _) = started_with(p, 1, UndoMode::Unlimited);
    assert_eq!(with, r.game().zone(&ZoneRef::from(ME, Zone::Library)));
}

#[test]
fn an_extra_turn_is_still_the_players() {
    let mut t = table(Pressure::Realistic, 0, 2, vec![]);
    t.ok(Action::ExtraTurn { player: ME });
    t.ok(Action::PassTurn);
    assert_eq!(t.board().turns, 0);
    t.ok(Action::PassTurn);
    assert_eq!(t.board().turns, 1);
}

#[test]
fn a_ghost_that_is_out_leaves_and_one_more_starts_from_zero() {
    let mut t = table(Pressure::Ruthless, 0, 3, vec![]);
    for _ in 0..8 {
        t.pass();
    }
    assert!(t.on_battlefield(SEAT) > 0);
    t.ok(Action::AddGhost);
    let second = t.p().extra_ghosts[0].board.as_ref().unwrap();
    assert_eq!((second.seat, second.lands), (PlayerId(201), 0));
    t.ok(Action::GhostLife { delta: -40 });
    assert!(t.on_battlefield(SEAT) > 0, "until the turn passes");
    t.pass();
    assert_eq!(t.on_battlefield(SEAT), 0);
    let turns = t.board().turns;
    t.pass();
    assert_eq!(t.board().turns, turns, "it still plays");
    for _ in 0..6 {
        t.pass();
    }
    assert!(t.on_battlefield(PlayerId(201)) > 0);
    t.ok(Action::RemoveGhost { ghost: 0 });
    assert!(t.p().cards.values().all(|c| c.owner == ME));
    // Its zones stay, empty: a patch cannot say that there is no zone.
    let mut zones = t.p().zones.iter();
    assert!(zones.all(|(z, v)| z.player() != Some(PlayerId(201)) || v.is_empty()));
}

#[test]
fn the_view_does_not_say_what_a_ghost_holds() {
    let mut t = table(Pressure::Realistic, 0, 4, vec![]);
    t.ok(Action::PassTurn);
    let v = view(t.p(), Viewer::Player(ME));
    let b = v.general.ghost.unwrap().board.unwrap();
    let real = t.board();
    assert_eq!(b.hand.total(), real.hand.total());
    assert_eq!(u32::from(b.hand.other), b.hand.total());
    assert_eq!(b.seed, 0);
    assert_eq!(b.lands, real.lands);
}

#[test]
fn its_lands_are_taken_off_by_hand() {
    let mut t = table(Pressure::Realistic, 0, 4, vec![]);
    t.ghost_plays(vec![]);
    t.ghost_plays(vec![]);
    let mana = |lands| Action::GhostMana {
        ghost: Endpoint::Ghost,
        lands,
        rocks: 0,
    };
    t.ok(mana(-1));
    assert_eq!(t.board().lands, 1);
    t.ok(mana(-5));
    assert_eq!(t.board().lands, 0);
}

// ── Its battlefield ──

#[test]
fn its_creatures_are_cards_like_any_other() {
    let mut t = table(Pressure::Realistic, 0, 5, vec![]);
    t.ghost_plays(vec![
        theirs("Bear", 2, 2, None),
        theirs("Wolf", 3, 3, None),
        theirs("Ogre", 4, 3, None),
        theirs("Troll", 5, 5, None),
    ]);
    let (bear, wolf, ogre, troll) = (t.id("Bear"), t.id("Wolf"), t.id("Ogre"), t.id("Troll"));
    // Destroying and exiling it.
    t.move_to(bear, Zone::Graveyard, None);
    assert_eq!(t.zone(bear), ZoneRef::from(SEAT, Zone::Graveyard));
    t.move_to(wolf, Zone::Exile, None);
    assert_eq!(t.zone(wolf), ZoneRef::from(SEAT, Zone::Exile));
    // To its hand: it is one more of its kind, and it plays it again.
    let before = t.board().hand.total();
    t.move_to(ogre, Zone::Hand, None);
    assert!(!t.p().cards.contains_key(&ogre));
    assert_eq!(t.board().hand.total(), before + 1);
    // Stolen until end of turn, it goes back; and it untaps on its own turn.
    t.ok(Action::TakeControl {
        cards: vec![troll],
        until_end_of_turn: true,
    });
    t.ok(Action::Tap {
        cards: vec![troll],
        tapped: true,
    });
    assert_eq!(t.zone(troll), ZoneRef::from(ME, Zone::Battlefield));
    t.ok(Action::PassTurn);
    assert_eq!(t.zone(troll), ZoneRef::from(SEAT, Zone::Battlefield));
    assert!(!t.p().cards[&troll].tapped || t.p().turn.ghosts.is_some());
    // It was not its own when it was given back, but it was there before its turn: it attacks.
    if t.p().turn.ghosts.is_some() {
        t.ok(Action::PassTurn);
    }
    // From its graveyard to my battlefield, and mine given to it.
    t.move_to(bear, Zone::Battlefield, None);
    assert_eq!(t.p().cards[&bear].controller, ME);
    t.ok(Action::GiveControl {
        cards: vec![bear],
        to: SEAT,
    });
    assert_eq!(t.p().cards[&bear].controller, SEAT);
}

#[test]
fn what_reaches_the_opponents_reaches_them() {
    let mut t = table(
        Pressure::Realistic,
        1,
        6,
        vec![mine("Priest", 2, 2, &[]), mine("Elesh", 4, 7, &[])],
    );
    t.ghost_plays(vec![theirs("Bear", 2, 2, None), theirs("Wolf", 3, 3, None)]);
    let (bear, wolf) = (t.id("Bear"), t.id("Wolf"));
    let (priest, elesh) = (t.play("Priest"), t.play("Elesh"));
    t.ok(Action::Link {
        effect: NewEffect {
            source: Some(elesh),
            gives: Gives {
                power: Some(Amount::fixed(-1)),
                toughness: Some(Amount::fixed(-1)),
                ..Gives::default()
            },
            to: Targets::Group {
                filter: CardFilter {
                    whose: Whose::Opponents,
                    types: vec!["Creature".into()],
                    ..CardFilter::default()
                },
                except: vec![],
            },
            lasts: Lasts::WhileSource,
            condition: None,
            offer: None,
            snapshot: false,
        },
    });
    let pt = |t: &T, id: CardId| {
        let has = table_engine::linked::applied(t.p());
        table_engine::linked::pt(&t.p().cards[&id], &has).unwrap()
    };
    assert_eq!(pt(&t, bear), (1, 1));
    assert_eq!(pt(&t, priest), (2, 2));
    // Exiled until the Priest leaves: it is offered, and it goes back to its battlefield.
    t.ok(Action::HoldCards {
        source: Some(priest),
        cards: vec![wolf],
        kind: HoldKind::Exile,
        lasts: Lasts::WhileSource,
    });
    assert_eq!(t.zone(wolf), ZoneRef::from(SEAT, Zone::Exile));
    t.move_to(priest, Zone::Graveyard, None);
    let hold = t.p().holds[0].clone();
    assert!(hold.released);
    t.ok(Action::ReleaseHold {
        id: hold.id,
        back: true,
    });
    assert_eq!(t.zone(wolf), ZoneRef::from(SEAT, Zone::Battlefield));
    // Stolen while I control another one, it goes back by itself.
    t.ok(Action::HoldCards {
        source: Some(elesh),
        cards: vec![wolf],
        kind: HoldKind::Control,
        lasts: Lasts::WhileSource,
    });
    assert_eq!(t.p().cards[&wolf].controller, ME);
    t.move_to(elesh, Zone::Graveyard, None);
    assert_eq!(t.p().cards[&wolf].controller, SEAT);
}

// ── Blocking ──

#[test]
fn a_block_kills_and_the_lifelink_is_the_ghosts() {
    let mut t = table(
        Pressure::Realistic,
        0,
        7,
        vec![mine("Goat", 1, 1, &[]), mine("Bull", 3, 3, &[])],
    );
    t.ghost_plays(vec![theirs("Cleric", 1, 4, Some("Lifelink"))]);
    let cleric = t.id("Cleric");
    let (goat, bull) = (t.play("Goat"), t.play("Bull"));
    t.attack(goat);
    t.attack(bull);
    let blocks = t.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(
        (blocks[0].attacker, blocks[0].why),
        (goat, BlockReason::Wins)
    );
    let fight = view(t.p(), Viewer::Player(ME))
        .general
        .combat
        .unwrap()
        .fights[0]
        .clone();
    assert!(fight.warnings.is_empty(), "{:?}", fight.warnings);
    t.ok(Action::ResolveCombat {
        against: Endpoint::Ghost,
        outcome: fight.outcome,
    });
    // Three from the Bull, one back from the Cleric.
    assert_eq!(t.p().ghost.as_ref().unwrap().life, 40 - 3 + 1);
    assert_eq!(t.p().combat_deaths, vec![goat]);
    assert_eq!(t.zone(cleric), ZoneRef::from(SEAT, Zone::Battlefield));
}

#[test]
fn asking_again_thinks_it_again_and_stealing_leaves_the_combat() {
    let mut t = table(
        Pressure::Realistic,
        0,
        7,
        vec![mine("Goat", 1, 1, &[]), mine("Bull", 3, 3, &[])],
    );
    assert_eq!(
        t.act(Action::GhostBlocks {
            ghost: Endpoint::Ghost
        }),
        Err(Rejection::NotAllowed),
        "nobody attacks it"
    );
    t.ghost_plays(vec![theirs("Troll", 5, 5, None)]);
    let troll = t.id("Troll");
    let (goat, bull) = (t.play("Goat"), t.play("Bull"));
    t.attack(goat);
    assert_eq!(t.blocks()[0].attacker, goat);
    t.attack(bull);
    // Now the one that hurts the most, and without the earlier block left behind.
    assert_eq!(t.blocks()[0].attacker, bull);
    let blocks = |t: &T| {
        let v = &t.p().arrows;
        v.iter().filter(|f| f.kind == ArrowKind::Block).count()
    };
    assert_eq!(blocks(&t), 1);
    t.ok(Action::TakeControl {
        cards: vec![troll],
        until_end_of_turn: true,
    });
    assert_eq!(blocks(&t), 0);
}

type Side<'a> = &'a [(&'a str, i32, i32, &'a [&'a str])];
type Expected<'a> = &'a [(&'a str, &'a str, BlockReason)];

/// One situation: my attackers, its creatures, its life and what it should do.
fn situation(what: &str, a: Side, b: Side, life: i32, want: Expected) {
    let mut t = table(
        Pressure::Realistic,
        0,
        11,
        a.iter().map(|(n, p, q, x)| mine(n, *p, *q, x)).collect(),
    );
    t.ghost_plays(
        b.iter()
            .map(|(n, p, q, x)| theirs(n, *p as u8, *q as u8, x.first().copied()))
            .collect(),
    );
    t.ok(Action::GhostLife { delta: life - 40 });
    for (n, ..) in a {
        let id = t.play(n);
        t.attack(id);
    }
    let name = |t: &T, id: CardId| t.p().cards[&id].origin.name.clone();
    let mut got: Vec<(String, String, BlockReason)> = t
        .blocks()
        .iter()
        .map(|x| (name(&t, x.blocker), name(&t, x.attacker), x.why))
        .collect();
    let mut want: Vec<(String, String, BlockReason)> = want
        .iter()
        .map(|(b, a, why)| ((*b).into(), (*a).into(), *why))
        .collect();
    got.sort_by(|x, y| (&x.0, &x.1).cmp(&(&y.0, &y.1)));
    want.sort_by(|x, y| (&x.0, &x.1).cmp(&(&y.0, &y.1)));
    assert_eq!(got, want, "{what}");
}

#[test]
fn twenty_situations_and_what_it_blocks_with() {
    use BlockReason::*;
    let n: &[&str] = &[];
    situation(
        "kills and lives",
        &[("Goat", 2, 2, n)],
        &[("Wolf", 3, 3, n)],
        40,
        &[("Wolf", "Goat", Wins)],
    );
    situation(
        "with the cheapest that is enough",
        &[("Goat", 2, 2, n)],
        &[("Troll", 5, 5, n), ("Wolf", 3, 3, n)],
        40,
        &[("Wolf", "Goat", Wins)],
    );
    situation(
        "trades equals",
        &[("Goat", 2, 2, n)],
        &[("Bear", 2, 2, n)],
        40,
        &[("Bear", "Goat", Trades)],
    );
    situation(
        "trades up with deathtouch",
        &[("Bull", 6, 6, n)],
        &[("Rat", 1, 1, &["Deathtouch"])],
        40,
        &[("Rat", "Bull", Trades)],
    );
    situation(
        "does not trade a big one for a small one",
        &[("Goat", 5, 1, n)],
        &[("Troll", 5, 5, n)],
        40,
        &[],
    );
    situation(
        "only stops it",
        &[("Goat", 2, 4, n)],
        &[("Wall", 1, 4, n)],
        40,
        &[("Wall", "Goat", Holds)],
    );
    situation(
        "does not throw one away",
        &[("Bull", 5, 5, n)],
        &[("Bear", 2, 2, n)],
        40,
        &[],
    );
    situation(
        "two together kill it",
        &[("Bull", 4, 4, n)],
        &[("Bear", 2, 2, n), ("Wolf", 3, 3, n)],
        40,
        &[("Bear", "Bull", Gang), ("Wolf", "Bull", Gang)],
    );
    situation(
        "does not reach a flyer",
        &[("Bird", 2, 2, &["Flying"])],
        &[("Troll", 5, 5, n)],
        40,
        &[],
    );
    situation(
        "with reach it does",
        &[("Bird", 2, 2, &["Flying"])],
        &[("Spider", 2, 4, &["Reach"])],
        40,
        &[("Spider", "Bird", Wins)],
    );
    situation(
        "menace needs two",
        &[("Thug", 2, 2, &["Menace"])],
        &[("Troll", 5, 5, n)],
        40,
        &[],
    );
    situation(
        "and with two it blocks",
        &[("Thug", 3, 2, &["Menace"])],
        &[("Troll", 5, 5, n), ("Ogre", 4, 4, n)],
        40,
        &[("Ogre", "Thug", Wins), ("Troll", "Thug", Wins)],
    );
    situation(
        "cannot be blocked",
        &[("Rogue", 2, 2, &["Can't be blocked"])],
        &[("Troll", 5, 5, n)],
        40,
        &[],
    );
    situation(
        "first strike wins",
        &[("Goat", 3, 2, n)],
        &[("Knight", 2, 2, &["First strike"])],
        40,
        &[("Knight", "Goat", Wins)],
    );
    situation(
        "nor against it",
        &[("Lancer", 3, 3, &["First strike"])],
        &[("Wolf", 3, 3, n)],
        40,
        &[],
    );
    situation(
        "an indestructible is only stopped",
        &[("God", 3, 3, &["Indestructible"])],
        &[("Troll", 5, 5, n)],
        40,
        &[("Troll", "God", Holds)],
    );
    situation(
        "gives itself up not to die",
        &[("Bull", 5, 5, n)],
        &[("Bear", 2, 2, n)],
        5,
        &[("Bear", "Bull", Chump)],
    );
    situation(
        "also to stay above a quarter",
        &[("Bull", 5, 5, n)],
        &[("Bear", 2, 2, n)],
        12,
        &[("Bear", "Bull", Chump)],
    );
    situation(
        "with trample it stops nothing: it does not",
        &[("Bull", 9, 9, &["Trample"])],
        &[("Elf", 0, 1, n)],
        40,
        &[],
    );
    situation(
        "poison is a limit too",
        &[("Worm", 10, 10, &["Infect"])],
        &[("Bear", 2, 2, n)],
        40,
        &[("Bear", "Worm", Chump)],
    );
    situation(
        "Lure: they all block",
        &[("Lure", 5, 5, &["Must be blocked"])],
        &[("Bear", 2, 2, n), ("Wolf", 3, 3, n)],
        40,
        &[("Bear", "Lure", Forced), ("Wolf", "Lure", Forced)],
    );
    situation(
        "each one has its own",
        &[("Goat", 2, 2, n), ("Bull", 4, 4, n)],
        &[("Wolf", 3, 3, n), ("Troll", 5, 5, n)],
        40,
        &[("Troll", "Bull", Wins), ("Wolf", "Goat", Wins)],
    );
}

#[test]
fn a_tapped_creature_and_one_that_is_not_there_do_not_block() {
    let mut t = table(Pressure::Realistic, 0, 8, vec![mine("Goat", 1, 1, &[])]);
    t.ghost_plays(vec![
        theirs("Wolf", 3, 3, None),
        theirs("Troll", 5, 5, None),
    ]);
    let (wolf, troll) = (t.id("Wolf"), t.id("Troll"));
    let goat = t.play("Goat");
    t.ok(Action::Tap {
        cards: vec![wolf],
        tapped: true,
    });
    t.ok(Action::PhaseOut {
        cards: vec![troll],
        value: true,
    });
    t.attack(goat);
    assert!(t.blocks().is_empty());
}

#[test]
fn a_thousand_random_combats_and_never_an_illegal_block() {
    const TRAITS: [&str; 12] = [
        "Flying",
        "Reach",
        "First strike",
        "Double strike",
        "Deathtouch",
        "Trample",
        "Lifelink",
        "Menace",
        "Skulk",
        "Fear",
        "Shadow",
        "Blocked by one at most",
    ];
    let mut random = Rng::new(77);
    let (mut fights, mut blocks) = (0, 0);
    for round in 0..250u64 {
        let trait_ = |random: &mut Rng| -> Vec<&'static str> {
            TRAITS
                .get(random.below(24) as usize)
                .map(|t| vec![*t])
                .unwrap_or_default()
        };
        let body = |random: &mut Rng| random.below(6) as i32 + 1;
        let mine: Vec<TableCard> = (0..random.below(5) + 1)
            .map(|i| {
                let (p, q) = (body(&mut random), body(&mut random));
                mine(&format!("Mine {i}"), p, q, &trait_(&mut random))
            })
            .collect();
        let names: Vec<String> = mine.iter().map(|c| c.origin.name.clone()).collect();
        let creatures: Vec<GhostCreature> = (0..random.below(6))
            .map(|i| {
                let (p, q) = (body(&mut random) as u8, body(&mut random) as u8);
                theirs(
                    &format!("Its {i}"),
                    p,
                    q,
                    trait_(&mut random).first().copied(),
                )
            })
            .collect();
        let mut t = table(Pressure::Realistic, 0, round, mine);
        t.ghost_plays(creatures);
        let ids: Vec<CardId> = names.iter().map(|n| t.play(n)).collect();
        for id in &ids {
            t.attack(*id);
        }
        // The same table with four lives.
        for life in [40, 14, 6, 1] {
            let now = t.p().ghost.as_ref().unwrap().life;
            t.ok(Action::GhostLife { delta: life - now });
            blocks += t.blocks().len();
            fights += 1;
            let fight = table_engine::combat::propose(t.p()).unwrap().fights[0].clone();
            let bad: Vec<&CombatWarning> = fight.warnings.iter().collect();
            assert!(bad.is_empty(), "round {round}, life {life}: {bad:?}");
        }
    }
    assert!(fights == 1_000 && blocks > 500, "{blocks} blocks");
}

#[test]
fn a_token_given_to_a_ghost_defends_it() {
    let mut t = table(Pressure::Realistic, 0, 8, vec![mine("Goat", 1, 1, &[])]);
    t.ok(Action::CreateToken {
        from: TokenSource::Free {
            name: "Horror".into(),
            power: Some("4".into()),
            toughness: Some("4".into()),
            colors: vec!['B'],
        },
        amount: 1,
        pile: false,
        pos: None,
    });
    let horror = t.id("Horror");
    t.ok(Action::GiveControl {
        cards: vec![horror],
        to: SEAT,
    });
    let goat = t.play("Goat");
    t.attack(goat);
    assert_eq!(t.blocks()[0].blocker, horror);
}

#[test]
fn the_token_a_spell_leaves_behind_is_created_for_the_ghost() {
    // Afterlife: its creature is destroyed and it gets a 1/1.
    let mut t = table(Pressure::Realistic, 0, 8, vec![mine("Goat", 1, 1, &[])]);
    t.ghost_plays(vec![theirs("Bear", 2, 2, None)]);
    let spirit = |player| Action::PerPlayer {
        player,
        action: Box::new(Action::CreateToken {
            from: TokenSource::Free {
                name: "Spirit".into(),
                power: Some("1".into()),
                toughness: Some("1".into()),
                colors: vec!['W'],
            },
            amount: 1,
            pile: false,
            pos: None,
        }),
    };
    let before = t.p().clone();
    t.ok(spirit(SEAT));
    let id = t.id("Spirit");
    let c = &t.p().cards[&id];
    assert_eq!((c.owner, c.controller, c.is_token), (SEAT, SEAT, true));
    assert!(t
        .p()
        .zone(&ZoneRef::from(SEAT, Zone::Battlefield))
        .contains(&id));
    // One event: one undo takes it back.
    t.ok_undo();
    assert_eq!(t.p().cards, before.cards);
    // Nothing else is done for a ghost, nor for one that is not there.
    assert_eq!(
        t.act(Action::PerPlayer {
            player: SEAT,
            action: Box::new(Action::Draw { n: 1 }),
        }),
        Err(Rejection::NotAllowed)
    );
    assert_eq!(
        t.act(spirit(PlayerId(SEAT.0 + 1))),
        Err(Rejection::NotFound)
    );
}

// ── Attacking ──

#[test]
fn the_turn_waits_for_the_answer_and_untaps_and_draws_only_once() {
    let mut t = table(Pressure::Realistic, 0, 7, vec![mine("Goat", 1, 1, &[])]);
    let goat = t.play("Goat");
    t.ghost_plays(vec![theirs("Bear", 2, 2, None)]);
    let bear = t.id("Bear");
    t.ok(Action::Tap {
        cards: vec![goat],
        tapped: true,
    });
    let (turn, hand) = (
        t.p().turn.number,
        t.p().zone(&ZoneRef::from(ME, Zone::Hand)).len(),
    );
    let before = t.p().clone();
    t.ok(Action::PassTurn);
    let step = t.p().turn.ghosts.clone().expect("the Bear did not attack");
    assert_eq!(t.p().turn.number, turn, "the turn passed");
    assert!(t.p().cards[&goat].tapped, "it untapped before time");
    assert!(t.p().cards[&bear].tapped, "attacking taps");
    assert_eq!(t.attacks()[0].0, "Bear");
    assert_eq!(step.attacks[0].damage, 2);
    assert_eq!(t.board().turns, 2);
    // Undoing gives back the whole turn, and redoing the same attack.
    t.ok_undo();
    assert_eq!(t.p().turn, before.turn);
    assert_eq!(t.board(), before.ghost.unwrap().board.as_ref().unwrap());
    t.act(Action::Redo).unwrap();
    assert_eq!(t.p().turn.ghosts.as_ref(), Some(&step));
    // Saved in the middle and read again, it is the same.
    let json = serde_json::to_string(t.p()).unwrap();
    assert_eq!(&serde_json::from_str::<Game>(&json).unwrap(), t.p());
    t.confirm();
    assert_eq!(t.life(), 38);
    assert!(t.p().turn.ghosts.is_some(), "it still waits");
    t.ok(Action::PassTurn);
    assert_eq!(t.p().turn.number, turn + 1);
    assert_eq!(t.board().turns, 2, "they played twice");
    assert!(!t.p().cards[&goat].tapped);
    assert_eq!(
        t.p().zone(&ZoneRef::from(ME, Zone::Hand)).len(),
        hand + 1,
        "one card per turn"
    );
}

#[test]
fn without_an_attack_it_is_a_single_tap_and_an_extra_turn_waits() {
    let mut t = table(Pressure::Realistic, 0, 7, vec![]);
    t.ok(Action::PassTurn);
    assert!(t.p().turn.ghosts.is_none());
    assert_eq!(t.p().turn.number, 2);
    t.ghost_plays(vec![theirs("Bear", 2, 2, None)]);
    t.ok(Action::ExtraTurn { player: ME });
    t.ok(Action::PassTurn);
    assert!(
        t.p().turn.ghosts.is_none(),
        "it was the player's extra turn"
    );
    t.ok(Action::PassTurn);
    assert!(t.p().turn.ghosts.is_some());
}

/// The reference case: Angel of the Dire Hour enters and exiles every attacker.
#[test]
fn exiling_the_attackers_leaves_no_damage_and_they_are_gone() {
    let angel = || mine("Angel", 5, 4, &["Flying"]);
    let mut t = table(Pressure::Realistic, 0, 7, vec![angel()]);
    t.ghost_plays(vec![
        theirs("Bear", 2, 2, None),
        theirs("Wolf", 3, 3, None),
        theirs("Ogre", 4, 3, None),
    ]);
    t.ok(Action::PassTurn);
    let attackers: Vec<CardId> = t
        .p()
        .turn
        .ghosts
        .as_ref()
        .unwrap()
        .attacks
        .iter()
        .map(|a| a.card)
        .collect();
    assert_eq!(attackers.len(), 3);
    assert_eq!(t.proposal().outcome.hits[0].life, 9);
    let angel = t.play("Angel");
    t.ok(Action::Move {
        cards: attackers.clone(),
        to: Destination {
            zone: DestinationZone::Owned(Zone::Exile),
            player: None,
            position: Position::Top,
        },
        how: None,
    });
    assert!(t.p().arrows.is_empty());
    assert!(view(t.p(), Viewer::Player(ME)).general.combat.is_none());
    t.ok(Action::PassTurn);
    assert_eq!(t.life(), 40);
    for id in &attackers {
        assert_eq!(t.zone(*id), ZoneRef::from(SEAT, Zone::Exile));
    }
    assert_eq!(t.zone(angel), ZoneRef::from(ME, Zone::Battlefield));
    assert_eq!(t.p().faced.last().unwrap().coming, 9);
    assert_eq!(t.p().faced.last().unwrap().taken, 0);
}

#[test]
fn a_fog_a_flash_blocker_and_stealing_one() {
    let mut t = table(
        Pressure::Realistic,
        0,
        7,
        vec![mine("Wall", 0, 7, &[]), mine("Goat", 1, 1, &[])],
    );
    t.ghost_plays(vec![theirs("Bear", 2, 2, None), theirs("Wolf", 3, 3, None)]);
    let (bear, wolf) = (t.id("Bear"), t.id("Wolf"));
    t.ok(Action::PassTurn);
    // A creature that comes in now can block.
    let wall = t.play("Wall");
    t.ok(Action::Arrow {
        from: Endpoint::Card(wall),
        to: Endpoint::Card(wolf),
        kind: ArrowKind::Block,
    });
    assert_eq!(t.proposal().outcome.hits[0].life, 2);
    t.ok(Action::TakeControl {
        cards: vec![bear],
        until_end_of_turn: true,
    });
    assert_eq!(t.proposal().attackers.len(), 1);
    assert!(t.proposal().outcome.hits.is_empty());
    t.ok_undo();
    t.ok(Action::CombatEffect {
        player: ME,
        effect: "~Prevent combat damage".into(),
        value: true,
    });
    assert!(t.proposal().outcome.hits.is_empty());
    t.confirm();
    t.ok(Action::PassTurn);
    assert_eq!(t.life(), 40);
    assert!(t.p().player(ME).unwrap().combat_effects.is_empty());
}

/// One situation: its creatures, mine, its life, and with what it attacks.
fn attack_situation(
    what: &str,
    pressure: Pressure,
    its: Side,
    ours: Side,
    lives: (i32, i32),
    want: &[(&str, AttackReason)],
) {
    let mut t = table(
        pressure,
        0,
        11,
        ours.iter().map(|(n, p, q, x)| mine(n, *p, *q, x)).collect(),
    );
    t.ghost_plays(
        its.iter()
            .map(|(n, p, q, x)| theirs(n, *p as u8, *q as u8, x.first().copied()))
            .collect(),
    );
    t.ok(Action::GhostLife {
        delta: lives.0 - 40,
    });
    t.ok(Action::Life {
        player: ME,
        delta: lives.1 - 40,
    });
    for (n, ..) in ours {
        t.play(n);
    }
    t.ok(Action::PassTurn);
    let mut got: Vec<(String, AttackReason)> =
        t.attacks().into_iter().map(|(n, _, w)| (n, w)).collect();
    let mut want: Vec<(String, AttackReason)> =
        want.iter().map(|(n, w)| ((*n).into(), *w)).collect();
    got.sort_by(|a, b| a.0.cmp(&b.0));
    want.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(got, want, "{what}");
}

#[test]
fn situations_and_what_it_attacks_with() {
    use AttackReason::*;
    use Pressure::*;
    let n: &[&str] = &[];
    let full = (40, 40);
    attack_situation(
        "nobody in front",
        Gentle,
        &[("Bear", 2, 2, n)],
        &[],
        full,
        &[("Bear", Open)],
    );
    attack_situation(
        "over the heads",
        Realistic,
        &[("Drake", 2, 2, &["Flying"]), ("Bear", 2, 2, n)],
        &[("Troll", 5, 5, n)],
        full,
        &[("Drake", Open)],
    );
    attack_situation(
        "nobody would kill it",
        Realistic,
        &[("Troll", 5, 5, n)],
        &[("Goat", 1, 1, n)],
        full,
        &[("Troll", Safe)],
    );
    attack_situation(
        "a trade it does not mind",
        Realistic,
        &[("Bear", 2, 2, n)],
        &[("Goat", 2, 2, n)],
        full,
        &[("Bear", Trades)],
    );
    attack_situation(
        "a gentle one does not trade",
        Gentle,
        &[("Bear", 2, 2, n)],
        &[("Goat", 2, 2, n)],
        full,
        &[],
    );
    attack_situation(
        "nor does it run into a wall that kills",
        Realistic,
        &[("Bear", 2, 2, n)],
        &[("Troll", 5, 5, n)],
        full,
        &[],
    );
    attack_situation(
        "many more of them",
        Realistic,
        &[
            ("Bear", 2, 2, n),
            ("Wolf", 2, 2, n),
            ("Boar", 2, 2, n),
            ("Ox", 2, 2, n),
        ],
        &[("Troll", 3, 5, n)],
        full,
        &[
            ("Bear", Swarm),
            ("Wolf", Swarm),
            ("Boar", Swarm),
            ("Ox", Swarm),
        ],
    );
    attack_situation(
        "everything to finish",
        Gentle,
        &[("Bear", 2, 2, n), ("Wolf", 3, 3, n)],
        &[("Troll", 5, 5, n)],
        (40, 2),
        &[("Bear", Lethal), ("Wolf", Lethal)],
    );
    attack_situation(
        "a wall does not attack",
        Realistic,
        &[("Wall", 4, 4, &["Defender"])],
        &[],
        full,
        &[],
    );
    // Low in life and with somebody in front, it keeps one at home; with vigilance both go.
    attack_situation(
        "keeps the small one at home",
        Realistic,
        &[("Drake", 4, 2, &["Flying"]), ("Bat", 1, 1, &["Flying"])],
        &[("Bull", 6, 6, n)],
        (12, 40),
        &[("Drake", Open)],
    );
    attack_situation(
        "vigilance attacks and stays",
        Realistic,
        &[("Drake", 4, 2, &["Vigilance"]), ("Bat", 1, 1, &["Flying"])],
        &[("Bull", 6, 1, &["Can't block"])],
        (12, 40),
        &[("Drake", Open), ("Bat", Open)],
    );
}

#[test]
fn what_has_just_come_out_and_what_makes_mana_stay() {
    let mut t = table(Pressure::Realistic, 0, 7, vec![]);
    let mut elf = theirs("Elf", 1, 1, None);
    elf.mana = true;
    t.ghost_plays(vec![elf]);
    for _ in 0..12 {
        let there: Vec<CardId> = t.p().cards.keys().copied().collect();
        t.ok(Action::PassTurn);
        let step = t.p().turn.ghosts.clone().unwrap_or_default();
        for a in &step.attacks {
            assert!(there.contains(&a.card), "it had just come out");
            assert!(t.p().cards[&a.card].origin.info.mana.is_empty());
        }
        if t.p().turn.ghosts.is_some() {
            t.ok(Action::PassTurn);
        }
    }
}

#[test]
fn it_goes_for_the_planeswalkers_with_what_is_enough() {
    let walker = |loyalty: i32| {
        let mut o = origin("Walker", "Legendary Planeswalker — Test", 4);
        o.info.loyalty = Some(loyalty.to_string());
        TableCard {
            deck_card: "deck-walker".into(),
            section: TableSection::Deck,
            origin: o,
        }
    };
    let attack = |loyalty: i32| {
        let mut t = table(Pressure::Realistic, 0, 7, vec![walker(loyalty)]);
        t.ghost_plays(vec![
            theirs("Bear", 2, 2, None),
            theirs("Wolf", 3, 3, None),
            theirs("Troll", 5, 5, None),
        ]);
        let id = t.play("Walker");
        assert_eq!(t.p().cards[&id].counters.get("loyalty"), Some(&loyalty));
        t.ok(Action::PassTurn);
        (t, id)
    };
    // The two small ones are enough for it; the big one, for the player.
    let (mut t, id) = attack(4);
    let to = |t: &T, n: &str| t.attacks().iter().find(|a| a.0 == n).unwrap().1;
    assert_eq!(to(&t, "Bear"), Endpoint::Card(id));
    assert_eq!(to(&t, "Wolf"), Endpoint::Card(id));
    assert_eq!(to(&t, "Troll"), Endpoint::Player(ME));
    let f = t.proposal();
    assert_eq!(f.defender, Endpoint::Player(ME), "a single combat");
    assert!(f.outcome.dies.contains(&id));
    t.confirm();
    assert_eq!(t.life(), 35);
    assert_eq!(t.p().faced.last().unwrap().coming, 5);
    // One that is worth more than everything they would take off the player: all of them.
    let (t, id) = attack(12);
    assert!(t.attacks().iter().all(|a| a.1 == Endpoint::Card(id)));
}

#[test]
fn propaganda_and_blazing_archon() {
    let table_with = |effect: &str| {
        let mut t = table(Pressure::Realistic, 0, 7, vec![]);
        t.ghost_plays(vec![theirs("Bear", 2, 2, None), theirs("Wolf", 3, 3, None)]);
        t.ghost_plays(vec![]);
        t.ghost_plays(vec![]);
        t.ghost_plays(vec![]);
        t.ok(Action::CombatEffect {
            player: ME,
            effect: effect.into(),
            value: true,
        });
        t.ok(Action::PassTurn);
        t.attacks().len()
    };
    // Four or five lands: with half of them it only pays for one.
    assert_eq!(table_with("Attack tax 2"), 1);
    assert_eq!(table_with("Can't be attacked"), 0);
}

#[test]
fn many_ghosts_fight_each_other_and_whether_it_hurts_is_chosen() {
    let play = |hurt: bool| {
        let mut c = config(1);
        c.extra_ghosts = Some(3);
        c.variants.ghosts = Some(GhostRules {
            pressure: Pressure::Ruthless,
            hurt_each_other: hurt,
        });
        c.players[0].player_deck.cards.truncate(1);
        let mut p = initialize("g".into(), c, 3, 0).unwrap();
        p.mulligan = None;
        p.turn.number = 1;
        p.options.assists.draw_at_start = false;
        let mut random = Rng::new(1);
        let (mut clashes, mut against_me) = (0, 0);
        for _ in 0..8 {
            let i = Intent {
                actor: ME,
                action: Action::PassTurn,
            };
            let ev = table_engine::resolve(&p, &i, &mut random, 1).unwrap();
            if let Change::Action {
                ghosts: Some(g), ..
            } = &ev.change
            {
                if let GhostsDo::Turn {
                    attacks,
                    clashes: c,
                    ..
                } = &**g
                {
                    clashes += c.len();
                    against_me += usize::from(!attacks.is_empty());
                    for x in c {
                        assert_ne!(x.from, x.to);
                        assert_eq!(x.hurts, hurt);
                        // Each creature attacks only once.
                        assert!(x.with.iter().all(|w| attacks.iter().all(|a| a.card != *w)));
                    }
                }
            }
            table_engine::apply(&mut p, &ev).unwrap();
            if p.turn.ghosts.is_some() {
                pass(&mut p, &mut random);
            }
        }
        let lost: i32 = ghosts::all(&p).map(|(_, g)| 40 - g.life).sum();
        (clashes, against_me, lost)
    };
    let (clashes, against_me, lost) = play(true);
    assert!(
        clashes > 2 && against_me > 2 && lost > 0,
        "{clashes} {against_me} {lost}"
    );
    assert_eq!(play(false).2, 0);
}

/// What dies when a ghost attacks another goes to its owner's graveyard with the same event.
#[test]
fn creatures_die_when_a_ghost_attacks_another() {
    let (mut died, mut blocked) = (0, 0);
    for seed in 0..30 {
        let mut c = config(1);
        c.extra_ghosts = Some(3);
        c.variants.ghosts = Some(rules(Pressure::Realistic));
        c.players[0].player_deck.cards.truncate(1);
        let mut p = initialize("g".into(), c, seed, 0).unwrap();
        p.mulligan = None;
        p.turn.number = 1;
        let mut random = Rng::new(1);
        for _ in 0..8 {
            let i = Intent {
                actor: ME,
                action: Action::PassTurn,
            };
            let ev = table_engine::resolve(&p, &i, &mut random, 1).unwrap();
            table_engine::apply(&mut p, &ev).unwrap();
            let clashes = match &ev.change {
                Change::Action {
                    ghosts: Some(g), ..
                } => match &**g {
                    GhostsDo::Turn {
                        clashes, attacks, ..
                    } => {
                        // Nobody attacks the player after dying.
                        let dead: Vec<CardId> =
                            clashes.iter().flat_map(|c| c.dead.clone()).collect();
                        assert!(attacks.iter().all(|a| !dead.contains(&a.card)));
                        clashes.clone()
                    }
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            };
            let mut seen = std::collections::BTreeSet::new();
            for x in &clashes {
                blocked += usize::from(x.damage == 0);
                for id in &x.dead {
                    assert!(seen.insert(*id), "it dies only once");
                    died += 1;
                    let owner = p.cards[id].owner;
                    assert!(owner == x.from || owner == x.to);
                    assert!(p.zone(&ZoneRef::from(owner, Zone::Graveyard)).contains(id));
                }
            }
            if p.turn.ghosts.is_some() {
                pass(&mut p, &mut random);
            }
        }
    }
    eprintln!("{died} creatures died, {blocked} attacks blocked whole");
    assert!(died > 20, "{died}");
}

/// Whom each ghost attacks with what is on the table, without anything they would play.
fn planned(p: &Game) -> ghosts::attack::Plan {
    let there = p.cards.keys().copied().collect();
    ghosts::attack::plan(p, &there, p.variants.ghosts.unwrap())
}

#[test]
fn they_join_against_whoever_wins_by_far() {
    let ogres = || vec![theirs("Ogre", 4, 3, None), theirs("Bear", 3, 3, None)];
    let mut t = table(
        Pressure::Realistic,
        2,
        7,
        vec![mine("Wall", 1, 5, &[]), mine("Bull", 5, 5, &[])],
    );
    for seat in [200, 201, 202] {
        t.plays_at(PlayerId(seat), ogres());
    }
    t.play("Wall");
    t.play("Bull");
    let mut p = t.p().clone();
    p.arrows.clear();
    // Even: each one minds its own, and alone none of them breaks through two blockers.
    assert!(planned(&p).attacks.len() < 4);
    // Far behind the player: all together, and nobody attacks anybody else.
    p.ghost.as_mut().unwrap().life = 24;
    p.extra_ghosts[0].life = 18;
    p.extra_ghosts[1].life = 25;
    let plan = planned(&p);
    assert!(plan.attacks.len() >= 5, "{plan:?}");
    assert!(plan.clashes.is_empty());
    // The gentle ones never agree.
    p.variants.ghosts = Some(rules(Pressure::Gentle));
    assert!(planned(&p).attacks.len() < 4);
}

#[test]
fn the_player_is_not_left_alone_for_long() {
    // The first ghost has something to gain against the player and against the other one.
    let mut quiet = 0;
    for seed in 0..60 {
        let mut t = table(Pressure::Realistic, 1, seed, vec![mine("Wall", 0, 4, &[])]);
        t.ghost_plays(vec![theirs("Bear", 2, 2, None)]);
        t.play("Wall");
        let mut p = t.p().clone();
        let faced = |coming: i32| ghosts::FacedTurn {
            turn: 1,
            coming,
            taken: 0,
        };
        p.faced = vec![faced(3), faced(0), faced(0)];
        assert_eq!(planned(&p).attacks.len(), 1, "two quiet turns: seed {seed}");
        p.faced = vec![faced(0), faced(0), faced(3)];
        quiet += usize::from(planned(&p).attacks.is_empty());
    }
    assert!(quiet > 5, "it always goes for the player: {quiet}");
}

#[test]
fn one_stays_home_for_the_ghosts_that_attack_later() {
    let mut t = table(Pressure::Realistic, 1, 7, vec![]);
    let two = || vec![theirs("Ogre", 6, 3, None), theirs("Bear", 6, 3, None)];
    t.ghost_plays(two());
    t.plays_at(PlayerId(201), two());
    let mut p = t.p().clone();
    p.ghost.as_mut().unwrap().life = 20;
    let from = |plan: &ghosts::attack::Plan, seat: u8| {
        let mut all: Vec<CardId> = plan.attacks.iter().map(|a| a.card).collect();
        all.extend(plan.clashes.iter().flat_map(|c| &c.with));
        all.iter()
            .filter(|c| p.cards[c].controller == PlayerId(seat))
            .count()
    };
    let plan = planned(&p);
    assert_eq!((from(&plan, 200), from(&plan, 201)), (1, 2), "{plan:?}");
}

#[test]
fn a_ghost_does_not_run_out_of_creatures() {
    // From turn 5 to 12 without the player touching them, three of them that attack each other and
    // lose creatures doing it: they keep coming.
    let (mut before, mut after, mut n) = (0, 0, 0.0);
    for seed in 0..60 {
        let turns = curves(Pressure::Realistic, seed, 12, 3);
        let at = |t: usize| -> usize { turns[(t - 1) * 3..t * 3].iter().map(|x| x.2).sum() };
        before += at(5);
        after += at(12);
        n += 3.0;
    }
    let (before, after) = (before as f64 / n, after as f64 / n);
    eprintln!("creatures: turn 5 {before:.1}, turn 12 {after:.1}");
    assert!(after > before + 2.5, "{before} {after}");
}

#[test]
fn whoever_hurts_it_is_remembered_until_it_answers() {
    let mut t = table(Pressure::Realistic, 1, 7, vec![mine("Bull", 4, 4, &[])]);
    let bull = t.play("Bull");
    t.attack(bull);
    t.confirm();
    assert_eq!(t.board().hurt, 4);
    t.ok(Action::PassTurn);
    assert_eq!(t.board().hurt, 0);
}

// ── One mana for everything ──

#[test]
fn the_sparring_pays_with_the_mana_the_ghost_kept() {
    let (mut reactions, mut held) = (0, 0);
    for seed in 0..500 {
        let mut t = table(
            Pressure::Realistic,
            1,
            seed,
            (0..12)
                .map(|i| mine(&format!("Bull {i}"), 5, 5, &[]))
                .collect(),
        );
        t.ok(Action::SparringIntensity {
            intensity: Intensity::Ruthless,
        });
        let mut random = Rng::new(seed);
        for i in 0..9 {
            let action = if i % 3 == 2 {
                Action::PassTurn
            } else {
                let id = t.id(&format!("Bull {i}"));
                Action::Move {
                    cards: vec![id],
                    to: Destination {
                        zone: DestinationZone::Owned(Zone::Battlefield),
                        player: None,
                        position: Position::Top,
                    },
                    how: None,
                }
            };
            let before = t.p().clone();
            t.ok(action);
            let ev = t.r.events.last().unwrap().clone();
            let Some(r) = table_engine::sparring::react(&before, t.p(), &ev, &mut random) else {
                continue;
            };
            reactions += 1;
            let seat = r.seat.expect("nobody reacts");
            let free = |t: &T| {
                ghosts::all(t.p())
                    .filter_map(|(_, g)| g.board.as_ref())
                    .find(|b| b.seat == seat)
                    .unwrap()
                    .free_mana()
            };
            let had = free(&t);
            assert!(r.paid <= had, "it paid {} with {had}", r.paid);
            held += u32::from(r.paid > 0);
            let (id, paid) = (r.id, r.paid);
            t.r.from_table(Change::Sparring { reaction: r }, 9_000)
                .unwrap();
            assert_eq!(free(&t), had - paid);
            t.ok(Action::DecideSparring {
                reaction: id,
                decision: Decision::HadAnswer,
                choice: None,
            });
        }
    }
    eprintln!("{reactions} reactions, {held} of them paid");
    assert!(reactions > 60 && held > 30, "{reactions} {held}");
}

// ── The summary ──

/// A game with what each turn of the ghosts brought: (coming, taken).
fn faced(turns: &[(i32, i32)]) -> table_engine::summary::PressureSummary {
    let mut t = table(Pressure::Realistic, 1, 7, vec![]);
    let mut p = t.p().clone();
    p.faced = turns
        .iter()
        .enumerate()
        .map(|(i, (coming, taken))| ghosts::FacedTurn {
            turn: i as u32 + 1,
            coming: *coming,
            taken: *taken,
        })
        .collect();
    p.extra_ghosts[0].life = 0;
    t.r = Log::new_card(p, UndoMode::Unlimited);
    table_engine::summarize(&t.r).pressure.unwrap()
}

#[test]
fn the_summary_says_whether_the_deck_held() {
    // It holds from turn 5 on.
    let s = faced(&[
        (0, 0),
        (3, 3),
        (5, 2),
        (8, 8),
        (9, 0),
        (4, 0),
        (0, 0),
        (12, 0),
    ]);
    assert_eq!((s.taken, s.stopped, s.attacks), (13, 28, 6));
    assert_eq!(s.held_since, Some(5));
    assert_eq!((s.out, s.ghosts), (1, 2));
    // It never does.
    assert_eq!(faced(&[(3, 3), (5, 0), (6, 0), (9, 9)]).held_since, None);
    // Nothing was ever lost: since the first attack; and without any there is nothing to hold.
    assert_eq!(faced(&[(0, 0), (4, 0), (4, 0), (4, 0)]).held_since, Some(2));
    assert_eq!(faced(&[(0, 0); 6]).held_since, None);
    let mut t = table(Pressure::Realistic, 0, 7, vec![]);
    t.ghost_plays(vec![theirs("Bear", 2, 2, None)]);
    t.ok(Action::PassTurn);
    // What has not been answered yet is not stopped.
    let s = table_engine::summarize(&t.r).pressure.unwrap();
    assert_eq!((s.stopped, s.attacks), (0, 0));
    // Without ghosts that fight there is no such summary.
    let (r, _) = started_with(
        initialize("g".into(), config(1), 1, 0).unwrap(),
        1,
        UndoMode::Unlimited,
    );
    assert!(table_engine::summarize(&r).pressure.is_none());
}

// ── How hard they press ──

/// The turn in which they finish somebody with 40 lives who does nothing, or who puts a 3/3 per
/// turn from the third one and blocks with them (the attacker that hurts the most, each one).
fn defeat(pressure: Pressure, extra: u8, defends: bool, seed: u64) -> u32 {
    const NEVER: u32 = 30;
    let mut c = config(1);
    c.players[0].player_deck.cards.truncate(1);
    c.variants.ghosts = Some(rules(pressure));
    c.extra_ghosts = Some(extra);
    let mut p = initialize("g".into(), c, seed, 0).unwrap();
    p.mulligan = None;
    p.turn.number = 1;
    p.turn.round = 1;
    p.options.assists.draw_at_start = false;
    let mut random = Rng::new(1);
    while p.turn.number < NEVER {
        if defends && p.turn.number >= 3 {
            do_it(
                &mut p,
                &mut random,
                Action::CreateToken {
                    from: TokenSource::Free {
                        name: "Guard".into(),
                        power: Some("3".into()),
                        toughness: Some("3".into()),
                        colors: vec!['W'],
                    },
                    amount: 1,
                    pile: false,
                    pos: None,
                },
            );
        }
        pass(&mut p, &mut random);
        if p.turn.ghosts.is_none() {
            continue;
        }
        let mut attackers: Vec<(i32, CardId)> = p
            .turn
            .ghosts
            .as_ref()
            .unwrap()
            .attacks
            .iter()
            .map(|a| (a.damage, a.card))
            .collect();
        attackers.sort_by_key(|(n, id)| (-*n, *id));
        let guards = p.zone(&ZoneRef::from(ME, Zone::Battlefield)).to_vec();
        let guards = guards
            .into_iter()
            .filter(|id| p.cards[id].origin.name == "Guard")
            .collect::<Vec<_>>();
        for (guard, (_, attacker)) in guards.iter().zip(&attackers) {
            do_it(
                &mut p,
                &mut random,
                Action::Arrow {
                    from: Endpoint::Card(*guard),
                    to: Endpoint::Card(*attacker),
                    kind: ArrowKind::Block,
                },
            );
        }
        let Some(view) = table_engine::combat::propose(&p) else {
            continue;
        };
        let f = view.fights[0].clone();
        do_it(
            &mut p,
            &mut random,
            Action::ResolveCombat {
                against: f.defender,
                outcome: f.outcome,
            },
        );
        if p.combat_deaths.is_empty() {
        } else {
            let cards = p.combat_deaths.clone();
            do_it(
                &mut p,
                &mut random,
                Action::Move {
                    cards,
                    to: Destination {
                        zone: DestinationZone::Owned(Zone::Graveyard),
                        player: None,
                        position: Position::Top,
                    },
                    how: None,
                },
            );
        }
        if p.players[0].life <= 0 {
            return p.turn.number;
        }
        pass(&mut p, &mut random);
    }
    NEVER
}

fn mean_defeat(pressure: Pressure, extra: u8, defends: bool, games: u64) -> f64 {
    let sum: u32 = (0..games)
        .map(|seed| defeat(pressure, extra, defends, seed))
        .sum();
    f64::from(sum) / games as f64
}

#[test]
fn how_long_somebody_who_does_nothing_lasts() {
    let [g, r, c] = [Pressure::Gentle, Pressure::Realistic, Pressure::Ruthless]
        .map(|p| mean_defeat(p, 0, false, 500));
    eprintln!("one ghost, nobody defends: gentle {g:.1}, realistic {r:.1}, ruthless {c:.1}");
    assert!((9.0..=12.0).contains(&r), "realistic {r}");
    assert!(g > r && r > c, "{g} {r} {c}");
}

#[test]
fn defending_lasts_longer() {
    let nothing = mean_defeat(Pressure::Realistic, 0, false, 100);
    let r = mean_defeat(Pressure::Realistic, 0, true, 100);
    let c = mean_defeat(Pressure::Ruthless, 0, true, 100);
    eprintln!("one ghost against a 3/3 per turn: realistic {r:.1}, ruthless {c:.1}");
    assert!(r > nothing + 3.0 && c <= r, "{nothing} {r} {c}");
}

#[test]
fn more_ghosts_are_a_table_and_not_an_execution() {
    let three = mean_defeat(Pressure::Realistic, 2, false, 200);
    let nine = mean_defeat(Pressure::Realistic, 8, false, 60);
    eprintln!("nobody defends: three ghosts {three:.1}, nine {nine:.1}");
    assert!(three >= 7.0 && nine >= 7.0, "{three} {nine}");
}

/// One with vigilance stays untapped, but it is already going for the player: another ghost does not
/// find it at home, or the attack that waits for an answer would be of a dead card.
#[test]
fn whoever_goes_for_the_player_does_not_block_another_ghost() {
    for seed in 0..60 {
        let mut t = table(Pressure::Ruthless, 2, seed, vec![]);
        for seat in 200..203 {
            t.plays_at(
                PlayerId(seat),
                vec![
                    theirs("Guard", 3, 3, Some("Vigilance")),
                    theirs("Ogre", 5, 5, None),
                ],
            );
        }
        let plan = planned(t.p());
        let dead: Vec<CardId> = plan.clashes.iter().flat_map(|c| c.dead.clone()).collect();
        // Each one with its name: the log tells it once the card is no longer anywhere.
        assert!(plan
            .clashes
            .iter()
            .all(|c| c.dead_names.len() == c.dead.len()
                && c.dead_names.iter().all(|n| !n.is_empty())));
        assert!(plan.attacks.iter().all(|a| !dead.contains(&a.card)));
        assert!(plan.tapped.iter().all(|c| !dead.contains(c)));
    }
}

/// Whoever would die of it blocks with everything, whatever it loses; otherwise, only what suits it.
#[test]
fn a_ghost_about_to_die_throws_what_it_has_in_the_way() {
    let clash = |life: i32| {
        (0..60)
            .find_map(|seed| {
                let mut t = table(Pressure::Ruthless, 1, seed, vec![]);
                t.ghost_plays(vec![
                    theirs("Giant", 8, 8, None),
                    theirs("Wall", 0, 9, None),
                ]);
                t.plays_at(PlayerId(201), vec![theirs("Bear", 2, 2, None)]);
                let mut p = t.p().clone();
                p.extra_ghosts[0].life = life;
                p.faced = vec![ghosts::FacedTurn {
                    turn: p.turn.number,
                    coming: 3,
                    taken: 3,
                }];
                planned(&p)
                    .clashes
                    .into_iter()
                    .find(|c| c.from == PlayerId(200))
            })
            .expect("it never attacks the other ghost")
    };
    let calm = clash(40);
    assert_eq!((calm.damage, calm.dead.len()), (8, 0), "{calm:?}");
    let last = clash(8);
    assert_eq!((last.damage, last.dead.len()), (0, 1), "{last:?}");
}
