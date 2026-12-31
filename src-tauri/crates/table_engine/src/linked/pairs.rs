//! **Paired creatures** (Soulbond, CR 702.95; catalogue 17). A creature is paired with another one
//! and no more, for as long as both are creatures on the battlefield under the same control;
//! what the text of either gives to "both creatures" is a linked effect with [`Targets::Pair`],
//! which comes with the pair and goes away with it.
//!
//! The pair is of the table, not of the effect: a card may only say "whenever a creature it's
//! paired with…", and someone may pair two creatures by hand.

use super::{applied, filter, Applied, OfferDoes, Targets};
use crate::combat::on_battlefield;
use crate::error::Rejection;
use crate::ids::CardId;
use crate::model::{Card, Game};

/// The creature this one is paired with.
pub fn partner(p: &Game, id: CardId) -> Option<CardId> {
    p.pairs.iter().find_map(|(a, b)| match id {
        x if x == *a => Some(*b),
        x if x == *b => Some(*a),
        _ => None,
    })
}

/// Whether a card can be in a pair as it is now: a creature (also one that an effect animates)
/// that is there. A phased-out one is not (702.26f: what lasts "for as long as" ends).
fn is_there(p: &Game, c: &Card, a: &Applied) -> bool {
    on_battlefield(p, c.id)
        && !c.phased_out
        && (filter::can_have_pt(c) || a.of(c.id).iter().any(|x| x.base.is_some()))
}

fn fit_together(p: &Game, x: CardId, y: CardId, a: &Applied) -> bool {
    match (p.cards.get(&x), p.cards.get(&y)) {
        (Some(c), Some(d)) => {
            x != y && c.controller == d.controller && is_there(p, c, a) && is_there(p, d, a)
        }
        _ => false,
    }
}

/// Whether these two can be paired now: neither is paired yet.
pub fn check(p: &Game, x: CardId, y: CardId) -> Result<(), Rejection> {
    if partner(p, x).is_some() || partner(p, y).is_some() {
        return Err(Rejection::NotAllowed);
    }
    if fit_together(p, x, y, &applied(p)) {
        Ok(())
    } else {
        Err(Rejection::NotAllowed)
    }
}

/// The places in a card's `offers` of what it gives to its pair, on the face it shows.
pub fn offers_of(c: &Card) -> Vec<u32> {
    if c.face_down {
        return Vec::new();
    }
    c.origin
        .info
        .offers
        .iter()
        .enumerate()
        .filter(|(_, o)| {
            o.face == c.face
                && matches!(
                    o.does,
                    OfferDoes::Effect {
                        to: Targets::Pair,
                        ..
                    }
                )
        })
        .map(|(i, _)| i as u32)
        .collect()
}

/// The pairs that no longer hold are over, and with them what they gave.
pub(super) fn settle(q: &mut Game) {
    if !q.pairs.is_empty() {
        let a = applied(q);
        let mut pairs = std::mem::take(&mut q.pairs);
        pairs.retain(|(x, y)| fit_together(q, *x, *y, &a));
        q.pairs = pairs;
    }
    if q.linked.iter().any(|e| e.to == Targets::Pair) {
        let mut linked = std::mem::take(&mut q.linked);
        linked.retain(|e| {
            e.to != Targets::Pair || e.source.is_some_and(|id| partner(q, id).is_some())
        });
        q.linked = linked;
    }
}
