//! **The proposal of a combat**: from the attack and block arrows, what would happen.
//!
//! The account a player would do by hand, and only that: who is attacked (each attack
//! arrow, by its defender), who blocks whom (block arrows) and whether they could (warnings,
//! never refusals: the traits may be incomplete), the modifiers of combat (exalted, battle
//! cry, bushido, flanking, rampage), the damage steps (first and double strike), how the
//! damage is assigned (lethal to each blocker in the order of the arrows, the rest to the
//! last one or, with trample, to the defender), what changes it (the damage of the
//! catalogue and of the players: more, double, prevented, protection) and what it does
//! (life, poison, commander damage, `-1/-1`, lifelink, deaths).
//!
//! Each combat starts from zero damage on the creatures: the model does not keep damage
//! marked earlier in the turn. What is not here (triggers, ninjutsu, goad, banding…) is done
//! by hand.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::effects::{meets, player_effects, Filter};
use super::traits::{PlayerEffect, Protection, Trait};
use super::{
    damage_power, knows_power, on_battlefield, traits_of, CombatOutcome, CommanderHit, Hit,
};
use crate::format::TeamMode;
use crate::ghosts;
use crate::ids::{CardId, PlayerId};
use crate::linked::{self, pt, Applied};
use crate::model::{ArrowKind, Card, Endpoint, Game};

/// Every combat on the table, one per defender.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CombatView {
    pub fights: Vec<Fight>,
}

/// The combat against one defender: a player, a ghost, or a battle that the attacker controls
/// (a Siege).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Fight {
    pub defender: Endpoint,
    /// Who confirms it: the defending player; against a ghost or one's own battle, the
    /// attacker.
    pub confirmer: PlayerId,
    pub attackers: Vec<AttackerView>,
    pub warnings: Vec<CombatWarning>,
    pub outcome: CombatOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AttackerView {
    pub card: CardId,
    /// How many attack: the tokens of a pile.
    pub count: u32,
    /// What it attacks: the player, a planeswalker or battle, a ghost.
    pub target: Endpoint,
    /// Power and toughness with the combat modifiers.
    pub power: i32,
    pub toughness: i32,
    /// The damage it assigns in each strike.
    pub damage: i32,
    /// It assigns its toughness and not its power.
    pub by_toughness: bool,
    /// Who blocks it, in the order of the arrows.
    pub blockers: Vec<CardId>,
    /// Its traits now, in canonical form (what the screen shows next to it).
    pub traits: Vec<String>,
}

/// Something the players should know about a combat. Nothing is refused: the traits may be
/// incomplete (an ability gained this turn that nobody marked).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum CombatWarning {
    /// This creature probably could not block that one.
    IllegalBlock {
        blocker: CardId,
        attacker: CardId,
        reason: BlockProblem,
    },
    /// It has menace and only one creature blocks it.
    Menace { attacker: CardId },
    /// It can't be blocked by more than one creature and more block it.
    OneAtMost { attacker: CardId },
    /// Every creature able to block it should (Lure), and some does not.
    MustBeBlocked { attacker: CardId },
    /// It has defender and nothing lets it attack.
    AttackerHasDefender { card: CardId },
    /// It points at two things: only the first counts.
    DuplicateAttack { card: CardId },
    /// The block arrow comes from a creature that does not defend in that combat.
    NotADefender { blocker: CardId },
    /// Creatures can't attack this player (Blazing Archon).
    CantBeAttacked { player: PlayerId },
    /// What attacking this player costs (Propaganda): the attacker pays it by hand.
    AttackTax { player: PlayerId, amount: u32 },
    /// The defender sacrifices this many permanents (by hand).
    Annihilator { attacker: CardId, amount: u32 },
    /// Only one token of this pile is blocked (by all its blockers): the others deal their
    /// damage. To block more of them, they are taken out of the pile.
    PileBlocked { attacker: CardId },
    /// A planeswalker or battle without loyalty or defense counters: nothing is taken off.
    NoDefenseCounters { card: CardId },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BlockProblem {
    Tapped,
    /// It can't block (or is decayed).
    CantBlock,
    /// A player effect: creatures can't block.
    NoBlocking,
    TooManyBlocks,
    OnlyFlyers,
    Flying,
    Shadow,
    Horsemanship,
    Fear,
    Intimidate,
    Skulk,
    Landwalk,
    Protection,
    CantBeBlocked,
    /// It is diving.
    Diving,
}

/// An attack: a creature, what it points at, against whom the combat is and who confirms it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attack {
    pub card: CardId,
    pub target: Endpoint,
    pub defender: Endpoint,
    pub confirmer: PlayerId,
}

/// The cards and players of the combat against `defender`: what `Action::ResolveCombat` may
/// touch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Members {
    pub confirmer: Option<PlayerId>,
    pub attackers: Vec<CardId>,
    pub blockers: Vec<CardId>,
    /// The planeswalkers and battles attacked.
    pub targets: Vec<CardId>,
    /// The controllers of all of them.
    pub players: BTreeSet<PlayerId>,
}

fn is_battle(c: &Card) -> bool {
    !c.face_down
        && c.origin
            .info
            .kind
            .as_deref()
            .is_some_and(|k| k.contains("Battle"))
}

/// What can be attacked besides a player: a planeswalker or a battle.
fn attackable(c: &Card) -> bool {
    !c.face_down
        && c.origin
            .info
            .kind
            .as_deref()
            .is_some_and(|k| k.contains("Planeswalker") || k.contains("Battle"))
}

/// Against whom an attack on `to` is, and who confirms it. An attack arrow to a creature is
/// not an attack (creatures are not attacked): pointed at one that attacks, it is how blocks
/// were drawn before `ArrowKind::Block` and it still counts as one (`blocks`); otherwise it is
/// only an arrow.
fn defender_of(p: &Game, attacker: &Card, to: Endpoint) -> Option<(Endpoint, PlayerId)> {
    match to {
        Endpoint::Player(j) => p.player(j).map(|_| (Endpoint::Player(j), j)),
        Endpoint::Ghost | Endpoint::OtherGhost(_) => Some((to, attacker.controller)),
        Endpoint::Card(t) => {
            let c = p.cards.get(&t)?;
            if !on_battlefield(p, t) || !attackable(c) {
                return None;
            }
            if c.controller != attacker.controller {
                Some((Endpoint::Player(c.controller), c.controller))
            } else if is_battle(c) {
                // A Siege is controlled by whoever cast it: its protector is not in the model,
                // so the attacker confirms.
                Some((Endpoint::Card(t), attacker.controller))
            } else {
                None
            }
        }
    }
}

/// The attacks on the table (the first arrow of each creature) and the creatures with more
/// than one.
pub fn attacks(p: &Game) -> (Vec<Attack>, Vec<CardId>) {
    let applied = linked::applied(p);
    let mut out: Vec<Attack> = Vec::new();
    let mut repeated = Vec::new();
    for f in &p.arrows {
        if f.kind != ArrowKind::Attack {
            continue;
        }
        let Endpoint::Card(id) = f.from else { continue };
        let Some(c) = p.cards.get(&id) else { continue };
        if !on_battlefield(p, id) || pt(c, &applied).is_none() {
            continue;
        }
        let Some((defender, confirmer)) = defender_of(p, c, f.to) else {
            continue;
        };
        if out.iter().any(|a| a.card == id) {
            if !repeated.contains(&id) {
                repeated.push(id);
            }
            continue;
        }
        out.push(Attack {
            card: id,
            target: f.to,
            defender,
            confirmer,
        });
    }
    (out, repeated)
}

/// Whether `blocker` defends in a combat against `defender` attacked by `attacker_side`.
fn defends(p: &Game, blocker: &Card, defender: Endpoint, attacker_side: PlayerId) -> bool {
    match defender {
        Endpoint::Player(j) => {
            blocker.controller == j
                || (p.variants.teams == TeamMode::TwoHeadedGiant
                    && p.team_of(j).is_some()
                    && p.team_of(j) == p.team_of(blocker.controller))
        }
        Endpoint::Card(_) => blocker.controller != attacker_side,
        // Only the creatures of a ghost that fights: the others are just a life.
        Endpoint::Ghost | Endpoint::OtherGhost(_) => {
            ghosts::seat_of(p, defender) == Some(blocker.controller)
        }
    }
}

/// Whether an arrow is a block: a `Block` one, or an attack one (drawn with «Attack / target»,
/// as before there were blocks) from a creature to an attacker of someone else.
pub(crate) fn is_block_arrow(p: &Game, f: &crate::model::Arrow, attackers: &[CardId]) -> bool {
    let (Endpoint::Card(b), Endpoint::Card(a)) = (f.from, f.to) else {
        return false;
    };
    match f.kind {
        ArrowKind::Block => true,
        ArrowKind::Attack => {
            attackers.contains(&a)
                && match (p.cards.get(&b), p.cards.get(&a)) {
                    (Some(bc), Some(ac)) => bc.controller != ac.controller,
                    _ => false,
                }
        }
        ArrowKind::Target => false,
    }
}

/// The blocks (blocker, attacker) in the order of the arrows, of those that defend in the
/// attacker's combat, and the block arrows of those that do not.
fn blocks(p: &Game, attacks: &[Attack]) -> (Vec<(CardId, CardId)>, Vec<CardId>) {
    let mut out: Vec<(CardId, CardId)> = Vec::new();
    let mut strangers = Vec::new();
    let applied = linked::applied(p);
    let attackers: Vec<CardId> = attacks.iter().map(|a| a.card).collect();
    for f in &p.arrows {
        if !is_block_arrow(p, f, &attackers) {
            continue;
        }
        let (Endpoint::Card(b), Endpoint::Card(a)) = (f.from, f.to) else {
            continue;
        };
        let Some(attack) = attacks.iter().find(|x| x.card == a) else {
            continue;
        };
        let (Some(bc), Some(ac)) = (p.cards.get(&b), p.cards.get(&a)) else {
            continue;
        };
        if !on_battlefield(p, b) || pt(bc, &applied).is_none() || out.contains(&(b, a)) {
            continue;
        }
        if defends(p, bc, attack.defender, ac.controller) {
            out.push((b, a));
        } else if !strangers.contains(&b) {
            strangers.push(b);
        }
    }
    (out, strangers)
}

/// The members of the combat against `defender` (empty if there is none).
pub fn fight_of(p: &Game, defender: Endpoint) -> Members {
    let (attacks, _) = attacks(p);
    let (blocks, _) = blocks(p, &attacks);
    let mut m = Members::default();
    for a in attacks.iter().filter(|a| a.defender == defender) {
        m.confirmer = Some(a.confirmer);
        m.attackers.push(a.card);
        if let Endpoint::Card(t) = a.target {
            if !m.targets.contains(&t) {
                m.targets.push(t);
            }
        }
    }
    for (b, a) in &blocks {
        if m.attackers.contains(a) && !m.blockers.contains(b) {
            m.blockers.push(*b);
        }
    }
    for id in m.attackers.iter().chain(&m.blockers).chain(&m.targets) {
        if let Some(c) = p.cards.get(id) {
            m.players.insert(c.controller);
        }
    }
    if let Endpoint::Player(j) = defender {
        if m.confirmer.is_some() {
            m.players.insert(j);
        }
    }
    m
}

/// A creature in combat, as the account goes.
#[derive(Debug, Clone)]
struct Fighter {
    /// A pile of tokens fights as this one plus `count - 1` equal ones that nobody blocks.
    count: u32,
    controller: PlayerId,
    traits: BTreeSet<Trait>,
    power: i32,
    toughness: i32,
    colors: Vec<char>,
    artifact: bool,
    commander: bool,
    attacking: bool,
    /// Damage marked in this combat.
    damage: i32,
    /// Damage from a source with deathtouch.
    deathtouched: bool,
    /// `-1/-1` counters received (wither, infect).
    minus: i32,
    dead: bool,
}

impl Fighter {
    fn new(p: &Game, fx: &Effects, c: &Card, attacking: bool) -> Fighter {
        let (power, toughness) = pt(c, &fx.applied).unwrap_or((0, 0));
        Fighter {
            count: c.amount.max(1),
            controller: c.controller,
            traits: traits_of(p, c, &fx.applied),
            power,
            toughness,
            colors: if c.face_down {
                Vec::new()
            } else {
                c.origin.info.colors.clone()
            },
            artifact: !c.face_down
                && c.origin
                    .info
                    .kind
                    .as_deref()
                    .is_some_and(|k| k.contains("Artifact")),
            commander: !c.face_down && c.origin.info.is_commander,
            attacking,
            damage: 0,
            deathtouched: false,
            minus: 0,
            dead: false,
        }
    }

    fn has(&self, t: &Trait) -> bool {
        self.traits.contains(t)
    }

    fn numbered(&self, f: impl Fn(&Trait) -> Option<u32>) -> u32 {
        self.traits.iter().filter_map(f).sum()
    }

    fn toughness_now(&self) -> i32 {
        self.toughness.saturating_sub(self.minus)
    }

    /// Damage that still has to be assigned to it to be lethal (deathtouch: 1).
    fn lethal_from(&self, deathtouch: bool) -> i32 {
        if self.dead || self.deathtouched || self.damage >= self.toughness_now() {
            return 0;
        }
        if deathtouch {
            1
        } else {
            (self.toughness_now() - self.damage).max(0)
        }
    }

    fn strikes(&self, step: Step) -> bool {
        let first = self.has(&Trait::FirstStrike);
        let double = self.has(&Trait::DoubleStrike);
        match step {
            Step::Only => true,
            Step::First => first || double,
            Step::Regular => double || !first,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Only,
    First,
    Regular,
}

/// Where a piece of damage goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Recipient {
    Creature(CardId),
    /// A player or ghost.
    Defender(Endpoint),
    /// A planeswalker or a battle.
    Permanent(CardId),
}

/// The damage an attacker deals to what it attacks.
fn target_recipient(target: Endpoint) -> Recipient {
    match target {
        Endpoint::Card(t) => Recipient::Permanent(t),
        other => Recipient::Defender(other),
    }
}

/// Splits `amount` among `who`: lethal to each one in order and the rest to the last one
/// (or, with `rest_to`, there).
fn assign(
    fighters: &BTreeMap<CardId, Fighter>,
    who: &[CardId],
    amount: i32,
    deathtouch: bool,
    rest_to: Option<Recipient>,
) -> Vec<(Recipient, i32)> {
    let mut out: Vec<(Recipient, i32)> = Vec::new();
    let mut rest = amount;
    for id in who {
        let lethal = fighters.get(id).map_or(0, |f| f.lethal_from(deathtouch));
        let give = rest.min(lethal);
        if give > 0 {
            out.push((Recipient::Creature(*id), give));
            rest -= give;
        }
    }
    if rest > 0 {
        match (rest_to, who.last()) {
            (Some(r), _) => out.push((r, rest)),
            (None, Some(last)) => match out
                .iter_mut()
                .find(|(r, _)| *r == Recipient::Creature(*last))
            {
                Some(x) => x.1 += rest,
                None => out.push((Recipient::Creature(*last), rest)),
            },
            (None, None) => {}
        }
    }
    out
}

/// The effects of every player and what the linked effects give each card, read once per combat.
struct Effects {
    applied: Applied,
    by_player: BTreeMap<PlayerId, Vec<(PlayerEffect, Option<Filter>)>>,
}

impl Effects {
    fn read(p: &Game) -> Effects {
        Effects {
            applied: linked::applied(p),
            by_player: p
                .players
                .iter()
                .map(|j| j.id)
                .chain(ghosts::seats(p))
                .map(|j| (j, player_effects(p, j)))
                .collect(),
        }
    }

    fn of(&self, j: PlayerId) -> &[(PlayerEffect, Option<Filter>)] {
        self.by_player.get(&j).map_or(&[], Vec::as_slice)
    }

    fn has(&self, j: PlayerId, e: &PlayerEffect) -> bool {
        self.of(j).iter().any(|(x, _)| x == e)
    }

    fn anyone(&self, e: &PlayerEffect) -> bool {
        self.by_player.values().flatten().any(|(x, _)| x == e)
    }
}

/// Whether a block is probably illegal, and why.
fn block_problem(
    p: &Game,
    fx: &Effects,
    b: &Fighter,
    a: &Fighter,
    blocked_count: usize,
) -> Option<BlockProblem> {
    if b.has(&Trait::CantBlock) || b.has(&Trait::Decayed) {
        return Some(BlockProblem::CantBlock);
    }
    if fx.anyone(&PlayerEffect::CreaturesCantBlock)
        || fx.has(b.controller, &PlayerEffect::MyCreaturesCantBlock)
    {
        return Some(BlockProblem::NoBlocking);
    }
    let allowed = if b.has(&Trait::BlocksAnyNumber) {
        usize::MAX
    } else if b.has(&Trait::BlocksAdditional) {
        2
    } else {
        1
    };
    if blocked_count > allowed {
        return Some(BlockProblem::TooManyBlocks);
    }
    if a.has(&Trait::CantBeBlocked) {
        return Some(BlockProblem::CantBeBlocked);
    }
    if a.has(&Trait::Diving) {
        return Some(BlockProblem::Diving);
    }
    if b.has(&Trait::BlocksOnlyFlyers) && !a.has(&Trait::Flying) {
        return Some(BlockProblem::OnlyFlyers);
    }
    if a.has(&Trait::Flying) && !b.has(&Trait::Flying) && !b.has(&Trait::Reach) {
        return Some(BlockProblem::Flying);
    }
    if a.has(&Trait::Shadow) != b.has(&Trait::Shadow) {
        return Some(BlockProblem::Shadow);
    }
    if a.has(&Trait::Horsemanship) && !b.has(&Trait::Horsemanship) {
        return Some(BlockProblem::Horsemanship);
    }
    if a.has(&Trait::Fear) && !b.artifact && !b.colors.contains(&'B') {
        return Some(BlockProblem::Fear);
    }
    if a.has(&Trait::Intimidate) && !b.artifact && !b.colors.iter().any(|c| a.colors.contains(c)) {
        return Some(BlockProblem::Intimidate);
    }
    if a.has(&Trait::Skulk) && b.power > a.power {
        return Some(BlockProblem::Skulk);
    }
    for t in &a.traits {
        match t {
            Trait::Landwalk(kind) if controls_land(p, b.controller, kind) => {
                return Some(BlockProblem::Landwalk);
            }
            Trait::Protection(Protection::Color(c)) if b.colors.contains(c) => {
                return Some(BlockProblem::Protection);
            }
            Trait::Protection(Protection::Creatures | Protection::Everything) => {
                return Some(BlockProblem::Protection);
            }
            _ => {}
        }
    }
    None
}

/// Whether `j` controls a land of that subtype.
fn controls_land(p: &Game, j: PlayerId, kind: &str) -> bool {
    let kind = kind.to_lowercase();
    p.cards.values().any(|c| {
        c.controller == j
            && !c.face_down
            && on_battlefield(p, c.id)
            && c.origin.info.kind.as_deref().is_some_and(|k| {
                let k = k.to_lowercase();
                k.contains("land") && k.split(|ch: char| !ch.is_alphanumeric()).any(|w| w == kind)
            })
    })
}

/// Whether protection prevents the damage of `source` to `to`.
fn protected(to: &Fighter, source: &Fighter) -> bool {
    to.traits.iter().any(|t| match t {
        Trait::Protection(Protection::Color(c)) => source.colors.contains(c),
        Trait::Protection(Protection::Creatures | Protection::Everything) => true,
        _ => false,
    })
}

/// The proposal of every combat on the table, or `None` without the assistance or without
/// attacks.
pub fn propose(p: &Game) -> Option<CombatView> {
    if !p.variants.combat {
        return None;
    }
    let fights: Vec<Fight> = every_fight(p).into_iter().map(|(f, _)| f).collect();
    (!fights.is_empty()).then_some(CombatView { fights })
}

/// The attackers that deal their combat damage as the table is now, of those for which something
/// ends with it (`linked::settle::waits_for_damage`). It is the account of `propose`, also in a
/// game without the combat assistance: whom they attack does not matter (a player, a ghost, a
/// planeswalker, a battle or the creature that blocks them), but a creature whose damage is
/// prevented, or with power 0, has dealt none. `only`: a combat that is being confirmed, with what
/// whoever confirms it says it does.
pub fn dealt_damage(p: &Game, only: Option<(Endpoint, &CombatOutcome)>) -> Vec<CardId> {
    let applied = linked::applied(p);
    if !p
        .cards
        .keys()
        .any(|id| linked::settle::waits_for_damage(p, &applied, *id))
    {
        return Vec::new();
    }
    let mut out = BTreeSet::new();
    for (f, dealt) in every_fight(p) {
        // Corrected down to nothing: it was prevented, or the attack never got through.
        let mut stopped = false;
        if let Some((against, confirmed)) = only {
            if f.defender != against {
                continue;
            }
            stopped = does_something(&f.outcome) && !does_something(confirmed);
        }
        out.extend(dealt.to_creatures);
        if !stopped {
            out.extend(dealt.to_target);
        }
    }
    out.retain(|id| linked::settle::waits_for_damage(p, &applied, *id));
    out.into_iter().collect()
}

/// Whether a combat does something to what is attacked (not to the creatures in it).
fn does_something(o: &CombatOutcome) -> bool {
    o.hits
        .iter()
        .any(|h| h.life > 0 || h.poison > 0 || h.commander.iter().any(|c| c.damage > 0))
        || o.counters
            .iter()
            .any(|(_, kind, n)| *n < 0 && (kind == "loyalty" || kind == "defense"))
}

/// The attackers that have dealt damage in a combat, and to what.
#[derive(Debug, Default)]
struct Dealt {
    to_target: BTreeSet<CardId>,
    to_creatures: BTreeSet<CardId>,
}

/// Every combat on the table, with the attackers that deal damage in each.
fn every_fight(p: &Game) -> Vec<(Fight, Dealt)> {
    let (attacks, repeated) = attacks(p);
    if attacks.is_empty() {
        return Vec::new();
    }
    let (blocks, strangers) = blocks(p, &attacks);
    let fx = Effects::read(p);

    // The modifiers that look at every attacker of a player, whoever they attack.
    let mut bonus: BTreeMap<CardId, (i32, i32)> = BTreeMap::new();
    let attacking_players: BTreeSet<PlayerId> = attacks
        .iter()
        .filter_map(|a| p.cards.get(&a.card).map(|c| c.controller))
        .collect();
    for j in attacking_players {
        let mine: Vec<CardId> = attacks
            .iter()
            .filter(|a| p.cards.get(&a.card).is_some_and(|c| c.controller == j))
            .map(|a| a.card)
            .collect();
        let how_many = |id: &CardId| p.cards.get(id).map_or(1, |c| c.amount.max(1)) as i32;
        if let ([alone], 1) = (mine.as_slice(), mine.iter().map(how_many).sum::<i32>()) {
            let exalted = p
                .cards
                .values()
                .filter(|c| c.controller == j && on_battlefield(p, c.id))
                .filter(|c| traits_of(p, c, &fx.applied).contains(&Trait::Exalted))
                .map(|c| c.amount.max(1) as i32)
                .sum::<i32>();
            let e = bonus.entry(*alone).or_default();
            e.0 += exalted;
            e.1 += exalted;
        }
        let cries: Vec<CardId> = mine
            .iter()
            .copied()
            .filter(|id| {
                p.cards
                    .get(id)
                    .is_some_and(|c| traits_of(p, c, &fx.applied).contains(&Trait::BattleCry))
            })
            .collect();
        for id in &mine {
            // Each one gives it to the others: in a pile, also to those of its own.
            let others: i32 =
                cries.iter().map(how_many).sum::<i32>() - i32::from(cries.contains(id));
            bonus.entry(*id).or_default().0 += others;
        }
    }

    let mut defenders: Vec<Endpoint> = Vec::new();
    for a in &attacks {
        if !defenders.contains(&a.defender) {
            defenders.push(a.defender);
        }
    }
    defenders
        .into_iter()
        .map(|d| {
            let mine: Vec<&Attack> = attacks.iter().filter(|a| a.defender == d).collect();
            let (mut f, dealt) = fight(p, &fx, &mine, &blocks, &bonus);
            for id in &repeated {
                if mine.iter().any(|a| a.card == *id) {
                    f.warnings
                        .push(CombatWarning::DuplicateAttack { card: *id });
                }
            }
            for b in &strangers {
                let attackers: Vec<CardId> = attacks.iter().map(|a| a.card).collect();
                let blocks_here = p.arrows.iter().any(|x| {
                    is_block_arrow(p, x, &attackers)
                        && x.from == Endpoint::Card(*b)
                        && mine.iter().any(|a| x.to == Endpoint::Card(a.card))
                });
                if blocks_here {
                    f.warnings.push(CombatWarning::NotADefender { blocker: *b });
                }
            }
            (f, dealt)
        })
        .collect()
}

/// One combat.
fn fight(
    p: &Game,
    fx: &Effects,
    attacks: &[&Attack],
    all_blocks: &[(CardId, CardId)],
    bonus: &BTreeMap<CardId, (i32, i32)>,
) -> (Fight, Dealt) {
    let defender = attacks.first().map_or(Endpoint::Ghost, |a| a.defender);
    let confirmer = attacks.first().map_or(PlayerId(0), |a| a.confirmer);
    let blocks: Vec<(CardId, CardId)> = all_blocks
        .iter()
        .copied()
        .filter(|(_, a)| attacks.iter().any(|x| x.card == *a))
        .collect();
    let blockers_of = |a: CardId| -> Vec<CardId> {
        blocks
            .iter()
            .filter(|(_, x)| *x == a)
            .map(|(b, _)| *b)
            .collect()
    };
    let blocked_by = |b: CardId| -> Vec<CardId> {
        blocks
            .iter()
            .filter(|(x, _)| *x == b)
            .map(|(_, a)| *a)
            .collect()
    };

    let mut fighters: BTreeMap<CardId, Fighter> = BTreeMap::new();
    for a in attacks {
        if let Some(c) = p.cards.get(&a.card) {
            let mut f = Fighter::new(p, fx, c, true);
            if let Some((dp, dt)) = bonus.get(&a.card) {
                f.power += dp;
                f.toughness += dt;
            }
            fighters.insert(a.card, f);
        }
    }
    for (b, _) in &blocks {
        if let Some(c) = p.cards.get(b) {
            fighters
                .entry(*b)
                .or_insert_with(|| Fighter::new(p, fx, c, false));
        }
    }

    let mut warnings = Vec::new();
    // Legality, before the modifiers (skulk compares the powers as they are).
    for (b, a) in &blocks {
        let (Some(bf), Some(af)) = (fighters.get(b), fighters.get(a)) else {
            continue;
        };
        let count = blocked_by(*b).len();
        let tapped = p.cards.get(b).is_some_and(|c| c.tapped);
        let reason = if tapped {
            Some(BlockProblem::Tapped)
        } else {
            block_problem(p, fx, bf, af, count)
        };
        if let Some(reason) = reason {
            warnings.push(CombatWarning::IllegalBlock {
                blocker: *b,
                attacker: *a,
                reason,
            });
        }
    }
    for a in attacks {
        let Some(af) = fighters.get(&a.card) else {
            continue;
        };
        let n = blockers_of(a.card).len();
        if n > 0 && af.count > 1 {
            warnings.push(CombatWarning::PileBlocked { attacker: a.card });
        }
        if af.has(&Trait::Menace) && n == 1 {
            warnings.push(CombatWarning::Menace { attacker: a.card });
        }
        if af.has(&Trait::BlockedByOneAtMost) && n > 1 {
            warnings.push(CombatWarning::OneAtMost { attacker: a.card });
        }
        if af.has(&Trait::Defender) && !af.has(&Trait::AttacksDespiteDefender) {
            warnings.push(CombatWarning::AttackerHasDefender { card: a.card });
        }
        if af.has(&Trait::MustBeBlocked) {
            let free = p.cards.values().any(|c| {
                on_battlefield(p, c.id)
                    && !c.tapped
                    && pt(c, &fx.applied).is_some()
                    && p.cards
                        .get(&a.card)
                        .is_some_and(|ac| defends(p, c, a.defender, ac.controller))
                    && !blocks.contains(&(c.id, a.card))
                    && !traits_of(p, c, &fx.applied).contains(&Trait::CantBlock)
            });
            if free {
                warnings.push(CombatWarning::MustBeBlocked { attacker: a.card });
            }
        }
        for t in &af.traits {
            if let Trait::Annihilator(n) = t {
                warnings.push(CombatWarning::Annihilator {
                    attacker: a.card,
                    amount: n.saturating_mul(af.count),
                });
            }
        }
    }
    if let Endpoint::Player(j) = defender {
        if fx.has(j, &PlayerEffect::CantBeAttacked) {
            warnings.push(CombatWarning::CantBeAttacked { player: j });
        }
        let tax: u32 = fx
            .of(j)
            .iter()
            .filter_map(|(e, _)| match e {
                PlayerEffect::AttackTax(n) => Some(*n),
                _ => None,
            })
            .sum();
        if tax > 0 {
            warnings.push(CombatWarning::AttackTax {
                player: j,
                amount: tax.saturating_mul(
                    attacks
                        .iter()
                        .map(|a| fighters.get(&a.card).map_or(1, |f| f.count))
                        .sum(),
                ),
            });
        }
    }

    // What each of the others of a pile deals, that nobody blocks: without what a block changes.
    let free: BTreeMap<CardId, i32> = fighters
        .iter()
        .map(|(id, f)| {
            let n = damage_power(&f.traits, f.power, f.toughness_now());
            (*id, n)
        })
        .collect();

    // The modifiers of each block.
    for a in attacks {
        let blockers = blockers_of(a.card);
        let Some(af) = fighters.get(&a.card).cloned() else {
            continue;
        };
        if blockers.is_empty() {
            continue;
        }
        let bushido = af.numbered(|t| match t {
            Trait::Bushido(n) => Some(*n),
            _ => None,
        }) as i32;
        let rampage = af.numbered(|t| match t {
            Trait::Rampage(n) => Some(*n),
            _ => None,
        }) as i32;
        let extra = rampage.saturating_mul(blockers.len() as i32 - 1);
        if let Some(f) = fighters.get_mut(&a.card) {
            f.power += bushido + extra;
            f.toughness += bushido + extra;
        }
        if af.has(&Trait::Flanking) {
            for b in &blockers {
                if let Some(f) = fighters.get_mut(b) {
                    if !f.has(&Trait::Flanking) {
                        f.power -= 1;
                        f.toughness -= 1;
                    }
                }
            }
        }
    }
    // Bushido of a blocker: once, however many it blocks.
    let blockers_now: BTreeSet<CardId> = blocks.iter().map(|(b, _)| *b).collect();
    for b in blockers_now {
        if let Some(f) = fighters.get_mut(&b) {
            let bushido = f.numbered(|t| match t {
                Trait::Bushido(n) => Some(*n),
                _ => None,
            }) as i32;
            if !f.attacking {
                f.power += bushido;
                f.toughness += bushido;
            }
        }
    }
    // A blocker left at 0 toughness by flanking dies before damage.
    for f in fighters.values_mut() {
        if f.toughness_now() <= 0 {
            f.dead = true;
        }
    }

    let mut account = Account::default();
    // Afflict: the defender loses life when the creature is blocked (it is not damage).
    for a in attacks {
        let n = fighters.get(&a.card).map_or(0, |f| {
            f.numbered(|t| match t {
                Trait::Afflict(n) => Some(*n),
                _ => None,
            })
        });
        if n > 0 && !blockers_of(a.card).is_empty() {
            if let Endpoint::Player(_) | Endpoint::Ghost | Endpoint::OtherGhost(_) = defender {
                account.hit(defender).life += n as i32;
            }
        }
    }

    let first = fighters
        .values()
        .any(|f| f.has(&Trait::FirstStrike) || f.has(&Trait::DoubleStrike));
    let steps: &[Step] = if first {
        &[Step::First, Step::Regular]
    } else {
        &[Step::Only]
    };
    let prevent_all = fx.anyone(&PlayerEffect::PreventCombatDamage);
    let mut dealt_by = Dealt::default();
    for step in steps {
        let mut damage: Vec<(CardId, Recipient, i32)> = Vec::new();
        for a in attacks {
            let Some(af) = fighters.get(&a.card) else {
                continue;
            };
            if !af.strikes(*step) {
                continue;
            }
            let declared = blockers_of(a.card);
            // The others of a pile go through even if the blocked one has already died.
            if !declared.is_empty() || !af.dead {
                let each = free.get(&a.card).copied().unwrap_or(0);
                for _ in 1..af.count {
                    if each != 0 {
                        damage.push((a.card, target_recipient(a.target), each));
                    }
                }
            }
            if af.dead {
                continue;
            }
            let amount = damage_power(&af.traits, af.power, af.toughness_now());
            if amount == 0 {
                continue;
            }
            let alive: Vec<CardId> = declared
                .iter()
                .copied()
                .filter(|b| fighters.get(b).is_some_and(|f| !f.dead))
                .collect();
            let trample = af.has(&Trait::Trample);
            let to = target_recipient(a.target);
            if declared.is_empty() || (alive.is_empty() && trample) {
                damage.push((a.card, to, amount));
            } else if !alive.is_empty() {
                let deathtouch = af.has(&Trait::Deathtouch);
                for (r, n) in assign(&fighters, &alive, amount, deathtouch, trample.then_some(to)) {
                    damage.push((a.card, r, n));
                }
            }
        }
        for (b, bf) in &fighters {
            if bf.attacking || bf.dead || !bf.strikes(*step) {
                continue;
            }
            let amount = damage_power(&bf.traits, bf.power, bf.toughness_now());
            let targets: Vec<CardId> = blocked_by(*b)
                .into_iter()
                .filter(|a| fighters.get(a).is_some_and(|f| !f.dead))
                .collect();
            if amount == 0 || targets.is_empty() {
                continue;
            }
            let deathtouch = bf.has(&Trait::Deathtouch);
            for (r, n) in assign(&fighters, &targets, amount, deathtouch, None) {
                damage.push((*b, r, n));
            }
        }
        // Simultaneous: everything is computed with the state at the start of the step.
        for (source, to, amount) in damage {
            let Some(src) = fighters.get(&source).cloned() else {
                continue;
            };
            let dealt = modified(p, fx, &fighters, &src, source, to, amount, prevent_all);
            if dealt <= 0 {
                continue;
            }
            if src.attacking {
                match to {
                    Recipient::Creature(_) => dealt_by.to_creatures.insert(source),
                    _ => dealt_by.to_target.insert(source),
                };
            }
            if src.has(&Trait::Lifelink) {
                *account.gains.entry(src.controller).or_default() += dealt;
            }
            match to {
                Recipient::Creature(id) => {
                    if let Some(f) = fighters.get_mut(&id) {
                        if src.has(&Trait::Infect) || src.has(&Trait::Wither) {
                            f.minus += dealt;
                        } else {
                            f.damage += dealt;
                        }
                        if src.has(&Trait::Deathtouch) {
                            f.deathtouched = true;
                        }
                    }
                }
                Recipient::Defender(e) => {
                    let infect = src.has(&Trait::Infect);
                    let h = account.hit(e);
                    if infect {
                        h.poison += dealt;
                    } else if !src.commander {
                        h.life += dealt;
                    }
                    if src.commander {
                        *h.commander.entry((source, !infect)).or_default() += dealt;
                    }
                    let poison = src.numbered(|t| match t {
                        Trait::Toxic(n) | Trait::Poisonous(n) => Some(*n),
                        _ => None,
                    });
                    h.poison += poison as i32;
                }
                Recipient::Permanent(id) => {
                    *account.permanents.entry(id).or_default() += dealt;
                }
            }
        }
        // What died in this step does not strike in the next one.
        for f in fighters.values_mut() {
            if f.dead {
                continue;
            }
            let toughness = f.toughness_now();
            let destroyed = f.damage >= toughness || f.deathtouched;
            if toughness <= 0 || (destroyed && !f.has(&Trait::Indestructible)) {
                f.dead = true;
            }
        }
    }

    // With a power that nobody knows (`*`), the account says 0 and that is only a guess.
    for a in attacks {
        let guessed = p
            .cards
            .get(&a.card)
            .is_some_and(|c| !knows_power(c, fx.applied.base(a.card)));
        let (none, unblocked) = (
            fighters
                .get(&a.card)
                .is_some_and(|f| damage_power(&f.traits, f.power, f.toughness_now()) == 0),
            blockers_of(a.card).is_empty(),
        );
        if guessed && none && unblocked && !prevent_all {
            dealt_by.to_target.insert(a.card);
        }
    }

    // The outcome.
    let mut outcome = CombatOutcome::default();
    for (e, h) in account.hits {
        let commander = h
            .commander
            .into_iter()
            .map(|((card, takes_life), damage)| CommanderHit {
                card,
                damage,
                takes_life,
            })
            .collect();
        outcome.hits.push(Hit {
            to: e,
            life: h.life,
            poison: h.poison,
            commander,
        });
    }
    outcome.gains = account.gains.into_iter().filter(|(_, n)| *n > 0).collect();
    for (id, f) in &fighters {
        // The counters of a pile are of all of it: those of the only one that fought are not put.
        if f.minus > 0 && f.count == 1 {
            outcome.counters.push((*id, "-1/-1".into(), f.minus));
        }
        if f.dead {
            outcome.dies.push(*id);
        }
    }
    for (id, n) in account.permanents {
        let Some(c) = p.cards.get(&id) else { continue };
        let kind = if is_battle(c) { "defense" } else { "loyalty" };
        match c.counters.get(kind) {
            Some(have) => {
                outcome.counters.push((id, kind.into(), -n));
                if have - n <= 0 {
                    outcome.dies.push(id);
                }
            }
            None => warnings.push(CombatWarning::NoDefenseCounters { card: id }),
        }
    }

    let attackers = attacks
        .iter()
        .filter_map(|a| {
            let f = fighters.get(&a.card)?;
            Some(AttackerView {
                card: a.card,
                count: f.count,
                target: a.target,
                power: f.power,
                toughness: f.toughness_now(),
                damage: damage_power(&f.traits, f.power, f.toughness_now()),
                by_toughness: f.has(&Trait::DamageByToughness),
                blockers: blockers_of(a.card),
                traits: f.traits.iter().map(Trait::canonical).collect(),
            })
        })
        .collect();
    let fight = Fight {
        defender,
        confirmer,
        attackers,
        warnings,
        outcome,
    };
    (fight, dealt_by)
}

/// What the damage really is after what changes it: more (Torbran), double or triple
/// (Furnace of Rath), and prevented (a Fog, protection, Iroas…). In that order.
#[allow(clippy::too_many_arguments)]
fn modified(
    p: &Game,
    fx: &Effects,
    fighters: &BTreeMap<CardId, Fighter>,
    src: &Fighter,
    source: CardId,
    to: Recipient,
    amount: i32,
    prevent_all: bool,
) -> i32 {
    if prevent_all {
        return 0;
    }
    let Some(card) = p.cards.get(&source) else {
        return amount;
    };
    let owner = match to {
        Recipient::Creature(id) | Recipient::Permanent(id) => {
            p.cards.get(&id).map(|c| c.controller)
        }
        Recipient::Defender(Endpoint::Player(j)) => Some(j),
        Recipient::Defender(_) => None,
    };
    // A ghost is always an opponent.
    let to_opponent = owner.is_none_or(|j| p.is_opponent(src.controller, j));
    let mut n = amount;
    for (e, filter) in fx.of(src.controller) {
        if let PlayerEffect::DamageBonus(x) = e {
            if to_opponent && meets(p, card, filter.as_ref(), &fx.applied) {
                n = n.saturating_add(*x as i32);
            }
        }
    }
    for (e, filter) in fx.of(src.controller) {
        let times = match e {
            PlayerEffect::DoubleDamage => 2,
            PlayerEffect::TripleDamage => 3,
            _ => continue,
        };
        if meets(p, card, filter.as_ref(), &fx.applied) {
            n = n.saturating_mul(times).min(1_000_000);
        }
    }
    match to {
        Recipient::Defender(Endpoint::Player(j)) => {
            if fx.has(j, &PlayerEffect::PreventCombatDamageToMe) {
                return 0;
            }
        }
        Recipient::Creature(id) => {
            let Some(f) = fighters.get(&id) else { return n };
            if fx.has(f.controller, &PlayerEffect::NoDamageToMyCreatures)
                || (f.attacking && fx.has(f.controller, &PlayerEffect::NoDamageToMyAttackers))
                || protected(f, src)
            {
                return 0;
            }
        }
        Recipient::Defender(_) | Recipient::Permanent(_) => {}
    }
    n
}

/// **One against one**, without drawing any arrow: what a ghost looks at to decide its attacks
/// (`ghosts::attack`). It is the account of `fight`, with the effects of the table read once.
pub struct Duels<'a> {
    p: &'a Game,
    fx: Effects,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Duel {
    pub attacker_dies: bool,
    pub blocker_dies: bool,
    /// The life and the poison that reach whoever is attacked.
    pub through: i32,
}

impl<'a> Duels<'a> {
    pub fn new(p: &'a Game) -> Self {
        Duels {
            p,
            fx: Effects::read(p),
        }
    }

    pub fn applied(&self) -> &Applied {
        &self.fx.applied
    }

    pub fn has(&self, id: CardId, t: &Trait) -> bool {
        self.p
            .cards
            .get(&id)
            .is_some_and(|c| traits_of(self.p, c, &self.fx.applied).contains(t))
    }

    /// Whether the rules let it block that attacker (alone or with another one: menace is not
    /// looked at). That it is untapped is asked by whoever calls.
    pub fn can_block(&self, blocker: CardId, attacker: CardId) -> bool {
        let (Some(b), Some(a)) = (self.p.cards.get(&blocker), self.p.cards.get(&attacker)) else {
            return false;
        };
        let b = Fighter::new(self.p, &self.fx, b, false);
        let a = Fighter::new(self.p, &self.fx, a, true);
        block_problem(self.p, &self.fx, &b, &a, 1).is_none()
    }

    /// `attacker` against `defender` with that blocker, or with none.
    pub fn fight(&self, attacker: CardId, blocker: Option<CardId>, defender: Endpoint) -> Duel {
        let attack = Attack {
            card: attacker,
            target: defender,
            defender,
            confirmer: PlayerId(0),
        };
        let blocks: Vec<(CardId, CardId)> = blocker.map(|b| (b, attacker)).into_iter().collect();
        let (f, _) = fight(self.p, &self.fx, &[&attack], &blocks, &BTreeMap::new());
        Duel {
            attacker_dies: f.outcome.dies.contains(&attacker),
            blocker_dies: blocker.is_some_and(|b| f.outcome.dies.contains(&b)),
            through: f
                .outcome
                .hits
                .iter()
                .map(|h| h.life + h.poison + h.commander.iter().map(|c| c.damage).sum::<i32>())
                .sum(),
        }
    }
}

#[derive(Debug, Default)]
struct PendingHit {
    life: i32,
    poison: i32,
    /// (commander, takes life) → damage.
    commander: BTreeMap<(CardId, bool), i32>,
}

#[derive(Debug, Default)]
struct Account {
    hits: Vec<(Endpoint, PendingHit)>,
    gains: BTreeMap<PlayerId, i32>,
    /// Damage to planeswalkers and battles.
    permanents: BTreeMap<CardId, i32>,
}

impl Account {
    fn hit(&mut self, e: Endpoint) -> &mut PendingHit {
        let i = match self.hits.iter().position(|(x, _)| *x == e) {
            Some(i) => i,
            None => {
                self.hits.push((e, PendingHit::default()));
                self.hits.len() - 1
            }
        };
        &mut self.hits[i].1
    }
}
