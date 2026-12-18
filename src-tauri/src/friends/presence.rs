//! **What my friends see of me**: the status I choose (online, away, do not disturb, invisible),
//! a text of mine and the kind of game I am in (solo, local, online; 1v1, 2v2…: never which one or
//! with whom, and it can be turned off).
//!
//! - The choice (`MyStatus`) lives in `app_settings` and lasts until it is changed, like in Steam.
//! - **Away by itself**: chosen «online» and `IDLE` without touching the app. The screen says when it
//!   is used (`friends_activity`); the time is counted here, because a hidden web view stops its own.
//! - `announce` tells the server, whole, only when something changed. 🛑 It goes **before** opening
//!   `/events` and before every `sync`: those two are what shows someone as connected, and whoever
//!   starts the app invisible must not be seen for an instant. If that fails being invisible, they
//!   do not go out (`announce_first`).
//! - The server hides the invisible ones (see its `docs/api.md`): a friend never finds out, they see
//!   me offline since the last moment I was visible.
//!
//! `start` looks every few seconds (without network) at whether what should be seen changed: that is
//! how opening or leaving a table is noticed without the table knowing anything about friends.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::time::Duration;

use iroh::SecretKey;
use serde::{Deserialize, Serialize};
use table_engine::ids::TeamId;
use tauri::{AppHandle, Manager};
use ts_rs::TS;

use super::sync_now::{is_active, publish};
use super::{now_ms, CODE, STATUS};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::settings;
use crate::table::session::Session;

/// Without using the app for this long, «away» (Discord and Slack do the same at 10 minutes).
const IDLE_MS: i64 = 10 * 60 * 1000;
const LOOK_EVERY: Duration = Duration::from_secs(5);
/// After a failure (the `sync` loop retries on its own too).
const AFTER_FAILURE: Duration = Duration::from_secs(60);
/// The longest the text can be, in UTF-16 units like the server and the field (`MAX_STATUS_TEXT`).
const MAX_TEXT: usize = 80;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Presence {
    #[default]
    Online,
    Away,
    /// «Do not disturb»: no system notifications either.
    Busy,
    Invisible,
}

/// How a friend is seen. There is no «invisible»: the server says «offline».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum FriendPresence {
    Online,
    Away,
    Busy,
    Offline,
}

impl FriendPresence {
    /// `online` rules: a server without statuses only sends that, and a status this version does not
    /// know is still someone connected.
    pub fn of(online: bool, presence: Option<&str>) -> Self {
        match presence {
            _ if !online => Self::Offline,
            Some("away") => Self::Away,
            Some("busy") => Self::Busy,
            _ => Self::Online,
        }
    }
}

/// The kind of game someone is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum GameKind {
    Solo,
    /// Several players on this device.
    Local,
    Online,
}

/// How the players are split, only the usual ways: how many play is not told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum GameSplit {
    #[serde(rename = "1v1")]
    Duel,
    #[serde(rename = "2v2")]
    TwoVsTwo,
    #[serde(rename = "3v3")]
    ThreeVsThree,
    /// Any other split into teams.
    #[serde(rename = "teams")]
    Teams,
    /// Everyone for themselves.
    #[serde(rename = "ffa")]
    FreeForAll,
}

impl GameSplit {
    /// From the team of each player; `None` for someone who plays alone.
    fn of(teams: &[Option<TeamId>]) -> Option<Self> {
        match teams.len() {
            0 | 1 => return None,
            2 => return Some(Self::Duel),
            _ => {}
        }
        if teams.iter().all(Option::is_none) {
            return Some(Self::FreeForAll);
        }
        let mut sizes: BTreeMap<TeamId, usize> = BTreeMap::new();
        for team in teams {
            match team {
                Some(t) => *sizes.entry(*t).or_default() += 1,
                None => return Some(Self::Teams),
            }
        }
        Some(match sizes.into_values().collect::<Vec<_>>()[..] {
            [2, 2] => Self::TwoVsTwo,
            [3, 3] => Self::ThreeVsThree,
            _ => Self::Teams,
        })
    }
}

/// The game someone is in, as their friends see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, TS, Serialize)]
#[ts(export)]
pub struct Playing {
    pub kind: GameKind,
    pub mode: Option<GameSplit>,
}

impl Playing {
    /// From what the server says; what this version does not know is left out.
    pub fn read(kind: Option<&str>, mode: Option<&str>) -> Option<Self> {
        fn known<T: serde::de::DeserializeOwned>(s: &str) -> Option<T> {
            serde_json::from_value(s.into()).ok()
        }
        Some(Playing {
            kind: known(kind?)?,
            mode: mode.and_then(known),
        })
    }

    /// Watching the replay of a game from the history is not playing.
    fn of(s: &Session) -> Option<Self> {
        if s.replay.as_ref().is_some_and(|r| r.from_history) {
            return None;
        }
        let teams: Vec<_> = s.game().players.iter().map(|p| p.team).collect();
        Some(Playing {
            kind: match (&s.net, teams.len()) {
                (Some(_), _) => GameKind::Online,
                (None, 0 | 1) => GameKind::Solo,
                (None, _) => GameKind::Local,
            },
            mode: GameSplit::of(&teams),
        })
    }
}

/// What I chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct MyStatus {
    pub presence: Presence,
    /// What my friends read under my name when I am not in a game; empty, nothing.
    pub text: String,
    /// Whether they see that I am in a game.
    pub show_game: bool,
}

impl Default for MyStatus {
    fn default() -> Self {
        MyStatus {
            presence: Presence::default(),
            text: String::new(),
            show_game: true,
        }
    }
}

/// What the server is told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Announcement {
    pub presence: Presence,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activity: Option<GameKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_mode: Option<GameSplit>,
}

impl Announcement {
    fn of(mine: &MyStatus, idle: bool, game: Option<Playing>) -> Self {
        let hidden = mine.presence == Presence::Invisible;
        let game = game.filter(|_| !hidden && mine.show_game);
        Announcement {
            presence: if mine.presence == Presence::Online && idle {
                Presence::Away
            } else {
                mine.presence
            },
            // Invisible, nobody sees them: they are not even sent.
            text: Some(mine.text.clone()).filter(|t| !hidden && !t.is_empty()),
            activity: game.map(|g| g.kind),
            game_mode: game.and_then(|g| g.mode),
        }
    }
}

/// One line, without what the server does not accept (control characters and those that turn the
/// direction of the text around), cut to the limit without splitting a character.
fn clean_text(s: &str) -> String {
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
    };
    let line: String = s.chars().map(|c| if odd(c) { ' ' } else { c }).collect();
    let mut units = 0;
    line.trim()
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= MAX_TEXT
        })
        .collect::<String>()
        .trim_end()
        .to_string()
}

pub fn mine(st: &AppState) -> MyStatus {
    settings::get(&st.db, STATUS)
        .ok()
        .flatten()
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default()
}

fn store(st: &AppState, s: &MyStatus) -> AppResult<()> {
    let json = serde_json::to_string(s)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    settings::set(&st.db, STATUS, &json)
}

fn is_idle(last_used: i64, now: i64) -> bool {
    last_used > 0 && now - last_used >= IDLE_MS
}

fn idle(st: &AppState) -> bool {
    is_idle(st.friends.last_used.load(Ordering::SeqCst), now_ms())
}

/// «Away» for not using the app (not because it was chosen).
pub fn away_by_itself(st: &AppState) -> bool {
    mine(st).presence == Presence::Online && idle(st)
}

fn to_announce(st: &AppState) -> Announcement {
    let game = st
        .table
        .lock()
        .ok()
        .and_then(|t| t.as_ref().and_then(Playing::of));
    Announcement::of(&mine(st), idle(st), game)
}

/// The person is using the app. If they were away, their friends see them back at once.
pub fn used(st: &AppState) {
    let before = st.friends.last_used.swap(now_ms(), Ordering::SeqCst);
    if is_idle(before, now_ms()) {
        st.friends.look.notify_one();
    }
}

/// A server from before statuses: the route does not exist (its own errors come with a `code`).
fn without_route(e: &AppError) -> bool {
    e.code == ErrorCode::Network && e.params.get("status").map(String::as_str) == Some("404")
}

/// Tells the server what my friends have to see, if it is not what it was last told.
pub(super) async fn announce(st: &AppState, key: &SecretKey) -> AppResult<()> {
    let mut told = st.friends.told.lock().await;
    let now = (super::sync_now::signature_hex(key), to_announce(st));
    if told.as_ref() == Some(&now) {
        return Ok(());
    }
    match st.friends.client()?.presence(key, &now.1).await {
        Ok(()) => {}
        // It shows everyone as online, as always; what it cannot do is hide me.
        Err(e) if without_route(&e) && now.1.presence != Presence::Invisible => {
            tracing::info!("friends: the server has no statuses");
        }
        Err(e) => return Err(e),
    }
    *told = Some(now);
    Ok(())
}

/// `announce` before what shows me as connected (`sync`, `/events`). Only for an invisible person is
/// a failure a reason not to go on; for the others, messages matter more than the status (`start`
/// tries again).
pub(super) async fn announce_first(st: &AppState, key: &SecretKey) -> AppResult<()> {
    match announce(st, key).await {
        Err(e) if mine(st).presence == Presence::Invisible => Err(e),
        Err(e) => {
            tracing::info!(code = ?e.code, "friends: the status could not be told");
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}

/// It has to be told again (another key, or the server forgot this one).
pub async fn forget_told(st: &AppState) {
    *st.friends.told.lock().await = None;
}

/// Changes what I show. If the server says no, it stays as it was; without network it is kept, and
/// nothing that shows me as connected goes out until it has been told (`announce`).
pub async fn change(app: &AppHandle, wanted: MyStatus) -> AppResult<()> {
    let st = app.state::<AppState>();
    let before = mine(&st);
    let wanted = MyStatus {
        text: clean_text(&wanted.text),
        ..wanted
    };
    store(&st, &wanted)?;
    used(&st);
    let r = announce(&st, &st.net.key()).await;
    if let Err(e) = &r {
        if e.code == ErrorCode::Server || without_route(e) {
            store(&st, &before)?;
            return r;
        }
        // `/events` open would go on showing me as before.
        st.friends.cut_off.notify_waiters();
        st.friends.now_please();
    }
    publish(app, st.friends.state());
    Ok(())
}

/// Starts looking, if the person accepted using the server and it is not already running.
pub fn start(app: AppHandle) {
    let st = app.state::<AppState>();
    if !is_active(&st) || st.friends.looking.swap(true, Ordering::SeqCst) {
        return;
    }
    used(&st);
    tauri::async_runtime::spawn(async move {
        let mut wait = LOOK_EVERY;
        loop {
            let st = app.state::<AppState>();
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = st.friends.look.notified() => {}
            }
            wait = LOOK_EVERY;
            if !is_active(&st) {
                st.friends.looking.store(false, Ordering::SeqCst);
                return;
            }
            // Before the first `hello` the server does not know me; that round announces it.
            let known = settings::get(&st.db, CODE).ok().flatten();
            if st.friends.in_background.load(Ordering::SeqCst) || known.is_none_or(|c| c.is_empty())
            {
                continue;
            }
            if let Err(e) = announce(&st, &st.net.key()).await {
                tracing::info!(code = ?e.code, "friends: the status could not be told");
                wait = AFTER_FAILURE;
            }
            let current = st.friends.state();
            if current.active && current.away != away_by_itself(&st) {
                publish(&app, current);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(presence: Presence) -> MyStatus {
        MyStatus {
            presence,
            text: "Looking for a table".into(),
            show_game: true,
        }
    }

    #[test]
    fn only_online_turns_into_away() {
        for (chosen, shown) in [
            (Presence::Online, Presence::Away),
            (Presence::Away, Presence::Away),
            (Presence::Busy, Presence::Busy),
            (Presence::Invisible, Presence::Invisible),
        ] {
            assert_eq!(
                Announcement::of(&status(chosen), true, None).presence,
                shown
            );
            assert_eq!(
                Announcement::of(&status(chosen), false, None).presence,
                chosen
            );
        }
    }

    #[test]
    fn ten_minutes_without_using_it() {
        assert!(!is_idle(1000, 1000 + IDLE_MS - 1));
        assert!(is_idle(1000, 1000 + IDLE_MS));
        // Not started yet.
        assert!(!is_idle(0, IDLE_MS * 2));
    }

    #[test]
    fn the_game_is_told_only_if_wanted_and_never_when_invisible() {
        let game = Some(Playing {
            kind: GameKind::Online,
            mode: Some(GameSplit::TwoVsTwo),
        });
        let a = Announcement::of(&status(Presence::Busy), false, game);
        assert_eq!(
            serde_json::to_value(&a).unwrap(),
            serde_json::json!({"presence": "busy", "text": "Looking for a table", "activity": "online", "gameMode": "2v2"})
        );
        let quiet = MyStatus {
            show_game: false,
            ..status(Presence::Online)
        };
        let a = Announcement::of(&quiet, false, game);
        assert_eq!((a.activity, a.game_mode), (None, None));
        let hidden = Announcement::of(&status(Presence::Invisible), false, game);
        assert_eq!(
            serde_json::to_value(&hidden).unwrap(),
            serde_json::json!({"presence": "invisible"})
        );
    }

    #[test]
    fn the_text_is_one_line_within_the_limit() {
        assert_eq!(clean_text("  hola\nmesa\u{202E}x "), "hola mesa x");
        assert_eq!(clean_text("👩‍🚀 ok"), "👩‍🚀 ok");
        assert_eq!(clean_text(&"a".repeat(100)).len(), MAX_TEXT);
        // An emoji takes two units and is not split.
        let cut = clean_text(&format!("a{}", "🎲".repeat(60)));
        assert_eq!(cut.encode_utf16().count(), 79);
    }

    #[test]
    fn settings_saved_with_missing_fields_are_read() {
        let s: MyStatus = serde_json::from_str(r#"{"presence":"away"}"#).unwrap();
        assert_eq!(s.presence, Presence::Away);
        assert!(s.show_game);
    }

    #[test]
    fn a_friend_from_any_server() {
        use FriendPresence as F;
        assert_eq!(F::of(true, None), F::Online);
        assert_eq!(F::of(false, None), F::Offline);
        assert_eq!(F::of(false, Some("busy")), F::Offline);
        assert_eq!(F::of(true, Some("busy")), F::Busy);
        assert_eq!(F::of(true, Some("away")), F::Away);
        assert_eq!(F::of(true, Some("from the future")), F::Online);
    }

    #[test]
    fn the_kind_of_game() {
        use crate::table::session::tests::{config, test_deck};
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        let kind = |s: &Session| Playing::of(s).map(|p| p.kind);
        assert_eq!(kind(&s), Some(GameKind::Solo));
        assert_eq!(Playing::of(&s).unwrap().mode, None);
        // Going over one's own finished game is still being at the table; one from the history is not.
        s.enter_replay(false).unwrap();
        assert_eq!(kind(&s), Some(GameKind::Solo));
        s.exit_replay();
        s.enter_replay(true).unwrap();
        assert_eq!(kind(&s), None);

        let mut two = config();
        two.players.push(two.players[0].clone());
        let s = Session::create(two, vec![test_deck(), test_deck()]).unwrap();
        let local_duel = Playing {
            kind: GameKind::Local,
            mode: Some(GameSplit::Duel),
        };
        assert_eq!(Playing::of(&s), Some(local_duel));
    }

    #[test]
    fn the_usual_ways_of_splitting_the_players() {
        let t = |n: u8| Some(TeamId(n));
        assert_eq!(GameSplit::of(&[None]), None);
        assert_eq!(GameSplit::of(&[None, None]), Some(GameSplit::Duel));
        assert_eq!(GameSplit::of(&[None; 5]), Some(GameSplit::FreeForAll));
        assert_eq!(
            GameSplit::of(&[t(0), t(1), t(0), t(1)]),
            Some(GameSplit::TwoVsTwo)
        );
        let three = [t(0), t(0), t(0), t(1), t(1), t(1)];
        assert_eq!(GameSplit::of(&three), Some(GameSplit::ThreeVsThree));
        assert_eq!(GameSplit::of(&[t(0), t(0), t(1)]), Some(GameSplit::Teams));
        assert_eq!(
            GameSplit::of(&[t(0), t(0), t(1), t(1), t(2), t(2)]),
            Some(GameSplit::Teams)
        );
        assert_eq!(GameSplit::of(&[t(0), t(0), None]), Some(GameSplit::Teams));
    }

    #[test]
    fn a_friends_game_from_any_server() {
        assert_eq!(Playing::read(None, Some("1v1")), None);
        assert_eq!(Playing::read(Some("chess"), None), None);
        let online = |mode| {
            Some(Playing {
                kind: GameKind::Online,
                mode,
            })
        };
        assert_eq!(
            Playing::read(Some("online"), Some("1v1")),
            online(Some(GameSplit::Duel))
        );
        assert_eq!(
            Playing::read(Some("online"), Some("from the future")),
            online(None)
        );
    }
}
