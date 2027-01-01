//! **Whom the ghosts attack, and with what**, with rules that can be told in one sentence each
//! (`AttackReason`). The account of each possible block is the one of the combat assistance
//! (`combat::Duels`), so flying, trample, deathtouch or protections count without repeating any
//! rule here.
//!
//! Each ghost, in order:
//!
//! 1. **Chooses one opponent.** If it can finish the player (with what the others already send) it
//!    goes for them; also if nobody has attacked them for `PATIENCE` turns. Otherwise it is drawn,
//!    and the player, whoever is ahead in life, whoever has just hurt it and whoever is left
//!    without blockers have more chances (`odds`). That is what keeps many ghosts from being an
//!    execution: like at a table, most of them are busy with each other.
//!    If the player is far ahead of all of them, though, they join against them (`allied`): their
//!    creatures are counted together against the same blockers, and nobody attacks anybody else.
//! 2. **Keeps at home** what it needs so that the player does not leave it low, nor the ghosts
//!    that attack after it take too much (`stays_home`): what attacks taps, and will not block.
//!    Nothing stays for what it could not block anyway.
//! 3. **Attacks with what gains by it** (`picks`): what nobody can block, what nobody would kill,
//!    what trades for something worth as much; and the rest, if thrown in together they take more
//!    than what they lose (`push`): each blocker stops one, and those that the other ghosts keep
//!    busy stop nobody.
//! 4. Against the player, **shares the attack** with the planeswalkers (`share_out`).
//!
//! When a ghost attacks another one, whoever defends blocks with what suits it (`defended`), and
//! what dies on either side goes to the graveyard in the same event.
//!
//! A creature that has just come out does not attack, and one that makes mana only to finish.

use std::collections::{BTreeMap, BTreeSet};

use super::policy::value_with;
use super::{
    all, curve, is_out, AttackReason, GhostAttack, GhostBoard, GhostClash, GhostRules, Pressure,
};
use crate::combat::effects::player_effects;
use crate::combat::traits::{PlayerEffect, Trait};
use crate::combat::{on_battlefield, Duels};
use crate::ids::{CardId, PlayerId};
use crate::linked;
use crate::model::{Endpoint, Game};
use crate::random::Rng;

/// The most creatures that attack the player at once (each one is an arrow, and there has to be
/// room for the blocks).
pub const MAX_ATTACKS: usize = 100;

/// Mixed with the seed of its turn, so that whom it attacks does not depend on what it drew.
const SALT: u32 = 0x5_0000;

/// With more opponents than this around the table, the player stands out less.
const CROWD: usize = 4;

/// What the ghosts do after playing their cards.
#[derive(Debug, Default)]
pub struct Plan {
    pub attacks: Vec<GhostAttack>,
    pub clashes: Vec<GhostClash>,
    /// The attackers without vigilance.
    pub tapped: Vec<CardId>,
}

/// After this many turns in a row without any attack on the player, the first ghost that gains
/// something by it goes for them.
const PATIENCE: usize = 2;

/// What a creature and a point of damage are worth to whoever blocks. Attacking, what is expected
/// of the other one is the worst.
const WARY: (i32, i32) = (1, 1);
/// A ghost with life to spare throws nothing in the way of another one.
const CALM: (i32, i32) = (4, 1);
/// To whoever would die of it, a point is worth more than any creature.
const DESPERATE: (i32, i32) = (1, 1_000);

/// Somebody who can be attacked.
#[derive(Clone, Copy)]
struct Side {
    who: Endpoint,
    seat: PlayerId,
    life: i32,
}

/// The letters of a name that go in an event.
const NAME: usize = 80;

pub(super) fn is_short(name: &str) -> bool {
    name.chars().count() <= NAME
}

/// What a card is called, to tell what it did once it is no longer anywhere.
fn name_of(p: &Game, id: CardId) -> String {
    p.cards
        .get(&id)
        .filter(|c| !c.face_down)
        .map(|c| c.origin.name.chars().take(NAME).collect())
        .unwrap_or_default()
}

struct Table<'a> {
    p: &'a Game,
    duels: Duels<'a>,
    /// Those that have already attacked in this turn.
    tapped: BTreeSet<CardId>,
    /// Those that have died in it, attacking or blocking another ghost.
    dead: BTreeSet<CardId>,
    /// Those that go for the player. One with vigilance stays untapped, but it does not block another
    /// ghost too: it would die there with its attack still to be answered.
    away: BTreeSet<CardId>,
    /// The loyalty left of each planeswalker, with what already goes to it.
    loyalty: BTreeMap<CardId, i32>,
}

/// A creature that attacks: what it deals and why it goes.
type Pick = (CardId, i32, AttackReason);

/// How an attack would end if whoever defends blocks well.
#[derive(Default)]
struct Clash {
    through: i32,
    /// What the creatures that die are worth, on each side.
    lost: u32,
    killed: u32,
    dead: Vec<CardId>,
    /// The blockers that die.
    slain: Vec<CardId>,
    /// The blockers that are used.
    busy: Vec<CardId>,
}

impl Clash {
    /// What the attacker gains, with each point of damage worth `eager`.
    fn gain(&self, eager: i32) -> i32 {
        self.through.saturating_mul(eager) + self.killed as i32 - self.lost as i32
    }
}

impl Table<'_> {
    fn creatures(&self, seat: PlayerId) -> Vec<CardId> {
        self.p
            .cards
            .values()
            .filter(|c| c.controller == seat && !c.phased_out && on_battlefield(self.p, c.id))
            .filter(|c| !self.dead.contains(&c.id))
            .filter(|c| linked::pt(c, self.duels.applied()).is_some())
            .map(|c| c.id)
            .collect()
    }

    fn is_untapped(&self, id: CardId) -> bool {
        !self.tapped.contains(&id) && self.p.cards.get(&id).is_some_and(|c| !c.tapped)
    }

    fn untapped(&self, seat: PlayerId) -> Vec<CardId> {
        let mut v = self.creatures(seat);
        v.retain(|id| self.is_untapped(*id) && !self.away.contains(id));
        v
    }

    fn value(&self, id: CardId) -> u32 {
        self.p
            .cards
            .get(&id)
            .map_or(0, |c| value_with(self.p, c, self.duels.applied()))
    }

    fn damage(&self, id: CardId, to: Endpoint) -> i32 {
        self.duels.fight(id, None, to).through
    }

    fn makes_mana(&self, id: CardId) -> bool {
        self.p
            .cards
            .get(&id)
            .is_some_and(|c| !c.face_down && !c.origin.info.mana.is_empty())
    }

    /// The creatures it may attack with, with what they deal, from the one that deals the most.
    fn able(
        &self,
        seat: PlayerId,
        since_before: &BTreeSet<CardId>,
        to: Endpoint,
    ) -> Vec<(CardId, i32)> {
        let mut v: Vec<(CardId, i32)> = self
            .untapped(seat)
            .into_iter()
            .filter(|id| since_before.contains(id))
            .filter(|id| {
                !self.duels.has(*id, &Trait::Defender)
                    || self.duels.has(*id, &Trait::AttacksDespiteDefender)
            })
            .map(|id| (id, self.damage(id, to)))
            .filter(|(_, n)| *n > 0)
            .collect();
        v.sort_by_key(|(id, n)| (-*n, *id));
        v
    }

    /// The damage that gets through if each blocker stops one, starting with the worst.
    fn gets_through(&self, attackers: &[(CardId, i32)], blockers: &[CardId], to: Endpoint) -> i32 {
        let mut free = blockers.to_vec();
        let mut total = 0i32;
        for (a, n) in attackers {
            let menace = self.duels.has(*a, &Trait::Menace);
            let by = (!menace)
                .then(|| free.iter().position(|b| self.duels.can_block(*b, *a)))
                .flatten();
            total = total.saturating_add(match by {
                Some(i) => self.duels.fight(*a, Some(free.remove(i)), to).through,
                None => *n,
            });
        }
        total
    }

    /// How it ends if the defender blocks each attacker, from the worst one, with what suits them
    /// the most.
    fn clash(&self, attackers: &[(CardId, i32)], blockers: &[CardId], to: Endpoint) -> Clash {
        self.clash_worth(attackers, blockers, to, WARY)
    }

    /// How a ghost really defends itself from another one: what suits it, unless that would finish
    /// it; then it stops all it can, whatever it loses.
    fn defended(&self, attackers: &[(CardId, i32)], blockers: &[CardId], to: &Side) -> Clash {
        let calm = self.clash_worth(attackers, blockers, to.who, CALM);
        if calm.through < to.life {
            return calm;
        }
        self.clash_worth(attackers, blockers, to.who, DESPERATE)
    }

    /// With what creatures and points of damage are worth to whoever defends.
    fn clash_worth(
        &self,
        attackers: &[(CardId, i32)],
        blockers: &[CardId],
        to: Endpoint,
        (creature, point): (i32, i32),
    ) -> Clash {
        let mut free = blockers.to_vec();
        let mut out = Clash::default();
        for (a, n) in attackers {
            let can: Vec<CardId> = free
                .iter()
                .copied()
                .filter(|b| self.duels.can_block(*b, *a))
                .collect();
            let menace = self.duels.has(*a, &Trait::Menace);
            let best = if menace && can.len() < 2 {
                None
            } else {
                can.iter()
                    .map(|b| {
                        let d = self.duels.fight(*a, Some(*b), to);
                        let kills = if d.attacker_dies { self.value(*a) } else { 0 };
                        let loses = if d.blocker_dies { self.value(*b) } else { 0 };
                        let score = (kills as i32 - loses as i32)
                            .saturating_mul(creature)
                            .saturating_add((*n - d.through).saturating_mul(point));
                        (score, std::cmp::Reverse(self.value(*b)), *b, d)
                    })
                    .filter(|(score, ..)| *score > 0)
                    .max_by_key(|(score, value, b, _)| (*score, *value, *b))
            };
            let Some((_, _, b, d)) = best else {
                out.through = out.through.saturating_add(*n);
                continue;
            };
            out.through = out.through.saturating_add(d.through);
            if d.attacker_dies {
                out.lost += self.value(*a);
                out.dead.push(*a);
            }
            if d.blocker_dies {
                out.killed += self.value(b);
                out.slain.push(b);
            }
            free.retain(|x| *x != b);
            out.busy.push(b);
            if menace {
                // The second one that it needs.
                if let Some(other) = can.iter().find(|x| **x != b) {
                    free.retain(|x| x != other);
                    out.busy.push(*other);
                }
            }
        }
        out
    }

    /// What each creature of that seat could deal to `me` in its turn, if the ghost can do
    /// something about it by staying at home; and apart, what it could not block.
    fn threat(&self, me: &Side, from: &[CardId]) -> (Vec<i32>, i32) {
        let mine = self.creatures(me.seat);
        let (mut stoppable, mut open) = (Vec::new(), 0i32);
        for id in from {
            let still = self.duels.has(*id, &Trait::Defender)
                && !self.duels.has(*id, &Trait::AttacksDespiteDefender);
            let n = self.damage(*id, me.who);
            if still || n <= 0 {
                continue;
            }
            if mine.iter().any(|b| self.duels.can_block(*b, *id)) {
                stoppable.push(n);
            } else {
                open = open.saturating_add(n);
            }
        }
        stoppable.sort_unstable_by(|a, b| b.cmp(a));
        (stoppable, open)
    }

    /// Of those that could attack, the ones that stay: with them, what the player has now would
    /// not leave the ghost low in their turn, nor any of the ghosts that attack `after` it take
    /// more than a quarter of its life.
    fn stays_home(
        &self,
        me: &Side,
        able: &[(CardId, i32)],
        player: PlayerId,
        after: &[(PlayerId, Vec<CardId>)],
        pressure: Pressure,
        fighting: usize,
    ) -> BTreeSet<CardId> {
        // How many of the worst ones have to be blocked not to fall under `floor`.
        let blocks = |threat: &[i32], life: i32, floor: i32| {
            (0..=threat.len())
                .find(|k| life - threat.iter().skip(*k).sum::<i32>() >= floor)
                .unwrap_or(threat.len())
        };
        let low = self.p.options.starting_life / 4;
        let floor = if pressure == Pressure::Ruthless || me.life <= low {
            1
        } else {
            low
        };
        let (mut theirs, open) = self.threat(me, &self.creatures(player));
        // The player shares out their attacks too.
        theirs.truncate(theirs.len().div_ceil(fighting.max(1)));
        let open = open / fighting.max(1) as i32;
        let needed = after
            .iter()
            .map(|(_, creatures)| {
                let (threat, open) = self.threat(me, creatures);
                // Half of them at most: nobody wins by staying at home.
                blocks(&threat, me.life - open, me.life - me.life / 4).min(able.len() / 2)
            })
            .chain([blocks(&theirs, me.life - open, floor)])
            .max()
            .unwrap_or(0);
        // What does not attack anyway, and what attacks without tapping, already stays.
        let there = self
            .untapped(me.seat)
            .into_iter()
            .filter(|id| {
                !able.iter().any(|(a, _)| a == id) || self.duels.has(*id, &Trait::Vigilance)
            })
            .count();
        let mut small: Vec<(i32, u32, CardId)> = able
            .iter()
            .filter(|(id, _)| !self.duels.has(*id, &Trait::Vigilance))
            .map(|(id, n)| (*n, self.value(*id), *id))
            .collect();
        small.sort_unstable();
        small
            .into_iter()
            .take(needed.saturating_sub(there))
            .map(|(_, _, id)| id)
            .collect()
    }

    /// What is added to `sure` because all of them together gain by it: it starts with the whole
    /// lot and leaves out what would die for nothing, one at a time.
    fn push(
        &self,
        sure: &[(CardId, i32)],
        mut rest: Vec<(CardId, i32)>,
        blockers: &[CardId],
        to: Endpoint,
        eager: i32,
    ) -> Vec<(CardId, i32)> {
        let already = self.clash(sure, blockers, to).gain(eager);
        while !rest.is_empty() {
            let mut all: Vec<(CardId, i32)> = sure.iter().chain(&rest).copied().collect();
            all.sort_by_key(|(id, n)| (-*n, *id));
            let c = self.clash(&all, blockers, to);
            if c.through > 0 && c.gain(eager) >= already.max(0) {
                return rest;
            }
            // The one that is lost for the least.
            let worst = rest
                .iter()
                .enumerate()
                .filter(|(_, (id, _))| c.dead.contains(id))
                .max_by_key(|(_, (id, n))| (self.value(*id) as i32 - n, *id))
                .map_or(rest.len() - 1, |(i, _)| i);
            rest.remove(worst);
        }
        rest
    }

    /// What attacks `to`, and why. Empty if nothing gains by it.
    fn picks(
        &self,
        able: &[(CardId, i32)],
        home: &BTreeSet<CardId>,
        to: &Side,
        blockers: &[CardId],
        pressure: Pressure,
        bold: i32,
    ) -> Vec<Pick> {
        if !able.is_empty() && self.gets_through(able, blockers, to.who) >= to.life {
            return able
                .iter()
                .map(|(id, n)| (*id, *n, AttackReason::Lethal))
                .collect();
        }
        let going: Vec<(CardId, i32)> = able
            .iter()
            .filter(|(id, _)| !home.contains(id) && !self.makes_mana(*id))
            .copied()
            .collect();
        // An even trade with another ghost only helps whoever is not in it: with somebody else to
        // gain from it, only a ruthless one makes it.
        let trades = match pressure {
            Pressure::Gentle => false,
            Pressure::Realistic => self.is_the_player(to),
            Pressure::Ruthless => true,
        };
        // How much less than its own creature may be worth what it takes with it.
        let slack = if pressure == Pressure::Ruthless { 2 } else { 0 };
        // What a point of damage is worth, against what its creatures are.
        let eager = match pressure {
            Pressure::Gentle => 0,
            Pressure::Realistic => 1 + bold,
            Pressure::Ruthless => 2 + bold,
        };
        let sure: Vec<Pick> = going
            .iter()
            .filter_map(|(a, n)| {
                let can: Vec<CardId> = blockers
                    .iter()
                    .copied()
                    .filter(|b| self.duels.can_block(*b, *a))
                    .collect();
                let alone = self.duels.has(*a, &Trait::Menace) && can.len() < 2;
                if can.is_empty() || alone {
                    return Some((*a, *n, AttackReason::Open));
                }
                let worth = self.value(*a);
                let mut killers = can
                    .iter()
                    .map(|b| (*b, self.duels.fight(*a, Some(*b), to.who)))
                    .filter(|(_, d)| d.attacker_dies)
                    .peekable();
                let why = if killers.peek().is_none() {
                    AttackReason::Safe
                } else if trades
                    && killers.all(|(b, d)| d.blocker_dies && self.value(b) + slack >= worth)
                {
                    AttackReason::Trades
                } else {
                    return None;
                };
                Some((*a, *n, why))
            })
            .collect();
        if eager == 0 {
            return sure;
        }
        let safe: Vec<(CardId, i32)> = sure.iter().map(|(id, n, _)| (*id, *n)).collect();
        let rest: Vec<(CardId, i32)> = going
            .iter()
            .filter(|x| !safe.contains(x))
            .copied()
            .collect();
        let more = self.push(&safe, rest, blockers, to.who, eager);
        sure.into_iter()
            .chain(more.into_iter().map(|(id, n)| (id, n, AttackReason::Swarm)))
            .collect()
    }

    fn is_the_player(&self, s: &Side) -> bool {
        !self.p.is_ghost_seat(s.seat)
    }

    /// The player's planeswalkers with their loyalty, from the one with the most.
    fn planeswalkers(&self, player: PlayerId) -> Vec<(CardId, i32)> {
        let mut v: Vec<(CardId, i32)> = self
            .p
            .cards
            .values()
            .filter(|c| c.controller == player && !c.phased_out && !c.face_down)
            .filter(|c| {
                c.origin
                    .info
                    .kind
                    .as_deref()
                    .is_some_and(|k| k.contains("Planeswalker"))
                    && on_battlefield(self.p, c.id)
            })
            .filter_map(|c| {
                let printed = c.counters.get("loyalty").copied();
                let left = self.loyalty.get(&c.id).copied().or(printed)?;
                (left > 0).then_some((c.id, left))
            })
            .collect();
        v.sort_by_key(|(id, n)| (-*n, *id));
        v
    }

    /// Which of those attack a planeswalker instead of the player: the smallest ones that are
    /// enough to kill it, or all of them if its loyalty is more than what the player would lose.
    fn share_out(&mut self, player: PlayerId, picks: &[Pick]) -> Vec<GhostAttack> {
        let mut left: Vec<Pick> = picks.to_vec();
        left.sort_by_key(|(id, n, _)| (*n, *id));
        let mut out = Vec::new();
        let finishing = picks.iter().any(|(_, _, w)| *w == AttackReason::Lethal);
        let walkers = if finishing {
            Vec::new()
        } else {
            self.planeswalkers(player)
        };
        for (walker, loyalty) in walkers {
            let mut sum = 0;
            let enough = left
                .iter()
                .position(|(_, n, _)| {
                    sum += n;
                    sum >= loyalty
                })
                .map_or(left.len(), |i| i + 1);
            let these: Vec<Pick> = left.drain(..enough).collect();
            let dealt: i32 = these.iter().map(|(_, n, _)| *n).sum();
            self.loyalty.insert(walker, loyalty - dealt);
            out.extend(these.into_iter().map(|(card, damage, why)| GhostAttack {
                card,
                to: Endpoint::Card(walker),
                damage,
                why,
                name: name_of(self.p, card),
                from: self.p.cards.get(&card).map(|c| c.controller),
            }));
            if left.is_empty() {
                break;
            }
        }
        out.extend(left.into_iter().map(|(card, damage, why)| GhostAttack {
            card,
            to: Endpoint::Player(player),
            damage,
            why,
            name: name_of(self.p, card),
            from: self.p.cards.get(&card).map(|c| c.controller),
        }));
        out
    }

    fn taps(&mut self, id: CardId) {
        if !self.duels.has(id, &Trait::Vigilance) {
            self.tapped.insert(id);
        }
    }
}

/// The chances of each opponent of being the one it attacks. `first`: nobody attacks the player
/// yet in this turn, and how many quiet ones they have had; with somebody already at it, the others
/// go back to their own fights, and with many around the table (`CROWD`) they never leave them.
fn odds(
    b: &GhostBoard,
    side: &Side,
    sides: &[Side],
    attackers: usize,
    blockers: usize,
    first: Option<usize>,
) -> u64 {
    let is_player = matches!(side.who, Endpoint::Player(_));
    let ahead = sides
        .iter()
        .all(|o| o.seat == side.seat || o.life < side.life);
    let mut n = match (is_player, sides.len() > CROWD) {
        (true, false) => 3,
        (true, true) => 2,
        (false, _) => 1,
    };
    if ahead {
        n += 1;
    }
    if is_player {
        n += first.unwrap_or(0).min(PATIENCE) as u64;
        if b.hurt > 0 {
            n += 3;
        }
    }
    // Whoever has just attacked with everything pays for it.
    if blockers < attackers {
        n += if is_player && first.is_some() { 3 } else { 1 };
    }
    n
}

/// How many turns in a row nobody has attacked the player.
fn quiet_turns(p: &Game) -> usize {
    p.faced.iter().rev().take_while(|f| f.coming == 0).count()
}

fn draw<'a>(random: &mut Rng, of: &[(&'a Side, u64)]) -> Option<&'a Side> {
    let mut i = random.below(of.iter().map(|(_, n)| n).sum());
    for (s, n) in of {
        if i < *n {
            return Some(*s);
        }
        i -= n;
    }
    None
}

/// How many creatures may attack the player with what it costs (Propaganda): what they can pay
/// with half their mana. `None`: nobody can attack them.
fn allowed(p: &Game, b: &GhostBoard, player: PlayerId) -> Option<usize> {
    let mut tax = 0u32;
    for (e, _) in player_effects(p, player) {
        match e {
            PlayerEffect::CantBeAttacked => return None,
            PlayerEffect::AttackTax(n) => tax = tax.saturating_add(n),
            _ => {}
        }
    }
    let mana = u32::from(b.lands.saturating_add(b.rocks)) / 2;
    Some(mana.checked_div(tax).map_or(usize::MAX, |n| n as usize))
}

/// What they attack the player with all together, if the player is winning by far: a quarter of the
/// starting life over every one of them. With many around the table they never agree.
fn allied(t: &Table, boards: &[&GhostBoard], sides: &[Side], case: &Case) -> Vec<Pick> {
    let Some(human) = sides.first() else {
        return Vec::new();
    };
    let far = t.p.options.starting_life / 4;
    let alive = || sides.iter().skip(1).filter(|s| s.life > 0);
    let several = (2..=CROWD).contains(&alive().count());
    if !several || case.pressure == Pressure::Gentle || alive().any(|s| s.life + far > human.life) {
        return Vec::new();
    }
    let (mut able, mut home) = (Vec::new(), BTreeSet::new());
    for b in boards {
        let Some(me) = alive().find(|s| s.seat == b.seat) else {
            continue;
        };
        let Some(most) = allowed(t.p, b, human.seat) else {
            return Vec::new();
        };
        let theirs = t.able(b.seat, case.since_before, human.who);
        home.extend(t.stays_home(me, &theirs, human.seat, &[], case.pressure, boards.len()));
        able.extend(theirs.into_iter().take(most));
    }
    able.sort_by_key(|(id, n)| (-*n, *id));
    let blockers = t.untapped(human.seat);
    let mut picks = t.picks(&able, &home, human, &blockers, case.pressure, 1);
    picks.truncate(MAX_ATTACKS);
    picks
}

struct Case<'a> {
    since_before: &'a BTreeSet<CardId>,
    pressure: Pressure,
}

/// The attacks of all the ghosts, with everything they played already on the table.
/// `since_before`: the cards that were there before this turn, the ones that can attack.
pub fn plan(p: &Game, since_before: &BTreeSet<CardId>, rules: GhostRules) -> Plan {
    let mut out = Plan::default();
    let Some(player) = p.players.iter().find(|j| j.eliminated.is_none()) else {
        return out;
    };
    let mut sides: Vec<Side> = vec![Side {
        who: Endpoint::Player(player.id),
        seat: player.id,
        life: player.life,
    }];
    let boards: Vec<&GhostBoard> = all(p)
        .filter(|(_, g)| !is_out(p, g))
        .filter_map(|(who, g)| {
            let b = g.board.as_ref()?;
            sides.push(Side {
                who,
                seat: b.seat,
                life: g.life,
            });
            Some(b)
        })
        .collect();
    let mut t = Table {
        p,
        duels: Duels::new(p),
        tapped: BTreeSet::new(),
        dead: BTreeSet::new(),
        away: BTreeSet::new(),
        loyalty: BTreeMap::new(),
    };
    let case = Case {
        since_before,
        pressure: rules.pressure,
    };
    let together = allied(&t, &boards, &sides, &case);
    if !together.is_empty() {
        for a in t.share_out(player.id, &together) {
            t.taps(a.card);
            out.attacks.push(a);
        }
        out.tapped = t.tapped.into_iter().collect();
        return out;
    }
    let quiet = quiet_turns(p);
    let crowd = boards.len() > CROWD;
    // The player's creatures that those that already attack them keep busy.
    let mut sent: Vec<(CardId, i32)> = Vec::new();
    for (i, b) in boards.iter().enumerate() {
        // Somebody may have finished it a moment ago.
        let Some(me) = sides.iter().find(|s| s.seat == b.seat && s.life > 0) else {
            continue;
        };
        let Some(human) = sides.first().filter(|s| s.life > 0).copied() else {
            break;
        };
        let able = t.able(b.seat, since_before, human.who);
        if able.is_empty() {
            continue;
        }
        let most = allowed(p, b, player.id);
        let after: Vec<(PlayerId, Vec<CardId>)> = boards
            .iter()
            .skip(i + 1)
            .filter(|o| sides.iter().any(|s| s.seat == o.seat && s.life > 0))
            .map(|o| {
                let mut v = t.untapped(o.seat);
                v.retain(|id| since_before.contains(id));
                (o.seat, v)
            })
            .collect();
        let home = t.stays_home(me, &able, player.id, &after, rules.pressure, boards.len());
        let coming = t.clash(&sent, &t.untapped(player.id), human.who);
        let mut free = t.untapped(player.id);
        free.retain(|id| !coming.busy.contains(id));
        let left = Side {
            // With many around the table each one minds its own: nobody finishes what others began.
            life: human.life - if crowd { 0 } else { coming.through },
            ..human
        };
        let bold = (quiet.min(PATIENCE) as i32) + i32::from(b.hurt > 0);
        let against_player = most
            .map(|m| {
                let mut v = t.picks(&able, &home, &left, &free, rules.pressure, bold);
                v.truncate(m.min(MAX_ATTACKS - out.attacks.len().min(MAX_ATTACKS)));
                v
            })
            .unwrap_or_default();
        let goes_for_them = against_player
            .iter()
            .any(|(_, _, w)| *w == AttackReason::Lethal)
            || (quiet >= PATIENCE && sent.is_empty() && !against_player.is_empty());
        let others: Vec<Side> = sides
            .iter()
            .filter(|s| s.seat != b.seat && s.life > 0)
            .copied()
            .collect();
        let first = (sent.is_empty() && !crowd).then_some(quiet);
        let mut chances: Vec<(&Side, u64)> = others
            .iter()
            .map(|s| {
                let blockers = if s.seat == player.id {
                    free.len()
                } else {
                    t.untapped(s.seat).len()
                };
                (s, odds(b, s, &others, able.len(), blockers, first))
            })
            .collect();
        let mut random = curve::randomness(b, p.turn.number ^ SALT);
        // With nothing to gain against the one it chooses, it looks at another one, only once:
        // if everybody ended up at whoever is least defended, many ghosts would be an execution.
        let mut chosen: Option<(&Side, Vec<Pick>)> = None;
        for _ in 0..2 {
            let side = if goes_for_them {
                Some(&human)
            } else {
                draw(&mut random, &chances)
            };
            let Some(side) = side else { break };
            let picks = if side.seat == player.id {
                against_player.clone()
            } else {
                t.picks(
                    &able,
                    &home,
                    side,
                    &t.untapped(side.seat),
                    rules.pressure,
                    0,
                )
            };
            if !picks.is_empty() {
                chosen = Some((side, picks));
                break;
            }
            chances.retain(|(s, _)| s.seat != side.seat);
        }
        let Some((target, picks)) = chosen else {
            continue;
        };
        if target.seat == player.id {
            for a in t.share_out(player.id, &picks) {
                t.taps(a.card);
                t.away.insert(a.card);
                if a.to == human.who {
                    sent.push((a.card, a.damage));
                }
                out.attacks.push(a);
            }
            continue;
        }
        let these: Vec<(CardId, i32)> = picks.iter().map(|(id, n, _)| (*id, *n)).collect();
        let end = t.defended(&these, &t.untapped(target.seat), target);
        let damage = end.through.clamp(0, crate::apply::MAX_DELTA);
        let dead: Vec<CardId> = end.dead.into_iter().chain(end.slain).collect();
        for (id, _) in &these {
            t.taps(*id);
        }
        let to = target.seat;
        out.clashes.push(GhostClash {
            from: b.seat,
            to,
            with: these.into_iter().map(|(id, _)| id).collect(),
            damage,
            hurts: rules.hurt_each_other,
            dead_names: dead.iter().map(|id| name_of(p, *id)).collect(),
            dead: dead.clone(),
        });
        t.dead.extend(dead);
        if rules.hurt_each_other {
            if let Some(s) = sides.iter_mut().find(|s| s.seat == to) {
                s.life -= damage;
            }
        }
    }
    out.tapped = t.tapped.difference(&t.dead).copied().collect();
    out
}
