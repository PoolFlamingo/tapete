//! **El registro de la partida**: deshacer, rehacer y repetición.
//!
//! - `Registro { inicial, eventos, fotos }` con una foto cada 50 eventos. Lo
//!   lleva el host; un invitado que entra a media partida empieza el suyo en
//!   la instantánea que recibe (su `inicial`).
//! - **Deshacer** lo calcula el host: la partida tal como estaba antes del
//!   evento deshecho (`en(seq - 1)`) viaja entera en un
//!   `Cambio::Restaurar`. Quien lo recibe reemplaza su copia, sin necesitar
//!   fotos de antes ni «el contrario» de cada acción.
//! - **Rehacer** (solo en solitario) vuelve a resolver las intenciones
//!   deshechas: un barajado rehecho da otro orden, como en la mesa.
//! - Permisos: en solitario sin límite; en multijugador, solo la última
//!   acción propia y si nadie ha hecho nada después.

use std::collections::BTreeMap;

use crate::action::{Action, Actor, Change, Event, Intent};
use crate::apply::{apply, Touched};
use crate::error::Rejection;
use crate::ids::PlayerId;
use crate::model::Game;
use crate::random::Rng;
use crate::resolve::resolve;

/// Cada cuántos eventos se guarda una foto de la partida.
pub const SNAPSHOT_EVERY: u64 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoMode {
    /// Solitario (o partida local): todo lo que se quiera.
    Unlimited,
    /// En red: solo la última acción propia.
    OwnLast,
}

/// Un evento metido en el registro y lo que tocó.
#[derive(Debug, Clone)]
pub struct Done {
    pub event: Event,
    pub touched: Touched,
}

#[derive(Debug, Clone)]
pub struct Log {
    pub initial: Game,
    pub events: Vec<Event>,
    pub snapshots: Vec<(u64, Game)>,
    pub mode: UndoMode,
    current: Game,
    /// Los `seq` que se pueden deshacer, en orden.
    alive: Vec<u64>,
    /// Lo que pidió cada evento (solo el host lo sabe).
    intents: BTreeMap<u64, Intent>,
    /// Lo deshecho, para rehacer (la última, la primera en salir).
    redo: Vec<Intent>,
}

fn undoable(ev: &Event) -> bool {
    match &ev.change {
        Change::Action { action: accion, .. } => !accion.outside_game_rules(),
        Change::Restore { .. } => false,
        _ => true,
    }
}

impl Log {
    pub fn new_card(initial: Game, mode: UndoMode) -> Self {
        Log {
            current: initial.clone(),
            initial,
            events: Vec::new(),
            snapshots: Vec::new(),
            mode,
            alive: Vec::new(),
            intents: BTreeMap::new(),
            redo: Vec::new(),
        }
    }

    /// Un registro guardado (la partida inicial y sus eventos), vuelto a
    /// aplicar. Lo que se pierde es solo lo que no viaja en los eventos: las
    /// intenciones para rehacer.
    pub fn rebuild(inicial: Game, eventos: Vec<Event>, modo: UndoMode) -> Result<Self, Rejection> {
        let mut r = Log::new_card(inicial, modo);
        for ev in eventos {
            r.insert(ev)?;
        }
        Ok(r)
    }

    pub fn game(&self) -> &Game {
        &self.current
    }

    /// Los eventos que siguen contando, en orden: sin lo deshecho, sin lo
    /// de antes de reiniciar y sin los propios `Restaurar` (el registro que
    /// se enseña). Lo que no se deshace (el chat, los avisos, las notas) se
    /// queda aunque caiga en medio de lo deshecho: en red, deshacer lo mío no
    /// borra lo que dijeron los demás.
    pub fn in_effect(&self) -> Vec<&Event> {
        let mut v: Vec<&Event> = Vec::new();
        for ev in &self.events {
            match &ev.change {
                Change::Restore {
                    undone: Some(k), ..
                } => v.retain(|e| e.seq < *k || !undoable(e)),
                Change::Restore { undone: None, .. } => v.clear(),
                _ => v.push(ev),
            }
        }
        v
    }

    /// ¿Cayó este evento en medio de algo que luego se deshizo? Su momento
    /// en la partida ya no existe (lo que había alrededor se quitó): la
    /// repetición lo enseña con la mesa de antes.
    pub fn in_undone(&self, seq: u64) -> bool {
        self.events.iter().any(|e| {
            matches!(&e.change, Change::Restore { undone: Some(k), .. } if *k <= seq && seq < e.seq)
        })
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn can_undo(&self, actor: PlayerId) -> bool {
        self.to_undo(actor, None).is_ok()
    }

    /// Lo que hace el host con una intención: la resuelve, la aplica y la
    /// apunta (o deshace, o rehace).
    pub fn process(
        &mut self,
        i: &Intent,
        azar: &mut Rng,
        ahora_ms: u64,
    ) -> Result<Done, Rejection> {
        match &i.action {
            Action::Undo { until: hasta } => self.deshacer(i.actor, *hasta, ahora_ms),
            Action::Redo => self.redo_one(azar, ahora_ms),
            _ => {
                let ev = resolve(&self.current, i, azar, ahora_ms)?;
                let seq = ev.seq;
                let hecho = self.insert(ev)?;
                if undoable(&hecho.event) {
                    self.intents.insert(seq, i.clone());
                    self.redo.clear();
                }
                Ok(hecho)
            }
        }
    }

    /// Un evento que genera la propia mesa (la reacción del sparring).
    pub fn from_table(&mut self, cambio: Change, ahora_ms: u64) -> Result<Done, Rejection> {
        let ev = Event {
            seq: self.current.seq.saturating_add(1),
            actor: Actor::Table,
            t_ms: ahora_ms,
            change: cambio,
        };
        self.insert(ev)
    }

    /// Cambia la partida entera (reiniciar): no se puede deshacer más allá.
    pub fn replace(
        &mut self,
        actor: PlayerId,
        partida: Game,
        ahora_ms: u64,
    ) -> Result<Done, Rejection> {
        let ev = Event {
            seq: self.current.seq.saturating_add(1),
            actor: Actor::Player(actor),
            t_ms: ahora_ms,
            change: Change::Restore {
                undone: None,
                game: Box::new(partida),
            },
        };
        self.redo.clear();
        self.insert(ev)
    }

    /// Lo que hace un invitado con lo que le manda el host.
    pub fn receive(&mut self, ev: Event) -> Result<Touched, Rejection> {
        Ok(self.insert(ev)?.touched)
    }

    fn insert(&mut self, ev: Event) -> Result<Done, Rejection> {
        let tocado = apply(&mut self.current, &ev)?;
        match &ev.change {
            Change::Restore {
                undone: Some(k), ..
            } => self.alive.retain(|s| s < k),
            Change::Restore { undone: None, .. } => self.alive.clear(),
            _ if undoable(&ev) => self.alive.push(ev.seq),
            _ => {}
        }
        if ev.seq.is_multiple_of(SNAPSHOT_EVERY) {
            self.snapshots.push((ev.seq, self.current.clone()));
        }
        self.events.push(ev.clone());
        Ok(Done {
            event: ev,
            touched: tocado,
        })
    }

    /// Desde qué `seq` se deshace (y si se puede).
    fn to_undo(&self, actor: PlayerId, hasta: Option<u64>) -> Result<u64, Rejection> {
        let ultimo = *self.alive.last().ok_or(Rejection::NotAllowed)?;
        match self.mode {
            UndoMode::Unlimited => {
                let k = hasta.unwrap_or(ultimo);
                if self.alive.contains(&k) {
                    Ok(k)
                } else {
                    Err(Rejection::NotAllowed)
                }
            }
            UndoMode::OwnLast => {
                if hasta.is_some_and(|h| h != ultimo) {
                    return Err(Rejection::NotAllowed);
                }
                // El último evento que cuenta (sin el chat) tiene que ser
                // ese y del actor.
                let ultimo_ev = self
                    .events
                    .iter()
                    .rev()
                    .find(|e| match &e.change {
                        Change::Action { action: accion, .. } => !accion.outside_game_rules(),
                        _ => true,
                    })
                    .ok_or(Rejection::NotAllowed)?;
                if ultimo_ev.seq == ultimo && ultimo_ev.actor == Actor::Player(actor) {
                    Ok(ultimo)
                } else {
                    Err(Rejection::NotAllowed)
                }
            }
        }
    }

    fn deshacer(
        &mut self,
        actor: PlayerId,
        hasta: Option<u64>,
        ahora_ms: u64,
    ) -> Result<Done, Rejection> {
        let k = self.to_undo(actor, hasta)?;
        let mut antes = self.within(k.saturating_sub(1))?;
        // Las notas y los tapetes no son del juego: deshacer no se los lleva.
        antes.notes = self.current.notes.clone();
        for j in &mut antes.players {
            if let Some(ahora) = self.current.player(j.id) {
                j.playmat = ahora.playmat.clone();
            }
        }
        let deshechas: Vec<Intent> = self
            .alive
            .iter()
            .filter(|s| **s >= k)
            .filter_map(|s| self.intents.get(s).cloned())
            .collect();
        let ev = Event {
            seq: self.current.seq.saturating_add(1),
            actor: Actor::Player(actor),
            t_ms: ahora_ms,
            change: Change::Restore {
                undone: Some(k),
                game: Box::new(antes),
            },
        };
        let hecho = self.insert(ev)?;
        // Se rehacen en el orden en que se hicieron.
        for i in deshechas.into_iter().rev() {
            self.redo.push(i);
        }
        Ok(hecho)
    }

    fn redo_one(&mut self, azar: &mut Rng, ahora_ms: u64) -> Result<Done, Rejection> {
        if self.mode != UndoMode::Unlimited {
            return Err(Rejection::NotAllowed);
        }
        let i = self.redo.last().cloned().ok_or(Rejection::NotAllowed)?;
        let ev = resolve(&self.current, &i, azar, ahora_ms)?;
        let seq = ev.seq;
        let hecho = self.insert(ev)?;
        self.redo.pop();
        self.intents.insert(seq, i);
        Ok(hecho)
    }

    /// La partida justo después del evento `seq` (la repetición). Con las
    /// fotos, en menos de `CADA_FOTO` aplicaciones.
    pub fn within(&self, seq: u64) -> Result<Game, Rejection> {
        let base = self.initial.seq;
        if seq < base || seq > self.current.seq {
            return Err(Rejection::NotFound);
        }
        let (desde, mut p) = self
            .snapshots
            .iter()
            .rev()
            .find(|(s, _)| *s <= seq)
            .map(|(s, p)| (*s, p.clone()))
            .unwrap_or((base, self.initial.clone()));
        for ev in self.events.iter().filter(|e| e.seq > desde && e.seq <= seq) {
            apply(&mut p, ev)?;
        }
        Ok(p)
    }
}
