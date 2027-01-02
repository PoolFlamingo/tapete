//! **The combat assistance** (catalogue 12): one case per rule of `combat::propose`, and
//! what confirming a combat (`ResolveCombat`) may and may not do.

mod common;

use common::*;
use table_engine::action::{Action, Intent, TokenSource};
use table_engine::combat::propose::{BlockProblem, CombatWarning};
use table_engine::combat::{effects::effect_key, propose, CombatOutcome, Fight, Hit};
use table_engine::format::{Format, Options, TeamMode, Variants};
use table_engine::model::{ArrowKind, CardOrigin, Endpoint, Game, Zone, ZoneRef};
use table_engine::setup::{initialize, Config, TableCard, TableSection};
use table_engine::view::{patch, view};
use table_engine::{CardId, Log, PlayerId, Rejection, Rng, UndoMode, Viewer};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

/// A card for the tests: `kind` is its type line, `pt` its power and toughness, `traits` its
/// own combat traits, `colors` its colours.
fn card(
    name: &str,
    kind: &str,
    pt: Option<(i32, i32)>,
    traits: &[&str],
    colors: &[char],
) -> TableCard {
    let mut o: CardOrigin = origin(name, kind, 2);
    o.info.power = pt.map(|(p, _)| p.to_string());
    o.info.toughness = pt.map(|(_, t)| t.to_string());
    o.info.combat_traits = if traits.is_empty() {
        Vec::new()
    } else {
        vec![traits.iter().map(|t| (*t).to_string()).collect()]
    };
    o.info.colors = colors.to_vec();
    o.info.combat_effect = effect_key(name);
    TableCard {
        deck_card: format!("deck-{name}"),
        section: TableSection::Deck,
        origin: o,
    }
}

fn creature(name: &str, p: i32, t: i32, traits: &[&str]) -> TableCard {
    card(name, "Creature — Test", Some((p, t)), traits, &[])
}

struct T {
    r: Log,
    random: Rng,
    t: u64,
}

/// A started table with the combat assistance and these extra cards for each player.
fn table_with(c: Config, extra: Vec<Vec<TableCard>>) -> T {
    let mut c = c;
    c.variants.combat = true;
    for (j, cards) in c.players.iter_mut().zip(extra) {
        j.player_deck.cards.extend(cards);
    }
    let n = c.players.len();
    let mut r = Log::new_card(
        initialize("c".into(), c, 7, 1_000).unwrap(),
        UndoMode::Unlimited,
    );
    let mut random = Rng::new(5);
    for j in 0..n {
        r.process(
            &Intent {
                actor: PlayerId(j as u8),
                action: Action::KeepHand { to_bottom: vec![] },
            },
            &mut random,
            2_000,
        )
        .unwrap();
    }
    T {
        r,
        random,
        t: 3_000,
    }
}

fn table(a: Vec<TableCard>, b: Vec<TableCard>) -> T {
    table_with(config(2), vec![a, b])
}

impl T {
    fn p(&self) -> &Game {
        self.r.game()
    }

    fn act(&mut self, actor: PlayerId, action: Action) -> Result<(), Rejection> {
        self.t += 1;
        self.r
            .process(&Intent { actor, action }, &mut self.random, self.t)
            .map(|_| ())
    }

    fn ok(&mut self, actor: PlayerId, action: Action) {
        let what = format!("{action:?}");
        if let Err(e) = self.act(actor, action) {
            panic!("{what}: {e:?}");
        }
    }

    fn id(&self, name: &str) -> CardId {
        *self
            .p()
            .cards
            .iter()
            .find(|(_, c)| c.origin.name == name)
            .unwrap_or_else(|| panic!("there is no {name}"))
            .0
    }

    /// The card onto its owner's battlefield.
    fn play(&mut self, name: &str) -> CardId {
        let id = self.id(name);
        let owner = self.p().cards[&id].owner;
        self.ok(
            owner,
            Action::Move {
                cards: vec![id],
                to: battlefield(),
                how: None,
            },
        );
        id
    }

    fn attack(&mut self, card: CardId, to: Endpoint) {
        let who = self.p().cards[&card].controller;
        self.ok(
            who,
            Action::Arrow {
                from: Endpoint::Card(card),
                to,
                kind: ArrowKind::Attack,
            },
        );
    }

    fn block(&mut self, blocker: CardId, attacker: CardId) {
        let who = self.p().cards[&blocker].controller;
        self.ok(
            who,
            Action::Arrow {
                from: Endpoint::Card(blocker),
                to: Endpoint::Card(attacker),
                kind: ArrowKind::Block,
            },
        );
    }

    fn fight(&self) -> Fight {
        propose(self.p()).expect("a combat").fights[0].clone()
    }

    fn fight_against(&self, e: Endpoint) -> Fight {
        propose(self.p())
            .expect("a combat")
            .fights
            .into_iter()
            .find(|f| f.defender == e)
            .expect("that combat")
    }

    fn keyword(&mut self, card: CardId, keyword: &str) {
        let who = self.p().cards[&card].controller;
        self.ok(
            who,
            Action::KeywordCounter {
                cards: vec![card],
                keyword: keyword.into(),
                value: true,
            },
        );
    }

    fn effect(&mut self, player: PlayerId, effect: &str) {
        self.ok(
            player,
            Action::CombatEffect {
                player,
                effect: effect.into(),
                value: true,
            },
        );
    }
}

fn battlefield() -> table_engine::action::Destination {
    table_engine::action::Destination {
        zone: table_engine::action::DestinationZone::Owned(Zone::Battlefield),
        position: table_engine::action::Position::Top,
        player: None,
    }
}

fn hit(f: &Fight, e: Endpoint) -> Hit {
    f.outcome
        .hits
        .iter()
        .find(|h| h.to == e)
        .cloned()
        .unwrap_or(Hit {
            to: e,
            life: 0,
            poison: 0,
            commander: Vec::new(),
        })
}

fn gain(f: &Fight, j: PlayerId) -> i32 {
    f.outcome
        .gains
        .iter()
        .find(|(x, _)| *x == j)
        .map_or(0, |(_, n)| *n)
}

fn counter(f: &Fight, id: CardId, kind: &str) -> i32 {
    f.outcome
        .counters
        .iter()
        .filter(|(c, k, _)| *c == id && k == kind)
        .map(|(_, _, n)| *n)
        .sum()
}

fn block_warning(f: &Fight, reason: BlockProblem) -> bool {
    f.warnings
        .iter()
        .any(|w| matches!(w, CombatWarning::IllegalBlock { reason: r, .. } if *r == reason))
}

const VS_B: Endpoint = Endpoint::Player(B);

// ── Damage ──

#[test]
fn unblocked_damage_goes_to_the_player() {
    let mut t = table(vec![creature("Ogre", 3, 3, &[])], vec![]);
    let ogre = t.play("Ogre");
    t.attack(ogre, VS_B);
    let f = t.fight();
    assert_eq!(f.confirmer, B);
    assert_eq!(hit(&f, VS_B).life, 3);
    assert!(f.outcome.dies.is_empty());
}

#[test]
fn trample_assigns_lethal_and_the_rest_goes_through() {
    let mut t = table(
        vec![creature("Wurm", 5, 5, &["Trample"])],
        vec![creature("Pup", 2, 2, &[])],
    );
    let wurm = t.play("Wurm");
    let pup = t.play("Pup");
    t.attack(wurm, VS_B);
    t.block(pup, wurm);
    let f = t.fight();
    assert_eq!(hit(&f, VS_B).life, 3);
    assert_eq!(f.outcome.dies, vec![pup]);
}

#[test]
fn trample_with_deathtouch_needs_only_one_per_blocker() {
    let mut t = table(
        vec![creature("Hydra", 5, 5, &["Trample", "Deathtouch"])],
        vec![creature("Wall 1", 4, 4, &[]), creature("Wall 2", 4, 4, &[])],
    );
    let hydra = t.play("Hydra");
    let w1 = t.play("Wall 1");
    let w2 = t.play("Wall 2");
    t.attack(hydra, VS_B);
    t.block(w1, hydra);
    t.block(w2, hydra);
    let f = t.fight();
    assert_eq!(hit(&f, VS_B).life, 3);
    assert!(f.outcome.dies.contains(&w1) && f.outcome.dies.contains(&w2));
    assert!(f.outcome.dies.contains(&hydra), "8 damage to a 5/5");
}

#[test]
fn lifelink_gains_for_whoever_controls_it() {
    let mut t = table(
        vec![
            creature("Vampire", 3, 3, &["Lifelink"]),
            creature("Bat", 1, 1, &["Lifelink", "Flying"]),
        ],
        vec![creature("Cleric", 1, 4, &["Lifelink"])],
    );
    let vampire = t.play("Vampire");
    let bat = t.play("Bat");
    let cleric = t.play("Cleric");
    t.attack(vampire, VS_B);
    t.attack(bat, VS_B);
    t.block(cleric, vampire);
    let f = t.fight();
    assert_eq!(gain(&f, A), 4, "3 to the cleric and 1 to the player");
    assert_eq!(gain(&f, B), 1);
    assert_eq!(hit(&f, VS_B).life, 1);
}

#[test]
fn first_strike_kills_the_blocker_before_it_strikes() {
    let mut t = table(
        vec![creature("Knight", 3, 1, &["First strike"])],
        vec![creature("Bear", 2, 2, &[])],
    );
    let knight = t.play("Knight");
    let bear = t.play("Bear");
    t.attack(knight, VS_B);
    t.block(bear, knight);
    let f = t.fight();
    assert_eq!(f.outcome.dies, vec![bear]);
}

#[test]
fn double_strike_unblocked_hits_twice() {
    let mut t = table(vec![creature("Duelist", 2, 2, &["Double strike"])], vec![]);
    let d = t.play("Duelist");
    t.attack(d, VS_B);
    assert_eq!(hit(&t.fight(), VS_B).life, 4);
}

#[test]
fn infect_gives_poison_and_minus_counters() {
    let mut t = table(
        vec![
            creature("Phyrexian", 2, 2, &["Infect"]),
            creature("Rat", 1, 1, &["Infect"]),
        ],
        vec![creature("Troll", 3, 3, &[])],
    );
    let ph = t.play("Phyrexian");
    let rat = t.play("Rat");
    let troll = t.play("Troll");
    t.attack(ph, VS_B);
    t.attack(rat, VS_B);
    t.block(troll, ph);
    let f = t.fight();
    let h = hit(&f, VS_B);
    assert_eq!((h.life, h.poison), (0, 1));
    assert_eq!(counter(&f, troll, "-1/-1"), 2);
    assert!(!f.outcome.dies.contains(&troll));
}

#[test]
fn wither_gives_minus_counters() {
    let mut t = table(
        vec![creature("Witherer", 3, 3, &["Wither"])],
        vec![creature("Ox", 1, 3, &[])],
    );
    let w = t.play("Witherer");
    let ox = t.play("Ox");
    t.attack(w, VS_B);
    t.block(ox, w);
    let f = t.fight();
    assert_eq!(counter(&f, ox, "-1/-1"), 3);
    assert!(f.outcome.dies.contains(&ox), "0 toughness");
}

#[test]
fn commander_damage_is_apart_from_life() {
    let mut cmd = creature("Captain", 3, 3, &[]);
    cmd.origin.info.is_commander = true;
    let mut t = table(vec![cmd, creature("Soldier", 2, 2, &[])], vec![]);
    let captain = t.play("Captain");
    let soldier = t.play("Soldier");
    t.attack(captain, VS_B);
    t.attack(soldier, VS_B);
    let h = hit(&t.fight(), VS_B);
    assert_eq!(h.life, 2, "the commander's 3 go through commander damage");
    assert_eq!(h.commander.len(), 1);
    assert_eq!(
        (
            h.commander[0].card,
            h.commander[0].damage,
            h.commander[0].takes_life
        ),
        (captain, 3, true)
    );
}

#[test]
fn toughness_damage_from_arcades() {
    let arcades = card(
        "Arcades, the Strategist",
        "Legendary Creature — Elder Dragon",
        Some((3, 5)),
        &["Flying", "Vigilance"],
        &['W', 'U', 'G'],
    );
    let mut t = table(
        vec![arcades, creature("Wall of Stone", 0, 5, &["Defender"])],
        vec![],
    );
    t.play("Arcades, the Strategist");
    let wall = t.play("Wall of Stone");
    t.attack(wall, VS_B);
    let f = t.fight();
    assert_eq!(hit(&f, VS_B).life, 5);
    assert!(f.attackers[0].by_toughness);
    assert!(
        !f.warnings
            .iter()
            .any(|w| matches!(w, CombatWarning::AttackerHasDefender { .. })),
        "Arcades lets it attack"
    );
}

#[test]
fn what_the_assistance_counts_by_itself_is_seen_on_the_cards() {
    let walls = vec![
        creature("Arcades, the Strategist", 3, 5, &[]),
        creature("Shapeshifter", 0, 0, &[]),
    ];
    let mut t = table(walls, vec![creature("Theirs", 1, 1, &["Defender"])]);
    let arcades = t.play("Arcades, the Strategist");
    let (shape, theirs) = (t.play("Shapeshifter"), t.play("Theirs"));
    let given = |t: &T, id: CardId| -> Vec<(CardId, usize)> {
        let v = view(t.p(), Viewer::Player(A));
        let c = v.cards.into_iter().find(|c| c.id == id).unwrap();
        c.given.iter().map(|g| (g.source, g.traits.len())).collect()
    };
    assert!(given(&t, shape).is_empty(), "it has no defender yet");
    // Corrupted Shapeshifter enters as a 0/12 with defender, both put by hand.
    t.ok(
        A,
        Action::SetPt {
            cards: vec![shape],
            row: table_engine::action::PtRow::Fixed,
            value: Some((0, 12)),
        },
    );
    t.keyword(shape, "Defender");
    assert_eq!(given(&t, shape), [(arcades, 2)]);
    assert!(given(&t, theirs).is_empty());
    t.attack(shape, VS_B);
    assert_eq!(hit(&t.fight(), VS_B).life, 12);
    // Gone Arcades, the card is sent again without it.
    let mut to = battlefield();
    to.zone = table_engine::action::DestinationZone::Owned(Zone::Graveyard);
    let leaves = Action::Move {
        cards: vec![arcades],
        to,
        how: None,
    };
    let intent = Intent {
        actor: A,
        action: leaves,
    };
    let done = t.r.process(&intent, &mut t.random, 9_000).unwrap();
    let p = patch(t.p(), &done.touched, Viewer::Player(A));
    let sent = p.cards.iter().find(|c| c.id == shape).unwrap();
    assert!(sent.given.is_empty());
}

#[test]
fn a_wall_without_arcades_warns_and_hits_for_its_power() {
    let mut t = table(vec![creature("Wall of Stone", 0, 5, &["Defender"])], vec![]);
    let wall = t.play("Wall of Stone");
    t.attack(wall, VS_B);
    let f = t.fight();
    assert_eq!(hit(&f, VS_B).life, 0);
    assert!(f
        .warnings
        .iter()
        .any(|w| matches!(w, CombatWarning::AttackerHasDefender { .. })));
}

#[test]
fn exalted_only_when_attacking_alone() {
    let mut t = table(
        vec![
            creature("Squire", 2, 2, &[]),
            creature("Angel", 1, 1, &["Exalted"]),
        ],
        vec![],
    );
    let squire = t.play("Squire");
    t.play("Angel");
    t.attack(squire, VS_B);
    assert_eq!(hit(&t.fight(), VS_B).life, 3);
}

#[test]
fn exalted_counts_every_defender() {
    let mut c = config(3);
    c.options = Options::factory_default(Format::Commander, &Variants::default(), 3);
    let mut t = table_with(
        c,
        vec![
            vec![
                creature("Squire", 2, 2, &[]),
                creature("Page", 2, 2, &[]),
                creature("Angel", 1, 1, &["Exalted"]),
            ],
            vec![],
            vec![],
        ],
    );
    let squire = t.play("Squire");
    let page = t.play("Page");
    t.play("Angel");
    t.attack(squire, VS_B);
    t.attack(page, Endpoint::Player(PlayerId(2)));
    assert_eq!(
        hit(&t.fight_against(VS_B), VS_B).life,
        2,
        "two attackers: no exalted"
    );
}

#[test]
fn a_planeswalker_loses_loyalty() {
    let mut t = table(vec![creature("Ogre", 3, 3, &[])], vec![]);
    let ogre = t.play("Ogre");
    let garruk = t
        .p()
        .cards
        .values()
        .find(|c| c.owner == B && c.origin.name == "Garruk")
        .unwrap()
        .id;
    t.ok(
        B,
        Action::Move {
            cards: vec![garruk],
            to: battlefield(),
            how: None,
        },
    );
    t.attack(ogre, Endpoint::Card(garruk));
    let f = t.fight();
    assert_eq!(f.defender, VS_B);
    assert_eq!(counter(&f, garruk, "loyalty"), -3);
    assert!(f.outcome.dies.contains(&garruk), "3 loyalty");
    assert!(f.outcome.hits.is_empty());
}

#[test]
fn against_the_ghost_the_attacker_confirms() {
    let mut c = config(1);
    c.options = Options::factory_default(Format::Commander, &Variants::default(), 1);
    let mut t = table_with(c, vec![vec![creature("Ogre", 3, 3, &[])]]);
    let ogre = t.play("Ogre");
    t.attack(ogre, Endpoint::Ghost);
    let f = t.fight();
    assert_eq!(f.confirmer, A);
    assert_eq!(hit(&f, Endpoint::Ghost).life, 3);
    let life = t.p().ghost.as_ref().unwrap().life;
    t.ok(
        A,
        Action::ResolveCombat {
            against: Endpoint::Ghost,
            outcome: f.outcome,
        },
    );
    assert_eq!(t.p().ghost.as_ref().unwrap().life, life - 3);
}

#[test]
fn a_blocker_of_two_splits_its_damage() {
    let mut t = table(
        vec![creature("Rat 1", 1, 1, &[]), creature("Rat 2", 1, 1, &[])],
        vec![creature("Giant", 3, 3, &["Blocks an additional creature"])],
    );
    let r1 = t.play("Rat 1");
    let r2 = t.play("Rat 2");
    let giant = t.play("Giant");
    t.attack(r1, VS_B);
    t.attack(r2, VS_B);
    t.block(giant, r1);
    t.block(giant, r2);
    let f = t.fight();
    assert!(f.outcome.dies.contains(&r1) && f.outcome.dies.contains(&r2));
    assert!(!block_warning(&f, BlockProblem::TooManyBlocks));
}

#[test]
fn protection_from_creatures_prevents_damage_and_lifelink() {
    let mut t = table(
        vec![creature("Vampire", 3, 3, &["Lifelink"])],
        vec![creature("Monk", 1, 1, &["Protection from creatures"])],
    );
    let v = t.play("Vampire");
    let monk = t.play("Monk");
    t.attack(v, VS_B);
    t.block(monk, v);
    let f = t.fight();
    assert!(!f.outcome.dies.contains(&monk));
    assert_eq!(gain(&f, A), 0);
}

#[test]
fn flanking_kills_a_one_toughness_blocker_before_damage() {
    let mut t = table(
        vec![creature("Rider", 2, 2, &["Flanking"])],
        vec![creature("Pikeman", 3, 1, &[])],
    );
    let rider = t.play("Rider");
    let pike = t.play("Pikeman");
    t.attack(rider, VS_B);
    t.block(pike, rider);
    let f = t.fight();
    assert_eq!(f.outcome.dies, vec![pike]);
}

#[test]
fn a_siege_the_attacker_controls_is_confirmed_by_the_attacker() {
    let mut t = table(
        vec![
            creature("Ogre", 3, 3, &[]),
            card("Invasion", "Battle — Siege", None, &[], &[]),
        ],
        vec![creature("Guard", 1, 1, &[])],
    );
    let ogre = t.play("Ogre");
    let siege = t.play("Invasion");
    t.attack(ogre, Endpoint::Card(siege));
    let guard = t.play("Guard");
    t.block(guard, ogre);
    let f = t.fight();
    assert_eq!(f.defender, Endpoint::Card(siege));
    assert_eq!(f.confirmer, A);
    assert!(f.outcome.dies.contains(&guard));
    // Without defense counters it only warns.
    assert!(f
        .warnings
        .iter()
        .all(|w| !matches!(w, CombatWarning::NoDefenseCounters { .. })));
}

// ── What changes the damage ──

#[test]
fn furnace_of_rath_doubles() {
    let mut t = table(
        vec![
            creature("Ogre", 3, 3, &[]),
            card("Furnace of Rath", "Enchantment", None, &[], &['R']),
        ],
        vec![],
    );
    let ogre = t.play("Ogre");
    t.play("Furnace of Rath");
    t.attack(ogre, VS_B);
    assert_eq!(hit(&t.fight(), VS_B).life, 6);
}

#[test]
fn a_fog_prevents_everything() {
    let mut t = table(
        vec![creature("Vampire", 3, 3, &["Lifelink"])],
        vec![creature("Bear", 2, 2, &[])],
    );
    let v = t.play("Vampire");
    let bear = t.play("Bear");
    t.attack(v, VS_B);
    t.block(bear, v);
    t.effect(B, "~Prevent combat damage");
    let f = t.fight();
    assert!(f.outcome.dies.is_empty());
    assert_eq!(gain(&f, A), 0);
}

#[test]
fn torbran_adds_before_doubling() {
    let torbran = card(
        "Torbran, Thane of Red Fell",
        "Legendary Creature — Dwarf Noble",
        Some((2, 4)),
        &[],
        &['R'],
    );
    let mut t = table(
        vec![
            card("Goblin", "Creature — Goblin", Some((3, 3)), &[], &['R']),
            torbran,
        ],
        vec![],
    );
    let goblin = t.play("Goblin");
    t.play("Torbran, Thane of Red Fell");
    t.effect(A, "Double damage");
    t.attack(goblin, VS_B);
    assert_eq!(hit(&t.fight(), VS_B).life, 10);
}

// ── Who can block whom (warnings) ──

#[test]
fn flying_needs_flying_or_reach() {
    let mut t = table(
        vec![creature("Drake", 2, 2, &["Flying"])],
        vec![creature("Spider", 1, 3, &[])],
    );
    let drake = t.play("Drake");
    let spider = t.play("Spider");
    t.attack(drake, VS_B);
    t.block(spider, drake);
    assert!(block_warning(&t.fight(), BlockProblem::Flying));
    t.keyword(spider, "~Reach");
    assert!(!block_warning(&t.fight(), BlockProblem::Flying));
}

#[test]
fn menace_with_one_blocker_warns() {
    let mut t = table(
        vec![creature("Brute", 3, 3, &["Menace"])],
        vec![creature("Bear", 2, 2, &[])],
    );
    let brute = t.play("Brute");
    let bear = t.play("Bear");
    t.attack(brute, VS_B);
    t.block(bear, brute);
    assert!(t
        .fight()
        .warnings
        .iter()
        .any(|w| matches!(w, CombatWarning::Menace { .. })));
}

#[test]
fn islandwalk_against_an_island() {
    let mut t = table(
        vec![creature("Merfolk", 2, 2, &["Islandwalk"])],
        vec![
            creature("Bear", 2, 2, &[]),
            card("Isle", "Basic Land — Island", None, &[], &[]),
        ],
    );
    let merfolk = t.play("Merfolk");
    let bear = t.play("Bear");
    t.attack(merfolk, VS_B);
    t.block(bear, merfolk);
    assert!(!block_warning(&t.fight(), BlockProblem::Landwalk));
    t.play("Isle");
    assert!(block_warning(&t.fight(), BlockProblem::Landwalk));
}

#[test]
fn protection_from_red_warns_and_prevents() {
    let mut t = table(
        vec![creature("Knight", 2, 2, &["Protection from red"])],
        vec![card(
            "Goblin",
            "Creature — Goblin",
            Some((2, 2)),
            &[],
            &['R'],
        )],
    );
    let knight = t.play("Knight");
    let goblin = t.play("Goblin");
    t.attack(knight, VS_B);
    t.block(goblin, knight);
    let f = t.fight();
    assert!(block_warning(&f, BlockProblem::Protection));
    assert!(
        !f.outcome.dies.contains(&knight),
        "the red damage is prevented"
    );
    assert!(f.outcome.dies.contains(&goblin));
}

#[test]
fn nobody_blocks_under_a_falter() {
    let mut t = table(
        vec![creature("Ogre", 3, 3, &[])],
        vec![creature("Bear", 2, 2, &[])],
    );
    let ogre = t.play("Ogre");
    let bear = t.play("Bear");
    t.attack(ogre, VS_B);
    t.block(bear, ogre);
    t.effect(A, "~Creatures can't block");
    assert!(block_warning(&t.fight(), BlockProblem::NoBlocking));
}

#[test]
fn lure_and_blazing_archon_warn() {
    let archon = card(
        "Blazing Archon",
        "Creature — Archon",
        Some((5, 6)),
        &["Flying"],
        &['W'],
    );
    let mut t = table(
        vec![creature("Bait", 1, 1, &["Must be blocked"])],
        vec![creature("Bear", 2, 2, &[]), archon],
    );
    let bait = t.play("Bait");
    t.play("Bear");
    t.play("Blazing Archon");
    t.attack(bait, VS_B);
    let f = t.fight();
    assert!(f
        .warnings
        .iter()
        .any(|w| matches!(w, CombatWarning::MustBeBlocked { .. })));
    assert!(f
        .warnings
        .iter()
        .any(|w| matches!(w, CombatWarning::CantBeAttacked { player } if *player == B)));
}

// ── Confirming ──

fn protected_table(a: Vec<TableCard>, b: Vec<TableCard>) -> T {
    let mut c = config(2);
    c.options.others_battlefield_protected = true;
    table_with(c, vec![a, b])
}

#[test]
fn blocking_with_someone_elses_card_or_a_non_attacker_is_refused() {
    let mut t = protected_table(
        vec![creature("Ogre", 3, 3, &[]), creature("Elf", 1, 1, &[])],
        vec![creature("Bear", 2, 2, &[])],
    );
    let ogre = t.play("Ogre");
    let elf = t.play("Elf");
    let bear = t.play("Bear");
    t.attack(ogre, VS_B);
    let block = |from, to| Action::Arrow {
        from: Endpoint::Card(from),
        to: Endpoint::Card(to),
        kind: ArrowKind::Block,
    };
    assert_eq!(t.act(B, block(elf, ogre)), Err(Rejection::NotPermitted));
    assert_eq!(t.act(B, block(bear, elf)), Err(Rejection::NotAllowed));
}

#[test]
fn only_the_defender_confirms_and_only_once() {
    let mut t = protected_table(vec![creature("Ogre", 3, 3, &[])], vec![]);
    let ogre = t.play("Ogre");
    t.attack(ogre, VS_B);
    let outcome = t.fight().outcome;
    let resolve = |o: CombatOutcome| Action::ResolveCombat {
        against: VS_B,
        outcome: o,
    };
    assert_eq!(
        t.act(A, resolve(outcome.clone())),
        Err(Rejection::NotPermitted)
    );
    let life = t.p().player(B).unwrap().life;
    t.ok(B, resolve(outcome.clone()));
    assert_eq!(t.p().player(B).unwrap().life, life - 3);
    assert!(t.p().arrows.is_empty());
    assert_eq!(
        t.act(B, resolve(outcome)),
        Err(Rejection::NotAllowed),
        "the combat closed"
    );
}

#[test]
fn confirming_touches_only_that_combat() {
    let mut t = table(
        vec![creature("Ogre", 3, 3, &[]), creature("Elf", 1, 1, &[])],
        vec![],
    );
    let ogre = t.play("Ogre");
    let elf = t.play("Elf");
    t.attack(ogre, VS_B);
    let mut o = t.fight().outcome;
    o.hits[0].to = Endpoint::Player(A);
    let r = t.act(
        B,
        Action::ResolveCombat {
            against: VS_B,
            outcome: o,
        },
    );
    assert_eq!(r, Err(Rejection::NotPermitted), "a hit to another player");
    let mut o = t.fight().outcome;
    o.counters.push((elf, "-1/-1".into(), 1));
    let r = t.act(
        B,
        Action::ResolveCombat {
            against: VS_B,
            outcome: o,
        },
    );
    assert_eq!(
        r,
        Err(Rejection::NotPermitted),
        "counters on a card outside the combat"
    );
}

#[test]
fn without_the_assistance_there_is_nothing_to_confirm() {
    let (mut r, mut random) = started(2, UndoMode::Unlimited);
    let ogre = r
        .game()
        .cards
        .values()
        .find(|c| c.owner == A && c.origin.info.is_creature)
        .unwrap()
        .id;
    r.process(
        &Intent {
            actor: A,
            action: Action::Move {
                cards: vec![ogre],
                to: battlefield(),
                how: None,
            },
        },
        &mut random,
        3_000,
    )
    .unwrap();
    r.process(
        &Intent {
            actor: A,
            action: Action::Arrow {
                from: Endpoint::Card(ogre),
                to: VS_B,
                kind: ArrowKind::Attack,
            },
        },
        &mut random,
        3_001,
    )
    .unwrap();
    assert!(propose(r.game()).is_none());
    let v = view(r.game(), Viewer::Player(B));
    assert!(v.general.combat.is_none());
    let res = r.process(
        &Intent {
            actor: B,
            action: Action::ResolveCombat {
                against: VS_B,
                outcome: CombatOutcome::default(),
            },
        },
        &mut random,
        3_002,
    );
    assert_eq!(res.err(), Some(Rejection::NotAllowed));
}

#[test]
fn one_undo_takes_the_whole_combat_back() {
    let mut t = table(
        vec![creature("Witherer", 3, 3, &["Wither", "Lifelink"])],
        vec![creature("Ox", 1, 4, &[])],
    );
    let w = t.play("Witherer");
    let ox = t.play("Ox");
    t.attack(w, VS_B);
    t.block(ox, w);
    let before = t.p().clone();
    let outcome = t.fight().outcome;
    t.ok(
        B,
        Action::ResolveCombat {
            against: VS_B,
            outcome,
        },
    );
    assert_eq!(t.p().cards[&ox].counters.get("-1/-1"), Some(&3));
    assert!(t.p().arrows.is_empty());
    t.ok(B, Action::Undo { until: None });
    assert_eq!(t.p().cards[&ox].counters, before.cards[&ox].counters);
    assert_eq!(t.p().arrows, before.arrows);
    assert_eq!(
        t.p().player(A).unwrap().life,
        before.player(A).unwrap().life
    );
    assert!(t.p().combat_deaths.is_empty());
}

#[test]
fn deaths_wait_for_their_controller_and_go_with_the_turn() {
    let mut t = table(
        vec![creature("Ogre", 3, 3, &[])],
        vec![creature("Bear", 2, 2, &[])],
    );
    let ogre = t.play("Ogre");
    let bear = t.play("Bear");
    t.attack(ogre, VS_B);
    t.block(bear, ogre);
    let outcome = t.fight().outcome;
    t.ok(
        B,
        Action::ResolveCombat {
            against: VS_B,
            outcome,
        },
    );
    assert_eq!(t.p().combat_deaths, vec![bear]);
    t.ok(
        B,
        Action::Move {
            cards: vec![bear],
            to: table_engine::action::Destination {
                zone: table_engine::action::DestinationZone::Owned(Zone::Graveyard),
                ..battlefield()
            },
            how: None,
        },
    );
    assert!(t.p().combat_deaths.is_empty(), "it left the battlefield");
}

#[test]
fn shared_life_takes_the_damage_in_two_headed_giant() {
    let variants = Variants {
        teams: TeamMode::TwoHeadedGiant,
        ..Variants::default()
    };
    let mut c = config(4);
    c.options = Options::factory_default(Format::Commander, &variants, 4);
    c.variants = variants;
    let mut t = table_with(
        c,
        vec![
            vec![creature("Ogre", 3, 3, &[])],
            vec![],
            vec![],
            vec![creature("Bear", 2, 2, &[])],
        ],
    );
    let ogre = t.play("Ogre");
    t.attack(ogre, Endpoint::Player(PlayerId(2)));
    // The teammate of the defender may block.
    let bear = t.play("Bear");
    t.block(bear, ogre);
    let f = t.fight();
    assert!(f.outcome.dies.contains(&bear));
    let mut t2 = table_with(
        {
            let variants = Variants {
                teams: TeamMode::TwoHeadedGiant,
                ..Variants::default()
            };
            let mut c = config(4);
            c.options = Options::factory_default(Format::Commander, &variants, 4);
            c.variants = variants;
            c
        },
        vec![vec![creature("Ogre", 3, 3, &[])], vec![], vec![], vec![]],
    );
    let ogre = t2.play("Ogre");
    t2.attack(ogre, Endpoint::Player(PlayerId(2)));
    let outcome = t2.fight().outcome;
    let team = t2.p().team_of(PlayerId(2)).unwrap();
    let shared = |g: &Game| {
        g.teams
            .iter()
            .find(|e| e.id == team)
            .unwrap()
            .shared_life
            .unwrap()
    };
    let before = shared(t2.p());
    t2.ok(
        PlayerId(2),
        Action::ResolveCombat {
            against: Endpoint::Player(PlayerId(2)),
            outcome,
        },
    );
    assert_eq!(shared(t2.p()), before - 3);
}

#[test]
fn effects_of_a_turn_go_with_it() {
    let mut t = table(vec![], vec![]);
    t.effect(A, "~Prevent combat damage");
    t.effect(A, "Double damage");
    assert_eq!(
        t.act(
            A,
            Action::CombatEffect {
                player: A,
                effect: "Haste".into(),
                value: true
            }
        ),
        Err(Rejection::Limit)
    );
    t.ok(A, Action::PassTurn);
    let left: Vec<&String> = t.p().player(A).unwrap().combat_effects.iter().collect();
    assert_eq!(left, vec!["Double damage"]);
}

// ── The view ──

#[test]
fn the_proposal_stays_up_to_date() {
    let mut t = table(
        vec![creature("Ogre", 3, 3, &[])],
        vec![creature("Bear", 2, 2, &[])],
    );
    let ogre = t.play("Ogre");
    let bear = t.play("Bear");
    t.attack(ogre, VS_B);
    t.block(bear, ogre);
    let v = view(t.p(), Viewer::Spectator);
    assert_eq!(v.general.combat.unwrap().fights[0].outcome.dies, vec![bear]);
    // The bear grows after blocking: a patch with the new proposal.
    t.t += 1;
    let h =
        t.r.process(
            &Intent {
                actor: B,
                action: Action::Counter {
                    cards: vec![bear],
                    kind: "+1/+1".into(),
                    delta: 2,
                },
            },
            &mut t.random,
            t.t,
        )
        .unwrap();
    let pa = patch(t.r.game(), &h.touched, Viewer::Player(A));
    let fight = &pa.general.expect("general").combat.expect("combat").fights[0];
    assert!(!fight.outcome.dies.contains(&bear), "a 4/4 survives the 3");
    let _ = ZoneRef::from(A, Zone::Battlefield);
}

#[test]
fn an_attack_arrow_to_an_attacker_is_a_block_as_before() {
    // Before `Block` arrows, a block was drawn with «Attack / target» from the blocker to the
    // attacker: it still counts, and confirming the combat takes that arrow away too.
    let mut t = table(
        vec![creature("Ogre", 3, 3, &[])],
        vec![creature("Bear", 2, 2, &[])],
    );
    let ogre = t.play("Ogre");
    let bear = t.play("Bear");
    t.attack(ogre, VS_B);
    t.attack(bear, Endpoint::Card(ogre));
    let f = t.fight();
    assert_eq!(
        propose(t.p()).unwrap().fights.len(),
        1,
        "the bear does not attack"
    );
    assert_eq!(f.attackers[0].blockers, vec![bear]);
    assert_eq!(f.outcome.dies, vec![bear]);
    assert_eq!(hit(&f, VS_B).life, 0);
    t.ok(
        B,
        Action::ResolveCombat {
            against: VS_B,
            outcome: f.outcome,
        },
    );
    assert!(t.p().arrows.is_empty());
}

#[test]
fn an_attack_arrow_to_a_creature_that_does_not_attack_is_no_combat() {
    let mut t = table(
        vec![creature("Ogre", 3, 3, &[])],
        vec![creature("Bear", 2, 2, &[])],
    );
    let ogre = t.play("Ogre");
    let bear = t.play("Bear");
    t.attack(ogre, Endpoint::Card(bear));
    assert!(propose(t.p()).is_none(), "creatures are not attacked");
}

// ── Piles ──

/// A pile of `n` tokens of `power`/`toughness` on A's battlefield.
fn pile(t: &mut T, name: &str, pt: (i32, i32), n: u32) -> CardId {
    t.ok(
        A,
        Action::CreateToken {
            from: TokenSource::Free {
                name: name.into(),
                power: Some(pt.0.to_string()),
                toughness: Some(pt.1.to_string()),
                colors: vec![],
            },
            amount: n,
            pile: true,
            pos: None,
        },
    );
    t.id(name)
}

fn total(f: &Fight) -> i32 {
    f.outcome.hits.iter().map(|h| h.life).sum()
}

#[test]
fn every_token_of_a_pile_deals_its_damage() {
    let mut t = table(vec![], vec![creature("Wall", 0, 9, &[])]);
    let fish = pile(&mut t, "Fish", (5, 4), 3);
    t.keyword(fish, "Lifelink");
    t.attack(fish, VS_B);
    let f = t.fight();
    assert_eq!(f.attackers[0].count, 3);
    assert_eq!(hit(&f, VS_B).life, 15);
    assert_eq!(gain(&f, A), 15);
    // Blocked, it is only one of them: the other two still hit.
    let wall = t.play("Wall");
    t.block(wall, fish);
    let f = t.fight();
    assert_eq!(hit(&f, VS_B).life, 10);
    assert!(f
        .warnings
        .contains(&CombatWarning::PileBlocked { attacker: fish }));
}

#[test]
fn the_rest_of_a_pile_hits_even_if_the_blocked_one_dies_first() {
    let mut t = table(vec![], vec![creature("Knight", 9, 9, &["First strike"])]);
    let fish = pile(&mut t, "Fish", (2, 2), 3);
    let knight = t.play("Knight");
    t.attack(fish, VS_B);
    t.block(knight, fish);
    let f = t.fight();
    assert_eq!(hit(&f, VS_B).life, 4);
    assert_eq!(f.outcome.dies, vec![fish]);
}

#[test]
fn a_pile_does_not_attack_alone() {
    let mut t = table(vec![creature("Angel", 1, 1, &["Exalted"])], vec![]);
    t.play("Angel");
    let fish = pile(&mut t, "Fish", (2, 2), 2);
    t.attack(fish, VS_B);
    assert_eq!(total(&t.fight()), 4);
}

#[test]
fn a_pile_attacks_several_targets_as_one_event() {
    let mut c = config(3);
    c.options = Options::factory_default(Format::Commander, &Variants::default(), 3);
    let mut t = table_with(c, vec![vec![], vec![], vec![]]);
    let fish = pile(&mut t, "Fish", (2, 2), 6);
    let third = Endpoint::Player(PlayerId(2));
    t.ok(
        A,
        Action::Counter {
            cards: vec![fish],
            kind: "+1/+1".into(),
            delta: 1,
        },
    );
    t.ok(
        A,
        Action::AttackFromPile {
            pile: fish,
            parts: vec![(VS_B, 3), (third, 2)],
            tap: true,
        },
    );
    // The one left behind neither attacks nor taps, and the counters go with each part.
    assert_eq!(t.p().cards[&fish].amount, 1);
    assert!(!t.p().cards[&fish].tapped);
    let attackers: Vec<_> = t.p().arrows.iter().map(|f| (f.from, f.to)).collect();
    assert_eq!(attackers.len(), 2);
    let mut spots = vec![t.p().cards[&fish].pos.unwrap()];
    for (from, _) in &attackers {
        let Endpoint::Card(id) = from else { panic!() };
        let c = &t.p().cards[id];
        assert!(c.tapped && c.is_token && *id != fish);
        assert_eq!(c.counters["+1/+1"], 1);
        spots.push(c.pos.unwrap());
    }
    for (i, a) in spots.iter().enumerate() {
        for b in &spots[..i] {
            assert!(a.x.abs_diff(b.x) >= 900, "they do not cover each other");
        }
    }
    assert_eq!(hit(&t.fight_against(VS_B), VS_B).life, 9);
    assert_eq!(hit(&t.fight_against(third), third).life, 6);
    // A single undo puts the pile back together.
    t.ok(A, Action::Undo { until: None });
    assert_eq!(t.p().cards[&fish].amount, 6);
    assert!(t.p().arrows.is_empty());
}

#[test]
fn a_pile_attack_that_does_not_fit_is_rejected() {
    let mut t = table(vec![], vec![]);
    let fish = pile(&mut t, "Fish", (2, 2), 2);
    let mut how = |parts: Vec<(Endpoint, u32)>| {
        t.act(
            A,
            Action::AttackFromPile {
                pile: fish,
                parts,
                tap: false,
            },
        )
    };
    assert_eq!(how(vec![]), Err(Rejection::NotAllowed));
    assert_eq!(how(vec![(VS_B, 0)]), Err(Rejection::NotAllowed));
    assert_eq!(how(vec![(VS_B, 3)]), Err(Rejection::Limit));
    assert_eq!(how(vec![(VS_B, 1), (VS_B, 1)]), Err(Rejection::NotAllowed));
    assert_eq!(
        how(vec![(Endpoint::Card(fish), 1)]),
        Err(Rejection::NotAllowed)
    );
    assert_eq!(how(vec![(Endpoint::Ghost, 1)]), Err(Rejection::NotFound));
    // The whole pile against one: it is the pile itself, and attacking again replaces it.
    how(vec![(VS_B, 2)]).unwrap();
    how(vec![(VS_B, 2)]).unwrap();
    assert_eq!(t.p().arrows.len(), 1);
    assert_eq!(t.p().cards[&fish].amount, 2);
}

#[test]
fn a_pile_of_real_cards_splits_card_by_card() {
    let mut c = config(3);
    c.options = Options::factory_default(Format::Commander, &Variants::default(), 3);
    let bears = ["Bear A", "Bear B", "Bear C"];
    let deck = bears.iter().map(|n| creature(n, 2, 2, &[])).collect();
    let mut t = table_with(c, vec![deck, vec![], vec![]]);
    let ids: Vec<CardId> = bears.iter().map(|n| t.play(n)).collect();
    t.ok(
        A,
        Action::Pile {
            cards: ids.clone(),
            as_they_are: false,
        },
    );
    let third = Endpoint::Player(PlayerId(2));
    t.ok(
        A,
        Action::AttackFromPile {
            pile: ids[0],
            parts: vec![(VS_B, 2), (third, 1)],
            tap: false,
        },
    );
    assert_eq!(t.p().arrows.len(), 3);
    assert_eq!(hit(&t.fight_against(VS_B), VS_B).life, 4);
    assert_eq!(hit(&t.fight_against(third), third).life, 2);
    let grouped = |id: &CardId| t.p().cards[id].grouped_under;
    assert_eq!(
        ids.iter().filter(|id| grouped(id) == Some(ids[0])).count(),
        1
    );
    assert_eq!(ids.iter().filter(|id| grouped(id).is_none()).count(), 2);
}

// ── Diving («can't be blocked until it deals combat damage while attacking») ──

fn is_diving(t: &T, id: CardId) -> bool {
    t.p().cards[&id].keywords.iter().any(|k| k == "Diving")
}

fn confirm(t: &mut T, who: PlayerId, f: &Fight, outcome: CombatOutcome) {
    t.ok(
        who,
        Action::ResolveCombat {
            against: f.defender,
            outcome,
        },
    );
}

/// A table without the combat assistance, with these cards for the first player.
fn plain(a: Vec<TableCard>, steps: bool) -> T {
    let mut c = config(2);
    c.variants.steps = steps;
    let mut t = table_with(c, vec![a, vec![]]);
    // `table_with` always turns the assistance on: the same game, without it.
    let mut g = t.p().clone();
    g.variants.combat = false;
    t.r = Log::new_card(g, UndoMode::Unlimited);
    t
}

#[test]
fn a_diving_creature_is_not_blocked_and_stays_so_between_turns() {
    let mut t = table(
        vec![creature("Fish", 3, 3, &[])],
        vec![creature("Wall", 0, 4, &[])],
    );
    let (fish, wall) = (t.play("Fish"), t.play("Wall"));
    t.keyword(fish, "Diving");
    t.ok(A, Action::PassTurn);
    t.ok(B, Action::PassTurn);
    assert!(is_diving(&t, fish), "it did not attack");
    t.attack(fish, VS_B);
    t.block(wall, fish);
    assert!(t.fight().warnings.contains(&CombatWarning::IllegalBlock {
        blocker: wall,
        attacker: fish,
        reason: BlockProblem::Diving,
    }));
}

#[test]
fn it_stops_diving_when_the_combat_it_dealt_damage_in_is_confirmed() {
    let mut t = table(
        vec![creature("Fish", 3, 3, &[]), creature("Weak", 0, 3, &[])],
        vec![],
    );
    let (fish, weak) = (t.play("Fish"), t.play("Weak"));
    for id in [fish, weak] {
        t.keyword(id, "Diving");
        t.attack(id, VS_B);
    }
    let f = t.fight();
    confirm(&mut t, B, &f, f.outcome.clone());
    assert!(!is_diving(&t, fish));
    assert!(is_diving(&t, weak), "with power 0 it dealt none");
    // It is one event: undoing it gives both things back.
    t.ok(A, Action::Undo { until: None });
    assert!(is_diving(&t, fish));
}

#[test]
fn prevented_damage_does_not_end_the_dive() {
    let mut t = table(vec![creature("Fish", 3, 3, &[])], vec![]);
    let fish = t.play("Fish");
    t.keyword(fish, "Diving");
    t.attack(fish, VS_B);
    // The defender corrects the total to nothing.
    let f = t.fight();
    confirm(&mut t, B, &f, CombatOutcome::default());
    assert!(is_diving(&t, fish));
    // A Fog.
    t.attack(fish, VS_B);
    t.ok(
        B,
        Action::CombatEffect {
            player: B,
            effect: "~Prevent combat damage".into(),
            value: true,
        },
    );
    let f = t.fight();
    confirm(&mut t, B, &f, f.outcome.clone());
    assert!(is_diving(&t, fish));
}

#[test]
fn whom_it_attacks_does_not_matter_but_it_has_to_attack() {
    let walker = card("Jace", "Legendary Planeswalker — Jace", None, &[], &[]);
    let mut t = table(
        vec![creature("Fish", 3, 3, &[]), creature("Guard", 3, 3, &[])],
        vec![walker, creature("Bear", 2, 2, &[])],
    );
    let (fish, guard) = (t.play("Fish"), t.play("Guard"));
    let (jace, bear) = (t.play("Jace"), t.play("Bear"));
    for id in [fish, guard] {
        t.keyword(id, "Diving");
    }
    // A planeswalker without loyalty counters: nothing is taken off, but the damage is dealt.
    t.attack(fish, Endpoint::Card(jace));
    t.ok(A, Action::PassTurn);
    assert!(!is_diving(&t, fish));
    // Blocking deals combat damage, and not while attacking.
    t.attack(bear, Endpoint::Player(A));
    t.block(guard, bear);
    let f = t.fight();
    confirm(&mut t, A, &f, f.outcome.clone());
    assert!(is_diving(&t, guard));
    // Pointing at a creature of someone else is not an attack.
    t.ok(B, Action::PassTurn);
    t.attack(guard, Endpoint::Card(bear));
    t.ok(A, Action::PassTurn);
    assert!(is_diving(&t, guard));
}

#[test]
fn without_the_assistance_it_ends_when_the_turn_passes_with_the_attack_drawn() {
    let mut t = plain(vec![creature("Fish", 3, 3, &[])], false);
    let fish = t.play("Fish");
    t.keyword(fish, "Diving");
    t.attack(fish, VS_B);
    // Taking the arrow away is calling the attack off.
    t.ok(A, Action::RemoveArrows { from: None });
    t.ok(A, Action::PassTurn);
    assert!(is_diving(&t, fish));
    t.ok(B, Action::PassTurn);
    t.attack(fish, VS_B);
    t.ok(A, Action::PassTurn);
    assert!(!is_diving(&t, fish));
}

#[test]
fn with_the_phases_it_ends_on_leaving_combat_and_may_dive_again() {
    use table_engine::model::TableStep;
    let mut t = plain(vec![creature("Fish", 3, 3, &[])], true);
    let fish = t.play("Fish");
    let step = |step| Action::SetStep { step };
    t.keyword(fish, "Diving");
    t.ok(A, step(TableStep::Combat));
    t.attack(fish, VS_B);
    t.ok(A, step(TableStep::Main2));
    assert!(!is_diving(&t, fish));
    assert!(t.p().arrows.is_empty(), "its combat is over");
    // Another card makes it dive afterwards: that one is for the next attack.
    t.keyword(fish, "Diving");
    t.ok(A, Action::PassTurn);
    assert!(is_diving(&t, fish));
}

#[test]
fn an_effect_until_combat_damage_ends_card_by_card() {
    use table_engine::linked::{Amount, CardFilter, Gives, Lasts, NewEffect, Targets};
    let mut t = plain(
        vec![creature("Fish", 3, 3, &[]), creature("Eel", 1, 1, &[])],
        false,
    );
    let (fish, eel) = (t.play("Fish"), t.play("Eel"));
    let effect = |to: Targets, snapshot: bool| Action::Link {
        effect: NewEffect {
            source: Some(eel),
            gives: Gives {
                power: Some(Amount::fixed(1)),
                traits: vec!["Diving".into()],
                ..Gives::default()
            },
            to,
            lasts: Lasts::CombatDamage,
            condition: None,
            offer: None,
            snapshot,
        },
    };
    let group = || Targets::Group {
        filter: CardFilter {
            types: vec!["Creature".into()],
            ..CardFilter::default()
        },
        except: vec![],
    };
    // A living group cannot say who has already dealt it.
    assert_eq!(t.act(A, effect(group(), false)), Err(Rejection::NotAllowed));
    t.ok(A, effect(group(), true));
    t.attack(fish, VS_B);
    t.ok(A, Action::PassTurn);
    let [e] = t.p().linked.as_slice() else {
        panic!("{:?}", t.p().linked)
    };
    assert_eq!(e.to, Targets::Cards { cards: vec![eel] });
    t.ok(B, Action::PassTurn);
    t.attack(eel, VS_B);
    t.ok(A, Action::PassTurn);
    assert!(t.p().linked.is_empty());
}

#[test]
fn an_event_without_anything_diving_says_nothing_new() {
    let mut t = table(vec![creature("Fish", 3, 3, &[])], vec![]);
    let fish = t.play("Fish");
    t.attack(fish, VS_B);
    let f = t.fight();
    let e = table_engine::resolve::resolve(
        t.p(),
        &Intent {
            actor: B,
            action: Action::ResolveCombat {
                against: f.defender,
                outcome: f.outcome.clone(),
            },
        },
        &mut Rng::new(1),
        5_000,
    )
    .unwrap();
    assert!(!serde_json::to_string(&e).unwrap().contains("dealtDamage"));
}
