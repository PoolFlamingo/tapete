//! **Resolver una intención**: de lo que pide un jugador a un evento.
//!
//! Aquí se mira si el actor puede tocar lo que nombra y se decide el azar
//! (una semilla nueva para el evento, o las tiradas de los dados). Que todo
//! lo nombrado exista y encaje lo comprueba `aplicar` al aplicarlo (el
//! registro lo aplica sobre una copia antes de darlo por bueno).
//!
//! Permisos de fábrica (como en una mesa de verdad, pero cada uno lo suyo):
//! las cartas que controla, su mano, su biblioteca y lo suyo de las demás
//! zonas; la vida de cualquiera, las flechas, las señales y el chat, todos.
//! «Todos tocan todo» (`Opciones::todos_tocan_todo`) lo abre. Con
//! `Opciones::campo_ajeno_protegido` (red) el campo de los demás se cierra: solo
//! se toca lo que uno controla.

use crate::action::{Action, Actor, Change, Event, Intent, Roll};
use crate::apply::planar_face;
use crate::error::Rejection;
use crate::ids::{CardId, PlayerId};
use crate::model::{Endpoint, Game, Zone, ZoneRef};
use crate::random::Rng;

/// Caras de dado que se pueden tirar.
pub const FACES: [u8; 7] = [4, 6, 8, 10, 12, 20, 100];

pub fn resolve(p: &Game, i: &Intent, random: &mut Rng, now_ms: u64) -> Result<Event, Rejection> {
    let me = i.actor;
    if p.player(me).is_none() {
        return Err(Rejection::NotFound);
    }
    if p.end.is_some() && !matches!(i.action, Action::Chat { .. } | Action::QuickNotice { .. }) {
        return Err(Rejection::NotAllowed);
    }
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
                    let value = random.entre(u32::from(*faces)) as u8;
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
            // Con N pulgares de Krark se lanzan 2^N y se elige.
            let at_once = 1usize << thumbs;
            let mut cast_count = Vec::new();
            let times = if *until_lost { 100 } else { *count as usize };
            for _ in 0..times {
                let l: Vec<bool> = (0..at_once).map(|_| random.coin()).collect();
                let wins = l.iter().any(|x| *x);
                cast_count.push(l);
                if *until_lost && !wins {
                    break;
                }
            }
            Change::Coins {
                cast_count,
                until_lost: *until_lost,
                animation_seed: random.next_u64() as u32,
            }
        }
        Action::PlanarDie => Change::PlanarDie {
            face: planar_face(random.entre(6)),
            cost: p.turn.planar_rolls,
            animation_seed: random.next_u64() as u32,
        },
        Action::Restart | Action::Undo { .. } | Action::Redo => return Err(Rejection::NotAllowed),
        another => Change::Action {
            action: another.clone(),
            random: needs_random(another).then(|| random.next_u64()),
        },
    };
    Ok(Event {
        seq: p.seq.saturating_add(1),
        actor: Actor::Player(me),
        t_ms: now_ms,
        change,
    })
}

/// Las acciones que barajan o eligen al azar.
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

/// Si el actor puede tocar esta carta. **Como en una mesa de verdad, cada uno
/// puede hacer lo que quiera** (girar, poner contadores, destruir, exiliar o
/// devolver lo de otro, contrarrestar su hechizo, reanimar de su cementerio…):
/// lo que está a la vista (campo, cementerio, exilio, mando, pila) es de
/// todos. Lo oculto (mano, biblioteca, banquillo) solo lo de uno, o lo de otro
/// que ya se ve (mirado, revelado): la información oculta es lo único que se
/// guarda. Lo que se mande a una mano, biblioteca o cementerio va siempre a la
/// de su dueño.
pub fn can_touch(p: &Game, me: PlayerId, id: CardId) -> Result<(), Rejection> {
    let c = p.cards.get(&id).ok_or(Rejection::NotFound)?;
    if p.options.everyone_touches_everything {
        return Ok(());
    }
    let (zone, index) = p.location(id).ok_or(Rejection::NotFound)?;
    // En red, lo que está en el campo es de quien lo controla (se coge con
    // `TomarControl`, que todos pueden hacer).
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

/// Enseñar o volver a tapar una carta oculta es de quien la tiene: la de una
/// mano, biblioteca o banquillo, de su dueño; la boca abajo del campo, de quien
/// la controla; la boca abajo de otra zona a la vista (el exilio), de su dueño.
/// Haberla visto (porque te la enseñaron o la miraste) no deja pasársela a otros
/// ni taparla a los demás. Lo que ya está a la vista no tiene nada que enseñar.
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

fn all(p: &Game, me: PlayerId, ids: &[CardId]) -> Result<(), Rejection> {
    for id in ids {
        can_touch(p, me, *id)?;
    }
    Ok(())
}

/// Las zonas de cualquier jugador se pueden mirar o tocar (lo que se ve
/// después lo decide `visibilidad`): basta con que exista.
fn theirs(p: &Game, _me: PlayerId, from: PlayerId) -> Result<(), Rejection> {
    p.player(from).map(|_| ()).ok_or(Rejection::NotFound)
}

fn permissions(p: &Game, me: PlayerId, a: &Action) -> Result<(), Rejection> {
    match a {
        // Lo que está en el campo es público: quien quiera lo toma (se ve en el
        // registro y, si hace falta, el dueño lo recupera igual).
        Action::TakeControl { cards, .. } => {
            for id in cards {
                p.cards.get(id).ok_or(Rejection::NotFound)?;
            }
            Ok(())
        }
        Action::PerPlayer { player, action } => {
            if p.player(*player).is_none() {
                return Err(Rejection::NotFound);
            }
            if !action.done_on_behalf() {
                return Err(Rejection::NotAllowed);
            }
            // Hacer que otro enseñe algo vale (Telepathy, Lantern of Insight, «revela la
            // de arriba de su biblioteca»); dejar de enseñarlo es de su dueño: lo que otro
            // enseña a la mesa no lo tapa nadie más.
            let stop_showing = matches!(
                **action,
                Action::HideTop { .. }
                    | Action::RevealHand { value: false }
                    | Action::PlayWithTopRevealed { value: false }
            );
            if stop_showing && *player != me && !p.options.everyone_touches_everything {
                return Err(Rejection::NotPermitted);
            }
            // Con el campo de los demás cerrado, tampoco se le endereza ni se le
            // ordena el suyo (sería tocar sus cartas sin pasar por `puede_tocar`).
            let touches_their_battlefield = matches!(**action, Action::UntapAll | Action::Arrange);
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
        Action::Move { cards, .. }
        | Action::Tap { cards, .. }
        | Action::FaceDown { cards, .. }
        | Action::Counter { cards, .. }
        | Action::KeywordCounter { cards, .. }
        | Action::PlusXPlusY { cards, .. }
        | Action::PhaseOut { cards, .. }
        | Action::DoesNotUntap { cards, .. }
        | Action::Highlight { cards, .. }
        | Action::TokenCopy { cards }
        | Action::GiveControl { cards, .. }
        | Action::Pile { cards }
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
        | Action::Detach { pile } => can_touch(p, me, *pile),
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
        Action::ResolveDig { chosen, rest, .. } => {
            for (c, _) in chosen {
                can_touch(p, me, *c)?;
            }
            all(p, me, rest)
        }
        Action::Arrow { from, .. } => match from {
            // Una flecha sale de algo mío (o de mí).
            Endpoint::Card(c) => {
                p.cards.get(c).ok_or(Rejection::NotFound)?;
                Ok(())
            }
            Endpoint::Player(_) | Endpoint::Ghost | Endpoint::OtherGhost(_) => Ok(()),
        },
        // Cada uno toca solo sus notas.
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
        Action::PassTurn => {
            if p.turn.active == me || p.options.everyone_touches_everything {
                Ok(())
            } else {
                Err(Rejection::OutOfTurn)
            }
        }
        Action::CastCount { commander, .. } | Action::NoExtraCost { commander, .. } => {
            let c = p.cards.get(commander).ok_or(Rejection::NotFound)?;
            theirs(p, me, c.owner)
        }
        Action::DecideSparring { .. } | Action::SparringIntensity { .. } => {
            // El sparring es del solitario: solo con un jugador.
            if p.players.len() == 1 {
                Ok(())
            } else {
                Err(Rejection::NotAllowed)
            }
        }
        _ => Ok(()),
    }
}
