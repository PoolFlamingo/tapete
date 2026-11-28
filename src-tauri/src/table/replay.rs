//! **La repetición de una partida** (H3): la mesa en modo «solo mirar» que
//! va a cualquier momento de una partida terminada. Es la misma sesión (el
//! mismo canal, las mismas imágenes) con otra partida delante: la que
//! calcula `Registro::en` para el punto que se mira, y la vista de quien se
//! elija (un jugador o todo, porque la partida ya terminó).
//!
//! Se entra de dos maneras: en el sitio, al acabar una partida (`entrar`), o
//! abriendo una guardada del historial (`desde_guardada`, en una sesión que
//! solo existe para verla).

use mesa::{apply, Change, Game, PlayerId};
use serde::Serialize;
use ts_rs::TS;

use super::saved_game::{self, SavedGame};
use super::session::Session;
use crate::error::{AppError, AppResult, ErrorCode};

/// El estado de la repetición dentro de la sesión.
pub struct Replay {
    /// La partida en el punto que se mira.
    pub point: Game,
    /// Cuántos eventos vigentes se han aplicado (0 = antes del primero).
    pub pos: u32,
    /// Quién mira: un jugador, o todo (`None`).
    pub as_player: Option<PlayerId>,
    /// Los `seq` de los eventos vigentes, en orden.
    seqs: Vec<u64>,
    /// Dónde empieza cada turno.
    milestones: Vec<Milestone>,
    /// La sesión se abrió solo para verla (del historial): al salir se cierra.
    pub from_history: bool,
}

/// Dónde empieza un turno en la línea de tiempo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Milestone {
    /// Posición (eventos aplicados) justo después de empezar el turno.
    pub pos: u32,
    #[serde(rename = "turno")]
    pub turn: u32,
    #[serde(rename = "ronda")]
    pub round: u32,
    #[serde(rename = "activo")]
    pub active: PlayerId,
    #[ts(type = "number")]
    pub t_ms: u64,
}

/// Lo que la pantalla necesita para pintar la línea de tiempo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReplayView {
    /// Eventos que cuentan.
    pub total: u32,
    pub pos: u32,
    #[serde(rename = "como")]
    pub as_player: Option<PlayerId>,
    #[serde(rename = "hitos")]
    pub milestones: Vec<Milestone>,
    /// La hora (del anfitrión) de cada evento, para el ritmo de la reproducción.
    #[ts(type = "Array<number>")]
    pub t_ms: Vec<u64>,
    #[serde(rename = "desdeHistorial")]
    pub from_history: bool,
}

impl Session {
    /// Una sesión solo para ver una partida guardada, ya en su último punto.
    pub fn from_saved(g: SavedGame) -> AppResult<Session> {
        let mut s = saved_game::session(g)?;
        s.enter_replay(true)?;
        Ok(s)
    }

    /// Pasa esta sesión a repetición (si no lo estaba), en el último punto.
    pub fn enter_replay(&mut self, from_history: bool) -> AppResult<ReplayView> {
        if self.replay.is_none() {
            let (seqs, milestones) = index(self)?;
            let pos = seqs.len() as u32;
            let point = self.log.game().clone();
            self.replay = Some(Replay {
                point,
                pos,
                as_player: None,
                seqs,
                milestones,
                from_history,
            });
        }
        self.send_message(self.view_message());
        self.replay_view()
    }

    /// Va al punto `pos` (eventos aplicados) viendo la partida como `como`.
    pub fn replay_seek(&mut self, pos: u32, as_player: Option<PlayerId>) -> AppResult<ReplayView> {
        let outside = || AppError::new(ErrorCode::Rejected).with("motivo", "no_es_repeticion");
        let r = self.replay.as_ref().ok_or_else(outside)?;
        let pos = pos.min(r.seqs.len() as u32);
        if let Some(c) = as_player {
            if self.log.game().player(c).is_none() {
                return Err(AppError::new(ErrorCode::Rejected).with("motivo", "no_existe"));
            }
        }
        // Un mensaje dicho en medio de algo que se deshizo: la mesa, la del
        // último evento de antes que sigue en pie.
        let mut n = pos as usize;
        while n > 0 && self.log.in_undone(r.seqs[n - 1]) {
            n -= 1;
        }
        let seq = match n {
            0 => r.seqs.first().map_or(0, |s| s.saturating_sub(1)),
            n => r.seqs[n - 1],
        };
        let point = self
            .log
            .within(seq.max(self.log.initial.seq))
            .map_err(|e| AppError::new(ErrorCode::Rejected).with("motivo", e.to_string()))?;
        if let Some(r) = self.replay.as_mut() {
            r.point = point;
            r.pos = pos;
            r.as_player = as_player;
        }
        self.send_message(self.view_message());
        self.replay_view()
    }

    /// Con la repetición abierta llegó algo nuevo (en red, el chat o lo que
    /// hacen los demás): la línea de tiempo se rehace para que cuadre con el
    /// registro; el punto que se mira no cambia.
    pub(super) fn refresh_replay(&mut self) {
        let Ok((seqs, milestones)) = index(self) else {
            return;
        };
        if let Some(r) = self.replay.as_mut() {
            r.pos = r.pos.min(seqs.len() as u32);
            r.seqs = seqs;
            r.milestones = milestones;
        }
    }

    /// Deja la repetición y vuelve a la partida tal como terminó.
    pub fn exit_replay(&mut self) {
        if self.replay.take().is_some() {
            self.send_message(self.view_message());
        }
    }

    pub fn replay_view(&self) -> AppResult<ReplayView> {
        let r = self
            .replay
            .as_ref()
            .ok_or_else(|| AppError::new(ErrorCode::Rejected).with("motivo", "no_es_repeticion"))?;
        let in_effect = self.log.in_effect();
        Ok(ReplayView {
            total: r.seqs.len() as u32,
            pos: r.pos,
            as_player: r.as_player,
            milestones: r.milestones.clone(),
            t_ms: in_effect.iter().map(|e| e.t_ms).collect(),
            from_history: r.from_history,
        })
    }
}

/// Los eventos que cuentan y dónde empieza cada turno: se recorre el
/// registro entero una vez, aplicando también lo deshecho para que cada
/// estado sea el de verdad.
fn index(s: &Session) -> AppResult<(Vec<u64>, Vec<Milestone>)> {
    let in_effect = s.log.in_effect();
    let seqs: Vec<u64> = in_effect.iter().map(|e| e.seq).collect();
    let mut p = s.log.initial.clone();
    let mut last = p.turn.number;
    let mut milestones = Vec::new();
    let mut pos = 0u32;
    let mut next = 0usize;
    for ev in &s.log.events {
        apply(&mut p, ev).map_err(|e| {
            AppError::new(ErrorCode::Internal).with("detalle", format!("repetición: {e}"))
        })?;
        if next < seqs.len() && seqs[next] == ev.seq {
            next += 1;
            pos += 1;
            if !matches!(ev.change, Change::Restore { .. }) && p.turn.number != last {
                milestones.push(Milestone {
                    pos,
                    turn: p.turn.number,
                    round: p.turn.round,
                    active: p.turn.active,
                    t_ms: ev.t_ms,
                });
            }
        }
        last = p.turn.number;
    }
    Ok((seqs, milestones))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::session::tests::{config, test_deck};
    use mesa::Action;

    fn played_session() -> Session {
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        s.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        for _ in 0..6 {
            s.action(Action::Draw { n: 1 }, None).unwrap();
            s.action(Action::PassTurn, None).unwrap();
        }
        s
    }

    #[test]
    fn seeking_anywhere_gives_that_fingerprint() {
        let mut s = played_session();
        let total = s.log.in_effect().len() as u32;
        let v = s.enter_replay(false).unwrap();
        assert_eq!(v.total, total);
        assert_eq!(v.pos, total);
        let end_print = mesa::fingerprint(s.game());
        for pos in [0, 1, 5, total / 2, total - 1, total] {
            s.replay_seek(pos, None).unwrap();
            let seq = if pos == 0 {
                s.log.in_effect()[0].seq - 1
            } else {
                s.log.in_effect()[pos as usize - 1].seq
            };
            let expected = s.log.within(seq).unwrap();
            assert_eq!(
                mesa::fingerprint(s.on_screen()),
                mesa::fingerprint(&expected),
                "pos {pos}"
            );
        }
        s.replay_seek(total, None).unwrap();
        assert_eq!(mesa::fingerprint(s.on_screen()), end_print);
    }

    #[test]
    fn one_milestone_per_turn_and_replay_is_read_only() {
        let mut s = played_session();
        let v = s.enter_replay(false).unwrap();
        assert!(v.milestones.len() >= 6, "{:?}", v.milestones);
        assert!(v.milestones.windows(2).all(|w| w[0].pos < w[1].pos));
        let e = s.action(Action::Draw { n: 1 }, None).unwrap_err();
        assert_eq!(e.params["motivo"], "repeticion");
        assert!(!s.savable());
        // Salir deja la partida como terminó.
        s.replay_seek(0, None).unwrap();
        s.exit_replay();
        assert!(s.replay.is_none());
        assert_eq!(s.on_screen().turn.number, s.log.game().turn.number);
    }

    #[test]
    fn view_as_player_everything_or_unknown() {
        let mut s = played_session();
        s.enter_replay(false).unwrap();
        s.replay_seek(3, Some(PlayerId(0))).unwrap();
        assert_eq!(s.view().me, Some(PlayerId(0)));
        s.replay_seek(3, None).unwrap();
        assert_eq!(s.view().me, None);
        assert!(s.replay_seek(3, Some(PlayerId(9))).is_err());
    }

    #[test]
    fn a_saved_game_opens_at_its_last_point() {
        let s = played_session();
        let g = saved_game::from_session(&s);
        let r = Session::from_saved(g).unwrap();
        assert!(r.replay.as_ref().is_some_and(|x| x.from_history));
        assert_eq!(mesa::fingerprint(r.game()), mesa::fingerprint(s.game()));
    }

    #[test]
    fn every_point_matches_its_original_fingerprint() {
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        let mut fingerprints = vec![mesa::fingerprint(s.game())];
        let mut play = |s: &mut Session, a: Action| {
            s.action(a, None).unwrap();
            fingerprints.push(mesa::fingerprint(s.game()));
        };
        play(&mut s, Action::KeepHand { to_bottom: vec![] });
        for _ in 0..8 {
            play(&mut s, Action::Draw { n: 1 });
            play(&mut s, Action::Shuffle);
            play(&mut s, Action::PassTurn);
        }
        s.enter_replay(false).unwrap();
        assert_eq!(
            fingerprints.len(),
            s.replay.as_ref().unwrap().seqs.len() + 1
        );
        for (pos, expected) in fingerprints.iter().enumerate() {
            s.replay_seek(pos as u32, None).unwrap();
            assert_eq!(&mesa::fingerprint(s.on_screen()), expected, "pos {pos}");
        }
    }
}
