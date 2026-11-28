//! **The replay of a game** (H3): the table in "watch only" mode that
//! goes to any moment of a finished game. It is the same session (the
//! same channel, the same images) with another game in front: the one
//! `Log::within` computes for the point being watched, and the view of whoever is
//! chosen (a player or everything, because the game already ended).
//!
//! It is entered in two ways: in place, when a game ends (`enter_replay`), or
//! opening a saved one from the history (`from_saved`, in a session that
//! only exists to see it).

use mesa::{apply, Change, Game, PlayerId};
use serde::Serialize;
use ts_rs::TS;

use super::saved_game::{self, SavedGame};
use super::session::Session;
use crate::error::{AppError, AppResult, ErrorCode};

/// The state of the replay inside the session.
pub struct Replay {
    /// The game at the point being watched.
    pub point: Game,
    /// How many in-effect events have been applied (0 = before the first).
    pub pos: u32,
    /// Who is watching: a player, or everything (`None`).
    pub as_player: Option<PlayerId>,
    /// The `seq`s of the in-effect events, in order.
    seqs: Vec<u64>,
    /// Where each turn starts.
    milestones: Vec<Milestone>,
    /// The session was opened only to see it (from the history): on leaving it closes.
    pub from_history: bool,
}

/// Where a turn starts on the timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Milestone {
    /// Position (events applied) right after the turn starts.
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

/// What the screen needs to paint the timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReplayView {
    /// Events that count.
    pub total: u32,
    pub pos: u32,
    #[serde(rename = "como")]
    pub as_player: Option<PlayerId>,
    #[serde(rename = "hitos")]
    pub milestones: Vec<Milestone>,
    /// The time (the host's) of each event, for the playback pace.
    #[ts(type = "Array<number>")]
    pub t_ms: Vec<u64>,
    #[serde(rename = "desdeHistorial")]
    pub from_history: bool,
}

impl Session {
    /// A session only to see a saved game, already at its last point.
    pub fn from_saved(g: SavedGame) -> AppResult<Session> {
        let mut s = saved_game::session(g)?;
        s.enter_replay(true)?;
        Ok(s)
    }

    /// Turns this session into a replay (if it was not), at the last point.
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

    /// Goes to point `pos` (events applied) watching the game as `as_player`.
    pub fn replay_seek(&mut self, pos: u32, as_player: Option<PlayerId>) -> AppResult<ReplayView> {
        let outside = || AppError::new(ErrorCode::Rejected).with("motivo", "no_es_repeticion");
        let r = self.replay.as_ref().ok_or_else(outside)?;
        let pos = pos.min(r.seqs.len() as u32);
        if let Some(c) = as_player {
            if self.log.game().player(c).is_none() {
                return Err(AppError::new(ErrorCode::Rejected).with("motivo", "no_existe"));
            }
        }
        // A message said in the middle of something that was undone: the table, that of the
        // last event before it that still stands.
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

    /// Something new arrived with the replay open (over the network, the chat or what
    /// the others do): the timeline is rebuilt so that it matches the
    /// log; the point being watched does not change.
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

    /// Leaves the replay and returns to the game as it ended.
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

/// The events that count and where each turn starts: the whole
/// log is walked once, also applying what was undone so that each
/// state is the real one.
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
        // Leaving leaves the game as it ended.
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
