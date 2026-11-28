//! **What a spectator sees** (E11): they do not have the game or run the
//! engine. They keep the spectator view the host sends them
//! (`Viewer::Spectator`: of hidden things, only how many) and apply its
//! patches; the screen receives it through the same channel as a game.

use std::collections::VecDeque;

use table_engine::action::Event;
use table_engine::view::{apply_patch, TableView, ViewPatch};
use tauri::ipc::Channel;

use super::protocol::PlayerNode;
use crate::table::session::TableMessage;

/// How many events are kept for the screen's log.
const LOG_CAP: usize = 500;

pub struct SpectatorView {
    pub epoch: u32,
    pub view: TableView,
    /// The game's players, to look for another host (Phase K).
    pub nodes: Vec<PlayerNode>,
    log: VecDeque<Event>,
    channel: Option<Channel<TableMessage>>,
}

/// What happened with a patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchOutcome {
    Applied,
    /// From an old epoch or already seen: dropped.
    Discarded,
    /// It does not follow the current view: it has to be requested whole.
    Gap,
}

impl SpectatorView {
    pub fn create(epoch: u32, view: TableView) -> Self {
        SpectatorView {
            epoch,
            view,
            nodes: Vec::new(),
            log: VecDeque::new(),
            channel: None,
        }
    }

    fn send_message(&self, m: TableMessage) {
        if let Some(c) = &self.channel {
            if let Err(e) = c.send(m) {
                tracing::warn!(error = %e, "could not send to the table");
            }
        }
    }

    fn view_message(&self) -> TableMessage {
        TableMessage::View {
            view: Box::new(self.view.clone()),
            log: self.log.iter().cloned().collect(),
            is_new: false,
        }
    }

    pub fn subscribe(&mut self, channel: Channel<TableMessage>) {
        self.channel = Some(channel);
        self.send_message(self.view_message());
    }

    /// The whole view (on entering, on returning, after an undo).
    pub fn full_view(&mut self, epoch: u32, view: TableView) {
        // The epoch is that of the host sending it (after a handover it may
        // be another one, higher or lower).
        self.epoch = epoch;
        self.view = view;
        self.send_message(self.view_message());
    }

    /// A patch from the host. Without the event (it cannot be told), the
    /// screen receives the whole view.
    pub fn patch(&mut self, epoch: u32, patch: ViewPatch, event: Option<Event>) -> PatchOutcome {
        if epoch < self.epoch || patch.version <= self.view.version {
            return PatchOutcome::Discarded;
        }
        if patch.version != self.view.version + 1 {
            return PatchOutcome::Gap;
        }
        self.epoch = epoch;
        apply_patch(&mut self.view, &patch);
        let Some(event) = event else {
            self.send_message(self.view_message());
            return PatchOutcome::Applied;
        };
        self.log.push_back(event.clone());
        while self.log.len() > LOG_CAP {
            self.log.pop_front();
        }
        self.send_message(TableMessage::Patch {
            patch: Box::new(patch),
            event: Box::new(event),
        });
        PatchOutcome::Applied
    }

    pub fn close(&mut self) {
        self.send_message(TableMessage::Closed);
        self.channel = None;
    }
}
