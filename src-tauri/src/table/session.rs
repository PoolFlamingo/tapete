//! **The game session**: the app's live game, with its local host.
//!
//! The session keeps the engine log (`table_engine::log::Log`), the generator
//! seeded with system entropy and the channel through which the screen
//! receives the view and its patches (`tauri::ipc::Channel`, in order). Each
//! intent is resolved, applied and recorded on the spot (they are
//! milliseconds); Phase E puts the network transport in front without touching
//! this.

use serde::{Deserialize, Serialize};
use table_engine::action::{Action, Event, Intent};
use table_engine::format::{Format, Options, Variants};
use table_engine::matches::Match;
use table_engine::model::{Game, ImageRef, Team};
use table_engine::setup::{initialize, Config, NewPlayer, TableDeck};
use table_engine::sparring::Intensity;
use table_engine::view::{patch, view, TableView, ViewPatch};
use table_engine::{Change, Log, PlayerId, Rejection, Rng, TeamId, UndoMode, Viewer};
use tauri::ipc::Channel;
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};

/// A player of the game being started.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TablePlayer {
    pub deck_id: String,
    #[serde(alias = "nombre")]
    pub name: String,
    /// CSS color.
    pub color: String,
    /// The deck's game list (its id), if only a part is played.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "lista")]
    pub list: Option<String>,
    /// Their team (from those in `TableConfig.teams`), if playing in teams.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "equipo")]
    pub team: Option<TeamId>,
}

/// What the screen chooses on starting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableConfig {
    #[serde(alias = "jugadores")]
    pub players: Vec<TablePlayer>,
    #[serde(alias = "formato")]
    pub format: Format,
    #[serde(alias = "variantes")]
    pub variants: Variants,
    /// `None`: the format's factory ones.
    #[serde(alias = "opciones")]
    pub options: Option<Options>,
    #[serde(alias = "intensidad")]
    pub intensity: Intensity,
    /// The game's teams (Phase G); the 2HG ones are set up by the engine itself.
    #[serde(default)]
    #[serde(alias = "equipos")]
    pub teams: Vec<Team>,
    /// "Best of" 1, 3 or 5 games (Phase G); `None`, a single game. There is no sideboard
    /// between them (Pablo, 2026-12-09): see `deck_change`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "alMejorDe")]
    pub best_of: Option<u8>,
    /// Who starts the first game (by seat); `None`, it is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "primero")]
    pub first: Option<PlayerId>,
    /// The extra imagined rivals in solo play, apart from the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(alias = "fantasmasExtra")]
    pub extra_ghosts: Option<u8>,
    /// Whether a player may change deck or list between games (the next one of a match or
    /// "Another game"); the others are told (`TableMessage::DeckChanged`). Chosen when the
    /// game is created; off by default.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub deck_change: bool,
    /// Whether experimental and unidentified cards are played (`table/unidentified.rs`): the ones
    /// written by hand, the ones the decks' lists name and were not found, with only their name,
    /// and the unlinked images as cards that may be anything. Chosen when the game is created; off by default.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub unidentified: bool,
}

/// What reaches the screen through the table channel.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum TableMessage {
    /// The whole view (on subscribing, on undoing, on restarting), with the
    /// log that still counts (the last `LOG_IN_VIEW`): that way the
    /// screen stops showing what was undone and the previous game's things.
    View {
        view: Box<TableView>,
        log: Vec<Event>,
        /// It comes from starting another game ("Another game", the next one of a
        /// match) and not from undoing: the screen shows who starts.
        #[serde(rename = "isNew")]
        is_new: bool,
    },
    /// What changed with an event, and the event (for the log).
    Patch {
        patch: Box<ViewPatch>,
        event: Box<Event>,
    },
    /// The game has been closed.
    Closed,
    /// Over the network: the host did not carry out an intent of this screen (it arrives
    /// later, not as a response to `table_action`).
    Rejection { reason: String },
    /// `player` will play the next game with another deck or list (`deck`, its name).
    DeckChanged { player: PlayerId, deck: String },
}

/// The session's role in a networked game.
pub enum NetSession {
    /// This app acts as host: it distributes each event to the others.
    Host(std::sync::Arc<crate::net::host::Host>),
    /// This app is a guest: it sends its intents to the host and applies
    /// the events that reach it.
    Guest(crate::net::guest::Guest),
}

/// What happened with an event arriving from the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Received {
    Applied,
    /// Already had it (repeated) or it is from an old epoch: dropped.
    Discarded,
    /// One before is missing: they have to be requested from this `seq`.
    Gap(u64),
    /// It does not fit the copy (or the fingerprint does not match): the
    /// whole game has to be requested.
    OutOfSync,
}

impl From<Rejection> for AppError {
    fn from(r: Rejection) -> Self {
        // The screen translates the serialized name, not the Rust identifier.
        let reason = serde_json::to_value(r).ok();
        let reason = reason.as_ref().and_then(|v| v.as_str()).unwrap_or_default();
        AppError::new(ErrorCode::Rejected).with("reason", reason)
    }
}

/// How many log events go with the whole view (those the screen
/// keeps, `MAX_LOG` in `table-store.ts`).
const LOG_IN_VIEW: usize = 500;

/// A seed from system entropy.
pub fn seed() -> u64 {
    let mut b = [0u8; 8];
    if getrandom::fill(&mut b).is_err() {
        // Without entropy (does not happen in practice): the clock.
        return crate::store::now_ms() as u64;
    }
    u64::from_le_bytes(b)
}

pub fn now_ms() -> u64 {
    crate::store::now_ms().max(0) as u64
}

pub struct Session {
    pub config: TableConfig,
    /// The prepared decks, to restart with the same list.
    pub decks: Vec<TableDeck>,
    pub log: Log,
    random: Rng,
    channel: Option<Channel<TableMessage>>,
    /// Who is watching on this screen.
    pub me: PlayerId,
    /// Events since the last save.
    pub unsaved: u32,
    /// When it was last saved (clock ms), so as not to leave
    /// plays unsaved for long even if they are few.
    pub saved_ms: u64,
    /// Over the network, this app's role; `None`, solo.
    pub net: Option<NetSession>,
    /// The score if playing best of several (`table/matches.rs`).
    pub current_match: Option<Match>,
    /// Whether a game's replay is being watched (`table/replay.rs`).
    pub replay: Option<super::replay::Replay>,
}

/// The deck as it goes into a game: without the sideboard (Pablo, 2026-12-09: what is played
/// is the list). New decks no longer bring one (`table_engine::setup::table_sections`); the
/// decks of a game saved by an earlier version may. And without its unidentified cards, unless
/// the game plays them.
pub fn playable(deck: &TableDeck, unidentified: bool) -> TableDeck {
    let mut d = deck.clone();
    d.cards
        .retain(|c| c.section != table_engine::setup::TableSection::Sideboard);
    super::unidentified::settle(&mut d, unidentified);
    d
}

/// The engine game for this configuration.
pub(super) fn game(
    config: &TableConfig,
    decks: &[TableDeck],
    seed: u64,
    first: Option<PlayerId>,
) -> AppResult<Game> {
    if config.players.len() != decks.len() {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    let options = config.options.clone().unwrap_or_else(|| {
        Options::factory_default(config.format, &config.variants, config.players.len())
    });
    let cfg = Config {
        extra_ghosts: config.extra_ghosts,
        format: config.format,
        variants: config.variants.clone(),
        options,
        players: config
            .players
            .iter()
            .zip(decks)
            .map(|(j, m)| NewPlayer {
                name: j.name.clone(),
                color: j.color.clone(),
                team: j.team,
                player_deck: playable(m, config.unidentified),
            })
            .collect(),
        teams: config.teams.clone(),
        first,
    };
    let id = format!("{seed:016x}");
    let mut p = initialize(id, cfg, seed, now_ms())?;
    p.sparring.intensity = config.intensity;
    Ok(p)
}

impl Session {
    pub fn create(config: TableConfig, decks: Vec<TableDeck>) -> AppResult<Session> {
        let s = seed();
        let p = game(&config, &decks, s, config.first)?;
        Ok(Session::with_log(
            config,
            decks,
            Log::new_card(p, UndoMode::Unlimited),
        ))
    }

    /// A session with an already made log (the saved game).
    pub fn with_log(config: TableConfig, decks: Vec<TableDeck>, log: Log) -> Session {
        let current_match = config.best_of.and_then(|n| Match::new_card(n).ok());
        Session {
            current_match,
            config,
            decks,
            log,
            random: Rng::new(seed()),
            channel: None,
            me: PlayerId(0),
            unsaved: 0,
            saved_ms: now_ms(),
            net: None,
            replay: None,
        }
    }

    /// The networked game the host starts (this app is player 0).
    /// Undo, only one's own last action and if nobody has done anything after.
    pub fn online(
        config: TableConfig,
        decks: Vec<TableDeck>,
        host: std::sync::Arc<crate::net::host::Host>,
    ) -> AppResult<Session> {
        let p = game(&config, &decks, seed(), config.first)?;
        let mut s = Session::with_log(config, decks, Log::new_card(p, UndoMode::OwnLast));
        s.net = Some(NetSession::Host(host));
        Ok(s)
    }

    /// The game a guest receives (or the new host, after migrating).
    pub fn as_guest(game: Game, me: PlayerId, inv: crate::net::guest::Guest) -> Session {
        let config = TableConfig {
            extra_ghosts: None,
            // The others' deck is not known; one's own, the chosen one
            // (to save it in its history).
            players: game
                .players
                .iter()
                .map(|j| {
                    let mine = (j.id == me).then(crate::net::my_deck).flatten();
                    TablePlayer {
                        deck_id: mine.as_ref().map(|d| d.deck_id.clone()).unwrap_or_default(),
                        name: j.name.clone(),
                        color: j.color.clone(),
                        list: mine.and_then(|d| d.list),
                        team: j.team,
                    }
                })
                .collect(),
            format: game.format,
            variants: game.variants.clone(),
            options: Some(game.options.clone()),
            intensity: Intensity::Off,
            teams: game.teams.clone(),
            best_of: None,
            deck_change: false,
            unidentified: false,
            first: None,
        };
        let mut s = Session::with_log(config, Vec::new(), Log::new_card(game, UndoMode::OwnLast));
        s.me = me;
        s.net = Some(NetSession::Guest(inv));
        s
    }

    /// Whether the game is saved to disk (the guest's is held by the host).
    pub fn savable(&self) -> bool {
        self.replay.is_none() && !matches!(self.net, Some(NetSession::Guest(_)))
    }

    pub fn host(&self) -> Option<&std::sync::Arc<crate::net::host::Host>> {
        match &self.net {
            Some(NetSession::Host(a)) => Some(a),
            _ => None,
        }
    }

    /// The real game, the current one, even if the replay is being watched
    /// in place. It is the one that goes to the network, is saved and decides.
    pub fn game(&self) -> &Game {
        self.log.game()
    }

    /// The game that is seen: the current one or, in a replay, that of the point
    /// being watched. 🛑 Only for the screen: nothing of the network or of what
    /// is saved comes out of here (a returning guest would receive the past).
    pub fn on_screen(&self) -> &Game {
        match &self.replay {
            Some(r) => &r.point,
            None => self.log.game(),
        }
    }

    pub fn viewer(&self) -> Viewer {
        match &self.replay {
            Some(r) => r.as_player.map_or(Viewer::Everything, Viewer::Player),
            None => Viewer::Player(self.me),
        }
    }

    pub fn view(&self) -> TableView {
        view(self.on_screen(), self.viewer())
    }

    pub(super) fn send_message(&self, m: TableMessage) {
        if let Some(c) = &self.channel {
            if let Err(e) = c.send(m) {
                tracing::warn!(error = %e, "could not send to the table");
            }
        }
    }

    /// The screen subscribes: it receives the whole view and, from then on, the
    /// patches.
    /// The whole view with the in-effect log.
    pub(super) fn view_message(&self) -> TableMessage {
        let mut in_effect = self.log.in_effect();
        if let Some(r) = &self.replay {
            in_effect.truncate(r.pos as usize);
        }
        let from = in_effect.len().saturating_sub(LOG_IN_VIEW);
        TableMessage::View {
            view: Box::new(self.view()),
            log: in_effect[from..].iter().map(|e| (*e).clone()).collect(),
            is_new: false,
        }
    }

    /// The whole view after a `Change::Restore`: with nothing undone, it is another game.
    fn message_after_restore(&self, undone: Option<u64>) -> TableMessage {
        match self.view_message() {
            TableMessage::View { view, log, .. } => TableMessage::View {
                view,
                log,
                is_new: undone.is_none(),
            },
            other => other,
        }
    }

    /// Keeps the screen's channel (to pass it to another session of
    /// the same game: the former host that carries on as guest, Phase K).
    pub fn take_channel(&mut self) -> Option<Channel<TableMessage>> {
        self.channel.take()
    }

    pub fn subscribe(&mut self, channel: Channel<TableMessage>) {
        self.channel = Some(channel);
        self.send_message(self.view_message());
    }

    pub fn close(&mut self) {
        self.send_message(TableMessage::Closed);
        self.channel = None;
    }

    /// An action from the screen. `as_player`: in the name of another player of this
    /// local session (local game of several, Phase G).
    pub fn action(&mut self, action: Action, as_player: Option<PlayerId>) -> AppResult<()> {
        // Watching the replay in place, the screen only talks (the chat).
        if self.replay.is_some() && !action.is_communication() {
            return Err(AppError::new(ErrorCode::Rejected).with("reason", "replay"));
        }
        // The guest applies nothing: it asks the host (without predicting,
        // decision D-E2 of the plan) and waits for the event.
        if let Some(NetSession::Guest(inv)) = &mut self.net {
            return inv.send(action);
        }
        // Acting in another's name only makes sense in a local game
        // (whoever commands the laptop); over the network each one is who they are.
        if self.net.is_some() && as_player.is_some_and(|c| c != self.me) {
            return Err(AppError::new(ErrorCode::Rejected).with("reason", "as_other"));
        }
        let actor = as_player.unwrap_or(self.me);
        self.perform(actor, action, None, false)
    }

    /// Switches to watching (and playing) as another player of the local game: the
    /// view is recomputed with what that player can see, their hand
    /// included, and sent whole. Over the network it cannot be done.
    pub fn switch_me(&mut self, player: PlayerId) -> AppResult<()> {
        if self.net.is_some() {
            return Err(AppError::new(ErrorCode::Rejected).with("reason", "online"));
        }
        if self.game().player(player).is_none() {
            return Err(AppError::new(ErrorCode::Rejected).with("reason", "missing"));
        }
        if player != self.me {
            self.me = player;
            self.send_message(self.view_message());
        }
        Ok(())
    }

    /// An intent from a remote player (on the host). `id` is theirs,
    /// to confirm it to them with the event.
    pub fn remote_action(&mut self, player: PlayerId, id: u64, action: Action) -> AppResult<()> {
        self.perform(player, action, Some((player, id)), false)
    }

    /// The host does something in another player's name: considering them eliminated
    /// on kicking them or keeping their hand if they left during the mulligan
    /// (G8). Only valid on the host of a networked game. The pause does not stop it.
    pub fn act_for(&mut self, actor: PlayerId, action: Action) -> AppResult<()> {
        if !matches!(self.net, Some(NetSession::Host(_))) {
            return Err(AppError::new(ErrorCode::Rejected).with("reason", "not_host"));
        }
        self.perform(actor, action, None, true)
    }

    fn perform(
        &mut self,
        actor: PlayerId,
        action: Action,
        origin: Option<(PlayerId, u64)>,
        even_paused: bool,
    ) -> AppResult<()> {
        // What the others ask goes on even if the host is watching the
        // replay (an "undo" of a `Finish` by mistake, the chat…): only
        // its screen stays in the past (`action`).
        // A host without the majority of players does not play (Phase K): those
        // missing could be carrying on the game with someone else.
        if let Some(NetSession::Host(a)) = &self.net {
            if !a.is_active() {
                return Err(AppError::new(ErrorCode::Rejected).with("reason", "no_majority"));
            }
        }
        // Starting another or ending everyone's is decided by the host (the bar
        // only offers it to the host); a guest's is not done.
        if origin.is_some() && matches!(action, Action::Restart | Action::Finish { .. }) {
            return Err(AppError::new(ErrorCode::Rejected).with("reason", "NotPermitted"));
        }
        let now = now_ms();
        // The ghost looks at the game before and after (only if it is
        // on: the copy is not free).
        let before =
            (self.game().sparring.intensity != Intensity::Off).then(|| self.game().clone());
        let new_playmat = match &action {
            Action::ChangePlaymat { playmat } => Some(playmat.clone()),
            _ => None,
        };
        let done = if action == Action::Restart {
            let first = self.first();
            let p = game(&self.config, &self.decks, seed(), first)?;
            self.log.replace(actor, p, now)?
        } else {
            let intent = Intent { actor, action };
            if even_paused {
                self.log
                    .process_even_paused(&intent, &mut self.random, now)?
            } else {
                self.log.process(&intent, &mut self.random, now)?
            }
        };
        let reaction = before.and_then(|a| {
            table_engine::sparring::react(&a, self.log.game(), &done.event, &mut self.random)
        });
        // The new playmat stays in "Another game" and in the next one of the
        // match: the new game comes from the decks.
        if let Some(playmat) = new_playmat {
            if let Some(i) = self.game().players.iter().position(|j| j.id == actor) {
                if let Some(m) = self.decks.get_mut(i) {
                    m.playmat = playmat;
                }
            }
        }
        self.publish(done, origin);
        // The reaction, as one more table event right behind.
        if let Some(reaction) = reaction {
            let h = self.log.from_table(Change::Sparring { reaction }, now)?;
            self.publish(h, None);
        }
        Ok(())
    }

    /// The playmat whoever plays here now has in the game.
    pub fn my_playmat(&self) -> Option<&ImageRef> {
        self.game().player(self.me).and_then(|j| j.playmat.as_ref())
    }

    /// On the guest: an event from the host, in `seq` order.
    pub fn receive(&mut self, ev: Event, fingerprint: Option<&str>) -> Received {
        let last = self.game().seq;
        if ev.seq <= last {
            return Received::Discarded;
        }
        if ev.seq > last + 1 {
            return Received::Gap(last + 1);
        }
        let Ok(touched) = self.log.receive(ev.clone()) else {
            return Received::OutOfSync;
        };
        if fingerprint.is_some_and(|h| h != table_engine::fingerprint(self.game())) {
            tracing::warn!(seq = ev.seq, "the game does not match the host's");
            return Received::OutOfSync;
        }
        self.publish(table_engine::log::Done { event: ev, touched }, None);
        Received::Applied
    }

    /// On the guest: the whole game (on returning or if it got out of sync).
    pub fn receive_game(&mut self, game: Game, me: PlayerId) {
        self.log = Log::new_card(game, UndoMode::OwnLast);
        self.me = me;
        // An open replay pointed at the previous log: it is rebuilt over
        // the new one, at its last point.
        if let Some(r) = self.replay.take() {
            if self.enter_replay(r.from_history).is_ok() {
                return;
            }
        }
        self.send_message(self.view_message());
    }

    /// On the guest: the host did not carry out intent `id`.
    pub fn refused(&mut self, id: Option<u64>, reason: String) {
        if let (Some(NetSession::Guest(inv)), Some(id)) = (&mut self.net, id) {
            inv.confirmed(id);
        }
        self.send_message(TableMessage::Rejection { reason });
    }

    /// On the guest: the event confirming intent `id`.
    pub fn confirmed(&mut self, id: u64) {
        if let Some(NetSession::Guest(inv)) = &mut self.net {
            inv.confirmed(id);
        }
    }

    /// Records a done event, sends it to the screen and, on the host,
    /// to the others (`origin`: which remote intent it comes from).
    pub(super) fn publish(
        &mut self,
        done: table_engine::log::Done,
        origin: Option<(PlayerId, u64)>,
    ) {
        if let Some(NetSession::Host(a)) = &self.net {
            a.distribute(self.log.game(), &done, origin);
        }
        self.unsaved += 1;
        // When the game ends, into the history (H2).
        if matches!(
            &done.event.change,
            Change::Action {
                action: Action::Finish { .. },
                ..
            }
        ) {
            if let Some(n) = super::history::from_session(self) {
                super::history::notify(n);
            }
        }
        // While replaying, the screen sees another moment: the new stuff waits, but
        // the timeline grows with what arrives.
        if self.replay.is_some() {
            self.refresh_replay();
            return;
        }
        if let Change::Restore { undone, .. } = &done.event.change {
            self.send_message(self.message_after_restore(*undone));
        } else {
            let pa = patch(self.game(), &done.touched, self.viewer());
            self.send_message(TableMessage::Patch {
                patch: Box::new(pa),
                event: Box::new(done.event),
            });
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use table_engine::model::{CardInfo, CardOrigin, ImageRef};
    use table_engine::setup::{TableCard, TableSection};

    pub fn test_deck() -> TableDeck {
        let card = |i: usize, kind: &str| TableCard {
            deck_card: format!("c{i}"),
            section: TableSection::Deck,
            origin: CardOrigin {
                deck_card: format!("c{i}"),
                name: format!("Carta {i}"),
                faces: vec![ImageRef::Generic],
                back: ImageRef::Generic,
                scryfall_id: None,
                info: CardInfo {
                    kind: Some(kind.into()),
                    is_land: kind.contains("Land"),
                    ..CardInfo::default()
                },
            },
        };
        TableDeck {
            name: "Prueba".into(),
            cards: (0..60)
                .map(|i| card(i, if i % 3 == 0 { "Land" } else { "Creature" }))
                .collect(),
            playmat: None,
            back: ImageRef::Generic,
        }
    }

    pub fn config() -> TableConfig {
        TableConfig {
            extra_ghosts: None,
            players: vec![TablePlayer {
                deck_id: "d".into(),
                name: "Yo".into(),
                color: "#e11d48".into(),
                list: None,
                team: None,
            }],
            format: Format::Constructed,
            variants: Variants::default(),
            options: None,
            intensity: Intensity::Off,
            teams: Vec::new(),
            best_of: None,
            deck_change: false,
            unidentified: false,
            first: None,
        }
    }

    #[test]
    fn fifty_actions_give_same_view_through_patches() {
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        s.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        // The screen's view on subscribing, and the patches that would be
        // arriving through the channel.
        let mut v = s.view();
        let mut random = Rng::new(5);
        let mut done_count = 0;
        while done_count < 50 {
            let action = match random.below(4) {
                0 => Action::Draw { n: 1 },
                1 => Action::Mill { n: 1 },
                2 => Action::PassTurn,
                _ => Action::Life {
                    player: PlayerId(0),
                    delta: -1,
                },
            };
            let before = s.log.events.len();
            if s.action(action, None).is_ok() {
                done_count += 1;
                let ev = s.log.events[before].clone();
                let mut p = s.log.within(ev.seq - 1).unwrap();
                let t = table_engine::apply(&mut p, &ev).unwrap();
                table_engine::view::apply_patch(&mut v, &patch(s.game(), &t, s.viewer()));
            }
        }
        assert_eq!(v, s.view());
    }

    /// With a game open the app is busy: the update
    /// (`update_install`) returns `Busy` and does not restart mid-game.
    #[test]
    fn app_is_busy_with_a_game() {
        let dir = tempfile::tempdir().unwrap();
        let st = crate::state::AppState::open(crate::state::Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        assert!(!st.is_busy());
        *st.table.lock().unwrap() = Some(Session::create(config(), vec![test_deck()]).unwrap());
        assert!(st.is_busy());
    }

    #[test]
    fn a_rejection_arrives_as_error_with_reason() {
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        let e = s.action(Action::PassTurn, None).unwrap_err();
        assert_eq!(e.code, ErrorCode::Rejected);
        assert_eq!(e.params["reason"], "NotAllowed");
    }

    /// With "Ruthless", playing creatures in round 6 ends up bringing a
    /// reaction; "Resolve it" removes the card and undoing gives it back.
    #[test]
    fn ghost_reacts_and_undo_restores_everything() {
        use table_engine::action::{Destination, DestinationZone, Position};
        use table_engine::model::{Pos, Zone, ZoneRef};
        use table_engine::sparring::{Decision, ReactionKind};
        let mut c = config();
        c.intensity = Intensity::Ruthless;
        let mut s = Session::create(c, vec![test_deck()]).unwrap();
        s.random = Rng::new(42);
        s.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        for _ in 0..5 {
            s.action(Action::PassTurn, None).unwrap();
        }
        assert_eq!(s.game().turn.round, 6);
        let me = s.me;
        let battlefield = ZoneRef::from(me, Zone::Battlefield);
        let library = ZoneRef::from(me, Zone::Library);
        for _ in 0..30 {
            // A creature from the library, straight onto the battlefield.
            let Some(id) = s
                .game()
                .zone(&library)
                .iter()
                .copied()
                .find(|c| s.game().cards[c].origin.info.kind.as_deref() == Some("Creature"))
            else {
                break;
            };
            s.action(
                Action::Move {
                    cards: vec![id],
                    to: Destination {
                        zone: DestinationZone::Owned(Zone::Battlefield),
                        player: Some(me),
                        position: Position::OnBattlefield(Pos::is_new(5_000, 5_000)),
                    },
                    how: None,
                },
                None,
            )
            .unwrap();
            let Some(r) = s.game().sparring.reactions.last().cloned() else {
                continue;
            };
            // It arrived as a table event, right behind.
            let last = s.log.events.last().unwrap();
            assert_eq!(last.actor, table_engine::action::Actor::Table);
            assert_eq!(last.seq, r.reaction.id);
            let before = s.game().clone();
            let choice = (r.reaction.kind == ReactionKind::Sacrifice).then_some(id);
            s.action(
                Action::DecideSparring {
                    reaction: r.reaction.id,
                    decision: Decision::Accept,
                    choice,
                },
                None,
            )
            .unwrap();
            let removed = r.reaction.target.first().copied().unwrap_or(id);
            if r.reaction.kind != ReactionKind::Wipe {
                assert!(!s.game().zone(&battlefield).contains(&removed));
            }
            // Undoing the decision gives everything back.
            s.action(Action::Undo { until: None }, None).unwrap();
            assert_eq!(s.game().cards, before.cards);
            assert_eq!(s.game().zones, before.zones);
            return;
        }
        panic!("the ghost did not react");
    }

    /// Two players on the same team (local game of Phase G).
    fn local_two_players() -> Session {
        let mut c = config();
        c.players.push(TablePlayer {
            deck_id: "d2".into(),
            name: "Rival".into(),
            color: "#2563eb".into(),
            list: None,
            team: None,
        });
        Session::create(c, vec![test_deck(), test_deck()]).unwrap()
    }

    fn visible_hand(s: &Session, from: u8) -> Option<Vec<table_engine::CardId>> {
        let z = table_engine::model::ZoneRef::from(PlayerId(from), table_engine::model::Zone::Hand);
        s.view()
            .zones
            .into_iter()
            .find(|v| v.zone == z)
            .and_then(|v| v.cards)
    }

    #[test]
    fn local_view_as_other_shows_their_hand_only() {
        let mut s = local_two_players();
        assert!(visible_hand(&s, 0).is_some_and(|m| m.len() == 7));
        assert!(visible_hand(&s, 1).is_none());
        s.switch_me(PlayerId(1)).unwrap();
        assert_eq!(s.view().me, Some(PlayerId(1)));
        assert!(visible_hand(&s, 1).is_some_and(|m| m.len() == 7));
        assert!(visible_hand(&s, 0).is_none());
        // A player that does not exist changes nothing.
        assert!(s.switch_me(PlayerId(7)).is_err());
        assert_eq!(s.me, PlayerId(1));
        // And the actions go out in the name of whoever is watching.
        s.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        assert!(s
            .game()
            .mulligan
            .as_ref()
            .is_some_and(|m| m.decided == vec![PlayerId(1)]));
    }

    #[test]
    fn online_cannot_view_or_act_as_another() {
        let mut s = local_two_players();
        s.net = Some(NetSession::Host(crate::net::host::Host::create(
            "A".into(),
            "s".into(),
        )));
        let e = s.switch_me(PlayerId(1)).unwrap_err();
        assert_eq!(e.code, ErrorCode::Rejected);
        let e = s
            .action(Action::KeepHand { to_bottom: vec![] }, Some(PlayerId(1)))
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::Rejected);
    }

    #[test]
    fn restart_begins_again_with_same_list() {
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        s.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        s.action(Action::Restart, None).unwrap();
        assert!(s.game().mulligan.is_some());
        assert_eq!(s.game().cards.len(), 60);
    }

    #[test]
    fn screen_tells_new_game_from_undo() {
        use std::sync::{Arc, Mutex};
        use tauri::ipc::{Channel, InvokeResponseBody};
        let new_flags: Arc<Mutex<Vec<bool>>> = Arc::default();
        let record = new_flags.clone();
        let channel = Channel::new(move |body| {
            if let InvokeResponseBody::Json(text) = body {
                let m: serde_json::Value = serde_json::from_str(&text).unwrap();
                if m["type"] == "view" {
                    record.lock().unwrap().push(m["isNew"].as_bool().unwrap());
                }
            }
            Ok(())
        });
        let mut s = local_two_players();
        s.subscribe(channel);
        s.action(Action::Mulligan, None).unwrap();
        s.action(Action::Undo { until: None }, None).unwrap();
        s.action(Action::Restart, None).unwrap();
        // Subscribe, undo (even if it leaves it unstarted again) and another game.
        assert_eq!(*new_flags.lock().unwrap(), vec![false, false, true]);
    }

    #[test]
    fn chosen_player_starts_and_restart_keeps_it() {
        let mut s = local_two_players();
        s.config.first = Some(PlayerId(1));
        s.action(Action::Restart, None).unwrap();
        assert_eq!(s.game().turn.first, PlayerId(1));
        assert_eq!(s.game().turn.active, PlayerId(1));
        // A new session with the choice made starts the same.
        let mut c = config();
        c.players.push(s.config.players[1].clone());
        c.first = Some(PlayerId(1));
        let n = Session::create(c, vec![test_deck(), test_deck()]).unwrap();
        assert_eq!(n.game().turn.first, PlayerId(1));
    }
}
