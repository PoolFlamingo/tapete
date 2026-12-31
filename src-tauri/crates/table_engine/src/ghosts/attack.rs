//! **Whom the ghosts attack, and with what**, with rules that can be told in one sentence each
//! (`AttackReason`). The account of each possible block is the one of the combat assistance
//! (`combat::Duels`), so flying, trample, deathtouch or protections count without repeating any
//! rule here.
//!
//! Each ghost, in order:
//!
//! 1. **Chooses one opponent.** If it can finish the player it goes for them; otherwise it is
//!    drawn, and the player, whoever is ahead in life, whoever has just hurt it and whoever is
//!    left without blockers have more chances (`odds`). That is what keeps many ghosts from being
//!    an execution: like at a table, most of them are busy with each other.
//! 2. **Keeps at home** what it needs so that the player's creatures do not leave it low
//!    (`stays_home`): what attacks taps, and will not block in the player's turn.
//! 3. **Attacks with what gains by it** (`picks`): what nobody can block, what nobody would kill,
//!    what trades for something worth as much, or everything if there are many more of them.
//! 4. Against the player, **shares the attack** with the planeswalkers (`share_out`).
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

/// Somebody who can be attacked.
struct Side {
    who: Endpoint,
    seat: PlayerId,
    life: i32,
}

struct Table<'a> {
    p: &'a Game,
    duels: Duels<'a>,
    /// Those that have already attacked in this turn.
    tapped: BTreeSet<CardId>,
    /// The loyalty left of each planeswalker, with what already goes to it.
    loyalty: BTreeMap<CardId, i32>,
}

/// A creature that attacks: what it deals and why it goes.
type Pick = (CardId, i32, AttackReason);

impl Table<'_> {
    fn creatures(&self, seat: PlayerId) -> Vec<CardId> {
        self.p
            .cards
            .values()
            .filter(|c| c.controller == seat && !c.phased_out && on_battlefield(self.p, c.id))
            .filter(|c| linked::pt(c, self.duels.applied()).is_some())
            .map(|c| c.id)
            .collect()
    }

    fn is_untapped(&self, id: CardId) -> bool {
        !self.tapped.contains(&id) && self.p.cards.get(&id).is_some_and(|c| !c.tapped)
    }

    fn untapped(&self, seat: PlayerId) -> Vec<CardId> {
        let mut v = self.creatures(seat);
        v.retain(|id| self.is_untapped(*id));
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

    /// Of those that could attack, the ones that stay: with them, what the player has now would
    /// not leave the ghost low in their turn.
    fn stays_home(
        &self,
        me: &Side,
        able: &[(CardId, i32)],
        player: PlayerId,
        pressure: Pressure,
        fighting: usize,
    ) -> BTreeSet<CardId> {
        let mut threat: Vec<i32> = self
            .creatures(player)
            .into_iter()
            .map(|id| self.damage(id, me.who))
            .filter(|n| *n > 0)
            .collect();
        threat.sort_unstable_by(|a, b| b.cmp(a));
        // The player shares out their attacks too.
        threat.truncate(threat.len().div_ceil(fighting.max(1)));
        let low = self.p.options.starting_life / 4;
        let floor = if pressure == Pressure::Ruthless || me.life <= low {
            1
        } else {
            low
        };
        let needed = (0..=threat.len())
            .find(|k| me.life - threat.iter().skip(*k).sum::<i32>() >= floor)
            .unwrap_or(threat.len());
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

    /// What attacks `to`, and why. Empty if nothing gains by it.
    fn picks(
        &self,
        able: &[(CardId, i32)],
        home: &BTreeSet<CardId>,
        to: &Side,
        pressure: Pressure,
    ) -> Vec<Pick> {
        let blockers = self.untapped(to.seat);
        if !able.is_empty() && self.gets_through(able, &blockers, to.who) >= to.life {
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
        // How much less than its own creature may be worth what it takes with it.
        let slack = if pressure == Pressure::Ruthless { 2 } else { 0 };
        let more = match pressure {
            Pressure::Gentle => None,
            Pressure::Realistic => Some(3),
            Pressure::Ruthless => Some(1),
        };
        let swarm = more.is_some_and(|m| going.len() >= blockers.len() + m);
        going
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
                } else if pressure != Pressure::Gentle
                    && killers.all(|(b, d)| d.blocker_dies && self.value(b) + slack >= worth)
                {
                    AttackReason::Trades
                } else if swarm {
                    AttackReason::Swarm
                } else {
                    return None;
                };
                Some((*a, *n, why))
            })
            .collect()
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
        }));
        out
    }

    fn taps(&mut self, id: CardId) {
        if !self.duels.has(id, &Trait::Vigilance) {
            self.tapped.insert(id);
        }
    }
}

/// The chances of each opponent of being the one it attacks.
fn odds(t: &Table, b: &GhostBoard, side: &Side, sides: &[&Side], attackers: usize) -> u64 {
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
    if is_player && b.hurt > 0 {
        n += 3;
    }
    if t.untapped(side.seat).len() < attackers {
        n += 1;
    }
    n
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
        loyalty: BTreeMap::new(),
    };
    for b in &boards {
        // Somebody may have finished it a moment ago.
        let Some(me) = sides.iter().find(|s| s.seat == b.seat && s.life > 0) else {
            continue;
        };
        let Some(human) = sides.first().filter(|s| s.life > 0) else {
            break;
        };
        let able = t.able(b.seat, since_before, human.who);
        if able.is_empty() {
            continue;
        }
        let most = allowed(p, b, player.id);
        let home = t.stays_home(me, &able, player.id, rules.pressure, boards.len());
        let against_player = most
            .map(|m| {
                let mut v = t.picks(&able, &home, human, rules.pressure);
                v.truncate(m.min(MAX_ATTACKS - out.attacks.len().min(MAX_ATTACKS)));
                v
            })
            .unwrap_or_default();
        let lethal = against_player
            .iter()
            .any(|(_, _, w)| *w == AttackReason::Lethal);
        let others: Vec<&Side> = sides
            .iter()
            .filter(|s| s.seat != b.seat && s.life > 0)
            .collect();
        let mut chances: Vec<(&Side, u64)> = others
            .iter()
            .map(|s| (*s, odds(&t, b, s, &others, able.len())))
            .collect();
        let mut random = curve::randomness(b, p.turn.number ^ SALT);
        // With nothing to gain against the one it chooses, it looks at another one, only once:
        // if everybody ended up at whoever is least defended, many ghosts would be an execution.
        let mut chosen: Option<(&Side, Vec<Pick>)> = None;
        for _ in 0..2 {
            let side = if lethal {
                Some(human)
            } else {
                draw(&mut random, &chances)
            };
            let Some(side) = side else { break };
            let picks = if side.seat == player.id {
                against_player.clone()
            } else {
                t.picks(&able, &home, side, rules.pressure)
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
                out.attacks.push(a);
            }
            continue;
        }
        let these: Vec<(CardId, i32)> = picks.iter().map(|(id, n, _)| (*id, *n)).collect();
        let damage = t
            .gets_through(&these, &t.untapped(target.seat), target.who)
            .clamp(0, crate::apply::MAX_DELTA);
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
        });
        if rules.hurt_each_other {
            if let Some(s) = sides.iter_mut().find(|s| s.seat == to) {
                s.life -= damage;
            }
        }
    }
    out.tapped = t.tapped.into_iter().collect();
    out
}
