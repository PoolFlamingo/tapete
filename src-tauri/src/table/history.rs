//! **The history when a game ends** (H2): when `Finish` arrives,
//! the session assembles what has to be saved and gives it to whoever saves it (the
//! database, which the session does not know). The hook is installed once at
//! startup; without it (in tests) nothing happens.

use std::sync::OnceLock;

use table_engine::summarize;

use super::saved_game;
use super::session::{now_ms, NetSession, Session};
use crate::store::games::{GameMode, HistoryPlayer, NewGame};

type Hook = Box<dyn Fn(NewGame) + Send + Sync>;

static HOOK: OnceLock<Hook> = OnceLock::new();

/// Who receives the finished games.
pub fn install(f: impl Fn(NewGame) + Send + Sync + 'static) {
    let _ = HOOK.set(Box::new(f));
}

/// Gives a finished game to whoever saves it.
pub fn notify(p: NewGame) {
    if let Some(g) = HOOK.get() {
        g(p);
    }
}

/// What is saved of this session's game, if it already ended. The guest
/// receives all the events: if its copy starts before the first turn (it
/// received it during the mulligan, not on returning from a mid-game drop), it saves
/// the whole replay like the host; if not, only the result.
pub fn from_session(s: &Session) -> Option<NewGame> {
    let p = s.game();
    let end = p.end.as_ref()?;
    let r = summarize(&s.log);
    let guest = matches!(s.net, Some(NetSession::Guest(_)));
    let from_the_start = s.log.initial.turn.number == 0;
    let log = if guest && !from_the_start {
        None
    } else {
        match saved_game::encode(&saved_game::from_session(s)) {
            Ok(b) => Some(b),
            Err(e) => {
                tracing::warn!(code = ?e.code, "could not compress the game for the history");
                None
            }
        }
    };
    let mode = if s.net.is_some() {
        GameMode::Online
    } else if p.players.len() > 1 {
        GameMode::Local
    } else {
        GameMode::Solo
    };
    let now = i64::try_from(now_ms()).unwrap_or(i64::MAX);
    let ended_at = if r.finished_ms == 0 {
        now
    } else {
        i64::try_from(r.finished_ms).unwrap_or(now)
    };
    Some(NewGame {
        id: p.id.clone(),
        started: i64::try_from(r.started_ms).unwrap_or(ended_at),
        finished: ended_at,
        format: p.format,
        mode,
        players: p
            .players
            .iter()
            .enumerate()
            .map(|(i, j)| HistoryPlayer {
                player: j.id,
                name: j.name.clone(),
                color: j.color.clone(),
                deck_id: s
                    .config
                    .players
                    .get(i)
                    .map(|c| c.deck_id.clone())
                    .unwrap_or_default(),
                deck: s
                    .decks
                    .get(i)
                    .map(|m| m.name.clone())
                    // A guest does not have the decks: its own, the one it chose.
                    .or_else(|| {
                        (j.id == s.me && guest)
                            .then(crate::net::my_deck)
                            .flatten()
                            .map(|d| d.name)
                    })
                    .unwrap_or_default(),
                // Its name and size are recorded by the history on saving.
                list_id: s
                    .config
                    .players
                    .get(i)
                    .and_then(|c| c.list.clone())
                    .unwrap_or_default(),
                list_name: String::new(),
                list_cards: 0,
                placing: r
                    .placings
                    .iter()
                    .find(|x| x.player == j.id)
                    .map_or(0, |x| x.placing),
            })
            .collect(),
        winners: end.winners.clone(),
        how: end.how,
        note: end.note.clone(),
        rounds: r.rounds,
        duration_ms: r.duration_ms,
        // What the replay paints: what was there at the start and what is there now (the
        // tokens that were created and left are not painted with a custom image).
        images: if log.is_some() {
            let mut v = crate::net::images::custom_images_of(&s.log.initial);
            v.extend(crate::net::images::custom_images_of(p));
            let mut shas: Vec<String> = v.into_iter().map(|(sha, _)| sha).collect();
            shas.sort();
            shas.dedup();
            shas
        } else {
            Vec::new()
        },
        log,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::session::tests::{config, test_deck};
    use table_engine::model::{Outcome, WinMethod};
    use table_engine::Action;

    #[test]
    fn unfinished_games_are_skipped_and_finished_ones_keep_log() {
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        s.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        assert!(from_session(&s).is_none());
        s.action(
            Action::Finish {
                outcome: Outcome {
                    winners: vec![],
                    how: WinMethod::Combat,
                    note: "uf".into(),
                },
            },
            None,
        )
        .unwrap();
        let n = from_session(&s).unwrap();
        assert_eq!(n.mode, GameMode::Solo);
        assert_eq!(n.how, WinMethod::Combat);
        assert_eq!(n.note, "uf");
        assert_eq!(n.players.len(), 1);
        assert_eq!(n.players[0].placing, 2, "lost against the opponent");
        // The log can be opened again and reaches the same point.
        let g = saved_game::decode(&n.log.unwrap()).unwrap();
        let s2 = saved_game::session(g).unwrap();
        assert_eq!(
            table_engine::fingerprint(s2.game()),
            table_engine::fingerprint(s.game())
        );
    }

    #[test]
    fn guest_following_from_mulligan_saves_full_replay() {
        let mut cfg = config();
        let mut other = cfg.players[0].clone();
        other.name = "Otro".into();
        cfg.players.push(other);
        let mut host = Session::create(cfg, vec![test_deck(), test_deck()]).unwrap();
        let initial = host.log.initial.clone();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let inv = crate::net::guest::Guest::create(1, 1, tx);
        let mut guest = Session::as_guest(initial, table_engine::PlayerId(1), inv);
        host.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        host.action(
            Action::KeepHand { to_bottom: vec![] },
            Some(table_engine::PlayerId(1)),
        )
        .unwrap();
        host.action(Action::Draw { n: 1 }, None).unwrap();
        host.action(
            Action::Finish {
                outcome: Outcome {
                    winners: vec![table_engine::PlayerId(0)],
                    how: WinMethod::Combo,
                    note: String::new(),
                },
            },
            None,
        )
        .unwrap();
        for ev in host.log.events.clone() {
            guest.receive(ev, None);
        }
        let n = from_session(&guest).unwrap();
        assert_eq!(n.mode, GameMode::Online);
        let g = saved_game::decode(&n.log.expect("with a log")).unwrap();
        let s2 = saved_game::session(g).unwrap();
        assert_eq!(
            table_engine::fingerprint(s2.game()),
            table_engine::fingerprint(host.game())
        );
    }
}
