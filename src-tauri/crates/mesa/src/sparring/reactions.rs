//! **Cuándo y cómo reacciona el fantasma.** Sin IA y sin reglas: tablas,
//! como Playgroup (`inventario-playgroup.md` §10).
//!
//! Tres ocasiones, mirando la partida antes y después de cada evento del
//! jugador:
//!
//! - **lanza** algo (de la mano o el mando a la pila, o un permanente que
//!   no es tierra directo al campo) → puede contrarrestarlo;
//! - **llega** al campo un permanente que no es tierra (al resolverse o
//!   puesto a mano), o una tierra muy fuerte → puede eliminarlo, devolverlo
//!   a la mano o hacer sacrificar una criatura;
//! - **pasa el turno** con criaturas → puede barrer.
//!
//! La probabilidad de cada una es `base × ritmo de la ronda × intensidad ×
//! peso` (el de la amenaza o, en los barridos, el de cuántas criaturas hay),
//! con un tope. Las bases salen de que, en la mezcla de una partida, las
//! reacciones se repartan como en Playgroup: eliminar 58 %, contrarrestar
//! 19 %, barrer 13 %, devolver 7 %, sacrificio 3 % (lo comprueba
//! `tests/sparring.rs` con 500 partidas simuladas por intensidad). Son
//! números de partida para afinar jugando, no medidos.
//!
//! Límites del fantasma: en la ronda N tiene N manás (salvo las cartas
//! gratis); respeta antimaleficio y velo (busca otro objetivo o se espera;
//! los sacrificios y los barridos no apuntan); no destruye lo indestructible
//! (sí lo exilia); de las tierras solo apunta a las muy fuertes
//! (`amenaza::tierra_fuerte`); y como
//! mucho reacciona una vez por ronda (tres en «Despiadado»), nunca con una
//! reacción sin decidir y nunca durante el mulligan.

use std::collections::BTreeMap;

use super::cards::{all, GhostCard};
use super::threat::{indestructible, protected, toughness, types, weight};
use super::{Explanation, Intensity, PhantomCard, ReactionKind, SparringReaction};
use crate::action::{Action, Actor, Change, Event};
use crate::ids::{CardId, PlayerId};
use crate::model::{Game, SharedZone, Zone, ZoneRef};
use crate::random::Rng;

/// El ritmo de la interacción por ronda (1 = el pico), del 0 al 12: tranquilo
/// al principio, el pico a mitad de partida.
const PACE: [f64; 13] = [
    0.0, 0.15, 0.35, 0.6, 0.85, 1.0, 1.0, 0.95, 0.85, 0.75, 0.7, 0.65, 0.6,
];
/// El de los barridos: empieza hacia la ronda 4 y tiene el pico más tarde.
const WIPE_PACE: [f64; 13] = [
    0.0, 0.0, 0.0, 0.1, 0.3, 0.6, 0.85, 1.0, 1.0, 0.9, 0.8, 0.75, 0.7,
];

/// La probabilidad de cada ocasión en el pico, con «Realista» y peso 1.
const BASE_ENTER: f64 = 0.42;
const BASE_CAST: f64 = 0.072;
const BASE_PASS: f64 = 0.052;
/// Ninguna ocasión salta con más de esto.
const CAP: f64 = 0.9;

/// Cuánto pesa cada reacción al llegar algo (eliminar, devolver, sacrificio).
const ENTER_SPREAD: [(ReactionKind, u32); 3] = [
    (ReactionKind::Eliminate, 58),
    (ReactionKind::Bounce, 7),
    (ReactionKind::Sacrifice, 3),
];

/// El reparto de Playgroup, para la explicación.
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
        ReactionKind::Eliminate => "eliminar",
        ReactionKind::CounterSpell => "contrarrestar",
        ReactionKind::Wipe => "barrer",
        ReactionKind::Bounce => "devolver",
        ReactionKind::Sacrifice => "sacrificio",
    }
}

fn intensity_key(i: Intensity) -> &'static str {
    match i {
        Intensity::Off => "apagado",
        Intensity::Gentle => "suave",
        Intensity::Realistic => "realista",
        Intensity::Ruthless => "despiadado",
    }
}

/// Cuánto multiplica cada intensidad.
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

/// El multiplicador de los barridos por criaturas: 0–1 → 1; 2 → 1,3; 3+ → 2,5.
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

/// Tira con probabilidad `p` (a diezmilésimas).
fn skips(random: &mut Rng, p: f64) -> bool {
    let threshold = (p.clamp(0.0, 1.0) * 10_000.0).round() as u64;
    random.below(10_000) < threshold
}

fn one<'a, T>(random: &mut Rng, v: &'a [T]) -> Option<&'a T> {
    v.get(random.below(v.len() as u64) as usize)
}

/// Las criaturas del campo de `j`.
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

/// Lo que se ha movido con el evento: lo lanzado y lo que ha llegado al campo.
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
            // Las tierras no se lanzan; llegar, sí (las fuertes se quitan).
            if from_hand && !land {
                cast.push(*id);
            }
            entered.push(*id);
        }
    }
    (cast, entered)
}

/// La reacción del fantasma a un evento del jugador, si la hay. `antes` es la
/// partida antes de aplicar `ev` y `despues`, la de ahora; la reacción lleva
/// de id el `seq` del evento que la traerá (`despues.seq + 1`).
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
    let mut ctx = Context {
        p: after,
        player: j,
        round,
        intensity,
        id: after.seq.saturating_add(1),
        random,
    };
    if matches!(action, Action::PassTurn) {
        return ctx.wipe();
    }
    let (cast, entered) = moved(before, after, j);
    if let Some(&id) = cast.last() {
        if let Some(r) = ctx.counter_spell(id) {
            return Some(r);
        }
    }
    // Lo último que llegó y pesa algo (una tierra básica no cuenta).
    let id = entered
        .iter()
        .rev()
        .copied()
        .find(|c| ctx.weight_of(*c) > 0.0)?;
    ctx.on_enter(id)
}

struct Context<'a> {
    p: &'a Game,
    player: PlayerId,
    round: u32,
    intensity: Intensity,
    id: u64,
    random: &'a mut Rng,
}

impl Context<'_> {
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

    /// Las cartas del fantasma de este tipo que puede pagar en esta ronda.
    fn payable(&self, kind: ReactionKind) -> Vec<&'static GhostCard> {
        all()
            .iter()
            .filter(|c| c.kind == kind && c.can_pay(self.round))
            .collect()
    }

    /// Las que pueden con `id` (tipo, coste, antimaleficio, indestructible).
    fn valid_ones_for(&self, kind: ReactionKind, id: CardId) -> Vec<&'static GhostCard> {
        let Some(c) = self.p.cards.get(&id) else {
            return Vec::new();
        };
        let info = &c.origin.info;
        let prot = protected(info, Some(c));
        let indestructible_flag = indestructible(info, Some(c));
        self.payable(kind)
            .into_iter()
            .filter(|f| f.valid_for(info))
            .filter(|f| !prot || f.not_logged)
            .filter(|f| !(indestructible_flag && kind == ReactionKind::Eliminate && !f.exiles))
            .collect()
    }

    fn card(f: &GhostCard) -> PhantomCard {
        PhantomCard {
            name: f.name.clone(),
            // Va por nombre: la app la busca en Scryfall al enseñarla.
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
        let mut reason = vec![("ronda", round.clone()), ("ritmo", percent(pace))];
        let mut base = vec![
            explanation(
                "reparto",
                &[
                    ("tipo", type_key(kind).into()),
                    ("pct", percent_of(kind).to_string()),
                ],
            ),
            explanation("ritmo", &[("ronda", round), ("pct", percent(pace))]),
        ];
        if let Some((id, w)) = threat {
            reason.push(("carta", self.name(id)));
            reason.push(("peso", one_decimal(w)));
            base.push(explanation(
                "amenaza",
                &[("carta", self.name(id)), ("peso", one_decimal(w))],
            ));
        }
        if let Some((n, m)) = creatures {
            reason.push(("criaturas", n.to_string()));
            base.push(explanation(
                "criaturas",
                &[("n", n.to_string()), ("mult", one_decimal(m))],
            ));
        }
        base.push(explanation(
            "intensidad",
            &[("intensidad", intensity_key(self.intensity).into())],
        ));
        base.push(explanation("probabilidad", &[("pct", percent(prob))]));
        base.push(explanation("modelo", &[]));
        SparringReaction {
            id: self.id,
            kind,
            target,
            card: Self::card(f),
            exiles: f.exiles,
            reason: explanation(type_key(kind), &reason),
            base,
        }
    }

    fn counter_spell(&mut self, id: CardId) -> Option<SparringReaction> {
        let w = self.weight_of(id);
        let pace = per_round(&PACE, self.round);
        let prob = (BASE_CAST * pace * factor(self.intensity) * w.min(2.0)).min(CAP);
        if w <= 0.0 || !skips(self.random, prob) {
            return None;
        }
        // Un contrahechizo apunta a un hechizo: el antimaleficio no lo para.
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
        // Primero lo que acaba de llegar; si no se puede (antimaleficio,
        // indestructible, nada que responda), lo que más pese del campo.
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
        let multiplier = per_creature(all.len());
        let pace = per_round(&WIPE_PACE, self.round);
        let prob = (BASE_PASS * pace * factor(self.intensity) * multiplier).min(CAP);
        if !skips(self.random, prob) {
            return None;
        }
        let payable = self.payable(ReactionKind::Wipe);
        let f = *one(self.random, &payable)?;
        // Lo indestructible se queda si el barrido destruye (no si exilia;
        // el daño tampoco lo mata, aunque luego exilie lo que muere).
        let mut by_hand = 0usize;
        let target: Vec<CardId> = all
            .iter()
            .copied()
            .filter(|id| {
                let Some(c) = self.p.cards.get(id) else {
                    return false;
                };
                if (!f.exiles || f.damage.is_some()) && indestructible(&c.origin.info, Some(c)) {
                    return false;
                }
                match f.damage {
                    None => true,
                    // Un barrido de daño: solo lo que no lo aguanta. Sin
                    // resistencia que se sepa, no se toca: lo resuelve el jugador.
                    Some(n) => match toughness(c) {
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
            r.reason.params.insert("dano".into(), n.to_string());
            r.reason.params.insert("aMano".into(), by_hand.to_string());
        }
        Some(r)
    }
}
