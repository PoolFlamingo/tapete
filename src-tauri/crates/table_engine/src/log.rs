//! **The game log**: undo, redo and replay.
//!
//! - `Log { initial, events, snapshots }` with a snapshot every 50 events. The host
//!   keeps it; a guest who joins mid-game starts theirs from the snapshot they receive
//!   (their `initial`).
//! - **Undo** is computed by the host: the game as it was before the undone event
//!   (`within(seq - 1)`) travels whole in a `Change::Restore`. Whoever receives it
//!   replaces their copy, without needing earlier snapshots or "the opposite" of each
//!   action.
//! - **Redo** (solo play only) resolves the undone intents again: a redone shuffle
//!   gives a different order, as at the table.
//! - Permissions: in solo play, no limit; in multiplayer, only your own last action and
//!   only if no one has done anything since.

use std::collections::BTreeMap;

use crate::action::{Action, Actor, Change, Event, Intent};
use crate::apply::{apply, Touched};
use crate::error::Rejection;
use crate::ids::PlayerId;
use crate::model::Game;
use crate::random::Rng;
use crate::resolve::resolve;

/// How many events between game snapshots.
pub const SNAPSHOT_EVERY: u64 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoMode {
    /// Solo play (or local game): as much as wanted.
    Unlimited,
    /// Over the network: only your own last action.
    OwnLast,
}

/// An event put into the log and what it touched.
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
    /// The `seq`s that can be undone, in order.
    alive: Vec<u64>,
    /// What each event asked for (only the host knows).
    intents: BTreeMap<u64, Intent>,
    /// What has been undone, to redo it (the last one in is the first one out).
    redo: Vec<Intent>,
}

fn undoable(ev: &Event) -> bool {
    match &ev.change {
        Change::Action { action, .. } => !action.outside_game_rules(),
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

    /// A saved log (the initial game and its events), applied again. The only thing lost is
    /// what does not travel in the events: the intents for redo.
    pub fn rebuild(initial: Game, events: Vec<Event>, mode: UndoMode) -> Result<Self, Rejection> {
        let mut r = Log::new_card(initial, mode);
        for ev in events {
            r.insert(ev)?;
        }
        Ok(r)
    }

    pub fn game(&self) -> &Game {
        &self.current
    }

    /// The events that still count, in order: without what was undone, without what came
    /// before restarting and without the `Restore`s themselves (the log that is shown).
    /// What is not undone (chat, notices, notes) stays even if it falls in the middle of
    /// what was undone: over the network, undoing mine does not erase what others said.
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

    /// Did this event fall in the middle of something that was later undone? Its moment in
    /// the game no longer exists (what was around it was removed): the replay shows it with
    /// the table from before.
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

    /// What the host does with an intent: resolves it, applies it and records it (or
    /// undoes, or redoes).
    pub fn process(
        &mut self,
        i: &Intent,
        random: &mut Rng,
        now_ms: u64,
    ) -> Result<Done, Rejection> {
        match &i.action {
            Action::Undo { until } => self.undo_up_to(i.actor, *until, now_ms),
            Action::Redo => self.redo_one(random, now_ms),
            _ => {
                let ev = resolve(&self.current, i, random, now_ms)?;
                let seq = ev.seq;
                let done = self.insert(ev)?;
                if undoable(&done.event) {
                    self.intents.insert(seq, i.clone());
                    self.redo.clear();
                }
                Ok(done)
            }
        }
    }

    /// An event generated by the table itself (the sparring reaction).
    pub fn from_table(&mut self, change: Change, now_ms: u64) -> Result<Done, Rejection> {
        let ev = Event {
            seq: self.current.seq.saturating_add(1),
            actor: Actor::Table,
            t_ms: now_ms,
            change,
        };
        self.insert(ev)
    }

    /// Changes the whole game (restart): it cannot be undone past it.
    pub fn replace(&mut self, actor: PlayerId, game: Game, now_ms: u64) -> Result<Done, Rejection> {
        let ev = Event {
            seq: self.current.seq.saturating_add(1),
            actor: Actor::Player(actor),
            t_ms: now_ms,
            change: Change::Restore {
                undone: None,
                game: Box::new(game),
            },
        };
        self.redo.clear();
        self.insert(ev)
    }

    /// What a guest does with what the host sends.
    pub fn receive(&mut self, ev: Event) -> Result<Touched, Rejection> {
        Ok(self.insert(ev)?.touched)
    }

    fn insert(&mut self, ev: Event) -> Result<Done, Rejection> {
        let touched = apply(&mut self.current, &ev)?;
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
        Ok(Done { event: ev, touched })
    }

    /// From which `seq` to undo (and whether it can be).
    fn to_undo(&self, actor: PlayerId, until: Option<u64>) -> Result<u64, Rejection> {
        let last = *self.alive.last().ok_or(Rejection::NotAllowed)?;
        match self.mode {
            UndoMode::Unlimited => {
                let k = until.unwrap_or(last);
                if self.alive.contains(&k) {
                    Ok(k)
                } else {
                    Err(Rejection::NotAllowed)
                }
            }
            UndoMode::OwnLast => {
                if until.is_some_and(|h| h != last) {
                    return Err(Rejection::NotAllowed);
                }
                // The last event that counts (without chat) has to be that one and the actor's.
                let last_event = self
                    .events
                    .iter()
                    .rev()
                    .find(|e| match &e.change {
                        Change::Action { action, .. } => !action.outside_game_rules(),
                        _ => true,
                    })
                    .ok_or(Rejection::NotAllowed)?;
                if last_event.seq == last && last_event.actor == Actor::Player(actor) {
                    Ok(last)
                } else {
                    Err(Rejection::NotAllowed)
                }
            }
        }
    }

    fn undo_up_to(
        &mut self,
        actor: PlayerId,
        until: Option<u64>,
        now_ms: u64,
    ) -> Result<Done, Rejection> {
        let k = self.to_undo(actor, until)?;
        let mut before = self.within(k.saturating_sub(1))?;
        // Notes and playmats are not part of play: undo does not take them away.
        before.notes = self.current.notes.clone();
        for j in &mut before.players {
            if let Some(now) = self.current.player(j.id) {
                j.playmat = now.playmat.clone();
            }
        }
        let undone: Vec<Intent> = self
            .alive
            .iter()
            .filter(|s| **s >= k)
            .filter_map(|s| self.intents.get(s).cloned())
            .collect();
        let ev = Event {
            seq: self.current.seq.saturating_add(1),
            actor: Actor::Player(actor),
            t_ms: now_ms,
            change: Change::Restore {
                undone: Some(k),
                game: Box::new(before),
            },
        };
        let done = self.insert(ev)?;
        // They are redone in the order they were done.
        for i in undone.into_iter().rev() {
            self.redo.push(i);
        }
        Ok(done)
    }

    fn redo_one(&mut self, random: &mut Rng, now_ms: u64) -> Result<Done, Rejection> {
        if self.mode != UndoMode::Unlimited {
            return Err(Rejection::NotAllowed);
        }
        let i = self.redo.last().cloned().ok_or(Rejection::NotAllowed)?;
        let ev = resolve(&self.current, &i, random, now_ms)?;
        let seq = ev.seq;
        let done = self.insert(ev)?;
        self.redo.pop();
        self.intents.insert(seq, i);
        Ok(done)
    }

    /// The game right after event `seq` (the replay). With the snapshots, in fewer than
    /// `SNAPSHOT_EVERY` applications.
    pub fn within(&self, seq: u64) -> Result<Game, Rejection> {
        let base = self.initial.seq;
        if seq < base || seq > self.current.seq {
            return Err(Rejection::NotFound);
        }
        let (from_side, mut p) = self
            .snapshots
            .iter()
            .rev()
            .find(|(s, _)| *s <= seq)
            .map(|(s, p)| (*s, p.clone()))
            .unwrap_or((base, self.initial.clone()));
        for ev in self
            .events
            .iter()
            .filter(|e| e.seq > from_side && e.seq <= seq)
        {
            apply(&mut p, ev)?;
        }
        Ok(p)
    }
}
