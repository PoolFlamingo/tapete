//! **Resolving an intent**: from what a player asks for to an event.
//!
//! Here it is checked whether the actor may touch what they name, and the randomness is
//! decided (a new seed for the event, or the dice rolls). That everything named exists
//! and fits is checked by `apply` when applying it (the log applies it on a copy before
//! accepting it).
//!
//! Default permissions (like at a real table, but each their own): the cards they
//! control, their hand, their library and their things in the other zones; anyone's
//! life, arrows, signals and chat, everyone.
//! "Everyone touches everything" (`Options::everyone_touches_everything`) opens it up.
//! With `Options::others_battlefield_protected` (network) other people's battlefields
//! are closed: you only touch what you control.

use crate::action::{Action, Actor, Change, Destination, DestinationZone, Event, Intent, Roll};
use crate::apply::planar_face;
use crate::combat;
use crate::error::Rejection;
use crate::ghosts::{self, GhostsDo};
use crate::ids::{CardId, PlayerId};
use crate::linked::{self, Targets};
use crate::model::{ArrowKind, Endpoint, Game, TableStep, TurnControlMode, Zone, ZoneRef};
use crate::random::Rng;

/// Die faces that can be rolled.
pub const FACES: [u8; 7] = [4, 6, 8, 10, 12, 20, 100];

pub fn resolve(p: &Game, i: &Intent, random: &mut Rng, now_ms: u64) -> Result<Event, Rejection> {
    let me = i.actor;
    if p.player(me).is_none() {
        return Err(Rejection::NotFound);
    }
    if p.end.is_some() && !matches!(i.action, Action::Chat { .. } | Action::QuickNotice { .. }) {
        return Err(Rejection::NotAllowed);
    }
    turn_not_yours(p, me, &i.action)?;
    permissions(p, me, &i.action)?;
    let change = match &i.action {
        Action::RollDice { dice } => {
            let total: u32 = dice.iter().map(|(_, n)| u32::from(*n)).sum();
            if dice.is_empty() || total == 0 || total > 100 {
                return Err(Rejection::Limit);
            }
            let mut rolls = Vec::new();
            for (faces, n) in dice {
                if !FACES.contains(faces) {
                    return Err(Rejection::Limit);
                }
                for _ in 0..*n {
                    let value = random.below_or_equal(u32::from(*faces)) as u8;
                    rolls.push(Roll {
                        faces: *faces,
                        value,
                    });
                }
            }
            Change::Dice {
                rolls,
                animation_seed: random.next_u64() as u32,
            }
        }
        Action::Coin {
            count,
            until_lost,
            thumbs,
        } => {
            if *count == 0 || *count > 50 || *thumbs > 4 {
                return Err(Rejection::Limit);
            }
            // With N Krark's Thumbs, 2^N are flipped and one is chosen.
            let at_once = 1usize << thumbs;
            let mut coin_flips = Vec::new();
            let times = if *until_lost { 100 } else { *count as usize };
            for _ in 0..times {
                let l: Vec<bool> = (0..at_once).map(|_| random.coin()).collect();
                let wins = l.iter().any(|x| *x);
                coin_flips.push(l);
                if *until_lost && !wins {
                    break;
                }
            }
            Change::Coins {
                coin_flips,
                until_lost: *until_lost,
                animation_seed: random.next_u64() as u32,
            }
        }
        Action::PlanarDie => Change::PlanarDie {
            face: planar_face(random.below_or_equal(6)),
            cost: p.turn.planar_rolls,
            animation_seed: random.next_u64() as u32,
        },
        Action::Restart | Action::Undo { .. } | Action::Redo => return Err(Rejection::NotAllowed),
        another => Change::Action {
            action: without_left_out(p, me, another),
            random: needs_random(another).then(|| random.next_u64()),
            dealt_damage: dealt_damage(p, another),
            ghosts: ghosts_do(p, another)?.map(Box::new),
        },
    };
    Ok(Event {
        seq: p.seq.saturating_add(1),
        actor: Actor::Player(me),
        t_ms: now_ms,
        change,
    })
}

/// Whether this action ends combats, and which attackers have dealt their damage in them, of those
/// for which something ends with it. With the combat assistance, when a combat is confirmed;
/// always, when the step marker leaves Combat and when the turn passes with attacks still drawn.
fn dealt_damage(p: &Game, action: &Action) -> Vec<CardId> {
    match action {
        Action::PerPlayer { action, .. } => dealt_damage(p, action),
        Action::PassTurn | Action::SkipTurn { .. } => combat::dealt_damage(p, None),
        Action::SetStep {
            step: TableStep::Main2 | TableStep::End,
        } if p.turn.step == Some(TableStep::Combat) => combat::dealt_damage(p, None),
        Action::ResolveCombat { against, outcome } => {
            combat::dealt_damage(p, Some((*against, outcome)))
        }
        _ => Vec::new(),
    }
}

/// What the ghosts that fight do with this action (`ghosts`).
fn ghosts_do(p: &Game, action: &Action) -> Result<Option<GhostsDo>, Rejection> {
    match action {
        Action::PerPlayer { action, .. } => ghosts_do(p, action),
        Action::PassTurn | Action::SkipTurn { .. } => Ok(ghosts::turn(p)),
        Action::GhostBlocks { ghost } => {
            if !ghosts::policy::is_attacked(p, *ghost) {
                return Err(Rejection::NotAllowed);
            }
            Ok(Some(GhostsDo::Blocks {
                blocks: ghosts::policy::blocks(p, *ghost),
            }))
        }
        _ => Ok(None),
    }
}

/// The effect of a spell on a group is kept as the list of cards it reaches when it is applied:
/// the ones it does nothing to are taken out here, so the event itself says so.
fn without_left_out(p: &Game, me: PlayerId, action: &Action) -> Action {
    let mut action = as_played_now(action.clone());
    if let Action::Loyalty { does, .. } = &mut action {
        for a in does.iter_mut() {
            *a = without_left_out(p, me, a);
        }
    }
    let (effect, editing) = match &mut action {
        Action::Link { effect } => (effect, None),
        Action::LinkEdit { id, effect } => (effect, Some(*id)),
        _ => return action,
    };
    if effect.snapshot {
        let out = linked::asked_over(p, me, editing, |p, me| linked::left_out(p, me, effect));
        if let Targets::Group { except, .. } = &mut effect.to {
            except.extend(out);
        }
    }
    action
}

/// What an action says of itself so that the events of earlier catalogues go on doing what they
/// did, whatever the one who asks for it says: a pause stops the clock of the turn too, and what
/// is piled or taken out of a pile keeps what it has.
fn as_played_now(action: Action) -> Action {
    match action {
        Action::Pause { value, .. } => Action::Pause { value, clock: true },
        Action::Pile { cards, .. } => Action::Pile {
            cards,
            as_they_are: true,
        },
        Action::TakeFromPile { pile, n, .. } => Action::TakeFromPile {
            pile,
            n,
            as_they_are: true,
        },
        Action::Detach { pile, .. } => Action::Detach {
            pile,
            as_they_are: true,
        },
        Action::PerPlayer { player, action } => Action::PerPlayer {
            player,
            action: Box::new(as_played_now(*action)),
        },
        other => other,
    }
}

/// The actions that shuffle or choose at random.
pub fn needs_random(a: &Action) -> bool {
    use crate::action::{DigRest, DiscardMode, Position};
    match a {
        Action::PerPlayer { action, .. } => needs_random(action),
        Action::Move { to: a, .. } => matches!(a.position, Position::Random | Position::ShuffleIn),
        Action::ResolveDig { to: a, .. } => *a == DigRest::BottomRandom,
        Action::Discard { mode } => matches!(mode, DiscardMode::Random(_)),
        Action::Shuffle
        | Action::Wheel { .. }
        | Action::Mulligan
        | Action::Resolve { .. }
        | Action::RandomFrom { .. }
        | Action::AllToBottomRandom { .. }
        | Action::ShuffleAllIn { .. } => true,
        _ => false,
    }
}

/// Whether the actor may touch this card. **Like at a real table, each one can do what
/// they want** (tap, put counters, destroy, exile or return someone else's, counter
/// their spell, reanimate from their graveyard…): what is in sight (battlefield,
/// graveyard, exile, command, stack) belongs to everyone. What is hidden (hand,
/// library, sideboard) only one's own, or someone else's that is already seen (looked
/// at, revealed): hidden information is the only thing that is protected. Whatever is
/// sent to a hand, library or graveyard always goes to its owner's.
pub fn can_touch(p: &Game, me: PlayerId, id: CardId) -> Result<(), Rejection> {
    let c = p.cards.get(&id).ok_or(Rejection::NotFound)?;
    if p.options.everyone_touches_everything {
        return Ok(());
    }
    let (zone, index) = p.location(id).ok_or(Rejection::NotFound)?;
    // Over the network, what is on the battlefield belongs to whoever controls it (it is
    // taken with `TakeControl`, which everyone can do).
    if p.options.others_battlefield_protected
        && matches!(
            zone,
            ZoneRef::Owned {
                zone: Zone::Battlefield,
                ..
            }
        )
        && c.controller != me
    {
        return Err(Rejection::NotPermitted);
    }
    if zone.is_public() || zone.player() == Some(me) {
        return Ok(());
    }
    if crate::visibility::sees(p, c, &zone, index, crate::visibility::Viewer::Player(me)) {
        Ok(())
    } else {
        Err(Rejection::NotPermitted)
    }
}

/// Showing or covering again a hidden card belongs to whoever has it: one in a hand,
/// library or sideboard, to its owner; a face-down one on the battlefield, to whoever
/// controls it; a face-down one in another visible zone (exile), to its owner. Having
/// seen it (because it was shown to you or you looked at it) does not let you pass it
/// on to others or cover it from the rest. What is already in sight has nothing to show.
fn shows_it(p: &Game, me: PlayerId, id: CardId) -> Result<(), Rejection> {
    if p.options.everyone_touches_everything {
        return Ok(());
    }
    let c = p.cards.get(&id).ok_or(Rejection::NotFound)?;
    let (zone, _) = p.location(id).ok_or(Rejection::NotFound)?;
    let theirs = if zone.is_battlefield() {
        !c.face_down || c.controller == me
    } else if zone.is_public() {
        !c.face_down || c.owner == me
    } else {
        zone.player() == Some(me)
    };
    if theirs {
        Ok(())
    } else {
        Err(Rejection::NotPermitted)
    }
}

/// A land never goes to the command zone (only a commander or a companion does, and no land is
/// either): the "To command zone" of its menu, a drop on that zone. Only on asking: events
/// already written are applied as they are.
fn fits_in<'a>(
    p: &Game,
    cards: impl Iterator<Item = &'a CardId>,
    to: &Destination,
) -> Result<(), Rejection> {
    if to.zone != DestinationZone::Owned(Zone::Command) {
        return Ok(());
    }
    for id in cards {
        let c = p.cards.get(id).ok_or(Rejection::NotFound)?;
        if c.origin.info.is_land && !c.origin.info.is_commander {
            return Err(Rejection::NotAllowed);
        }
    }
    Ok(())
}

fn all(p: &Game, me: PlayerId, ids: &[CardId]) -> Result<(), Rejection> {
    for id in ids {
        can_touch(p, me, *id)?;
    }
    Ok(())
}

/// Any player's zones can be looked at or touched (what is seen afterwards is decided by
/// `visibility`): it is enough that it exists.
fn theirs(p: &Game, _me: PlayerId, from: PlayerId) -> Result<(), Rejection> {
    p.player(from).map(|_| ()).ok_or(Rejection::NotFound)
}

/// Online, whoever has their turn controlled by someone else (Mindslaver, Emrakul) does not
/// play it: they talk, write notes, pause, concede or end the control. At a local table it is the
/// same hands anyway, and with "Everyone touches everything" nothing is closed.
fn turn_not_yours(p: &Game, me: PlayerId, a: &Action) -> Result<(), Rejection> {
    let closed = p.options.others_battlefield_protected && !p.options.everyone_touches_everything;
    let controlled = p.turn.active == me && p.turn.controller.is_some_and(|c| c != me);
    if !closed || !controlled {
        return Ok(());
    }
    let allowed = a.outside_game_rules()
        || a.is_pause()
        || matches!(
            a,
            Action::Signal { .. }
                | Action::Concede
                | Action::ControlTurn {
                    mode: TurnControlMode::End,
                    ..
                }
        );
    if allowed {
        Ok(())
    } else {
        Err(Rejection::TurnControlled)
    }
}

fn permissions(p: &Game, me: PlayerId, a: &Action) -> Result<(), Rejection> {
    match a {
        Action::ControlTurn {
            player,
            mode: TurnControlMode::End,
        } => {
            let controls = p.turn.controlled_by(me, *player)
                || p.turn
                    .next_controllers
                    .iter()
                    .any(|(x, c)| x == player && *c == me);
            if *player == me
                || controls
                || p.options.everyone_touches_everything
                || !p.options.others_battlefield_protected
            {
                Ok(())
            } else {
                Err(Rejection::NotPermitted)
            }
        }
        // What is on the battlefield is public: whoever wants takes it (it shows in the log
        // and, if needed, the owner gets it back the same way).
        Action::TakeControl { cards, .. } => {
            for id in cards {
                p.cards.get(id).ok_or(Rejection::NotFound)?;
            }
            Ok(())
        }
        Action::PerPlayer { player, action } => {
            if p.is_ghost_seat(*player) {
                return if action.done_for_a_ghost() {
                    Ok(())
                } else {
                    Err(Rejection::NotAllowed)
                };
            }
            if p.player(*player).is_none() {
                return Err(Rejection::NotFound);
            }
            // Whoever controls this player's turn acts as them in everything (what they could
            // touch and see): what else may be done is up to `apply`.
            if p.turn.controlled_by(me, *player) {
                return permissions(p, *player, action);
            }
            if !action.done_on_behalf() {
                return Err(Rejection::NotAllowed);
            }
            // Making someone else show something is fine (Telepathy, Lantern of Insight, "reveal
            // the top card of their library"); stopping showing it belongs to its owner: what
            // someone else shows the table is not covered by anyone else.
            let stop_showing = matches!(
                **action,
                Action::HideTop { .. }
                    | Action::RevealHand { value: false }
                    | Action::PlayWithTopRevealed { value: false }
            );
            if stop_showing && *player != me && !p.options.everyone_touches_everything {
                return Err(Rejection::NotPermitted);
            }
            // With other people's battlefields closed, theirs is not untapped or arranged for them
            // either (it would be touching their cards without going through `can_touch`).
            let touches_their_battlefield = matches!(
                **action,
                Action::UntapAll | Action::Arrange | Action::PileLands
            );
            if touches_their_battlefield
                && *player != me
                && p.options.others_battlefield_protected
                && !p.options.everyone_touches_everything
            {
                return Err(Rejection::NotPermitted);
            }
            permissions(p, *player, action)
        }
        Action::Place { cards, .. } => {
            let ids: Vec<CardId> = cards.iter().map(|(c, _)| *c).collect();
            all(p, me, &ids)
        }
        Action::Move { cards, to, .. } => {
            fits_in(p, cards.iter(), to)?;
            all(p, me, cards)
        }
        Action::ResolveDig { chosen, rest, .. } => {
            for (c, to) in chosen {
                fits_in(p, [c].into_iter(), to)?;
                can_touch(p, me, *c)?;
            }
            all(p, me, rest)
        }
        Action::Tap { cards, .. }
        | Action::FaceDown { cards, .. }
        | Action::Counter { cards, .. }
        | Action::KeywordCounter { cards, .. }
        | Action::PlusXPlusY { cards, .. }
        | Action::SetPt { cards, .. }
        | Action::PhaseOut { cards, .. }
        | Action::DoesNotUntap { cards, .. }
        | Action::Highlight { cards, .. }
        | Action::TokenCopy { cards }
        | Action::GiveControl { cards, .. }
        | Action::Pile { cards, .. }
        | Action::Group { cards, .. } => all(p, me, cards),
        Action::RevealTo { cards, .. }
        | Action::ShowEveryone { cards }
        | Action::StopShowing { cards } => {
            all(p, me, cards)?;
            for id in cards {
                shows_it(p, me, *id)?;
            }
            Ok(())
        }
        Action::SwitchFace { card }
        | Action::SetCounter { card, .. }
        | Action::MultiplyCounters { card, .. }
        | Action::Pt { card, .. }
        | Action::Label { card, .. }
        | Action::Attach { card, .. }
        | Action::AbilityOnStack { card, .. }
        | Action::PlayFaceDown { card, .. }
        | Action::Resolve { card, .. }
        | Action::StackAfter { card }
        | Action::AbandonScheme { card } => can_touch(p, me, *card),
        Action::TakeFromPile { pile, .. }
        | Action::SwapPile { pile, .. }
        | Action::Detach { pile, .. }
        | Action::AttackFromPile { pile, .. } => can_touch(p, me, *pile),
        Action::Reorder {
            from,
            top,
            bottom,
            graveyard,
            exile,
        } => {
            theirs(p, me, *from)?;
            let _ = (top, bottom, graveyard, exile);
            Ok(())
        }
        Action::Look { from, .. } | Action::Search { from } | Action::LookAtHand { from, .. } => {
            theirs(p, me, *from)
        }
        // A block starts from a creature I may touch (mine; on an open table, any).
        Action::Arrow {
            from,
            kind: ArrowKind::Block,
            ..
        } => match from {
            Endpoint::Card(c) => can_touch(p, me, *c),
            Endpoint::Player(_) | Endpoint::Ghost | Endpoint::OtherGhost(_) => {
                Err(Rejection::NotAllowed)
            }
        },
        Action::Arrow { from, .. } => match from {
            // An arrow starts from something of mine (or from me).
            Endpoint::Card(c) => {
                p.cards.get(c).ok_or(Rejection::NotFound)?;
                Ok(())
            }
            Endpoint::Player(_) | Endpoint::Ghost | Endpoint::OtherGhost(_) => Ok(()),
        },
        // A combat is confirmed by whoever it belongs to (the defender; against a ghost or one's
        // own battle, the attacker); on an open table, by anyone, like everything else there.
        Action::ResolveCombat { against, .. } => {
            let m = crate::combat::fight_of(p, *against);
            let Some(confirmer) = m.confirmer else {
                return Err(Rejection::NotAllowed);
            };
            if confirmer == me
                || p.options.everyone_touches_everything
                || !p.options.others_battlefield_protected
            {
                Ok(())
            } else {
                Err(Rejection::NotPermitted)
            }
        }
        // Each one touches only their own notes.
        Action::EditNote { id, .. } | Action::RemoveNote { id } | Action::AttachNote { id, .. } => {
            let n = p
                .notes
                .iter()
                .find(|n| n.id == *id)
                .ok_or(Rejection::NotFound)?;
            if n.author == me || p.options.everyone_touches_everything {
                Ok(())
            } else {
                Err(Rejection::NotPermitted)
            }
        }
        Action::PassTurn | Action::SetStep { .. } => {
            if p.turn.active == me || p.options.everyone_touches_everything {
                Ok(())
            } else {
                Err(Rejection::OutOfTurn)
            }
        }
        // A reminder goes on a card of the battlefield (`add_note` checks it), whoever's it is.
        Action::Proliferate { cards, .. } => all(p, me, cards),
        Action::CastCount { commander, .. } | Action::NoExtraCost { commander, .. } => {
            let c = p.cards.get(commander).ok_or(Rejection::NotFound)?;
            theirs(p, me, c.owner)
        }
        Action::DecideSparring { .. } | Action::SparringIntensity { .. } => {
            // Sparring is for solo play: only with one player.
            if p.players.len() == 1 {
                Ok(())
            } else {
                Err(Rejection::NotAllowed)
            }
        }
        // An effect comes from a card one may touch. What it reaches may be someone else's (it
        // neither moves nor taps it, and it is in everyone's sight), but they may take their own
        // cards out of it.
        Action::Link { effect } => effect.source.map_or(Ok(()), |id| can_touch(p, me, id)),
        Action::LinkTargets { id, add, remove } => {
            let e = effect(p, *id)?;
            if rules_over(p, me, e.author, e.source) {
                return Ok(());
            }
            if !add.is_empty() || remove.is_empty() {
                return Err(Rejection::NotPermitted);
            }
            all(p, me, remove)
        }
        Action::LinkPause { id, .. } | Action::LinkEdit { id, .. } => {
            let e = effect(p, *id)?;
            allowed(rules_over(p, me, e.author, e.source))
        }
        Action::Unlink { ids } => {
            for id in ids {
                let e = effect(p, *id)?;
                allowed(rules_over(p, me, e.author, e.source))?;
            }
            Ok(())
        }
        Action::Pair { card, with } => all(p, me, &[*card, *with]),
        Action::Unpair { card } => can_touch(p, me, *card),
        Action::Loyalty {
            card,
            change,
            does,
            anyway,
            ..
        } => {
            can_touch(p, me, *card)?;
            let c = p.cards.get(card).ok_or(Rejection::NotFound)?;
            // It is used by whoever controls it, for themselves.
            allowed(c.controller == me)?;
            crate::loyalty::can_use(p, c, *change, *anyway)?;
            for a in does {
                if !crate::loyalty::may_do(a) {
                    return Err(Rejection::NotAllowed);
                }
                permissions(p, me, a)?;
            }
            Ok(())
        }
        // Like `TakeControl`: what is on the battlefield is public and whoever wants takes it.
        Action::HoldCards { source, cards, .. } => {
            if let Some(id) = source {
                can_touch(p, me, *id)?;
            }
            for id in cards {
                let (zone, _) = p.location(*id).ok_or(Rejection::NotFound)?;
                if !zone.is_battlefield() {
                    can_touch(p, me, *id)?;
                }
            }
            Ok(())
        }
        // Also the owner of what is held: they get it back.
        Action::ReleaseHold { id, .. } => {
            let h = p
                .holds
                .iter()
                .find(|h| h.id == *id)
                .ok_or(Rejection::NotFound)?;
            let mine = h
                .cards
                .iter()
                .any(|c| p.cards.get(&c.card).is_some_and(|c| c.owner == me));
            allowed(mine || rules_over(p, me, h.author, h.source))
        }
        _ => Ok(()),
    }
}

fn effect(p: &Game, id: u32) -> Result<&crate::linked::LinkedEffect, Rejection> {
    p.linked
        .iter()
        .find(|e| e.id == id)
        .ok_or(Rejection::NotFound)
}

fn allowed(yes: bool) -> Result<(), Rejection> {
    if yes {
        Ok(())
    } else {
        Err(Rejection::NotPermitted)
    }
}

/// Whether `me` manages an effect or a hold: they made it, they control its source or the table
/// is open.
fn rules_over(p: &Game, me: PlayerId, author: PlayerId, source: Option<CardId>) -> bool {
    author == me
        || p.options.everyone_touches_everything
        || !p.options.others_battlefield_protected
        || crate::linked::controller_of(p, source, author) == me
}
