//! The commands of the game table: starting or resuming a game, sending it
//! actions, subscribing to its view and the playmat.

use serde::Serialize;
use table_engine::action::{Action, TokenSource};
use table_engine::format::Format;
use table_engine::linked::NewEffect;
use table_engine::list::{check, DeckRules, GameList, ListCard, ListWarning};
use table_engine::loyalty::TokenSpec;
use table_engine::model::{CardOrigin, ImageRef};
use table_engine::setup::{table_sections, TableSection};
use table_engine::summary::GameSummary;
use table_engine::view::TableView;
use table_engine::{CardId, PlayerId};
use tapete_core::design::model::DesignLang;
use tapete_core::model::Deck;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::net::spectator::SpectatorView;
use crate::scryfall::client::CardApi;
use crate::scryfall::query::{exact_name, EXTRAS};
use crate::state::AppState;
use crate::store::game_lists;
use crate::store::games::{self, DeckHistory, GeneralHistory};
use crate::store::missing_cards::{self, MissingLine};
use crate::table::dice::{self, DiceLook, DiceLookView};
use crate::table::images;
use crate::table::matches::MatchView;
use crate::table::pace::Pace;
use crate::table::playmat::{self, Playmat, PlaymatLook, PlaymatSource};
use crate::table::replay::ReplayView;
use crate::table::saved_game::{self, SavedGameSummary};
use crate::table::session::{NetSession, Session, TableConfig, TableMessage};
use crate::table::setup::{list_cards, table_deck};
use crate::table::unidentified::{asks_for_them, in_the_editor, Unidentified};

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableProgressEvent {
    pub job_id: u32,
    /// Which deck is being prepared (of `decks`).
    pub deck: u32,
    pub decks: u32,
    /// Cards prepared from that deck.
    pub done_count: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableDoneEvent {
    pub job_id: u32,
    pub error: Option<AppError>,
}

/// Whether there is an open game and, if not, whether there is a saved one to resume.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableState {
    pub open: bool,
    /// The decks of the open game (for "Edit this deck").
    pub deck_ids: Vec<String>,
    pub saved_game: Option<SavedGameSummary>,
}

/// The rules text of a card on the table ("Inspect").
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CardRules {
    pub name: String,
    pub faces: Vec<FaceRules>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FaceRules {
    pub name: String,
    pub cost: Option<String>,
    pub kind: Option<String>,
    pub text: Option<String>,
    pub power: Option<String>,
    pub toughness: Option<String>,
    pub loyalty: Option<String>,
}

fn no_game() -> AppError {
    AppError::new(ErrorCode::NotFound).with("reason", "no_game")
}

fn with_session<T>(state: &AppState, f: impl FnOnce(&mut Session) -> AppResult<T>) -> AppResult<T> {
    let mut m = state
        .table
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    let s = m.as_mut().ok_or_else(no_game)?;
    f(s)
}

/// Saves the game to its file (without blocking on a disk failure).
pub(crate) fn save_if_due(state: &AppState, force: bool) {
    let Ok(mut m) = state.table.lock() else {
        return;
    };
    let Some(s) = m.as_mut() else { return };
    // A guest's game is saved by its host.
    if !s.savable() {
        return;
    }
    let now = crate::table::session::now_ms();
    let old = s.unsaved > 0 && now.saturating_sub(s.saved_ms) >= saved_game::EVERY_MS;
    if force || old || s.unsaved >= saved_game::EVERY {
        match saved_game::save(&state.paths.data, s) {
            Ok(()) => {
                s.unsaved = 0;
                s.saved_ms = now;
            }
            Err(e) => tracing::warn!(code = ?e.code, "could not save the game"),
        }
    }
}

/// How many cards of a deck are played without a list at any table (without the experimental ones).
fn counted_cards(deck: &Deck) -> u32 {
    main_cards(deck).filter(|c| c.own().is_none()).count() as u32
}

/// The cards of the main deck, its commander and its companion.
fn main_cards(deck: &Deck) -> impl Iterator<Item = &tapete_core::model::DeckCard> {
    table_sections(deck, None)
        .into_iter()
        .filter(|(_, s)| {
            matches!(
                s,
                TableSection::Deck | TableSection::Commander | TableSection::Companion
            )
        })
        .map(|(c, _)| c)
}

/// The names of the experimental cards of a deck (written by hand), one per copy.
fn experimental_names(deck: &Deck) -> Vec<String> {
    main_cards(deck)
        .filter(|c| c.own().is_some())
        .map(|c| c.meta.name.clone())
        .collect()
}

/// A player's game list, checked. Without a list, the whole deck,
/// unless it has more cards than fit in the format: then one has to be
/// chosen (`reason: missing_list`). A list that is not valid for the format
/// does not allow starting (`reason: list`; `experimental_list` if what it lacks are the cards this
/// game does not allow).
async fn playable_list(
    state: &AppState,
    deck: &Deck,
    id: Option<&str>,
    format: Format,
    unidentified: Unidentified,
) -> AppResult<Option<GameList>> {
    let bad = |reason: &str| AppError::new(ErrorCode::InvalidInput).with("reason", reason);
    let Some(id) = id else {
        // A guest does not know whether the experimental ones and the ones not found will be played:
        // they do not count.
        let missing = if unidentified == Unidentified::Yes {
            experimental_names(deck).len() + missing_cards::of_deck(&state.db, deck)?.len()
        } else {
            0
        };
        let counted = counted_cards(deck) + missing as u32;
        if DeckRules::from(format).is_some_and(|c| c.requires_list(counted)) {
            return Err(bad("missing_list"));
        }
        return Ok(None);
    };
    let list = game_lists::one(&state.db, &deck.id, id)?.ok_or_else(|| bad("list"))?;
    let cards = list_cards(
        state,
        state.scryfall.as_ref(),
        deck,
        unidentified.included(),
    )
    .await?;
    if check(&cards, &list, format)
        .iter()
        .any(ListWarning::prevents)
    {
        let left_out = !unidentified.included() && asks_for_them(deck, &list);
        return Err(bad(if left_out {
            "experimental_list"
        } else {
            "list"
        }));
    }
    Ok(Some(list))
}

/// Which job and which deck the emitted progress belongs to.
#[derive(Debug, Clone, Copy)]
pub struct Progress {
    pub job_id: u32,
    pub deck: u32,
    pub decks: u32,
}

/// What a job calls for each prepared card: it tells the screen, but not every time (`Pace`).
fn tell_progress(app: &AppHandle, p: Progress) -> impl Fn(u32, u32) + Sync {
    let app = app.clone();
    let pace = Pace::starting_now();
    move |done_count: u32, total: u32| {
        if !pace.is_due(done_count, total) {
            return;
        }
        let _ = app.emit(
            "table://progress",
            TableProgressEvent {
                job_id: p.job_id,
                deck: p.deck,
                decks: p.decks,
                done_count,
                total,
            },
        );
    }
}

/// Prepares a deck for the table (with its list and its playmat), emitting
/// `table://progress`.
pub async fn prepare_deck(
    app: &AppHandle,
    state: &AppState,
    p: Progress,
    deck_id: &str,
    list: Option<&str>,
    format: Format,
    unidentified: Unidentified,
) -> AppResult<table_engine::setup::TableDeck> {
    let deck = crate::store::decks::open(&state.db, deck_id)?;
    let progress = tell_progress(app, p);
    let list = playable_list(state, &deck, list, format, unidentified).await?;
    let mut m = table_deck(
        state,
        state.scryfall.as_ref(),
        &deck,
        list.as_ref(),
        unidentified,
        &progress,
    )
    .await?;
    if let Some(t) = playmat::of_deck(state, deck_id)? {
        m.playmat = playmat::for_table(state, &t.blob).ok();
    }
    Ok(m)
}

/// Prepares the decks and opens the game (a long job with progress:
/// painting the designed cards can take a while the first time).
async fn open(
    app: &AppHandle,
    state: &AppState,
    job_id: u32,
    config: TableConfig,
) -> AppResult<()> {
    let mut decks = Vec::new();
    let n = config.players.len() as u32;
    for (i, j) in config.players.iter().enumerate() {
        let progress = Progress {
            job_id,
            deck: i as u32,
            decks: n,
        };
        decks.push(
            prepare_deck(
                app,
                state,
                progress,
                &j.deck_id,
                j.list.as_deref(),
                config.format,
                Unidentified::of(config.unidentified),
            )
            .await?,
        );
    }
    let s = Session::create(config, decks)?;
    saved_game::save(&state.paths.data, &s)?;
    let mut m = state
        .table
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    *m = Some(s);
    Ok(())
}

/// Launches a long table job (preparing decks, joining, starting).
///
/// 🛑 If the task panics, the finished notice (`table://done`) would
/// never arrive and the screen would stay on "Setting up the table…" for
/// ever. A second task waits for it and, if it ended badly, sends the notice itself.
pub(crate) fn spawn_job<F>(app: AppHandle, job_id: u32, job: F)
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    let inner = tauri::async_runtime::spawn(job);
    tauri::async_runtime::spawn(async move {
        if let Err(e) = inner.await {
            tracing::error!(job_id, error = %e, "the table job ended without notice");
            app.state::<AppState>().jobs.unregister(job_id);
            let _ = app.emit(
                "table://done",
                TableDoneEvent {
                    job_id,
                    error: Some(AppError::new(ErrorCode::Internal)),
                },
            );
        }
    });
}

/// Starts a game. Returns the job id (`table://progress`,
/// `table://done`).
#[tauri::command]
pub fn table_start(app: AppHandle, state: State<'_, AppState>, config: TableConfig) -> u32 {
    let (job_id, _) = state.jobs.register();
    spawn_job(app.clone(), job_id, async move {
        let current_state = app.state::<AppState>();
        let r = {
            let _job_guard = current_state.start_job();
            open(&app, &current_state, job_id, config).await
        };
        current_state.jobs.unregister(job_id);
        let _ = app.emit(
            "table://done",
            TableDoneEvent {
                job_id,
                error: r.err(),
            },
        );
    });
    job_id
}

/// The images of a saved game that are no longer in the cache.
fn missing_images(state: &AppState, g: &saved_game::SavedGame) -> bool {
    let is_missing = |r: &ImageRef| match r {
        ImageRef::Custom { sha256, .. } => !images::custom_path(state, sha256).exists(),
        ImageRef::Scryfall { id, face, .. } => !images::scryfall_path(state, id, *face).exists(),
        ImageRef::Generic => false,
    };
    g.decks.iter().any(|m| {
        is_missing(&m.back)
            || m.cards
                .iter()
                .any(|c| c.origin.faces.iter().any(is_missing) || is_missing(&c.origin.back))
    })
}

async fn resume(app: &AppHandle, state: &AppState, job_id: u32) -> AppResult<()> {
    let g = saved_game::read(&state.paths.data)?.ok_or_else(no_game)?;
    // If the cache was deleted, they are prepared again (the same ones come out).
    if missing_images(state, &g) {
        let n = g.config.players.len() as u32;
        for (i, j) in g.config.players.iter().enumerate() {
            let Ok(deck) = crate::store::decks::open(&state.db, &j.deck_id) else {
                continue;
            };
            let progress = tell_progress(
                app,
                Progress {
                    job_id,
                    deck: i as u32,
                    decks: n,
                },
            );
            // The list may have been deleted later: it only changes which images are prepared.
            let list = match &j.list {
                Some(id) => game_lists::one(&state.db, &j.deck_id, id)?,
                None => None,
            };
            table_deck(
                state,
                state.scryfall.as_ref(),
                &deck,
                list.as_ref(),
                Unidentified::of(g.config.unidentified),
                &progress,
            )
            .await?;
        }
    }
    let s = saved_game::session(g)?;
    let mut m = state
        .table
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    *m = Some(s);
    Ok(())
}

/// Resumes the saved game (a job, in case the images have to be prepared
/// again).
#[tauri::command]
pub fn table_resume(app: AppHandle, state: State<'_, AppState>) -> u32 {
    let (job_id, _) = state.jobs.register();
    spawn_job(app.clone(), job_id, async move {
        let current_state = app.state::<AppState>();
        let r = {
            let _job_guard = current_state.start_job();
            resume(&app, &current_state, job_id).await
        };
        current_state.jobs.unregister(job_id);
        let _ = app.emit(
            "table://done",
            TableDoneEvent {
                job_id,
                error: r.err(),
            },
        );
    });
    job_id
}

#[tauri::command]
pub fn table_state(state: State<'_, AppState>) -> AppResult<TableState> {
    let open = state.has_game() || state.has_spectator();
    let deck_ids = state
        .table
        .lock()
        .ok()
        .and_then(|m| {
            m.as_ref()
                .map(|s| s.config.players.iter().map(|j| j.deck_id.clone()).collect())
        })
        .unwrap_or_default();
    let saved_game = if open {
        None
    } else {
        match saved_game::read(&state.paths.data) {
            Ok(Some(g)) => saved_game::summary(&g).ok(),
            Ok(None) => None,
            // A saved one that cannot be understood does not prevent starting another.
            Err(e) => {
                tracing::warn!(code = ?e.code, "unreadable saved game");
                None
            }
        }
    };
    Ok(TableState {
        open,
        deck_ids,
        saved_game,
    })
}

/// The screen subscribes to the table: it receives the view and then the patches.
/// With what a spectator sees, if it is one (`None`: there is no spectator view).
fn with_spectator_view<T>(state: &AppState, f: impl FnOnce(&mut SpectatorView) -> T) -> Option<T> {
    let mut m = state.spectator.lock().ok()?;
    m.as_mut().map(f)
}

/// So that the phone screen does not turn off while a table is open (and
/// does so again on leaving). A failure is only logged: it does not prevent playing.
fn keep_screen_on(app: &AppHandle, on: bool) {
    if let Err(e) = crate::android::keep_screen_on(app, crate::android::ScreenUse::Table, on) {
        tracing::warn!("keep screen on ({on}): {e:?}");
    }
}

#[tauri::command]
pub fn table_subscribe(
    app: AppHandle,
    state: State<'_, AppState>,
    channel: Channel<TableMessage>,
) -> AppResult<()> {
    // Any table being watched (local, networked, as spectator or replay).
    keep_screen_on(&app, true);
    if !state.has_game() {
        if let Some(()) = with_spectator_view(&state, |v| v.subscribe(channel.clone())) {
            return Ok(());
        }
    }
    with_session(&state, |s| {
        s.subscribe(channel);
        Ok(())
    })
}

#[tauri::command]
pub fn table_view(state: State<'_, AppState>) -> AppResult<TableView> {
    if !state.has_game() {
        if let Some(v) = with_spectator_view(&state, |v| v.view.clone()) {
            return Ok(v);
        }
    }
    with_session(&state, |s| Ok(s.view()))
}

/// Switches to watching (and playing) as another player of the local game. Over the network,
/// `Rejected { reason: "online" }`.
#[tauri::command]
pub fn table_view_as(state: State<'_, AppState>, player: PlayerId) -> AppResult<()> {
    with_session(&state, |s| s.switch_me(player))
}

#[tauri::command]
pub fn table_action(
    state: State<'_, AppState>,
    action: Action,
    as_player: Option<PlayerId>,
) -> AppResult<()> {
    if !state.has_game() && state.has_spectator() {
        return Err(AppError::new(ErrorCode::Rejected).with("reason", "spectator"));
    }
    with_session(&state, |s| s.action(action, as_player))?;
    save_if_due(&state, false);
    Ok(())
}

/// The cards a linked effect would reach if it were made now, for the dialog that makes it or
/// changes the one in force (`editing`).
#[tauri::command]
pub fn table_effect_reach(
    state: State<'_, AppState>,
    effect: NewEffect,
    player: PlayerId,
    editing: Option<u32>,
) -> AppResult<Vec<CardId>> {
    use table_engine::linked::{asked_over, would_reach};
    with_session(&state, |s| {
        Ok(asked_over(s.on_screen(), player, editing, |p, me| {
            would_reach(p, me, &effect)
        }))
    })
}

/// Every subtype in English, with its name in the interface language if it is known: the types
/// of the cards are kept in English and the screen writes them.
#[tauri::command]
pub fn table_subtypes(lang: DesignLang) -> Vec<(String, Option<String>)> {
    use tapete_core::design::language_types::{subtype_in, subtypes};
    subtypes()
        .iter()
        .map(|s| (s.clone(), subtype_in(s, lang).map(str::to_string)))
        .collect()
}

/// How the match (best of several) is going and who starts the game.
#[tauri::command]
pub fn table_match(state: State<'_, AppState>) -> AppResult<MatchView> {
    with_session(&state, |s| Ok(s.match_view()))
}

/// Which place each one finished in, when and by whom they fell (H1).
#[tauri::command]
pub fn table_summary(state: State<'_, AppState>) -> AppResult<GameSummary> {
    with_session(&state, |s| Ok(table_engine::summarize(&s.log)))
}

/// A deck's finished games and how it has done (H2). Apart from the
/// library details: playing does not change the deck's date.
#[tauri::command]
pub fn deck_games(state: State<'_, AppState>, deck: String) -> AppResult<DeckHistory> {
    games::of_deck(&state.db, &deck)
}

/// All finished games, of all decks: one page, from the most
/// recent to the oldest (J1).
#[tauri::command]
pub fn all_games(state: State<'_, AppState>, limit: u32, from: u32) -> AppResult<GeneralHistory> {
    games::all(&state.db, limit, from)
}

/// Deletes a game from the history.
#[tauri::command]
pub fn game_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    for sha in games::remove(&state.db, &id)? {
        crate::table::images::forget_from_history(&state, &sha);
    }
    Ok(())
}

/// What the host answers to a deck change, with a wait limit.
async fn host_answer(rx: tokio::sync::oneshot::Receiver<Result<(), String>>) -> AppResult<()> {
    match tokio::time::timeout(std::time::Duration::from_secs(10), rx).await {
        Ok(Ok(Ok(()))) => Ok(()),
        Ok(Ok(Err(reason))) => Err(AppError::new(ErrorCode::Rejected).with("reason", reason)),
        _ => Err(AppError::new(ErrorCode::Network).with("reason", "no_reply")),
    }
}

/// Changes the deck (and list) `player` plays the next game with, if the game allows it
/// (`TableConfig::deck_change`). It is a job (`table://progress`, `table://done`): the deck is
/// prepared like on starting. A networked guest sends it to the host, which holds the decks;
/// everyone is told (`TableMessage::DeckChanged`). It is checked before preparing, so as not to
/// make anyone wait for nothing.
#[tauri::command]
pub fn table_change_deck(
    app: AppHandle,
    state: State<'_, AppState>,
    player: PlayerId,
    deck_id: String,
    list: Option<String>,
) -> AppResult<u32> {
    let (format, unidentified) = with_session(&state, |s| {
        s.can_change_deck(player)?;
        // Only the host knows whether they are played.
        let unidentified = match s.net {
            Some(NetSession::Guest(_)) => Unidentified::IfAllowed,
            _ => Unidentified::of(s.config.unidentified),
        };
        Ok((s.config.format, unidentified))
    })?;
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
                unidentified,
            )
            .await?;
            let is_guest = with_session(&current_state, |s| {
                Ok(matches!(s.net, Some(NetSession::Guest(_))))
            })?;
            if is_guest {
                let name = deck.name.clone();
                let rx = with_session(&current_state, |s| match &mut s.net {
                    Some(NetSession::Guest(i)) => i.ask_deck_change(deck),
                    _ => Err(no_game()),
                })?;
                host_answer(rx).await?;
                // The guest's history goes under the deck it now plays with.
                crate::net::remember_my_deck(Some(crate::net::MyDeck {
                    deck_id,
                    list,
                    name,
                }));
                Ok(())
            } else {
                with_session(&current_state, |s| {
                    s.change_deck(player, deck, Some((deck_id, list)))
                })?;
                save_if_due(&current_state, true);
                Ok(())
            }
        }
        .await;
        current_state.jobs.unregister(job_id);
        let _ = app.emit(
            "table://done",
            TableDoneEvent {
                job_id,
                error: r.err(),
            },
        );
    });
    Ok(job_id)
}

/// Closes the finished game and opens the next one of the match.
#[tauri::command]
pub fn table_next_game(state: State<'_, AppState>) -> AppResult<()> {
    with_session(&state, |s| s.next_game())?;
    save_if_due(&state, true);
    Ok(())
}

/// Saves the game now (on closing the app or leaving the tab).
#[tauri::command]
pub fn table_save(state: State<'_, AppState>) -> AppResult<()> {
    save_if_due(&state, true);
    Ok(())
}

/// Leaves the table. With `save`, the game stays saved to
/// resume it later; without it, it is ended and forgotten.
#[tauri::command]
pub fn table_leave(app: AppHandle, state: State<'_, AppState>, save: bool) -> AppResult<()> {
    keep_screen_on(&app, false);
    if save {
        save_if_due(&state, true);
    }
    let mut m = state
        .table
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    // A replay from the history is not the saved game: leaving it
    // does not touch the file of the half-finished game.
    let was_replay = m
        .as_ref()
        .and_then(|s| s.replay.as_ref())
        .is_some_and(|r| r.from_history);
    if let Some(s) = m.as_mut() {
        s.close();
    }
    *m = None;
    drop(m);
    if let Ok(mut v) = state.spectator.lock() {
        if let Some(v) = v.as_mut() {
            v.close();
        }
        *v = None;
    }
    // Over the network, leaving the table is leaving the game.
    // A guest that leaves while connected no longer wants to return; with the
    // connection lost, it can (`net/rejoin.rs`).
    let connected = state.net.with_room(|s| match s {
        Some(crate::net::Room::Guest { connection, .. }) => connection
            .current
            .lock()
            .map(|c| c.is_some())
            .unwrap_or(false),
        _ => false,
    });
    if connected {
        crate::net::rejoin::forget(&state.db)?;
    }
    if let Some(room) = state.net.take_room() {
        tauri::async_runtime::spawn(room.close());
    }
    if !save && !was_replay {
        saved_game::erase(&state.paths.data);
    }
    Ok(())
}

/// Opens a game from the history to watch it (H3). There must be no
/// other open game; the screen subscribes afterwards, as to any
/// table.
#[tauri::command]
pub fn replay_open(state: State<'_, AppState>, id: String) -> AppResult<ReplayView> {
    let rejection = |m: &str| AppError::new(ErrorCode::Rejected).with("reason", m);
    if state.has_game() {
        return Err(rejection("game_is_open"));
    }
    let bytes = games::log(&state.db, &id)?.ok_or_else(|| rejection("no_log"))?;
    let s = Session::from_saved(saved_game::decode(&bytes)?)?;
    let v = s.replay_view()?;
    let mut m = state
        .table
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    if m.is_some() {
        return Err(rejection("game_is_open"));
    }
    *m = Some(s);
    Ok(v)
}

/// The Scryfall printings of the replay cards without a custom image
/// (it never reached this app before the game was saved): the screen
/// paints them with their original (`table_originals`). With a room open it is not
/// needed: whatever is missing is requested over the network.
#[tauri::command]
pub fn replay_missing_images(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    if state.net.with_room(|s| s.is_some()) {
        return Ok(Vec::new());
    }
    with_session(&state, |s| {
        Ok(crate::table::images::missing_images_of(
            &state,
            &[&s.log.initial, s.game()],
        ))
    })
}

/// Replays the game that just ended, in place.
#[tauri::command]
pub fn replay_current(state: State<'_, AppState>) -> AppResult<ReplayView> {
    with_session(&state, |s| {
        if s.game().end.is_none() {
            return Err(AppError::new(ErrorCode::Rejected).with("reason", "unfinished"));
        }
        s.enter_replay(false)
    })
}

/// Goes to a point of the replay (events applied) watching the game as
/// `as_player` (`None`: everything visible).
#[tauri::command]
pub fn replay_seek(
    state: State<'_, AppState>,
    pos: u32,
    as_player: Option<PlayerId>,
) -> AppResult<ReplayView> {
    with_session(&state, |s| s.replay_seek(pos, as_player))
}

/// Leaves the replay: returns to the finished game or, if it was opened from the
/// history, closes the table.
#[tauri::command]
pub fn replay_leave(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let from_history = with_session(&state, |s| {
        Ok(s.replay.as_ref().is_some_and(|r| r.from_history))
    })?;
    if from_history {
        return table_leave(app, state, false);
    }
    with_session(&state, |s| {
        s.exit_replay();
        Ok(())
    })
}

#[tauri::command]
pub async fn table_card_info(state: State<'_, AppState>, card: CardId) -> AppResult<CardRules> {
    let origin = with_session(&state, |s| {
        let p = s.on_screen();
        let c = p.cards.get(&card).ok_or_else(no_game)?;
        let (z, i) = p.location(card).ok_or_else(no_game)?;
        if !table_engine::visibility::sees(p, c, &z, i, s.viewer()) {
            return Err(AppError::new(ErrorCode::Rejected).with("reason", "NotPermitted"));
        }
        Ok(c.origin.clone())
    })?;
    let data = match &origin.scryfall_id {
        Some(id) => crate::scryfall::cache::read(&state.db, id)?.map(|(c, _)| c),
        None => None,
    };
    let faces = match &data {
        Some(d) if !d.card_faces.is_empty() => d
            .card_faces
            .iter()
            .map(|f| FaceRules {
                name: f.name.clone(),
                cost: f.mana_cost.clone(),
                kind: f.type_line.clone(),
                text: f.oracle_text.clone(),
                power: f.power.clone(),
                toughness: f.toughness.clone(),
                loyalty: None,
            })
            .collect(),
        Some(d) => vec![FaceRules {
            name: d.name.clone(),
            cost: d.cost(),
            kind: d.type_line.clone(),
            text: d.oracle_text.clone(),
            power: d.power.clone(),
            toughness: d.toughness.clone(),
            loyalty: d.loyalty.clone(),
        }],
        None => vec![FaceRules {
            name: origin.name.clone(),
            cost: origin.info.cost.clone(),
            kind: origin.info.kind.clone(),
            text: None,
            power: origin.info.power.clone(),
            toughness: origin.info.toughness.clone(),
            loyalty: origin.info.loyalty.clone(),
        }],
    };
    Ok(CardRules {
        name: origin.name,
        faces,
    })
}

/// A Scryfall card or token ready to be created on the table (tokens
/// not in the deck, copying real cards).
#[tauri::command]
pub async fn table_scryfall_origin(
    state: State<'_, AppState>,
    scryfall_id: String,
) -> AppResult<CardOrigin> {
    scryfall_origin(&state, scryfall_id).await
}

/// How long the card of a token is waited for: without a connection it appears without an image.
const TOKEN_WAIT: std::time::Duration = std::time::Duration::from_secs(6);

/// **The token a loyalty ability creates**, ready for `CreateToken`: the one in the deck of whoever
/// creates it if there is one, its card on Scryfall or, without either, one with its name.
#[tauri::command]
pub async fn table_token_for(
    state: State<'_, AppState>,
    token: TokenSpec,
    player: PlayerId,
) -> AppResult<TokenSource> {
    token_for(&state, token, player).await
}

/// The Jace token of «empower Jace», with the loyalty it enters with: the one of `player`'s deck, its
/// card on Scryfall or, without either, one with its name and its two abilities.
#[tauri::command]
pub async fn table_jace_for(
    state: State<'_, AppState>,
    player: PlayerId,
    loyalty: u32,
) -> AppResult<TokenSource> {
    let origin = match token_for(&state, TokenSpec::jace(), player).await? {
        TokenSource::Card { origin } => Some(origin),
        TokenSource::FromDeck { index } => with_session(&state, |s| {
            Ok(s.on_screen()
                .player(player)
                .and_then(|j| j.tokens.get(index as usize).cloned()))
        })?,
        TokenSource::Free { .. } => None,
    };
    Ok(TokenSource::Card {
        origin: TokenSpec::with_loyalty(
            origin.unwrap_or_else(|| TokenSpec::jace().plain()),
            loyalty,
        ),
    })
}

async fn token_for(state: &AppState, token: TokenSpec, player: PlayerId) -> AppResult<TokenSource> {
    let index = with_session(state, |s| {
        Ok(s.on_screen()
            .player(player)
            .and_then(|j| j.tokens.iter().position(|o| token.is(o))))
    })?;
    if let Some(i) = index {
        return Ok(TokenSource::FromDeck { index: i as u32 });
    }
    let found = tokio::time::timeout(TOKEN_WAIT, token_card(state, &token)).await;
    let origin = match found {
        Ok(Ok(Some(o))) => o,
        _ => token.plain(),
    };
    Ok(TokenSource::Card { origin })
}

async fn token_card(state: &AppState, token: &TokenSpec) -> AppResult<Option<CardOrigin>> {
    if let Some(id) = &token.scryfall_id {
        return scryfall_origin(state, id.clone()).await.map(Some);
    }
    let query = format!("{} t:token {}", exact_name(&token.name), EXTRAS);
    let cards = state.scryfall.search(&query, false, 60).await?;
    let same = cards.iter().find(|c| {
        token.is(&CardOrigin {
            deck_card: String::new(),
            name: c.name.clone(),
            faces: Vec::new(),
            back: ImageRef::Generic,
            scryfall_id: Some(c.id.clone()),
            info: crate::table::setup::info_of(&token_deck_card(&c.id), Some(c)),
        })
    });
    match same {
        Some(c) => {
            crate::scryfall::cache::save(&state.db, c)?;
            scryfall_origin(state, c.id.clone()).await.map(Some)
        }
        None => Ok(None),
    }
}

/// How many cards are accepted in one request for originals.
const MAX_ORIGINALS: usize = 1000;

/// **Originals in my language** (E9): resolves, in order and at its own pace, the
/// printing in `language` (or the English one) of each Scryfall card in `ids`
/// and reports each one through `table://originals` (`TableOriginal`). It returns
/// right away; what is already resolved is sent again without repeating requests. It is only for
/// this screen: nothing is sent to anyone.
#[tauri::command]
pub fn table_originals(app: AppHandle, ids: Vec<String>, language: String) -> AppResult<()> {
    use crate::table::originals::{card_language_for, claim, finish, localize, Claim};
    let language = card_language_for(&language)
        .ok_or_else(|| AppError::new(ErrorCode::InvalidInput))?
        .to_string();
    let mut seen = std::collections::BTreeSet::new();
    let ids: Vec<String> = ids
        .into_iter()
        .filter(|i| images::is_scryfall_id(i) && seen.insert(i.clone()))
        .take(MAX_ORIGINALS)
        .collect();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        for id in ids {
            match claim(&id, &language) {
                Claim::Wait => continue,
                Claim::Resend(o) => {
                    let _ = app.emit("table://originals", o);
                    continue;
                }
                Claim::Resolve => {}
            }
            let done = async {
                let card = match crate::scryfall::cache::read(&state.db, &id)? {
                    Some((c, _)) => c,
                    None => {
                        let c = state
                            .scryfall
                            .card(&id)
                            .await?
                            .ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
                        crate::scryfall::cache::save(&state.db, &c)?;
                        c
                    }
                };
                localize(
                    state.scryfall.as_ref(),
                    &images::folder(&state),
                    &card,
                    &language,
                )
                .await
            }
            .await;
            match done {
                // No other printing: it stays as it is (and is recorded, so as not to
                // ask again).
                Ok(faces) => {
                    let faces = faces.unwrap_or_default();
                    finish(&id, &language, Some(faces.clone()));
                    let _ = app.emit(
                        "table://originals",
                        crate::table::originals::TableOriginal {
                            scryfall_id: id,
                            language: language.clone(),
                            faces,
                        },
                    );
                }
                Err(e) => {
                    tracing::warn!("originals of {id}: {e:?}");
                    finish(&id, &language, None);
                }
            }
        }
    });
    Ok(())
}

/// The `app_settings` key that remembers the Scryfall id of a ghost card.
pub(crate) fn sparring_card_key(name: &str) -> String {
    format!("table.sparring.{name}")
}

/// The card the sparring ghost reacts with. The ghost's cards
/// go by name (`table_engine/assets/sparring/cards.json`): the first
/// time it is searched in Scryfall and its id is remembered in `app_settings`
/// (`table.sparring.<name>`).
#[tauri::command]
pub async fn table_sparring_card(
    state: State<'_, AppState>,
    name: String,
) -> AppResult<CardOrigin> {
    if table_engine::sparring::cards::by_name(&name).is_none() {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    let key = sparring_card_key(&name);
    let id = match crate::store::settings::get(&state.db, &key)? {
        Some(id) if images::is_scryfall_id(&id) => id,
        _ => {
            let col = state
                .scryfall
                .collection(&[crate::scryfall::models::Identifier::Name { name: name.clone() }])
                .await?;
            let c = col
                .data
                .into_iter()
                .next()
                .ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
            crate::scryfall::cache::save(&state.db, &c)?;
            crate::store::settings::set(&state.db, &key, &c.id)?;
            c.id
        }
    };
    scryfall_origin(&state, id).await
}

/// A Scryfall card as a table origin, with its images prepared.
async fn scryfall_origin(state: &AppState, scryfall_id: String) -> AppResult<CardOrigin> {
    if !images::is_scryfall_id(&scryfall_id) {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    let api = state.scryfall.as_ref();
    let card = match crate::scryfall::cache::read(&state.db, &scryfall_id)? {
        Some((c, _)) => c,
        None => {
            let c = api
                .card(&scryfall_id)
                .await?
                .ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
            crate::scryfall::cache::save(&state.db, &c)?;
            c
        }
    };
    let mut faces = Vec::new();
    let n = if card.is_dfc() { 2 } else { 1 };
    for i in 0..n {
        let Some((url, _)) = card.print_url(i) else {
            continue;
        };
        let face = i as u8;
        let path = images::scryfall_path(state, &scryfall_id, face);
        if !path.exists() {
            let bytes = api.download(&url).await?;
            let img = tapete_core::imaging::decode::decode(&bytes)?;
            images::save_scryfall(state, &scryfall_id, face, &img)?;
        }
        faces.push(ImageRef::Scryfall {
            id: scryfall_id.clone(),
            face,
            url,
        });
    }
    if faces.is_empty() {
        faces.push(ImageRef::Generic);
    }
    Ok(CardOrigin {
        deck_card: String::new(),
        name: card.name.clone(),
        faces,
        back: ImageRef::Generic,
        info: crate::table::setup::info_of(&token_deck_card(&scryfall_id), Some(&card)),
        scryfall_id: Some(scryfall_id),
    })
}

/// A token as a deck card, for what is read from its Scryfall one.
fn token_deck_card(scryfall_id: &str) -> tapete_core::model::DeckCard {
    tapete_core::model::DeckCard {
        id: String::new(),
        source: tapete_core::model::CardSource::Token {
            scryfall_id: scryfall_id.to_string(),
        },
        front: None,
        back: tapete_core::model::BackSpec::DeckDefault,
        edits: Default::default(),
        locked: false,
        meta: Default::default(),
        design: None,
        mark: None,
        own_data: None,
    }
}

/// A deck's own playmat (`deck: null`: the general one).
#[tauri::command]
pub fn table_playmat_get(
    state: State<'_, AppState>,
    deck: Option<String>,
) -> AppResult<Option<Playmat>> {
    playmat::own(&state, deck.as_deref())
}

/// Sets (or removes, with `origin: null`) the playmat of a deck or the general one.
#[tauri::command]
pub async fn table_playmat_set(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    deck: Option<String>,
    origin: Option<PlaymatSource>,
    look: PlaymatLook,
) -> AppResult<Option<Playmat>> {
    // An Android image arrives as `content://`: it is read through the system and
    // enters the store like any other.
    let origin = match origin {
        Some(PlaymatSource::File { path }) if crate::file_access::is_uri(&path) => {
            let bytes = crate::file_access::read_bytes(&app, &path, dice::IMAGE_CAP)?;
            let img = state.blobs.put_bytes(
                &state.db,
                &bytes,
                tapete_core::model::ImageOrigin::Upload,
            )?;
            Some(PlaymatSource::Blob { blob: img.blob })
        }
        other => other,
    };
    let t = match origin {
        Some(o) => Some(Playmat::with_look(
            playmat::import_file(&state, state.scryfall.as_ref(), &o).await?,
            look,
        )),
        None => None,
    };
    playmat::save(&state, deck.as_deref(), t.as_ref())?;
    Ok(t)
}

/// Changes only the veil and the blur (intensity and radius) of the existing playmat.
#[tauri::command]
pub fn table_playmat_settings(
    state: State<'_, AppState>,
    deck: Option<String>,
    look: PlaymatLook,
) -> AppResult<()> {
    if let Some(mut t) = playmat::own(&state, deck.as_deref())? {
        t.set_look(look);
        playmat::save(&state, deck.as_deref(), Some(&t))?;
    }
    Ok(())
}

/// Brings to the open game the playmat this deck has now (its own or,
/// without it, the general one) so that the others see it: one more `ChangePlaymat`.
/// Without a game or if it has not changed, it does nothing. The veil and the blur belong
/// to each screen and do not travel.
#[tauri::command]
pub async fn table_playmat_in_game(state: State<'_, AppState>, deck: String) -> AppResult<()> {
    if !state.has_game() {
        return Ok(());
    }
    let fresh = match playmat::of_deck(&state, &deck)? {
        Some(t) => Some(playmat::for_table(&state, &t.blob)?),
        None => None,
    };
    let same = with_session(&state, |s| Ok(s.my_playmat() == fresh.as_ref()))?;
    if same {
        return Ok(());
    }
    with_session(&state, |s| {
        s.action(Action::ChangePlaymat { playmat: fresh }, None)
    })?;
    save_if_due(&state, false);
    Ok(())
}

/// The look of the player's dice and coin.
#[tauri::command]
pub fn table_dice_get(state: State<'_, AppState>) -> AppResult<DiceLookView> {
    dice::view(&state)
}

/// Saves the look of the dice (the image, the one it already had or none).
#[tauri::command]
pub fn table_dice_set(state: State<'_, AppState>, look: DiceLook) -> AppResult<DiceLookView> {
    dice::save(&state, &look)?;
    dice::view(&state)
}

/// Puts an image from the device on the dice (or removes it, with `path: null`).
#[tauri::command]
pub fn table_dice_image(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: Option<String>,
) -> AppResult<DiceLookView> {
    let image = match path {
        Some(r) => {
            let bytes = crate::file_access::read_bytes(&app, &r, dice::IMAGE_CAP)?;
            Some(dice::import_image_bytes(&state, &bytes)?)
        }
        None => None,
    };
    let look = DiceLook {
        image,
        ..dice::read(&state)?
    };
    dice::save(&state, &look)?;
    dice::view(&state)
}

/// A deck's game lists and how many of its cards count (to
/// know whether one has to be chosen: more than fit in the format).
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeckGameLists {
    pub lists: Vec<GameList>,
    pub counted: u32,
    /// The names of its experimental cards (written by hand), one per copy: only in a game with
    /// `TableConfig::unidentified`, and not in `counted`.
    pub experimental: Vec<String>,
    /// Those of the ones its list has and were not found, likewise.
    pub missing: Vec<String>,
    /// The ids of all those cards: a list that names any of them is only played in such a game.
    pub experimental_ids: Vec<String>,
}

#[tauri::command]
pub fn table_lists(state: State<'_, AppState>, deck: String) -> AppResult<DeckGameLists> {
    let d = crate::store::decks::open(&state.db, &deck)?;
    let missing = missing_cards::of_deck(&state.db, &d)?;
    Ok(DeckGameLists {
        lists: game_lists::of_deck(&state.db, &deck)?,
        counted: counted_cards(&d),
        experimental: experimental_names(&d),
        experimental_ids: d
            .cards
            .iter()
            .filter(|c| c.own().is_some())
            .map(|c| c.id.clone())
            .chain(missing.iter().map(|m| m.id.clone()))
            .collect(),
        missing: missing.into_iter().map(|m| m.name).collect(),
    })
}

/// The names a deck's list has that were not found and are still not in it, one per copy.
#[tauri::command]
pub fn deck_missing_names(state: State<'_, AppState>, deck: String) -> AppResult<Vec<String>> {
    let d = crate::store::decks::open(&state.db, &deck)?;
    Ok(missing_cards::of_deck(&state.db, &d)?
        .into_iter()
        .map(|m| m.name)
        .collect())
}

/// Notes what loading a list into the deck did not find: instead of what there was (`replace`) or
/// after it. With no lines and `replace`, they are forgotten.
#[tauri::command]
pub fn deck_missing_note(
    state: State<'_, AppState>,
    deck: String,
    lines: Vec<MissingLine>,
    replace: bool,
) -> AppResult<()> {
    missing_cards::note(&state.db, &deck, &lines, replace)
}

/// The eligible copies of a deck with their data (from Scryfall or the design),
/// for the list editor. `unidentified`: the option of the game; an experimental deck shows its
/// experimental cards without it (`in_the_editor`).
#[tauri::command]
pub async fn table_list_cards(
    state: State<'_, AppState>,
    deck: String,
    unidentified: bool,
) -> AppResult<Vec<ListCard>> {
    let d = crate::store::decks::open(&state.db, &deck)?;
    let all = in_the_editor(&state, &d, unidentified)?;
    list_cards(&state, state.scryfall.as_ref(), &d, all).await
}

/// What is wrong (or only warns) in a list for a format.
#[tauri::command]
pub async fn table_list_check(
    state: State<'_, AppState>,
    deck: String,
    format: Format,
    list: GameList,
    unidentified: bool,
) -> AppResult<Vec<ListWarning>> {
    let d = crate::store::decks::open(&state.db, &deck)?;
    let all = in_the_editor(&state, &d, unidentified)?;
    let cards = list_cards(&state, state.scryfall.as_ref(), &d, all).await?;
    Ok(check(&cards, &list, format))
}

/// Saves (creates or replaces) a list; returns the saved one, with its id.
#[tauri::command]
pub fn table_list_save(
    state: State<'_, AppState>,
    deck: String,
    list: GameList,
) -> AppResult<GameList> {
    let saved = game_lists::save(&state.db, &deck, &list)?;
    // Who leads the deck may be another one now, and with it its combos.
    state.details.forget(&deck);
    Ok(saved)
}

#[tauri::command]
pub fn table_list_delete(state: State<'_, AppState>, deck: String, id: String) -> AppResult<()> {
    game_lists::remove(&state.db, &deck, &id)?;
    state.details.forget(&deck);
    Ok(())
}
