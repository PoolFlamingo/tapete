//! **When and how the ghost reacts.** No AI and no rules: tables, like Playgroup
//! (`inventario-playgroup.md` §10).
//!
//! Three occasions, looking at the game before and after each player event:
//!
//! - they **cast** something (from hand or command to the stack, or a nonland permanent
//!   straight to the battlefield) → it can counter it;
//! - a nonland permanent, or a very strong land, **arrives** on the battlefield (on
//!   resolving or placed by hand) → it can remove it, return it to hand or force a
//!   creature sacrifice;
//! - they **pass the turn** with creatures → it can wipe.
//!
//! The probability of each is `base × round pace × intensity × weight` (the threat's or,
//! in wipes, that of how many creatures there are), with a cap. The bases come from
//! having, across the mix of a game, reactions spread as in Playgroup: removal 58 %,
//! counter 19 %, wipe 13 %, bounce 7 %, sacrifice 3 % (checked by `tests/sparring.rs`
//! with 500 simulated games per intensity). They are starting numbers to tune by
//! playing, not measured.
//!
//! With the ghosts that fight (`ghosts`) the mana is not a guess: whoever reacts is the one that
//! kept the most in its turn, it pays with that and one without mana does nothing. A wipe takes
//! the creatures of everybody, so it is rarer if they have more to lose, and none comes in a turn
//! in which they attack.
//!
//! The ghost's limits: in round N it has N mana (except the free cards); it respects
//! hexproof and shroud (it looks for another target or waits; sacrifices and wipes do
//! not target); it does not destroy what is indestructible (it does exile it); among
//! lands it only targets the very strong ones
//! (`threat::strong_land`); and it reacts at most once per round (three on "Ruthless"),
//! never with a reaction still undecided and never during the mulligan.

use std::collections::BTreeMap;

use super::cards::{all, GhostCard};
use super::threat::{indestructible, protected, toughness, types, weight};
use super::{Explanation, Intensity, PhantomCard, ReactionKind, SparringReaction};
use crate::action::{Action, Actor, Change, Event};
use crate::combat::traits::Trait;
use crate::ghosts;
use crate::ids::{CardId, PlayerId};
use crate::linked::{self, Applied};
use crate::model::{Card, Game, SharedZone, Zone, ZoneRef};
use crate::random::Rng;

/// The pace of interaction per round (1 = the peak), from 0 to 12: calm at first, the
/// peak mid-game.
const PACE: [f64; 13] = [
    0.0, 0.15, 0.35, 0.6, 0.85, 1.0, 1.0, 0.95, 0.85, 0.75, 0.7, 0.65, 0.6,
];
/// That of wipes: it starts around round 4 and peaks later.
const WIPE_PACE: [f64; 13] = [
    0.0, 0.0, 0.0, 0.1, 0.3, 0.6, 0.85, 1.0, 1.0, 0.9, 0.8, 0.75, 0.7,
];

/// The probability of each occasion at the peak, on "Realistic" and weight 1.
const BASE_ENTER: f64 = 0.42;
const BASE_CAST: f64 = 0.072;
const BASE_PASS: f64 = 0.052;
/// No occasion triggers with more than this.
const CAP: f64 = 0.9;
/// A wipe when the ghosts have more creatures than the player.
const LOSES_MORE: f64 = 0.25;

/// How much each reaction weighs when something arrives (removal, bounce, sacrifice).
const ENTER_SPREAD: [(ReactionKind, u32); 3] = [
    (ReactionKind::Eliminate, 58),
    (ReactionKind::Bounce, 7),
    (ReactionKind::Sacrifice, 3),
];

/// Playgroup's spread, for the explanation.
fn percent_of(t: ReactionKind) -> u32 {
    match t {
        ReactionKind::Eliminate => 58,
        ReactionKind::CounterSpell => 19,
        ReactionKind::Wipe => 13,
        ReactionKind::Bounce => 7,
        ReactionKind::Sacrifice => 3,
    }
}

pub fn type_key(t: ReactionKind) -> &'static str {
    match t {
        ReactionKind::Eliminate => "eliminate",
        ReactionKind::CounterSpell => "counterSpell",
        ReactionKind::Wipe => "wipe",
        ReactionKind::Bounce => "bounce",
        ReactionKind::Sacrifice => "sacrifice",
    }
}

fn intensity_key(i: Intensity) -> &'static str {
    match i {
        Intensity::Off => "off",
        Intensity::Gentle => "gentle",
        Intensity::Realistic => "realistic",
        Intensity::Ruthless => "ruthless",
    }
}

/// How much each intensity multiplies.
pub fn factor(i: Intensity) -> f64 {
    match i {
        Intensity::Off => 0.0,
        Intensity::Gentle => 0.45,
        Intensity::Realistic => 1.0,
        Intensity::Ruthless => 1.8,
    }
}

fn per_round(t: &[f64; 13], round: u32) -> f64 {
    t.get(round as usize)
        .or_else(|| t.last())
        .copied()
        .unwrap_or(0.0)
}

/// The wipe multiplier by creatures: 0–1 → 1; 2 → 1.3; 3+ → 2.5.
fn per_creature(n: usize) -> f64 {
    match n {
        0 | 1 => 1.0,
        2 => 1.3,
        _ => 2.5,
    }
}

fn percent(x: f64) -> String {
    format!("{}", (x * 100.0).round() as i64)
}

fn one_decimal(x: f64) -> String {
    format!("{:.1}", x)
}

fn explanation(key: &str, params: &[(&str, String)]) -> Explanation {
    Explanation {
        key: key.into(),
        params: params
            .iter()
            .map(|(k, v)| ((*k).to_string(), v.clone()))
            .collect::<BTreeMap<_, _>>(),
    }
}

/// Rolls with probability `p` (to ten-thousandths).
fn skips(random: &mut Rng, p: f64) -> bool {
    let threshold = (p.clamp(0.0, 1.0) * 10_000.0).round() as u64;
    random.below(10_000) < threshold
}

fn one<'a, T>(random: &mut Rng, v: &'a [T]) -> Option<&'a T> {
    v.get(random.below(v.len() as u64) as usize)
}

/// The creatures on `j`'s battlefield.
fn creatures(p: &Game, j: PlayerId) -> Vec<CardId> {
    p.zone(&ZoneRef::from(j, Zone::Battlefield))
        .iter()
        .copied()
        .filter(|id| {
            p.cards
                .get(id)
                .is_some_and(|c| c.face_down || types(&c.origin.info).creature)
        })
        .collect()
}

/// What has moved with the event: what was cast and what has reached the battlefield.
fn moved(before: &Game, after: &Game, j: PlayerId) -> (Vec<CardId>, Vec<CardId>) {
    let mut cast = Vec::new();
    let mut entered = Vec::new();
    let battlefield = ZoneRef::from(j, Zone::Battlefield);
    let stack = ZoneRef::common(SharedZone::Stack);
    let is_hand_zone = |z: &ZoneRef| z.is(Zone::Hand) || z.is(Zone::Command);
    for (id, c) in &after.cards {
        let Some((now, _)) = after.location(*id) else {
            continue;
        };
        let previous_z = before.location(*id).map(|(z, _)| z);
        if previous_z == Some(now) || c.is_token || c.ability.is_some() {
            continue;
        }
        let info = &c.origin.info;
        let land = types(info).land;
        let from_hand = previous_z.is_some_and(|z| z.player() == Some(j) && is_hand_zone(&z));
        if now == stack && from_hand {
            cast.push(*id);
        }
        if now == battlefield {
            // Lands are not cast; arriving, yes (the strong ones get removed).
            if from_hand && !land {
                cast.push(*id);
            }
            entered.push(*id);
        }
    }
    (cast, entered)
}

/// The ghost's reaction to a player event, if any. `before` is the game before applying
/// `ev` and `after`, the current one; the reaction takes as id the `seq` of the event
/// that will bring it (`after.seq + 1`).
pub fn react(
    before: &Game,
    after: &Game,
    ev: &Event,
    random: &mut Rng,
) -> Option<SparringReaction> {
    let s = &after.sparring;
    let intensity = s.intensity;
    let Actor::Player(j) = ev.actor else {
        return None;
    };
    let Change::Action { action, .. } = &ev.change else {
        return None;
    };
    if intensity == Intensity::Off
        || after.players.len() != 1
        || after.mulligan.is_some()
        || after.end.is_some()
        || s.reactions.iter().any(|r| r.decision.is_none())
        || matches!(
            action,
            Action::DecideSparring { .. } | Action::SparringIntensity { .. }
        )
    {
        return None;
    }
    let round = after.turn.round;
    let cap = if intensity == Intensity::Ruthless {
        3
    } else {
        1
    };
    if s.reactions.iter().filter(|r| r.round == round).count() >= cap {
        return None;
    }
    // With a battlefield of their own, they answer with the mana they kept.
    let (ghost, mana) = if after.variants.ghosts.is_some() {
        let (seat, n) = ghosts::all(after)
            .filter(|(_, g)| !ghosts::is_out(after, g))
            .filter_map(|(_, g)| g.board.as_ref())
            .map(|b| (b.seat, b.free_mana()))
            // On a tie, the first one.
            .min_by_key(|(seat, n)| (std::cmp::Reverse(*n), seat.0))?;
        (Some(seat), u32::from(n))
    } else {
        (None, round)
    };
    let mut ctx = Context {
        ghost,
        mana,
        p: after,
        applied: linked::applied(after),
        player: j,
        round,
        intensity,
        id: after.seq.saturating_add(1),
        random,
    };
    if matches!(action, Action::PassTurn) {
        // Whoever attacks does not wipe their own attack, and when it ends the turn had already
        // passed.
        if before.turn.ghosts.is_some() || after.turn.ghosts.is_some() {
            return None;
        }
        return ctx.wipe();
    }
    let (cast, entered) = moved(before, after, j);
    if let Some(&id) = cast.last() {
        if let Some(r) = ctx.counter_spell(id) {
            return Some(r);
        }
    }
    // The last thing that arrived and weighs something (a basic land does not count).
    let id = entered
        .iter()
        .rev()
        .copied()
        .find(|c| ctx.weight_of(*c) > 0.0)?;
    ctx.on_enter(id)
}

struct Context<'a> {
    p: &'a Game,
    /// The ghost that reacts, if they fight.
    ghost: Option<PlayerId>,
    /// What it can pay.
    mana: u32,
    /// What the linked effects give (nothing in the games it was calibrated with).
    applied: Applied,
    player: PlayerId,
    round: u32,
    intensity: Intensity,
    id: u64,
    random: &'a mut Rng,
}

impl Context<'_> {
    /// Indestructible by itself, by hand or by a linked effect (Avacyn).
    fn is_indestructible(&self, c: &Card) -> bool {
        indestructible(&c.origin.info, Some(c))
            || self.applied.traits(c.id).contains(&Trait::Indestructible)
    }

    /// Its toughness now, with what the linked effects give it.
    fn toughness_of(&self, c: &Card) -> Option<i32> {
        match self.applied.base(c.id) {
            Some(_) => linked::pt(c, &self.applied).map(|(_, t)| t),
            None => {
                let bonus = self.applied.bonus(c.id).1;
                toughness(c).map(|t| {
                    if c.pt.fixed.is_some() {
                        t
                    } else {
                        t.saturating_add(bonus)
                    }
                })
            }
        }
    }

    fn name(&self, id: CardId) -> String {
        self.p
            .cards
            .get(&id)
            .map(|c| c.origin.name.clone())
            .unwrap_or_default()
    }

    fn weight_of(&self, id: CardId) -> f64 {
        self.p
            .cards
            .get(&id)
            .map_or(0.0, |c| weight(&c.origin.info, &c.origin.name, c.is_token))
    }

    /// The ghost cards of this kind that it can pay for.
    fn payable(&self, kind: ReactionKind) -> Vec<&'static GhostCard> {
        all()
            .iter()
            .filter(|c| c.kind == kind && c.can_pay(self.mana))
            .collect()
    }

    /// Those that can handle `id` (type, cost, hexproof, indestructible).
    fn valid_ones_for(&self, kind: ReactionKind, id: CardId) -> Vec<&'static GhostCard> {
        let Some(c) = self.p.cards.get(&id) else {
            return Vec::new();
        };
        let info = &c.origin.info;
        let prot = protected(info, Some(c));
        let indestructible_flag = self.is_indestructible(c);
        self.payable(kind)
            .into_iter()
            .filter(|f| f.valid_for(info))
            .filter(|f| !prot || f.non_targeting)
            .filter(|f| !(indestructible_flag && kind == ReactionKind::Eliminate && !f.exiles))
            .collect()
    }

    fn card(f: &GhostCard) -> PhantomCard {
        PhantomCard {
            name: f.name.clone(),
            // It goes by name: the app looks it up on Scryfall when showing it.
            scryfall_id: String::new(),
            cost: f.cost.clone(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn reaction(
        &self,
        kind: ReactionKind,
        target: Vec<CardId>,
        f: &GhostCard,
        pace: f64,
        prob: f64,
        threat: Option<(CardId, f64)>,
        creatures: Option<(usize, f64)>,
    ) -> SparringReaction {
        let round = self.round.to_string();
        let mut reason = vec![("round", round.clone()), ("pace", percent(pace))];
        let mut base = vec![
            explanation(
                "spread",
                &[
                    ("kind", type_key(kind).into()),
                    ("pct", percent_of(kind).to_string()),
                ],
            ),
            explanation("pace", &[("round", round), ("pct", percent(pace))]),
        ];
        if let Some((id, w)) = threat {
            reason.push(("card", self.name(id)));
            reason.push(("weight", one_decimal(w)));
            base.push(explanation(
                "threat",
                &[("card", self.name(id)), ("weight", one_decimal(w))],
            ));
        }
        if let Some((n, m)) = creatures {
            reason.push(("creatures", n.to_string()));
            base.push(explanation(
                "creatures",
                &[("n", n.to_string()), ("mult", one_decimal(m))],
            ));
        }
        base.push(explanation(
            "intensity",
            &[("intensity", intensity_key(self.intensity).into())],
        ));
        base.push(explanation("chance", &[("pct", percent(prob))]));
        base.push(explanation("model", &[]));
        SparringReaction {
            id: self.id,
            kind,
            target,
            card: Self::card(f),
            exiles: f.exiles,
            reason: explanation(type_key(kind), &reason),
            base,
            seat: self.ghost,
            paid: self.ghost.map_or(0, |_| f.costs().min(99) as u8),
        }
    }

    fn counter_spell(&mut self, id: CardId) -> Option<SparringReaction> {
        let w = self.weight_of(id);
        let pace = per_round(&PACE, self.round);
        let prob = (BASE_CAST * pace * factor(self.intensity) * w.min(2.0)).min(CAP);
        if w <= 0.0 || !skips(self.random, prob) {
            return None;
        }
        // A counterspell targets a spell: hexproof does not stop it.
        let info = &self.p.cards.get(&id)?.origin.info;
        let valid: Vec<_> = self
            .payable(ReactionKind::CounterSpell)
            .into_iter()
            .filter(|f| f.valid_for(info))
            .collect();
        let f = *one(self.random, &valid)?;
        Some(self.reaction(
            ReactionKind::CounterSpell,
            vec![id],
            f,
            pace,
            prob,
            Some((id, w)),
            None,
        ))
    }

    fn on_enter(&mut self, id: CardId) -> Option<SparringReaction> {
        let w = self.weight_of(id);
        let pace = per_round(&PACE, self.round);
        let prob = (BASE_ENTER * pace * factor(self.intensity) * w.min(2.0)).min(CAP);
        if w <= 0.0 || !skips(self.random, prob) {
            return None;
        }
        let has_creatures = !creatures(self.p, self.player).is_empty();
        let options: Vec<(ReactionKind, u32)> = ENTER_SPREAD
            .iter()
            .copied()
            .filter(|(t, _)| *t != ReactionKind::Sacrifice || has_creatures)
            .collect();
        let total: u32 = options.iter().map(|(_, k)| k).sum();
        let mut x = self.random.below(u64::from(total.max(1))) as u32;
        let kind = options
            .iter()
            .find(|(_, k)| {
                if x < *k {
                    true
                } else {
                    x -= k;
                    false
                }
            })
            .map_or(ReactionKind::Eliminate, |(t, _)| *t);

        if kind == ReactionKind::Sacrifice {
            let payable = self.payable(ReactionKind::Sacrifice);
            let f = *one(self.random, &payable)?;
            return Some(self.reaction(kind, Vec::new(), f, pace, prob, Some((id, w)), None));
        }
        // First what just arrived; if that is not possible (hexproof, indestructible, nothing
        // that responds), the heaviest thing on the battlefield.
        let battlefield = ZoneRef::from(self.player, Zone::Battlefield);
        let mut others: Vec<(CardId, f64)> = self
            .p
            .zone(&battlefield)
            .iter()
            .filter(|c| **c != id)
            .map(|c| (*c, self.weight_of(*c)))
            .filter(|(_, w)| *w > 0.0)
            .collect();
        others.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        for (target, wo) in std::iter::once((id, w)).chain(others) {
            let valid = self.valid_ones_for(kind, target);
            if let Some(f) = one(self.random, &valid).copied() {
                return Some(self.reaction(
                    kind,
                    vec![target],
                    f,
                    pace,
                    prob,
                    Some((target, wo)),
                    None,
                ));
            }
        }
        None
    }

    fn wipe(&mut self) -> Option<SparringReaction> {
        let all = creatures(self.p, self.player);
        if all.is_empty() {
            return None;
        }
        let mut multiplier = per_creature(all.len());
        // The ghosts' creatures go too.
        let theirs: Vec<CardId> = ghosts::seats(self.p)
            .flat_map(|j| creatures(self.p, j))
            .collect();
        if theirs.len() > all.len() {
            multiplier *= LOSES_MORE;
        }
        let pace = per_round(&WIPE_PACE, self.round);
        let prob = (BASE_PASS * pace * factor(self.intensity) * multiplier).min(CAP);
        if !skips(self.random, prob) {
            return None;
        }
        let payable = self.payable(ReactionKind::Wipe);
        let f = *one(self.random, &payable)?;
        // What is indestructible stays if the wipe destroys (not if it exiles; damage does not
        // kill it either, even if it then exiles what dies).
        let mut by_hand = 0usize;
        let target: Vec<CardId> = all
            .iter()
            .chain(&theirs)
            .copied()
            .filter(|id| {
                let Some(c) = self.p.cards.get(id) else {
                    return false;
                };
                if (!f.exiles || f.damage.is_some()) && self.is_indestructible(c) {
                    return false;
                }
                match f.damage {
                    None => true,
                    // A damage wipe: only what cannot withstand it. Without a known toughness, it is not
                    // touched: the player resolves it.
                    Some(n) => match self.toughness_of(c) {
                        Some(r) => r <= n,
                        None => {
                            by_hand += 1;
                            false
                        }
                    },
                }
            })
            .collect();
        if target.is_empty() && by_hand == 0 {
            return None;
        }
        let mut r = self.reaction(
            ReactionKind::Wipe,
            target,
            f,
            pace,
            prob,
            None,
            Some((all.len(), multiplier)),
        );
        if let Some(n) = f.damage {
            r.reason.params.insert("damage".into(), n.to_string());
            r.reason.params.insert("byHand".into(), by_hand.to_string());
        }
        Some(r)
    }
}
