//! **The match in the session**: the "best of 1, 3 or 5" score, changing deck or list
//! between games and moving on to the next one. The counts are pure and live in
//! `table_engine::matches` (the engine); here they are only joined to the session. They do
//! not change the `Game` (so `Action` and `Change` stay the same): the next one opens with the
//! same replacement as "Another game", with the decks as they are and the score up to date.
//!
//! 🛑 There is no sideboard (Pablo, 2026-12-09): what is played is the list. If the game was
//! created allowing it (`TableConfig::deck_change`), between two games (of a match or with
//! "Another game") a player changes deck or list, and the others are told.

use serde::Serialize;
use table_engine::matches::{Match, MatchState};
use table_engine::setup::TableDeck;
use table_engine::PlayerId;
use ts_rs::TS;

use super::session::{game, now_ms, seed, NetSession, Session, TableMessage};
use crate::error::{AppError, AppResult, ErrorCode};

/// Why whoever starts the current game starts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StartReason {
    /// Chosen when setting up the game.
    Chosen,
    /// Lost the previous game of the match.
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Starter {
    pub player: PlayerId,
    pub reason: StartReason,
}

/// What the screen needs to know about how the game starts and goes.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MatchView {
    /// The score; `None` if a single game is being played.
    #[ts(optional)]
    pub state: Option<MatchState>,
    /// Who starts the next one (the one who lost), if known.
    #[ts(optional)]
    pub first: Option<PlayerId>,
    /// Who starts the current game and why (`None`: it was drawn).
    #[ts(optional)]
    pub starter: Option<Starter>,
    /// Whether a player may change deck or list before the next game.
    pub deck_change: bool,
}

fn rejection(reason: &str) -> AppError {
    AppError::new(ErrorCode::Rejected).with("reason", reason)
}

impl Session {
    /// Who won the current game, if it already ended (empty = a draw).
    fn current_winners(&self) -> Option<Vec<PlayerId>> {
        self.game().end.as_ref().map(|f| f.winners.clone())
    }

    /// How the game is going: the match score (if there is one) and who starts.
    pub fn match_view(&self) -> MatchView {
        let n = self.game().players.len();
        let current = self.current_winners();
        MatchView {
            state: self
                .current_match
                .as_ref()
                .map(|e| e.state(n, current.as_deref())),
            first: self
                .current_match
                .as_ref()
                .and_then(|_| current.as_deref().and_then(|g| Match::next_first(n, g))),
            starter: self.starter(),
            deck_change: self.config.deck_change,
        }
    }

    /// Who starts the game opening now and why: in the first one,
    /// whoever was chosen on starting (if chosen); in the following ones of a
    /// match, whoever lost the previous one. `None`: the engine draws it.
    fn starter(&self) -> Option<Starter> {
        let n = self.game().players.len();
        match self.current_match.as_ref().and_then(|e| e.closed.last()) {
            Some(last) => Match::next_first(n, last).map(|player| Starter {
                player,
                reason: StartReason::Lost,
            }),
            None => self.config.first.map(|player| Starter {
                player,
                reason: StartReason::Chosen,
            }),
        }
    }

    /// The player forced to start the game opening now.
    pub(super) fn first(&self) -> Option<PlayerId> {
        self.starter().map(|e| e.player)
    }

    /// What has to hold to go on to the next game of the match: being who runs the game,
    /// there being a match and the game having already ended. Returns who won.
    fn between_games(&self) -> AppResult<Vec<PlayerId>> {
        // Over the network, whoever holds everyone's decks is the host.
        if matches!(self.net, Some(NetSession::Guest(_))) {
            return Err(rejection("guest"));
        }
        if self.current_match.is_none() {
            return Err(rejection("no_match"));
        }
        self.have_the_decks()?;
        self.current_winners()
            .ok_or_else(|| rejection("unfinished"))
    }

    /// A host that inherited the game does not have the others' decks (each one keeps their
    /// own): it cannot open another game.
    fn have_the_decks(&self) -> AppResult<()> {
        if self.decks.len() != self.game().players.len() {
            return Err(rejection("no_decks"));
        }
        Ok(())
    }

    /// Over the network, whoever plays from this screen only touches their own deck.
    fn require_mine(&self, player: PlayerId) -> AppResult<()> {
        if self.net.is_some() && player != self.me {
            return Err(rejection("not_yours"));
        }
        Ok(())
    }

    /// Whether `player` may change deck now: the game allows it, the current one has ended
    /// and there will be another (a decided match has none). Checked before preparing the new
    /// deck, so as not to make the person wait for nothing. A guest checks it with what the
    /// host told it; the host checks it again when the deck arrives.
    pub fn can_change_deck(&self, player: PlayerId) -> AppResult<()> {
        self.require_mine(player)?;
        if !self.config.deck_change {
            return Err(rejection("deck_change_off"));
        }
        if self.game().player(player).is_none() {
            return Err(rejection("missing"));
        }
        let Some(winners) = self.current_winners() else {
            return Err(rejection("unfinished"));
        };
        let n = self.game().players.len();
        if self
            .current_match
            .as_ref()
            .is_some_and(|e| e.state(n, Some(&winners)).finished)
        {
            return Err(rejection("match_over"));
        }
        Ok(())
    }

    /// `player` plays the next game with `deck` (already prepared). `from`: the deck and list
    /// it comes from in this app's library, to save the history under them (`None` when the
    /// host receives a guest's deck: it is not in its library).
    pub fn change_deck(
        &mut self,
        player: PlayerId,
        deck: TableDeck,
        from: Option<(String, Option<String>)>,
    ) -> AppResult<()> {
        self.can_change_deck(player)?;
        self.change_deck_of(player, deck, from)
    }

    /// The same, without looking at whose screen this is: the host uses it for the guest that
    /// sends its deck. Tells everyone.
    pub fn change_deck_of(
        &mut self,
        player: PlayerId,
        deck: TableDeck,
        from: Option<(String, Option<String>)>,
    ) -> AppResult<()> {
        if matches!(self.net, Some(NetSession::Guest(_))) {
            return Err(rejection("guest"));
        }
        if !self.config.deck_change {
            return Err(rejection("deck_change_off"));
        }
        self.have_the_decks()?;
        if self.current_winners().is_none() {
            return Err(rejection("unfinished"));
        }
        let i = usize::from(player.0);
        let (Some(slot), Some(seat)) = (self.decks.get_mut(i), self.config.players.get_mut(i))
        else {
            return Err(rejection("missing"));
        };
        let name = deck.name.clone();
        *slot = deck;
        if let Some((deck_id, list)) = from {
            seat.deck_id = deck_id;
            seat.list = list;
        }
        if let Some(NetSession::Host(a)) = &self.net {
            a.broadcast_deck_changed(player, &name);
        }
        self.deck_changed(player, name);
        Ok(())
    }

    /// Tells this screen that `player` changed deck (on the guest, when the host says so).
    pub fn deck_changed(&mut self, player: PlayerId, deck: String) {
        self.send_message(TableMessage::DeckChanged { player, deck });
    }

    /// Closes the current game, adds its result to the score and opens the
    /// next one with the decks as they are. Whoever lost starts.
    pub fn next_game(&mut self) -> AppResult<()> {
        let winners = self.between_games()?;
        let n = self.game().players.len();
        let finished = self
            .current_match
            .as_ref()
            .is_some_and(|e| e.state(n, Some(&winners)).finished);
        if finished {
            return Err(rejection("match_over"));
        }
        let first = Match::next_first(n, &winners);
        let p = game(&self.config, &self.decks, seed(), first)?;
        let done = self.log.replace(self.me, p, now_ms())?;
        // Up to here nothing has changed if something failed: now yes, the score.
        if let Some(e) = &mut self.current_match {
            e.close(winners);
        }
        // The guests keep the score on their own: it is sent to them before
        // the new game, so that when it arrives they already have it up to date.
        if let Some(NetSession::Host(a)) = &self.net {
            a.broadcast_match(self.current_match.clone(), self.config.first);
        }
        self.publish(done, None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::session::tests::{config, test_deck};
    use crate::table::session::TablePlayer;
    use table_engine::action::Action;
    use table_engine::model::{Outcome, WinMethod, Zone, ZoneRef};
    use table_engine::setup::{TableCard, TableSection};

    /// Two players in a best of three, with 60 cards each and changing deck allowed. Their
    /// decks still bring 3 sideboard cards, like those of a game saved by an earlier version.
    fn two_player_match() -> Session {
        let mut c = config();
        c.best_of = Some(3);
        c.deck_change = true;
        c.players.push(TablePlayer {
            deck_id: "d2".into(),
            name: "Rival".into(),
            color: "#2563eb".into(),
            list: None,
            team: None,
        });
        let with_sideboard = || {
            let mut m = test_deck();
            for i in 0..3 {
                let mut extra: TableCard = m.cards[i].clone();
                extra.deck_card = format!("banq{i}");
                extra.origin.deck_card = format!("banq{i}");
                extra.origin.name = format!("Del banquillo {i}");
                extra.section = TableSection::Sideboard;
                m.cards.push(extra);
            }
            m
        };
        let mut s = Session::create(c, vec![with_sideboard(), with_sideboard()]).unwrap();
        for j in 0..2 {
            s.action(Action::KeepHand { to_bottom: vec![] }, Some(PlayerId(j)))
                .unwrap();
        }
        s
    }

    fn wins(s: &mut Session, who: u8) {
        s.action(
            Action::Finish {
                outcome: Outcome {
                    winners: vec![PlayerId(who)],
                    how: WinMethod::Combat,
                    note: String::new(),
                },
            },
            None,
        )
        .unwrap();
    }

    fn in_play(s: &Session, j: u8) -> Vec<String> {
        let p = s.game();
        [Zone::Library, Zone::Hand]
            .into_iter()
            .flat_map(|z| p.zone(&ZoneRef::from(PlayerId(j), z)).to_vec())
            .map(|c| p.cards[&c].origin.deck_card.clone())
            .collect()
    }

    /// Another deck of 60 cards, with other ids.
    fn other_deck() -> TableDeck {
        let mut m = test_deck();
        m.name = "Otro".into();
        for c in &mut m.cards {
            c.deck_card = format!("otro-{}", c.deck_card);
            c.origin.deck_card = c.deck_card.clone();
        }
        m
    }

    #[test]
    fn unfinished_game_blocks_deck_change_and_next() {
        let mut s = two_player_match();
        assert_eq!(
            s.can_change_deck(PlayerId(0)).unwrap_err().params["reason"],
            "unfinished"
        );
        assert_eq!(
            s.change_deck(PlayerId(0), other_deck(), None)
                .unwrap_err()
                .params["reason"],
            "unfinished"
        );
        assert_eq!(s.next_game().unwrap_err().params["reason"], "unfinished");
    }

    #[test]
    fn the_sideboard_never_reaches_the_table() {
        let s = two_player_match();
        for j in 0..2 {
            assert_eq!(in_play(&s, j).len(), 60);
            assert!(!in_play(&s, j).iter().any(|c| c.starts_with("banq")));
            assert!(s
                .game()
                .zone(&ZoneRef::from(PlayerId(j), Zone::Sideboard))
                .is_empty());
        }
    }

    #[test]
    fn changing_deck_needs_the_game_to_allow_it() {
        let mut c = config();
        c.best_of = Some(3);
        c.players.push(TablePlayer {
            deck_id: "d2".into(),
            name: "Rival".into(),
            color: "#2563eb".into(),
            list: None,
            team: None,
        });
        let mut s = Session::create(c, vec![test_deck(), test_deck()]).unwrap();
        for j in 0..2 {
            s.action(Action::KeepHand { to_bottom: vec![] }, Some(PlayerId(j)))
                .unwrap();
        }
        wins(&mut s, 0);
        assert_eq!(
            s.change_deck(PlayerId(0), other_deck(), None)
                .unwrap_err()
                .params["reason"],
            "deck_change_off"
        );
    }

    #[test]
    fn another_game_comes_with_the_new_deck() {
        let mut c = config();
        c.deck_change = true;
        let mut s = Session::create(c, vec![test_deck()]).unwrap();
        s.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        wins(&mut s, 0);
        s.change_deck(
            PlayerId(0),
            other_deck(),
            Some(("d9".into(), Some("lista".into()))),
        )
        .unwrap();
        assert_eq!(s.config.players[0].deck_id, "d9");
        assert_eq!(s.config.players[0].list.as_deref(), Some("lista"));
        s.action(Action::Restart, None).unwrap();
        assert!(in_play(&s, 0).iter().all(|c| c.starts_with("otro-")));
    }

    #[test]
    fn a_single_game_has_no_match() {
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        assert!(s.match_view().state.is_none());
        assert_eq!(s.next_game().unwrap_err().params["reason"], "no_match");
    }

    #[test]
    fn best_of_three_ends_2_1_with_a_deck_change_in_second() {
        let mut s = two_player_match();
        assert_eq!(s.match_view().state.unwrap().score, vec![0, 0]);

        // Game 1: 0 wins. It already counts even if not closed.
        wins(&mut s, 0);
        let v = s.match_view();
        let e = v.state.clone().unwrap();
        assert_eq!(e.score, vec![1, 0]);
        assert!(!e.finished);
        // Whoever lost starts.
        assert_eq!(v.first, Some(PlayerId(1)));

        // 0 changes deck for the next game.
        s.change_deck(PlayerId(0), other_deck(), None).unwrap();

        s.next_game().unwrap();
        // Game 2 starts with the score, a new hand and the loser first.
        assert_eq!(s.match_view().state.unwrap().score, vec![1, 0]);
        assert!(s.game().end.is_none());
        assert_eq!(s.game().turn.active, PlayerId(1));
        assert_eq!(
            s.match_view().starter,
            Some(Starter {
                player: PlayerId(1),
                reason: StartReason::Lost
            })
        );
        let en = in_play(&s, 0);
        assert_eq!(en.len(), 60);
        assert!(en.iter().all(|c| c.starts_with("otro-")));
        // The other one touched nothing.
        assert!(!in_play(&s, 1).iter().any(|c| c.starts_with("otro-")));

        // Game 2: 1 wins (1–1) and game 3: 0 wins → 2–1.
        for j in 0..2 {
            s.action(Action::KeepHand { to_bottom: vec![] }, Some(PlayerId(j)))
                .unwrap();
        }
        wins(&mut s, 1);
        assert_eq!(s.match_view().state.unwrap().score, vec![1, 1]);
        s.next_game().unwrap();
        for j in 0..2 {
            s.action(Action::KeepHand { to_bottom: vec![] }, Some(PlayerId(j)))
                .unwrap();
        }
        wins(&mut s, 0);
        let end = s.match_view().state.unwrap();
        assert_eq!(end.score, vec![2, 1]);
        assert!(end.finished);
        assert_eq!(end.winners, vec![PlayerId(0)]);
        // And there is no other one.
        assert_eq!(s.next_game().unwrap_err().params["reason"], "match_over");
        // Nor a deck change for it.
        assert_eq!(
            s.can_change_deck(PlayerId(0)).unwrap_err().params["reason"],
            "match_over"
        );
    }

    #[test]
    fn undoing_finish_leaves_no_points() {
        let mut s = two_player_match();
        wins(&mut s, 0);
        assert_eq!(s.match_view().state.unwrap().score, vec![1, 0]);
        s.action(Action::Undo { until: None }, None).unwrap();
        assert!(s.game().end.is_none());
        assert_eq!(s.match_view().state.unwrap().score, vec![0, 0]);
    }

    #[test]
    fn score_is_saved_with_the_game() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = two_player_match();
        wins(&mut s, 0);
        s.next_game().unwrap();
        crate::table::saved_game::save(dir.path(), &s).unwrap();
        let g = crate::table::saved_game::read(dir.path()).unwrap().unwrap();
        let another = crate::table::saved_game::session(g).unwrap();
        assert_eq!(another.current_match, s.current_match);
        assert_eq!(another.match_view().state.unwrap().score, vec![1, 0]);
    }
}
