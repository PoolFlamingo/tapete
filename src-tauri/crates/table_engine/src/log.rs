//! **The game log**: undo, redo and replay.
//!
//! - `Log { initial, events, snapshots }` with a snapshot every 50 events. The host
//!   keeps it; a guest who joins mid-game starts theirs from the snapshot they receive
//!   (their `initial`).
//! - **Undo** is computed by the host: the game as it was before the undone event
//!   (`within(seq - 1)`) travels whole in a `Change::Restore`. Whoever receives it
//!   replaces their copy, without needing earlier snapshots or "the opposite" of each
//!   action.
//! - **Redo** resolves again what was asked for: a redone shuffle gives a different order, as at
//!   the table. 🛑 What is left to redo comes from the events alone (`asked`), so everyone who
//!   has them knows it: it survives saving, resuming and another player carrying on as host.
//! - Permissions: in solo play, no limit; in multiplayer, only your own actions, one after another
//!   while the last one that counts is yours, and redoing them until someone plays.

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
    /// Over the network: only your own actions, while no one else has done anything since.
    OwnLast,
}

/// Something undone, to do it again.
#[derive(Debug, Clone, PartialEq)]
enum Undone {
    Player(Intent),
    /// Something of the table itself (the sparring reaction): it comes back as it was.
    Table(Change),
}

/// What was asked for to get this event (`None`: it is not undone).
fn asked(ev: &Event) -> Option<Undone> {
    if !undoable(ev) {
        return None;
    }
    let Actor::Player(actor) = ev.actor else {
        return Some(Undone::Table(ev.change.clone()));
    };
    let action = match &ev.change {
        Change::Action { action, .. } => action.clone(),
        Change::Dice { rolls, .. } => {
            let mut dice: Vec<(u8, u8)> = Vec::new();
            for r in rolls {
                match dice.last_mut() {
                    Some((faces, n)) if *faces == r.faces => *n = n.saturating_add(1),
                    _ => dice.push((r.faces, 1)),
                }
            }
            Action::RollDice { dice }
        }
        Change::Coins {
            coin_flips,
            until_lost,
            ..
        } => Action::Coin {
            // Until losing, the number asked for is not looked at.
            count: if *until_lost {
                1
            } else {
                u8::try_from(coin_flips.len()).unwrap_or(u8::MAX)
            },
            until_lost: *until_lost,
            // With N Krark's Thumbs, 2^N are flipped at once.
            thumbs: coin_flips
                .first()
                .map_or(0, |c| c.len().max(1).ilog2() as u8),
        },
        Change::PlanarDie { .. } => Action::PlanarDie,
        Change::Restore { .. } | Change::Sparring { .. } => return None,
    };
    Some(Undone::Player(Intent { actor, action }))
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
    /// What has been undone, to redo it (the last one in is the first one out).
    redo: Vec<Undone>,
}

fn undoable(ev: &Event) -> bool {
    match &ev.change {
        Change::Action { action, .. } => !action.outside_game_rules() && !action.is_pause(),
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
            redo: Vec::new(),
        }
    }

    /// A saved log (the initial game and its events), applied again: it can be undone and redone
    /// as if it had not been closed.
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
    /// undoes, or redoes). With the game paused, only what `Action::goes_on_paused` says; once it
    /// has ended there is no pause to respect (undoing a mistaken end has to be possible).
    pub fn process(
        &mut self,
        i: &Intent,
        random: &mut Rng,
        now_ms: u64,
    ) -> Result<Done, Rejection> {
        if self.current.paused && self.current.end.is_none() && !i.action.goes_on_paused() {
            return Err(Rejection::Paused);
        }
        self.process_even_paused(i, random, now_ms)
    }

    /// The same without looking at the pause: what the host itself decides about the room
    /// (someone kicked is out of the game, paused or not).
    pub fn process_even_paused(
        &mut self,
        i: &Intent,
        random: &mut Rng,
        now_ms: u64,
    ) -> Result<Done, Rejection> {
        match &i.action {
            Action::Undo { until } => self.undo_up_to(i.actor, *until, now_ms),
            Action::Redo => self.redo_one(i.actor, random, now_ms),
            _ => {
                let ev = resolve(&self.current, i, random, now_ms)?;
                self.insert(ev)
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
            } => {
                let from = self.alive.partition_point(|s| s < k);
                // They are redone in the order they were done.
                for seq in self.alive.split_off(from).into_iter().rev() {
                    self.redo.extend(self.event(seq).and_then(asked));
                }
            }
            Change::Restore { undone: None, .. } => {
                self.alive.clear();
                self.redo.clear();
            }
            _ => {
                if let Some(this) = asked(&ev) {
                    self.alive.push(ev.seq);
                    self.done_again(&this);
                }
            }
        }
        if ev.seq.is_multiple_of(SNAPSHOT_EVERY) {
            self.snapshots.push((ev.seq, self.current.clone()));
        }
        self.events.push(ev.clone());
        Ok(Done { event: ev, touched })
    }

    /// Event `seq`, if this log has it (they are in order and without gaps).
    fn event(&self, seq: u64) -> Option<&Event> {
        let i = self.events.binary_search_by_key(&seq, |e| e.seq).ok()?;
        self.events.get(i)
    }

    /// Something new happens: if it is what was going to be redone, the rest can still be; if it
    /// is another play, nothing can (the table is another one). A reaction of the table replaces
    /// the undone one, and what comes after it is still valid.
    fn done_again(&mut self, this: &Undone) {
        match (self.redo.last(), this) {
            (Some(Undone::Table(_)), Undone::Table(_)) => {
                self.redo.pop();
            }
            (_, Undone::Table(_)) => {}
            (Some(top), _) if top == this => {
                self.redo.pop();
            }
            _ => self.redo.clear(),
        }
    }

    /// From which `seq` to undo (and whether it can be).
    fn to_undo(&self, actor: PlayerId, until: Option<u64>) -> Result<u64, Rejection> {
        let last = *self.alive.last().ok_or(Rejection::NotAllowed)?;
        let k = until.unwrap_or(last);
        let i = self
            .alive
            .binary_search(&k)
            .map_err(|_| Rejection::NotAllowed)?;
        // In multiplayer, everything it takes away has to be the actor's.
        let mine = |seq: &u64| {
            self.event(*seq)
                .is_some_and(|e| e.actor == Actor::Player(actor))
        };
        if self.mode == UndoMode::OwnLast && !self.alive.iter().skip(i).all(mine) {
            return Err(Rejection::NotAllowed);
        }
        Ok(k)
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
        // Nor is the pause: a play made before pausing is undone with the game going on.
        before.paused = self.current.paused;
        before.turn.paused_at = self.current.turn.paused_at;
        // Nor what the clock of this turn has been stopped.
        if before.turn.number == self.current.turn.number {
            before.turn.paused_ms = self.current.turn.paused_ms;
        }
        for j in &mut before.players {
            if let Some(now) = self.current.player(j.id) {
                j.playmat = now.playmat.clone();
            }
        }
        let ev = Event {
            seq: self.current.seq.saturating_add(1),
            actor: Actor::Player(actor),
            t_ms: now_ms,
            change: Change::Restore {
                undone: Some(k),
                game: Box::new(before),
            },
        };
        self.insert(ev)
    }

    fn redo_one(
        &mut self,
        actor: PlayerId,
        random: &mut Rng,
        now_ms: u64,
    ) -> Result<Done, Rejection> {
        let next = self.redo.last().cloned().ok_or(Rejection::NotAllowed)?;
        match next {
            Undone::Player(i) => {
                if self.mode == UndoMode::OwnLast && i.actor != actor {
                    return Err(Rejection::NotAllowed);
                }
                let ev = resolve(&self.current, &i, random, now_ms)?;
                self.insert(ev)
            }
            Undone::Table(mut change) => {
                // A reaction is named by its event.
                if let Change::Sparring { reaction } = &mut change {
                    reaction.id = self.current.seq.saturating_add(1);
                }
                self.from_table(change, now_ms)
            }
        }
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
