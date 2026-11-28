//! **Lo que ve un espectador** (E11): no tiene la partida ni ejecuta el
//! motor. Guarda la vista de espectador que le manda el anfitrión
//! (`Mirador::Espectador`: de lo oculto, solo cuántas) y le aplica sus
//! parches; la pantalla la recibe por el mismo canal que una partida.

use std::collections::VecDeque;

use mesa::action::Event;
use mesa::view::{apply_patch, TableView, ViewPatch};
use tauri::ipc::Channel;

use super::protocol::PlayerNode;
use crate::table::session::TableMessage;

/// Cuántos eventos se guardan para el registro de la pantalla.
const LOG_CAP: usize = 500;

pub struct SpectatorView {
    pub epoch: u32,
    pub view: TableView,
    /// Los jugadores de la partida, para buscar otro anfitrión (Fase K).
    pub nodes: Vec<PlayerNode>,
    log: VecDeque<Event>,
    channel: Option<Channel<TableMessage>>,
}

/// Lo que pasó con un parche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchOutcome {
    Applied,
    /// De una época vieja o ya visto: se tira.
    Discarded,
    /// No sigue a la vista que hay: hay que pedirla entera.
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
                tracing::warn!(error = %e, "no se pudo mandar a la mesa");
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

    /// La vista entera (al entrar, al volver, tras un deshacer).
    pub fn full_view(&mut self, epoch: u32, view: TableView) {
        // La época es la del anfitrión que la manda (tras un traspaso puede
        // ser otra, mayor o menor).
        self.epoch = epoch;
        self.view = view;
        self.send_message(self.view_message());
    }

    /// Un parche del anfitrión. Sin el evento (no se puede contar), la
    /// pantalla recibe la vista entera.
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
