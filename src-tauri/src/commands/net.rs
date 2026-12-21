//! Commands of the networked game: the installation's identity and the
//! direct code game (create, join, start and leave).

use std::time::Duration;

use serde::{Deserialize, Serialize};
use table_engine::format::Format;
use table_engine::sparring::Intensity;
use table_engine::{CardId, PlayerId};
use tauri::{AppHandle, Emitter, Manager, State};
use ts_rs::TS;

use super::table::{prepare_deck, Progress, TableDoneEvent};
use crate::commands::table::spawn_job;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::net::code::{new_secret, Code};
use crate::net::guest::{join_game, JoinInfo};
use crate::net::host::{handle, start_game, Host};
use crate::net::identity::{self, Identity};
use crate::net::node::{relay_from_env, Relay};
use crate::net::protocol::{RoomMember, RoomRole};
use crate::net::rejoin::{self, RejoinInfo};
use crate::net::table::AppTable;
use crate::net::Room;
use crate::state::AppState;
use crate::table::session::TableConfig;
use crate::table::unidentified::Unidentified;

/// The identity used to play over the network (public key, nickname, avatar).
#[tauri::command]
pub fn net_identity(state: State<'_, AppState>) -> AppResult<Identity> {
    identity::read(&state.db, &state.net.key())
}

/// Changes the nickname and the avatar (a blob fingerprint or none).
#[tauri::command]
pub fn net_identity_set(
    state: State<'_, AppState>,
    nickname: String,
    avatar: Option<String>,
) -> AppResult<Identity> {
    identity::save(&state.db, &nickname, avatar.as_deref())?;
    identity::read(&state.db, &state.net.key())
}

/// Saves the installation's identity to `path` (a file that allows
/// playing as this installation: the screen warns not to share it). On
/// Android `path` is a `content://`: it is written to the cache (private) and
/// copied to the destination.
#[tauri::command]
pub fn net_identity_export(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<()> {
    let key = state.net.key();
    crate::file_access::write(&app, &path, Some("identity.json"), |destination| {
        identity::export_identity(&key, destination)
    })
}

/// Replaces this installation's identity with that of an exported file.
/// With a game, a room or a lobby open it cannot be done (`Busy`).
#[tauri::command]
pub async fn net_identity_import(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<Identity> {
    if state.net.busy() || state.has_game() || state.has_spectator() {
        return Err(AppError::new(ErrorCode::Busy).with("reason", "game_open"));
    }
    let fresh = {
        let copy = crate::file_access::read(&app, &path, Some("identity.json"))?;
        let vault = crate::android::vault(&app);
        identity::import_file(&state.paths.data, &copy, vault.as_deref())?
    };
    state.net.change_key(fresh).await;
    crate::friends::sync_now::key_replaced(&app).await?;
    identity::read(&state.db, &state.net.key())
}

/// What this app does in the networked game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NetRole {
    Host,
    Player,
    Spectator,
}

/// This app's networked game, for the screen.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NetState {
    pub role: Option<NetRole>,
    /// The code to invite (host only).
    pub code: Option<String>,
    /// Who is in the room (host only; the guest receives it through
    /// `net://notice`).
    pub room: Vec<RoomMember>,
    pub started: bool,
    /// Host only: whether on leaving the game goes on with another player (if
    /// not, it closes for everyone).
    pub can_hand_over: bool,
}

fn busy() -> AppError {
    AppError::new(ErrorCode::Busy).with("reason", "game_open")
}

/// During a game no other one is opened by code.
fn is_busy(state: &AppState) -> bool {
    state.has_game() || state.has_spectator()
}

#[tauri::command]
pub fn net_state(state: State<'_, AppState>) -> NetState {
    state.net.with_room(|s| match s {
        None => NetState {
            role: None,
            code: None,
            room: Vec::new(),
            started: false,
            can_hand_over: false,
        },
        Some(Room::Host {
            host_state, code, ..
        }) => NetState {
            role: Some(NetRole::Host),
            code: Some(code.clone()),
            room: host_state.room_view(),
            started: host_state.started(),
            can_hand_over: host_state.can_hand_over(),
        },
        Some(Room::Guest { role, .. }) => NetState {
            role: Some(match role {
                RoomRole::Player => NetRole::Player,
                RoomRole::Spectator => NetRole::Spectator,
            }),
            code: None,
            room: Vec::new(),
            started: state.has_game() || state.has_spectator(),
            can_hand_over: false,
        },
    })
}

/// Opens a networked game: brings up the node, starts serving whoever
/// arrives with the code and returns it (`TP1-…`). `deck` is the name of the
/// host's deck, for the room.
#[tauri::command]
pub async fn net_create(
    app: AppHandle,
    state: State<'_, AppState>,
    nickname: String,
    deck: Option<String>,
) -> AppResult<String> {
    if is_busy(&state) {
        return Err(busy());
    }
    if let Some(old) = state.net.take_room() {
        old.close().await;
    }
    let ep = state.net.node().await?;
    // With a relay, the code carries its own: wait (a little) until it is there.
    if relay_from_env() != Relay::None {
        let _ = tokio::time::timeout(Duration::from_secs(5), ep.online()).await;
    }
    let host_state = Host::create(nickname, new_secret()?);
    if let Ok(mut d) = host_state.deck.lock() {
        *d = deck;
    }
    let code = Code {
        addr: ep.addr(),
        secret: host_state.secret().to_string(),
    }
    .to_text()?;
    let task = tokio::spawn(handle(ep, host_state.clone(), AppTable(app)));
    state.net.with_room(|s| {
        *s = Some(Room::Host {
            host_state,
            task: task.abort_handle(),
            code: code.clone(),
        })
    });
    Ok(code)
}

fn no_room() -> AppError {
    AppError::new(ErrorCode::NotFound).with("reason", "no_room")
}

/// Changes what this app is called in the waiting room: the host tells
/// everyone at once; a guest asks the host, which does
/// the same. Without a room, `NotFound`.
#[tauri::command]
pub fn net_nickname(app: AppHandle, state: State<'_, AppState>, nickname: String) -> AppResult<()> {
    let host = state.net.with_room(|s| match s {
        Some(Room::Host { host_state, .. }) => Ok(Some(host_state.clone())),
        Some(Room::Guest { connection, .. }) => {
            connection.change_nickname(&nickname);
            Ok(None)
        }
        None => Err(no_room()),
    })?;
    if let Some(host_state) = host {
        if host_state.set_nickname(&nickname) {
            host_state.notify_room(&AppTable(app));
        }
    }
    Ok(())
}

/// The host changes the deck it is seen with in the waiting room (its
/// own is prepared on start, it is not needed before). `None`: no deck.
#[tauri::command]
pub fn net_host_deck(
    app: AppHandle,
    state: State<'_, AppState>,
    deck_id: Option<String>,
) -> AppResult<()> {
    let host_state = state
        .net
        .with_room(|s| match s {
            Some(Room::Host { host_state, .. }) if !host_state.started() => {
                Some(host_state.clone())
            }
            _ => None,
        })
        .ok_or_else(no_room)?;
    let name = match deck_id {
        Some(id) => Some(crate::store::decks::open(&state.db, &id)?.name),
        None => None,
    };
    if let Ok(mut d) = host_state.deck.lock() {
        *d = name;
    }
    host_state.notify_room(&AppTable(app));
    Ok(())
}

/// A guest changes the deck (and the list) it plays with, already in the waiting
/// room: it prepares it and sends it to the host, which tells everyone. It is
/// a job (`table://progress`, `table://done`), like joining.
#[tauri::command]
pub fn net_deck(
    app: AppHandle,
    state: State<'_, AppState>,
    deck_id: String,
    list: Option<String>,
    format: Format,
) -> AppResult<u32> {
    let plays = state.net.with_room(|s| {
        matches!(
            s,
            Some(Room::Guest {
                role: RoomRole::Player,
                ..
            })
        )
    });
    if !plays {
        return Err(no_room());
    }
    let (job_id, _) = state.jobs.register();
    spawn_job(app.clone(), job_id, async move {
        let current_state = app.state::<AppState>();
        let r = async {
            let _job_guard = current_state.start_job();
            let p = Progress {
                job_id,
                deck: 0,
                decks: 1,
            };
            let deck = prepare_deck(
                &app,
                &current_state,
                p,
                &deck_id,
                list.as_deref(),
                format,
                Unidentified::IfAllowed,
            )
            .await?;
            crate::net::remember_my_deck(Some(crate::net::MyDeck {
                deck_id: deck_id.clone(),
                list: list.clone(),
                name: deck.name.clone(),
            }));
            current_state.net.with_room(|s| match s {
                Some(Room::Guest { connection, .. }) => {
                    connection.change_deck(deck);
                    Ok(())
                }
                _ => Err(no_room()),
            })
        }
        .await;
        finish(&app, job_id, r);
    });
    Ok(job_id)
}

fn finish(app: &AppHandle, job_id: u32, r: AppResult<()>) {
    let current_state = app.state::<AppState>();
    current_state.jobs.unregister(job_id);
    let _ = app.emit(
        "table://done",
        TableDoneEvent {
            job_id,
            error: r.err(),
        },
    );
}

/// Joins the game of a code: prepares the deck (if playing) and connects.
/// It is a job (`table://progress`, `table://done`); a rejection from the
/// host arrives as a `Rejected` error with its `reason`.
/// What the screen joins a game with.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JoinRequest {
    /// The host's code (`TP1-…`).
    pub code: String,
    pub nickname: String,
    pub role: RoomRole,
    /// The deck it plays with (spectators bring none).
    pub deck_id: Option<String>,
    pub list: Option<String>,
    /// The format the list is checked with.
    pub format: Format,
}

#[tauri::command]
pub fn net_join(
    app: AppHandle,
    state: State<'_, AppState>,
    request: JoinRequest,
) -> AppResult<u32> {
    let JoinRequest {
        code,
        nickname,
        role,
        deck_id,
        list,
        format,
    } = request;
    if is_busy(&state) {
        return Err(busy());
    }
    let code = Code::from_text(&code)?;
    let deck_id = match role {
        RoomRole::Player => Some(
            deck_id.ok_or_else(|| AppError::new(ErrorCode::InvalidInput).with("reason", "deck"))?,
        ),
        RoomRole::Spectator => None,
    };
    let (job_id, _) = state.jobs.register();
    spawn_job(app.clone(), job_id, async move {
        let current_state = app.state::<AppState>();
        let r = async {
            let _job_guard = current_state.start_job();
            if let Some(old) = current_state.net.take_room() {
                old.close().await;
            }
            let deck = match &deck_id {
                Some(id) => {
                    let p = Progress {
                        job_id,
                        deck: 0,
                        decks: 1,
                    };
                    let d = prepare_deck(
                        &app,
                        &current_state,
                        p,
                        id,
                        list.as_deref(),
                        format,
                        Unidentified::IfAllowed,
                    )
                    .await?;
                    crate::net::remember_my_deck(Some(crate::net::MyDeck {
                        deck_id: id.clone(),
                        list: list.clone(),
                        name: d.name.clone(),
                    }));
                    Some(d)
                }
                None => {
                    crate::net::remember_my_deck(None);
                    None
                }
            };
            let ep = current_state.net.node().await?;
            let connection = join_game(
                ep,
                JoinInfo {
                    code,
                    nickname,
                    role,
                    deck,
                },
                AppTable(app.clone()),
            )
            .await?;
            current_state
                .net
                .with_room(|s| *s = Some(Room::Guest { connection, role }));
            Ok(())
        }
        .await;
        finish(&app, job_id, r);
    });
    Ok(job_id)
}

/// The networked game this guest dropped from and can return to
/// (`net/rejoin.rs`), if any.
#[tauri::command]
pub fn net_rejoin_info(state: State<'_, AppState>) -> AppResult<Option<RejoinInfo>> {
    rejoin::read(&state.db)
}

/// No longer wanting to return to that game.
#[tauri::command]
pub fn net_rejoin_forget(state: State<'_, AppState>) -> AppResult<()> {
    rejoin::forget(&state.db)
}

/// Returns to the networked game it dropped from: joins with the same code
/// and, as the host recognizes it by its node, recovers its seat and the
/// whole game (no deck needed). It also works with the table open after
/// losing the connection (the guest session catches up). If the
/// host no longer has it, it forgets it.
#[tauri::command]
pub fn net_rejoin(app: AppHandle, state: State<'_, AppState>) -> AppResult<u32> {
    let dropped_guest = state
        .table
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?
        .as_ref()
        .is_some_and(|s| matches!(s.net, Some(crate::table::session::NetSession::Guest(_))));
    if !dropped_guest && is_busy(&state) {
        return Err(busy());
    }
    let (code, nickname) = rejoin::to_rejoin(&state.db)?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("reason", "no_rejoin"))?;
    let (job_id, _) = state.jobs.register();
    spawn_job(app.clone(), job_id, async move {
        let current_state = app.state::<AppState>();
        let r = async {
            let _job_guard = current_state.start_job();
            if let Some(old) = current_state.net.take_room() {
                old.close().await;
            }
            let ep = current_state.net.node().await?;
            let join = JoinInfo {
                code,
                nickname,
                role: RoomRole::Player,
                deck: None,
            };
            let connection = match join_game(ep, join, AppTable(app.clone())).await {
                Ok(c) => c,
                Err(e) => {
                    // There is nothing to return to any more (closed, another game, kicked).
                    if e.code == ErrorCode::Rejected {
                        rejoin::forget(&current_state.db)?;
                    }
                    return Err(e);
                }
            };
            current_state.net.with_room(|s| {
                *s = Some(Room::Guest {
                    connection,
                    role: RoomRole::Player,
                })
            });
            Ok(())
        }
        .await;
        finish(&app, job_id, r);
    });
    Ok(job_id)
}

/// The host starts the game with those in the room who brought a deck.
/// `config` carries the host (player 0, with its deck) and what it chose for
/// the guests; `guests` are their connections by seat (empty, in order
/// of arrival). Over the network there is no sparring. It is a job, like `table_start`.
#[tauri::command]
pub fn net_start(
    app: AppHandle,
    state: State<'_, AppState>,
    mut config: TableConfig,
    guests: Vec<u64>,
) -> AppResult<u32> {
    let host_state = state
        .net
        .with_room(|s| match s {
            Some(Room::Host { host_state, .. }) if !host_state.started() => {
                Some(host_state.clone())
            }
            _ => None,
        })
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("reason", "no_room"))?;
    // The host and, after it, what it chose for each guest (color and
    // team), in the same order as `guests`.
    if config.players.is_empty() || config.players.len() > 1 + guests.len() {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    config.intensity = Intensity::Off;
    let (job_id, _) = state.jobs.register();
    spawn_job(app.clone(), job_id, async move {
        let current_state = app.state::<AppState>();
        let r = async {
            let _job_guard = current_state.start_job();
            let j = &config.players[0];
            let p = Progress {
                job_id,
                deck: 0,
                decks: 1,
            };
            let deck = prepare_deck(
                &app,
                &current_state,
                p,
                &j.deck_id,
                j.list.as_deref(),
                config.format,
                Unidentified::of(config.unidentified),
            )
            .await?;
            let ep = current_state.net.node().await?;
            start_game(
                &host_state,
                &AppTable(app.clone()),
                ep.id(),
                config,
                deck,
                &guests,
            )
        }
        .await;
        finish(&app, job_id, r);
    });
    Ok(job_id)
}

/// Live movement (E7): the screen drags a card (or moves its
/// cursor, without a card) over the board of `board`, in 0–10,000 coordinates.
/// It goes by datagram to the host, which relays it; without a networked game or
/// being a spectator, it does nothing. None of this is saved.
#[tauri::command]
pub fn table_ghost(
    state: State<'_, AppState>,
    board: PlayerId,
    card: Option<CardId>,
    more: Option<Vec<CardId>>,
    x: u16,
    y: u16,
) {
    crate::net::latency::move_ghost(&state, board, card, more.unwrap_or_default(), x, y);
}

/// Pings a card or a player: a 2 s ring on all screens.
#[tauri::command]
pub fn table_signal(state: State<'_, AppState>, card: Option<CardId>, a: Option<PlayerId>) {
    crate::net::latency::send_signal(&state, card, a);
}

/// Leaves the networked game (in the room or started): the host closes it
/// for everyone, the guest says goodbye. `table_leave` closes the table.
#[tauri::command]
pub async fn net_leave(state: State<'_, AppState>) -> AppResult<()> {
    if let Some(s) = state.net.take_room() {
        s.close().await;
    }
    Ok(())
}

/// The host kicks a player from the game (by seat): cuts its connection, it can no longer
/// get in and, with the game started, it is considered eliminated. It used to go through the room
/// server (removed in the Tapete plan, D7), which with a direct code never managed to find the node.
#[tauri::command]
pub fn net_kick(app: AppHandle, state: State<'_, AppState>, player: u8) -> AppResult<()> {
    use crate::net::table::Table;
    let host_state = state
        .net
        .with_room(|s| match s {
            Some(Room::Host { host_state, .. }) => Some(host_state.clone()),
            _ => None,
        })
        .ok_or_else(|| AppError::new(ErrorCode::Rejected).with("reason", "not_host"))?;
    let me = state.net.key().public();
    let node = host_state
        .nodes(me)
        .into_iter()
        .find(|n| n.player == PlayerId(player))
        .and_then(|n| n.node.parse::<iroh::EndpointId>().ok())
        .filter(|n| *n != me)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
    let table = AppTable(app.clone());
    match host_state.kick(node) {
        Some(player) => table.with_session(|m| {
            if let Some(s) = m.as_mut() {
                let me = s.me;
                if let Err(e) = s.act_for(me, table_engine::Action::Eliminate { player, by: None })
                {
                    tracing::warn!(error = ?e.code, "could not eliminate the kicked player");
                }
            }
        }),
        None => host_state.notify_room(&table),
    }
    Ok(())
}
