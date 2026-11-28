//! **The match in the session**: the "best of 1, 3 or 5" score, the
//! swapping of cards with the sideboard between games and moving on to the
//! next one. The counts are pure and live in `mesa::matches` (the engine);
//! here they are only joined to the session. They do not change the `Game` (so `Action` and
//! `Change` stay the same): the next one opens with the same replacement as
//! "Another game", but with the decks already changed and the score up to date.

use mesa::matches::{swap, Match, MatchState};
use mesa::setup::TableSection;
use mesa::PlayerId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::session::{game, now_ms, seed, NetSession, Session};
use crate::error::{AppError, AppResult, ErrorCode};

/// A card of the deck or sideboard, for the swap dialog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SideboardCard {
    /// The card's id in the deck (what is sent to swap it).
    pub id: String,
    #[serde(rename = "nombre")]
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SideboardView {
    #[serde(rename = "mazo")]
    pub deck: Vec<SideboardCard>,
    #[serde(rename = "banquillo")]
    pub sideboard: Vec<SideboardCard>,
}

/// Why whoever starts the current game starts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StartReason {
    /// Chosen when setting up the game.
    #[serde(rename = "elegido")]
    Chosen,
    /// Lost the previous game of the match.
    #[serde(rename = "perdio")]
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Starter {
    #[serde(rename = "jugador")]
    pub player: PlayerId,
    #[serde(rename = "porque")]
    pub reason: StartReason,
}

/// What the screen needs to know about how the game starts and goes.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MatchView {
    /// The score; `None` if a single game is being played.
    #[ts(optional)]
    #[serde(rename = "estado")]
    pub state: Option<MatchState>,
    /// Who starts the next one (the one who lost), if known.
    #[ts(optional)]
    #[serde(rename = "primero")]
    pub first: Option<PlayerId>,
    /// Who starts the current game and why (`None`: it was drawn).
    #[ts(optional)]
    #[serde(rename = "empieza")]
    pub starter: Option<Starter>,
}

fn rejection(reason: &str) -> AppError {
    AppError::new(ErrorCode::Rejected).with("motivo", reason)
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

    /// What has to hold to touch the sideboard or go on: being who
    /// runs the game, there being a match and the game having already
    /// ended. Returns who won.
    fn between_games(&self) -> AppResult<Vec<PlayerId>> {
        // Over the network, whoever holds everyone's decks is the host; the
        // guest swaps its own through the host (`sideboard_of`).
        if matches!(self.net, Some(NetSession::Guest(_))) {
            return Err(rejection("invitado"));
        }
        if self.current_match.is_none() {
            return Err(rejection("sin_encuentro"));
        }
        // A host that inherited the game does not have the others' decks
        // (each one keeps their own): it cannot open the next one.
        if self.decks.len() != self.game().players.len() {
            return Err(rejection("sin_mazos"));
        }
        self.current_winners()
            .ok_or_else(|| rejection("sin_terminar"))
    }

    /// Over the network, whoever plays from this screen only touches their own deck.
    fn require_mine(&self, player: PlayerId) -> AppResult<()> {
        if self.net.is_some() && player != self.me {
            return Err(rejection("ajeno"));
        }
        Ok(())
    }

    /// A player's deck and sideboard, to choose what to swap.
    pub fn sideboard(&self, player: PlayerId) -> AppResult<SideboardView> {
        self.require_mine(player)?;
        self.sideboard_of(player)
    }

    /// The same, without looking at whose screen this is: the host uses it
    /// for the guest that asks.
    pub fn sideboard_of(&self, player: PlayerId) -> AppResult<SideboardView> {
        self.between_games()?;
        let deck = self
            .decks
            .get(usize::from(player.0))
            .ok_or_else(|| rejection("no_existe"))?;
        let from = |s: TableSection| {
            let mut v: Vec<SideboardCard> = deck
                .cards
                .iter()
                .filter(|c| c.section == s)
                .map(|c| SideboardCard {
                    id: c.deck_card.clone(),
                    name: c.origin.name.clone(),
                })
                .collect();
            v.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
            v
        };
        Ok(SideboardView {
            deck: from(TableSection::Deck),
            sideboard: from(TableSection::Sideboard),
        })
    }

    /// Swaps cards between a player's deck and sideboard for the
    /// next game (the deck size does not change).
    pub fn swap_sideboard(
        &mut self,
        player: PlayerId,
        leaves: Vec<String>,
        enters: Vec<String>,
    ) -> AppResult<()> {
        self.require_mine(player)?;
        self.swap_sideboard_of(player, leaves, enters)
    }

    /// The same, without looking at whose screen this is (see `sideboard_of`).
    pub fn swap_sideboard_of(
        &mut self,
        player: PlayerId,
        leaves: Vec<String>,
        enters: Vec<String>,
    ) -> AppResult<()> {
        self.between_games()?;
        let deck = self
            .decks
            .get_mut(usize::from(player.0))
            .ok_or_else(|| rejection("no_existe"))?;
        swap(deck, &leaves, &enters).map_err(|e| rejection("cambio").with("detalle", e.to_string()))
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
            return Err(rejection("encuentro_terminado"));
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
    use mesa::action::Action;
    use mesa::model::{Outcome, WinMethod, Zone, ZoneRef};
    use mesa::setup::TableCard;

    /// Two players in a best of three, with 60 cards and 3 sideboard ones each.
    fn two_player_match() -> Session {
        let mut c = config();
        c.best_of = Some(3);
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

    #[test]
    fn unfinished_game_blocks_sideboard_and_next() {
        let mut s = two_player_match();
        assert_eq!(
            s.sideboard(PlayerId(0)).unwrap_err().params["motivo"],
            "sin_terminar"
        );
        assert_eq!(s.next_game().unwrap_err().params["motivo"], "sin_terminar");
    }

    #[test]
    fn a_single_game_has_no_match() {
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        assert!(s.match_view().state.is_none());
        assert_eq!(s.next_game().unwrap_err().params["motivo"], "sin_encuentro");
    }

    #[test]
    fn best_of_three_ends_2_1_with_swaps_in_second() {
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

        // 0 swaps two deck cards for two sideboard ones.
        let b = s.sideboard(PlayerId(0)).unwrap();
        assert_eq!((b.deck.len(), b.sideboard.len()), (60, 3));
        let leaves: Vec<String> = b.deck.iter().take(2).map(|c| c.id.clone()).collect();
        let enters: Vec<String> = b.sideboard.iter().take(2).map(|c| c.id.clone()).collect();
        s.swap_sideboard(PlayerId(0), leaves.clone(), enters.clone())
            .unwrap();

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
        for id in &enters {
            assert!(en.contains(id), "{id} should be in the library");
        }
        for id in &leaves {
            assert!(!en.contains(id), "{id} should have left");
        }
        // The other one touched nothing.
        assert!(!in_play(&s, 1).iter().any(|c| c.starts_with("banq")));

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
        assert_eq!(
            s.next_game().unwrap_err().params["motivo"],
            "encuentro_terminado"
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
    fn a_mismatched_swap_changes_nothing() {
        let mut s = two_player_match();
        wins(&mut s, 0);
        let before = s.sideboard(PlayerId(0)).unwrap();
        let e = s
            .swap_sideboard(
                PlayerId(0),
                vec![before.deck[0].id.clone()],
                vec![before.deck[1].id.clone()],
            )
            .unwrap_err();
        assert_eq!(e.params["motivo"], "cambio");
        assert_eq!(s.sideboard(PlayerId(0)).unwrap(), before);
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
