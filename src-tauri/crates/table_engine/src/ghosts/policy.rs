//! **What a ghost blocks with**, with a rule that can be told in one sentence each
//! (`BlockReason`). The account of each possible block is the one of the combat assistance
//! (`combat::propose`), so trample, deathtouch, first strike, protections or a Fog count without
//! repeating any rule here.
//!
//! In order: what has to block; what kills without dying; what trades for something worth as much,
//! alone or two together; what only stops the damage; and, only if the ghost would be out or left
//! with less than a quarter of its life, giving creatures up. A creature that does not gain
//! anything by blocking does not block. 🛑 Never a block that the assistance would warn about.

use super::{of, seat_of, BlockReason, GhostBlock};
use crate::combat::propose::CombatWarning;
use crate::combat::traits::Trait;
use crate::combat::{self, traits_of, Fight};
use crate::ids::{CardId, PlayerId};
use crate::linked::{self, Applied};
use crate::model::{Arrow, ArrowKind, Card, Endpoint, Game};

/// The most creatures that are tried in pairs: beyond that nothing better comes out.
const IN_PAIRS: usize = 8;

/// The attackers against a ghost that fights.
pub fn is_attacked(p: &Game, ghost: Endpoint) -> bool {
    seat_of(p, ghost).is_some() && !combat::fight_of(p, ghost).attackers.is_empty()
}

struct Table {
    /// A copy with the attacks and the blocks already chosen.
    p: Game,
    ghost: Endpoint,
    seat: PlayerId,
    blocks: Vec<GhostBlock>,
    /// Those that can still block, from the least valuable.
    free: Vec<CardId>,
}

/// What a possible block does.
struct Tried {
    with: Vec<CardId>,
    kills: bool,
    /// The value of those that die.
    loses: u32,
    /// The value of those that block.
    uses: u32,
    /// What reaches the ghost with it, in life.
    damage: i32,
}

fn arrow(seat: PlayerId, blocker: CardId, attacker: CardId) -> Arrow {
    Arrow {
        from: Endpoint::Card(blocker),
        to: Endpoint::Card(attacker),
        kind: ArrowKind::Block,
        of_player: seat,
    }
}

/// What a creature is worth on the table: its body, what it has and what it cost.
fn value(p: &Game, c: &Card) -> u32 {
    value_with(p, c, &linked::applied(p))
}

pub(super) fn value_with(p: &Game, c: &Card, applied: &Applied) -> u32 {
    let (power, toughness) = linked::pt(c, applied).unwrap_or((0, 0));
    let own = traits_of(p, c, applied).len() as u32;
    let commander = if c.is_a_commander() { 6 } else { 0 };
    (power.max(0) + toughness.max(0)) as u32
        + own * 2
        + u32::from(c.origin.info.cmc())
        + u32::from(!c.origin.info.mana.is_empty()) * 2
        + commander
}

/// Whether the fight warns of a block of that attacker that the rules do not allow.
fn is_illegal(f: &Fight, attacker: CardId) -> bool {
    f.warnings.iter().any(|w| match w {
        CombatWarning::IllegalBlock { attacker: a, .. }
        | CombatWarning::Menace { attacker: a }
        | CombatWarning::OneAtMost { attacker: a } => *a == attacker,
        CombatWarning::NotADefender { .. } => true,
        _ => false,
    })
}

/// The damage that reaches the ghost: the life, the poison and the most of a commander.
fn received(f: &Fight, ghost: Endpoint) -> (i32, i32, Vec<(CardId, i32)>) {
    f.outcome
        .hits
        .iter()
        .find(|h| h.to == ghost)
        .map_or((0, 0, Vec::new()), |h| {
            let from_commanders: i32 = h
                .commander
                .iter()
                .filter(|c| c.takes_life)
                .map(|c| c.damage)
                .sum();
            (
                h.life + from_commanders,
                h.poison,
                h.commander.iter().map(|c| (c.card, c.damage)).collect(),
            )
        })
}

impl Table {
    fn new(p: &Game, ghost: Endpoint) -> Option<Table> {
        let seat = seat_of(p, ghost)?;
        let mut p = p.clone();
        // It is thought again from the start: its earlier blocks do not count.
        let theirs = |id: &CardId| p.cards.get(id).is_some_and(|c| c.controller == seat);
        let arrows: Vec<Arrow> = p
            .arrows
            .iter()
            .filter(|f| {
                f.kind != ArrowKind::Block || !matches!(&f.from, Endpoint::Card(c) if theirs(c))
            })
            .cloned()
            .collect();
        p.arrows = arrows;
        p.variants.combat = true;
        let applied = linked::applied(&p);
        let mut free: Vec<(u32, CardId)> = p
            .cards
            .values()
            .filter(|c| c.controller == seat && !c.tapped && !c.phased_out)
            .filter(|c| combat::on_battlefield(&p, c.id) && linked::pt(c, &applied).is_some())
            .map(|c| (value(&p, c), c.id))
            .collect();
        free.sort_unstable();
        Some(Table {
            free: free.into_iter().map(|(_, id)| id).collect(),
            p,
            ghost,
            seat,
            blocks: Vec::new(),
        })
    }

    fn fight(&self) -> Option<Fight> {
        combat::propose(&self.p)?
            .fights
            .into_iter()
            .find(|f| f.defender == self.ghost)
    }

    fn value(&self, id: CardId) -> u32 {
        self.p.cards.get(&id).map_or(0, |c| value(&self.p, c))
    }

    /// The outcome of blocking `attacker` with those, or `None` if it is not legal.
    fn attempt(&mut self, attacker: CardId, with: &[CardId]) -> Option<Tried> {
        let before = self.p.arrows.len();
        for b in with {
            self.p.arrows.push(arrow(self.seat, *b, attacker));
        }
        let f = self.fight();
        self.p.arrows.truncate(before);
        let f = f?;
        if is_illegal(&f, attacker) {
            return None;
        }
        let dies = |id: &CardId| f.outcome.dies.contains(id);
        Some(Tried {
            kills: dies(&attacker),
            loses: with
                .iter()
                .filter(|b| dies(b))
                .map(|b| self.value(*b))
                .sum(),
            uses: with.iter().map(|b| self.value(*b)).sum(),
            damage: received(&f, self.ghost).0,
            with: with.to_vec(),
        })
    }

    fn block(&mut self, attacker: CardId, with: &[CardId], why: BlockReason) {
        for b in with {
            self.p.arrows.push(arrow(self.seat, *b, attacker));
            self.blocks.push(GhostBlock {
                blocker: *b,
                attacker,
                why,
            });
            self.free.retain(|x| x != b);
        }
    }

    fn is_blocked(&self, attacker: CardId) -> bool {
        self.blocks.iter().any(|b| b.attacker == attacker)
    }

    fn has(&self, id: CardId, t: &Trait) -> bool {
        let applied = linked::applied(&self.p);
        self.p
            .cards
            .get(&id)
            .is_some_and(|c| traits_of(&self.p, c, &applied).contains(t))
    }

    /// Every legal block with one creature, and with two if asked for (or if it needs them).
    fn tries(&mut self, attacker: CardId, pairs: bool) -> Vec<Tried> {
        let free = self.free.clone();
        let mut out = Vec::new();
        if self.has(attacker, &Trait::Menace) || pairs {
            let few: Vec<CardId> = free.iter().rev().take(IN_PAIRS).copied().collect();
            for (i, a) in few.iter().enumerate() {
                for b in few.iter().skip(i + 1) {
                    out.extend(self.attempt(attacker, &[*b, *a]));
                }
            }
        } else {
            for b in &free {
                out.extend(self.attempt(attacker, &[*b]));
            }
        }
        out
    }

    /// Whether the ghost would be out, or almost, with what reaches it now.
    fn in_danger(&self) -> bool {
        let (Some(f), Some(g)) = (self.fight(), of(&self.p, self.ghost)) else {
            return false;
        };
        let (life, poison, commanders) = received(&f, self.ghost);
        let limit = self.p.options.commander_damage_limit;
        let quarter = self.p.options.starting_life / 4;
        (life > 0 && g.life - life < quarter)
            || (poison > 0 && g.poison + poison >= self.p.options.poison_limit)
            || commanders
                .iter()
                .any(|(c, n)| g.commander_damage.get(c).copied().unwrap_or(0) + n >= limit)
    }
}

/// The blocks of a ghost against the attacks drawn now, each one with its reason.
pub fn blocks(p: &Game, ghost: Endpoint) -> Vec<GhostBlock> {
    let Some(mut t) = Table::new(p, ghost) else {
        return Vec::new();
    };
    let Some(f) = t.fight() else {
        return Vec::new();
    };
    // From the one that hurts the most.
    let mut attackers: Vec<(i32, u32, CardId)> = f
        .attackers
        .iter()
        .map(|a| {
            let n = a.damage.saturating_mul(a.count.min(1_000) as i32);
            (n, t.value(a.card), a.card)
        })
        .collect();
    attackers.sort_unstable_by(|a, b| b.cmp(a));

    for (_, _, a) in &attackers {
        if t.has(*a, &Trait::MustBeBlocked) {
            forced(&mut t, *a);
        }
    }
    type Choice = fn(&Tried, u32) -> bool;
    let wins: Choice = |x, _| x.kills && x.loses == 0;
    let trades: Choice = |x, worth| x.kills && x.loses <= worth;
    let rounds: [(bool, Choice, BlockReason); 4] = [
        (false, wins, BlockReason::Wins),
        (false, trades, BlockReason::Trades),
        (true, trades, BlockReason::Gang),
        (false, |x, _| !x.kills && x.loses == 0, BlockReason::Holds),
    ];
    for (pairs, good, why) in rounds {
        for (damage, worth, a) in &attackers {
            // What does not hurt is only blocked to kill it.
            if t.is_blocked(*a) || (*damage <= 0 && why == BlockReason::Holds) {
                continue;
            }
            let best = t
                .tries(*a, pairs)
                .into_iter()
                .filter(|x| good(x, *worth))
                .min_by_key(|x| (x.loses, x.uses));
            if let Some(x) = best {
                let why = if x.with.len() > 1 && why == BlockReason::Trades {
                    BlockReason::Gang
                } else {
                    why
                };
                t.block(*a, &x.with, why);
            }
        }
    }
    for (damage, _, a) in &attackers {
        if *damage <= 0 || t.is_blocked(*a) || !t.in_danger() {
            continue;
        }
        let now = t.fight().map_or(0, |f| received(&f, ghost).0);
        let poison = t.fight().map_or(0, |f| received(&f, ghost).1);
        let best = t
            .tries(*a, false)
            .into_iter()
            // With trample a small one stops almost nothing: it is not thrown away.
            .filter(|x| x.damage < now || poison > 0)
            .min_by_key(|x| (x.damage, x.uses));
        if let Some(x) = best {
            t.block(*a, &x.with, BlockReason::Chump);
        }
    }
    t.blocks
}

/// Every creature that can block it does (Lure), one if it cannot be blocked by more.
fn forced(t: &mut Table, attacker: CardId) {
    let alone = t.has(attacker, &Trait::BlockedByOneAtMost);
    let able: Vec<CardId> = if t.has(attacker, &Trait::Menace) {
        let mut out: Vec<CardId> = Vec::new();
        for x in t.tries(attacker, true) {
            for b in x.with {
                if !out.contains(&b) {
                    out.push(b);
                }
            }
        }
        out
    } else {
        t.tries(attacker, false)
            .into_iter()
            .flat_map(|x| x.with)
            .collect()
    };
    let n = if alone { 1 } else { able.len() };
    let these: Vec<CardId> = able.into_iter().take(n).collect();
    t.block(attacker, &these, BlockReason::Forced);
}
