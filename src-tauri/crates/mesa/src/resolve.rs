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

pub fn resolve(p: &Game, i: &Intent, azar: &mut Rng, ahora_ms: u64) -> Result<Event, Rejection> {
    let yo = i.actor;
    if p.player(yo).is_none() {
        return Err(Rejection::NotFound);
    }
    if p.end.is_some() && !matches!(i.action, Action::Chat { .. } | Action::QuickNotice { .. }) {
        return Err(Rejection::NotAllowed);
    }
    permissions(p, yo, &i.action)?;
    let cambio = match &i.action {
        Action::RollDice { dice: dados } => {
            let total: u32 = dados.iter().map(|(_, n)| u32::from(*n)).sum();
            if dados.is_empty() || total == 0 || total > 100 {
                return Err(Rejection::Limit);
            }
            let mut tiradas = Vec::new();
            for (caras, n) in dados {
                if !FACES.contains(caras) {
                    return Err(Rejection::Limit);
                }
                for _ in 0..*n {
                    let valor = azar.entre(u32::from(*caras)) as u8;
                    tiradas.push(Roll {
                        faces: *caras,
                        value: valor,
                    });
                }
            }
            Change::Dice {
                rolls: tiradas,
                animation_seed: azar.next_u64() as u32,
            }
        }
        Action::Coin {
            count: cuantas,
            until_lost: hasta_perder,
            thumbs: pulgares,
        } => {
            if *cuantas == 0 || *cuantas > 50 || *pulgares > 4 {
                return Err(Rejection::Limit);
            }
            // Con N pulgares de Krark se lanzan 2^N y se elige.
            let a_la_vez = 1usize << pulgares;
            let mut lanzamientos = Vec::new();
            let veces = if *hasta_perder {
                100
            } else {
                *cuantas as usize
            };
            for _ in 0..veces {
                let l: Vec<bool> = (0..a_la_vez).map(|_| azar.coin()).collect();
                let gana = l.iter().any(|x| *x);
                lanzamientos.push(l);
                if *hasta_perder && !gana {
                    break;
                }
            }
            Change::Coins {
                cast_count: lanzamientos,
                until_lost: *hasta_perder,
                animation_seed: azar.next_u64() as u32,
            }
        }
        Action::PlanarDie => Change::PlanarDie {
            face: planar_face(azar.entre(6)),
            cost: p.turn.planar_rolls,
            animation_seed: azar.next_u64() as u32,
        },
        Action::Restart | Action::Undo { .. } | Action::Redo => return Err(Rejection::NotAllowed),
        otra => Change::Action {
            action: otra.clone(),
            random: needs_random(otra).then(|| azar.next_u64()),
        },
    };
    Ok(Event {
        seq: p.seq.saturating_add(1),
        actor: Actor::Player(yo),
        t_ms: ahora_ms,
        change: cambio,
    })
}

/// Las acciones que barajan o eligen al azar.
pub fn needs_random(a: &Action) -> bool {
    use crate::action::{DigRest, DiscardMode, Position};
    match a {
        Action::PerPlayer { action: accion, .. } => needs_random(accion),
        Action::Move { to: a, .. } => matches!(a.position, Position::Random | Position::ShuffleIn),
        Action::ResolveDig { to: a, .. } => *a == DigRest::BottomRandom,
        Action::Discard { mode: modo } => matches!(modo, DiscardMode::Random(_)),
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
pub fn can_touch(p: &Game, yo: PlayerId, id: CardId) -> Result<(), Rejection> {
    let c = p.cards.get(&id).ok_or(Rejection::NotFound)?;
    if p.options.everyone_touches_everything {
        return Ok(());
    }
    let (zona, indice) = p.location(id).ok_or(Rejection::NotFound)?;
    // En red, lo que está en el campo es de quien lo controla (se coge con
    // `TomarControl`, que todos pueden hacer).
    if p.options.others_battlefield_protected
        && matches!(
            zona,
            ZoneRef::Owned {
                zone: Zone::Battlefield,
                ..
            }
        )
        && c.controller != yo
    {
        return Err(Rejection::NotPermitted);
    }
    if zona.is_public() || zona.player() == Some(yo) {
        return Ok(());
    }
    if crate::visibility::sees(p, c, &zona, indice, crate::visibility::Viewer::Player(yo)) {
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
fn shows_it(p: &Game, yo: PlayerId, id: CardId) -> Result<(), Rejection> {
    if p.options.everyone_touches_everything {
        return Ok(());
    }
    let c = p.cards.get(&id).ok_or(Rejection::NotFound)?;
    let (zona, _) = p.location(id).ok_or(Rejection::NotFound)?;
    let suya = if zona.is_battlefield() {
        !c.face_down || c.controller == yo
    } else if zona.is_public() {
        !c.face_down || c.owner == yo
    } else {
        zona.player() == Some(yo)
    };
    if suya {
        Ok(())
    } else {
        Err(Rejection::NotPermitted)
    }
}

fn all(p: &Game, yo: PlayerId, ids: &[CardId]) -> Result<(), Rejection> {
    for id in ids {
        can_touch(p, yo, *id)?;
    }
    Ok(())
}

/// Las zonas de cualquier jugador se pueden mirar o tocar (lo que se ve
/// después lo decide `visibilidad`): basta con que exista.
fn theirs(p: &Game, _yo: PlayerId, de: PlayerId) -> Result<(), Rejection> {
    p.player(de).map(|_| ()).ok_or(Rejection::NotFound)
}

fn permissions(p: &Game, yo: PlayerId, a: &Action) -> Result<(), Rejection> {
    match a {
        // Lo que está en el campo es público: quien quiera lo toma (se ve en el
        // registro y, si hace falta, el dueño lo recupera igual).
        Action::TakeControl { cards: cartas, .. } => {
            for id in cartas {
                p.cards.get(id).ok_or(Rejection::NotFound)?;
            }
            Ok(())
        }
        Action::PerPlayer {
            player: jugador,
            action: accion,
        } => {
            if p.player(*jugador).is_none() {
                return Err(Rejection::NotFound);
            }
            if !accion.done_on_behalf() {
                return Err(Rejection::NotAllowed);
            }
            // Hacer que otro enseñe algo vale (Telepathy, Lantern of Insight, «revela la
            // de arriba de su biblioteca»); dejar de enseñarlo es de su dueño: lo que otro
            // enseña a la mesa no lo tapa nadie más.
            let deja_de_ensenar = matches!(
                **accion,
                Action::HideTop { .. }
                    | Action::RevealHand { value: false }
                    | Action::PlayWithTopRevealed { value: false }
            );
            if deja_de_ensenar && *jugador != yo && !p.options.everyone_touches_everything {
                return Err(Rejection::NotPermitted);
            }
            // Con el campo de los demás cerrado, tampoco se le endereza ni se le
            // ordena el suyo (sería tocar sus cartas sin pasar por `puede_tocar`).
            let toca_su_campo = matches!(**accion, Action::UntapAll | Action::Arrange);
            if toca_su_campo
                && *jugador != yo
                && p.options.others_battlefield_protected
                && !p.options.everyone_touches_everything
            {
                return Err(Rejection::NotPermitted);
            }
            permissions(p, *jugador, accion)
        }
        Action::Place { cards: cartas, .. } => {
            let ids: Vec<CardId> = cartas.iter().map(|(c, _)| *c).collect();
            all(p, yo, &ids)
        }
        Action::Move { cards: cartas, .. }
        | Action::Tap { cards: cartas, .. }
        | Action::FaceDown { cards: cartas, .. }
        | Action::Counter { cards: cartas, .. }
        | Action::KeywordCounter { cards: cartas, .. }
        | Action::PlusXPlusY { cards: cartas, .. }
        | Action::PhaseOut { cards: cartas, .. }
        | Action::DoesNotUntap { cards: cartas, .. }
        | Action::Highlight { cards: cartas, .. }
        | Action::TokenCopy { cards: cartas }
        | Action::GiveControl { cards: cartas, .. }
        | Action::Pile { cards: cartas }
        | Action::Group { cards: cartas, .. } => all(p, yo, cartas),
        Action::RevealTo { cards: cartas, .. }
        | Action::ShowEveryone { cards: cartas }
        | Action::StopShowing { cards: cartas } => {
            all(p, yo, cartas)?;
            for id in cartas {
                shows_it(p, yo, *id)?;
            }
            Ok(())
        }
        Action::SwitchFace { card: carta }
        | Action::SetCounter { card: carta, .. }
        | Action::MultiplyCounters { card: carta, .. }
        | Action::Pt { card: carta, .. }
        | Action::Label { card: carta, .. }
        | Action::Attach { card: carta, .. }
        | Action::AbilityOnStack { card: carta, .. }
        | Action::PlayFaceDown { card: carta, .. }
        | Action::Resolve { card: carta, .. }
        | Action::StackAfter { card: carta }
        | Action::AbandonScheme { card: carta } => can_touch(p, yo, *carta),
        Action::TakeFromPile { pile: monton, .. }
        | Action::SwapPile { pile: monton, .. }
        | Action::Detach { pile: monton } => can_touch(p, yo, *monton),
        Action::Reorder {
            from: de,
            top: arriba,
            bottom: abajo,
            graveyard: cementerio,
            exile: exilio,
        } => {
            theirs(p, yo, *de)?;
            let _ = (arriba, abajo, cementerio, exilio);
            Ok(())
        }
        Action::Look { from: de, .. }
        | Action::Search { from: de }
        | Action::LookAtHand { from: de, .. } => theirs(p, yo, *de),
        Action::ResolveDig {
            chosen: elegidas,
            rest: resto,
            ..
        } => {
            for (c, _) in elegidas {
                can_touch(p, yo, *c)?;
            }
            all(p, yo, resto)
        }
        Action::Arrow { from: de, .. } => match de {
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
            if n.author == yo || p.options.everyone_touches_everything {
                Ok(())
            } else {
                Err(Rejection::NotPermitted)
            }
        }
        Action::PassTurn => {
            if p.turn.active == yo || p.options.everyone_touches_everything {
                Ok(())
            } else {
                Err(Rejection::OutOfTurn)
            }
        }
        Action::CastCount {
            commander: comandante,
            ..
        }
        | Action::NoExtraCost {
            commander: comandante,
            ..
        } => {
            let c = p.cards.get(comandante).ok_or(Rejection::NotFound)?;
            theirs(p, yo, c.owner)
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
