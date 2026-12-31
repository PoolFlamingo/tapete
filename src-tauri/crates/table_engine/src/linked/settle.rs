//! **What is over goes away.** It runs after each event (`apply::apply`) and does nothing in a
//! game without links.
//!
//! 🛑 After *each* event, and not in each action that takes a card off the battlefield: there
//! are many (moving, a sweeper, piling tokens, a player who leaves…) and one would be forgotten.
//! It also has to be each one because a card keeps its id when it changes zone: one that leaves
//! and comes back is a new object, and by then the link is no longer there.

use std::collections::BTreeSet;

use super::{pt, Applied, Hold, HoldKind, Lasts, LinkedEffect, Targets};
use crate::combat::traits::Trait;
use crate::combat::{knows_toughness, on_battlefield};
use crate::error::Rejection;
use crate::ids::{CardId, PlayerId};
use crate::model::{Game, ZoneRef};

/// How to give a card back to a battlefield (`apply::move_to_battlefield_of`).
pub type GiveBack = fn(&mut Game, CardId, PlayerId) -> Result<(), Rejection>;

fn over(q: &Game, source: Option<CardId>, controller: PlayerId, lasts: Lasts) -> bool {
    if let Lasts::UntilTurnOf { player } = lasts {
        // The turn of someone who is out never comes.
        return q.player(player).is_none_or(|j| j.eliminated.is_some());
    }
    if !lasts.needs_source() {
        return false;
    }
    let Some(c) = source.and_then(|id| q.cards.get(&id)) else {
        return true;
    };
    !on_battlefield(q, c.id)
        || (lasts == Lasts::WhileSourceTapped && !c.tapped)
        || (lasts == Lasts::WhileControlled && c.controller != controller)
}

fn effect_is_over(q: &Game, e: &LinkedEffect) -> bool {
    let nobody_left = matches!(&e.to, Targets::Cards { cards } if cards.is_empty());
    // What it does to itself or to what it is attached to needs it there, whatever it lasts.
    let gone = matches!(e.to, Targets::AttachedTo | Targets::Source)
        && !e.source.is_some_and(|id| on_battlefield(q, id));
    nobody_left || gone || over(q, e.source, e.controller, e.lasts)
}

pub fn settle(q: &mut Game, give_back: GiveBack) -> Result<(), Rejection> {
    if !q.linked.is_empty() {
        let there: BTreeSet<CardId> = q
            .zones
            .iter()
            .filter(|(z, _)| z.is_battlefield())
            .flat_map(|(_, v)| v.iter().copied())
            .collect();
        let mut linked = std::mem::take(&mut q.linked);
        for e in &mut linked {
            match &mut e.to {
                Targets::Cards { cards } => cards.retain(|c| there.contains(c)),
                Targets::Group { except, .. } => except.retain(|c| there.contains(c)),
                Targets::AttachedTo | Targets::Source | Targets::Pair | Targets::Nobody => {}
            }
        }
        linked.retain(|e| !effect_is_over(q, e));
        q.linked = linked;
    }
    if !q.holds.is_empty() {
        settle_holds(q, give_back)?;
    }
    // The last thing: what is given back may break a pair.
    super::pairs::settle(q);
    Ok(())
}

fn settle_holds(q: &mut Game, give_back: GiveBack) -> Result<(), Rejection> {
    // The exiled cards that are no longer in exile are not held.
    let mut holds = std::mem::take(&mut q.holds);
    for h in holds.iter_mut().filter(|h| h.kind == HoldKind::Exile) {
        h.cards.retain(|c| {
            q.location(c.card)
                .is_some_and(|(z, _)| z.is(crate::model::Zone::Exile))
        });
        h.released = h.released || over(q, h.source, h.controller, h.lasts);
    }
    q.holds = holds;
    // Giving something back can end another one (what was stolen was itself a source).
    for _ in 0..=super::MAX_LINKED {
        let Some(h) = q
            .holds
            .iter()
            .find(|h| h.kind == HoldKind::Control && over(q, h.source, h.controller, h.lasts))
            .cloned()
        else {
            break;
        };
        end_control(q, &h, give_back)?;
    }
    drop_lost_control(q);
    q.holds.retain(|h| !h.cards.is_empty());
    Ok(())
}

/// Ends a hold of control: each card goes back to where it was. If someone took it from there
/// later (another hold), it stays with them and it is that hold that will give it back.
pub fn end_control(q: &mut Game, h: &Hold, give_back: GiveBack) -> Result<(), Rejection> {
    q.holds.retain(|x| x.id != h.id);
    for held in &h.cards {
        let later = q
            .holds
            .iter_mut()
            .filter(|x| x.kind == HoldKind::Control && x.id > h.id)
            .find_map(|x| x.cards.iter_mut().find(|c| c.card == held.card));
        if let Some(l) = later {
            l.from = held.from;
            continue;
        }
        let Some(back_to) = held.from.player() else {
            continue;
        };
        let still_held = on_battlefield(q, held.card)
            && q.cards
                .get(&held.card)
                .is_some_and(|c| c.controller == h.author);
        if still_held && q.has_seat(back_to) {
            give_back(q, held.card, back_to)?;
        }
    }
    Ok(())
}

/// What was stolen and left the battlefield, or was taken by hand by someone else, is no longer
/// held (unless a later hold has it, or it is only borrowed until end of turn).
fn drop_lost_control(q: &mut Game) {
    let mut holds = std::mem::take(&mut q.holds);
    let later: Vec<(u32, CardId)> = holds
        .iter()
        .filter(|h| h.kind == HoldKind::Control)
        .flat_map(|h| h.cards.iter().map(|c| (h.id, c.card)))
        .collect();
    for h in holds.iter_mut().filter(|h| h.kind == HoldKind::Control) {
        let (id, author) = (h.id, h.author);
        h.cards.retain(|held| {
            on_battlefield(q, held.card)
                && q.cards.get(&held.card).is_some_and(|c| {
                    c.controller == author
                        || c.return_to.is_some()
                        || later.iter().any(|(i, x)| *i > id && *x == held.card)
                })
        });
    }
    q.holds = holds;
}

/// At the end of the turn: what lasted until then.
pub fn end_of_turn(q: &mut Game, give_back: GiveBack) -> Result<(), Rejection> {
    q.linked.retain(|e| e.lasts != Lasts::EndOfTurn);
    end_holds(q, |l| l == Lasts::EndOfTurn, give_back)
}

/// When `player`'s turn starts: what lasted until then.
pub fn turn_starts(q: &mut Game, player: PlayerId, give_back: GiveBack) -> Result<(), Rejection> {
    let until = Lasts::UntilTurnOf { player };
    q.linked.retain(|e| e.lasts != until);
    end_holds(q, |l| l == until, give_back)
}

fn end_holds(
    q: &mut Game,
    ends: impl Fn(Lasts) -> bool,
    give_back: GiveBack,
) -> Result<(), Rejection> {
    for h in q.holds.iter_mut().filter(|h| h.kind == HoldKind::Exile) {
        h.released = h.released || ends(h.lasts);
    }
    let control: Vec<Hold> = q
        .holds
        .iter()
        .filter(|h| h.kind == HoldKind::Control && ends(h.lasts))
        .cloned()
        .collect();
    for h in &control {
        end_control(q, h, give_back)?;
    }
    Ok(())
}

/// `player` has untapped: what "doesn't untap during its controller's next untap step" has
/// already skipped it.
pub fn untapped(q: &mut Game, player: PlayerId) {
    let theirs = |q: &Game, id: &CardId| q.cards.get(id).is_some_and(|c| c.controller == player);
    let mut linked = std::mem::take(&mut q.linked);
    for e in linked.iter_mut().filter(|e| e.lasts == Lasts::NextUntap) {
        if let Targets::Cards { cards } = &mut e.to {
            cards.retain(|id| !theirs(q, id));
        }
    }
    linked.retain(|e| {
        e.lasts != Lasts::NextUntap
            || matches!(&e.to, Targets::Cards { cards } if !cards.is_empty())
    });
    q.linked = linked;
}

/// These attackers have dealt their combat damage: what lasted until then is over for them, and
/// they are no longer diving.
pub fn dealt_damage(q: &mut Game, dealt: &[CardId]) {
    for id in dealt {
        if let Some(c) = q.cards.get_mut(id) {
            c.keywords
                .retain(|k| Trait::parse(k) != Some(Trait::Diving));
        }
    }
    let mut linked = std::mem::take(&mut q.linked);
    linked.retain_mut(|e| {
        if e.lasts != Lasts::CombatDamage {
            return true;
        }
        let source = e.source.and_then(|id| q.cards.get(&id));
        match &mut e.to {
            Targets::Cards { cards } => {
                cards.retain(|c| !dealt.contains(c));
                !cards.is_empty()
            }
            Targets::Source => !source.is_some_and(|c| dealt.contains(&c.id)),
            Targets::AttachedTo => !source
                .and_then(|c| c.attached_to)
                .is_some_and(|on| dealt.contains(&on)),
            Targets::Pair | Targets::Group { .. } | Targets::Nobody => true,
        }
    });
    q.linked = linked;
}

/// Whether something on this card ends when it deals combat damage.
pub fn waits_for_damage(q: &Game, a: &Applied, id: CardId) -> bool {
    let diving = |k: &String| Trait::parse(k) == Some(Trait::Diving);
    q.cards
        .get(&id)
        .is_some_and(|c| c.keywords.iter().any(diving))
        || a.of(id).iter().any(|x| {
            q.linked
                .iter()
                .any(|e| e.id == x.effect && e.lasts == Lasts::CombatDamage)
        })
}

/// The part taken from a pile of tokens is under the same effects as the pile.
pub fn split(q: &mut Game, pile: CardId, part: CardId) {
    for e in &mut q.linked {
        if let Targets::Cards { cards: v } | Targets::Group { except: v, .. } = &mut e.to {
            if v.contains(&pile) && !v.contains(&part) {
                v.push(part);
            }
        }
    }
}

/// The creatures that a change in the linked effects leaves with toughness 0 or less (the one
/// that gave them +1/+1 died) wait in `Game.combat_deaths` for their controller, like those of a
/// combat; if the effect comes back they stop waiting. 🛑 Nothing is moved.
pub fn note_deaths(before: &Game, a: &Applied, q: &mut Game, b: &Applied) {
    let touched: BTreeSet<CardId> = a.cards().chain(b.cards()).copied().collect();
    for id in touched {
        let Some(c) = q.cards.get(&id) else { continue };
        if !on_battlefield(q, id) || !knows_toughness(c, b.base(id)) {
            continue;
        }
        let was = before
            .cards
            .get(&id)
            .filter(|_| on_battlefield(before, id))
            .and_then(|c| pt(c, a))
            .map(|(_, t)| t);
        let same = a.bonus(id).1 == b.bonus(id).1 && a.base(id) == b.base(id);
        let Some((_, now)) = pt(c, b) else { continue };
        if same {
            continue;
        }
        if now <= 0 && was.is_none_or(|t| t > 0) && !q.combat_deaths.contains(&id) {
            q.combat_deaths.push(id);
        } else if now > 0 && was.is_some_and(|t| t <= 0) {
            q.combat_deaths.retain(|x| *x != id);
        }
    }
}

/// Where a held card goes back: its owner's battlefield, or the zone it was in.
pub fn way_back(q: &Game, held: &super::HeldCard) -> Option<ZoneRef> {
    let owner = q.cards.get(&held.card)?.owner;
    Some(match held.from {
        ZoneRef::Owned { zone, .. } => ZoneRef::from(owner, zone),
        common @ ZoneRef::Common { .. } => common,
    })
}
