//! Comandos de la partida en red: la identidad de la instalación y la
//! partida por código directo (crear, unirse, empezar y salir).

use std::time::Duration;

use mesa::format::Format;
use mesa::sparring::Intensity;
use mesa::{CardId, PlayerId};
use serde::{Deserialize, Serialize};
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

/// La identidad con la que se juega en red (clave pública, apodo, avatar).
#[tauri::command]
pub fn net_identity(state: State<'_, AppState>) -> AppResult<Identity> {
    identity::read(&state.db, &state.net.key())
}

/// Cambia el apodo y el avatar (una huella de blob o ninguno).
#[tauri::command]
pub fn net_identity_set(
    state: State<'_, AppState>,
    nickname: String,
    avatar: Option<String>,
) -> AppResult<Identity> {
    identity::save(&state.db, &nickname, avatar.as_deref())?;
    identity::read(&state.db, &state.net.key())
}

/// Guarda la identidad de la instalación en `ruta` (un fichero que permite
/// jugar como esta instalación: la pantalla avisa de que no se comparta). En
/// Android `ruta` es un `content://`: se escribe en la caché (privado) y se
/// copia al destino.
#[tauri::command]
pub fn net_identity_export(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<()> {
    let key = state.net.key();
    crate::file_access::write(&app, &path, Some("identidad.json"), |destination| {
        identity::export_identity(&key, destination)
    })
}

/// Cambia la identidad de esta instalación por la de un fichero exportado.
/// Con una partida, una sala o un salón abiertos no se puede (`Busy`).
#[tauri::command]
pub async fn net_identity_import(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> AppResult<Identity> {
    if state.net.busy() || state.has_game() || state.has_spectator() {
        return Err(AppError::new(ErrorCode::Busy).with("motivo", "partida"));
    }
    let fresh = {
        let copy = crate::file_access::read(&app, &path, Some("identidad.json"))?;
        let vault = crate::android::vault(&app);
        identity::import_file(&state.paths.data, &copy, vault.as_deref())?
    };
    state.net.change_key(fresh).await;
    crate::friends::sync_now::key_replaced(&app).await?;
    identity::read(&state.db, &state.net.key())
}

/// Qué hace esta app en la partida en red.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NetRole {
    #[serde(rename = "anfitrion")]
    Host,
    #[serde(rename = "jugador")]
    Player,
    #[serde(rename = "espectador")]
    Spectator,
}

/// La partida en red de esta app, para la pantalla.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NetState {
    #[serde(rename = "papel")]
    pub role: Option<NetRole>,
    /// El código para invitar (solo el anfitrión).
    #[serde(rename = "codigo")]
    pub code: Option<String>,
    /// Quién hay en la sala (solo el anfitrión; el invitado lo recibe por
    /// `red://aviso`).
    #[serde(rename = "sala")]
    pub room: Vec<RoomMember>,
    #[serde(rename = "empezada")]
    pub started: bool,
    /// Solo el anfitrión: si al salir la partida sigue con otro jugador (si
    /// no, se cierra para todos).
    #[serde(rename = "puedeCeder")]
    pub can_hand_over: bool,
}

fn busy() -> AppError {
    AppError::new(ErrorCode::Busy).with("motivo", "partida")
}

/// En una partida no se abre otra por código.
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

/// Abre una partida en red: levanta el nodo, empieza a atender a quien
/// llegue con el código y lo devuelve (`PB1-…`). `deck` es el nombre del
/// deck del anfitrión, para la sala.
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
    // Con relé, el código lleva el suyo: se espera (un poco) a tenerlo.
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
    AppError::new(ErrorCode::NotFound).with("motivo", "sin_sala")
}

/// Cambia cómo se llama esta app en la sala de espera: el anfitrión se lo
/// cuenta a todos al momento; un invitado se lo pide al anfitrión, que hace
/// lo mismo. Sin sala, `NotFound`.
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

/// El anfitrión cambia el deck con el que se le ve en la sala de espera (el
/// suyo se prepara al empezar, no hace falta antes). `None`: sin deck.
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

/// Un invitado cambia el deck (y la lista) con el que juega, ya en la sala de
/// espera: lo prepara y se lo manda al anfitrión, que se lo cuenta a todos. Es
/// un trabajo (`mesa://progress`, `mesa://done`), como unirse.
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
            let deck =
                prepare_deck(&app, &current_state, p, &deck_id, list.as_deref(), format).await?;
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
        "mesa://done",
        TableDoneEvent {
            job_id,
            error: r.err(),
        },
    );
}

/// Se une a la partida de un código: prepara el deck (si juega) y conecta.
/// Es un trabajo (`mesa://progress`, `mesa://done`); un rechazo del
/// anfitrión llega como error `Rejected` con su `motivo`.
/// Con qué se une la pantalla a una partida.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JoinRequest {
    /// El código del anfitrión (`PB1-…`).
    #[serde(rename = "codigo")]
    pub code: String,
    #[serde(rename = "apodo")]
    pub nickname: String,
    #[serde(rename = "rol")]
    pub role: RoomRole,
    /// El deck con el que juega (los espectadores no traen).
    pub deck_id: Option<String>,
    #[serde(rename = "lista")]
    pub list: Option<String>,
    /// El formato con el que se comprueba la lista.
    #[serde(rename = "formato")]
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
            deck_id.ok_or_else(|| AppError::new(ErrorCode::InvalidInput).with("motivo", "deck"))?,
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
                    let d =
                        prepare_deck(&app, &current_state, p, id, list.as_deref(), format).await?;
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

/// La partida en red de la que se cayó este invitado y a la que puede volver
/// (`red/vuelta.rs`), si la hay.
#[tauri::command]
pub fn net_rejoin_info(state: State<'_, AppState>) -> AppResult<Option<RejoinInfo>> {
    rejoin::read(&state.db)
}

/// Ya no se quiere volver a esa partida.
#[tauri::command]
pub fn net_rejoin_forget(state: State<'_, AppState>) -> AppResult<()> {
    rejoin::forget(&state.db)
}

/// Vuelve a la partida en red de la que se cayó: se une con el mismo código
/// y, como el anfitrión lo reconoce por su nodo, recupera su asiento y la
/// partida entera (no hace falta deck). Vale también con la mesa abierta tras
/// perder la conexión (la sesión de invitado se pone al día). Si el
/// anfitrión ya no la tiene, la olvida.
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
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("motivo", "sin_vuelta"))?;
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
                    // Ya no hay a qué volver (cerrada, otra partida, expulsado).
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

/// El anfitrión empieza la partida con los de la sala que trajeron deck.
/// `config` trae al anfitrión (el jugador 0, con su deck) y lo que eligió de
/// los invitados; `invitados` son sus conexiones por asiento (vacío, por orden
/// de llegada). En red no hay sparring. Es un trabajo, como `mesa_empezar`.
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
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("motivo", "sin_sala"))?;
    // El anfitrión y, tras él, lo que eligió de cada invitado (color y
    // equipo), por el mismo orden que `invitados`.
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

/// Movimiento en vivo (E7): la pantalla arrastra una carta (o mueve su
/// cursor, sin carta) por el tablero de `tablero`, en coordenadas 0–10.000.
/// Va por datagrama al anfitrión, que lo reparte; sin partida en red o
/// siendo espectador, no hace nada. Nada de esto se guarda.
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

/// Señala una carta o a un jugador: un aro de 2 s en todas las pantallas.
#[tauri::command]
pub fn table_signal(state: State<'_, AppState>, card: Option<CardId>, a: Option<PlayerId>) {
    crate::net::latency::send_signal(&state, card, a);
}

/// Sale de la partida en red (en la sala o empezada): el anfitrión la
/// cierra para todos, el invitado se despide. La mesa la cierra `mesa_salir`.
#[tauri::command]
pub async fn net_leave(state: State<'_, AppState>) -> AppResult<()> {
    if let Some(s) = state.net.take_room() {
        s.close().await;
    }
    Ok(())
}

/// El anfitrión expulsa a un jugador de la partida (por su asiento): corta su conexión, ya no
/// entra y, con la partida empezada, se le da por eliminado. Antes iba por el servidor de salas
/// (retirado en el plan Tapete, D7), que con un código directo no llegaba a encontrar el nodo.
#[tauri::command]
pub fn net_kick(app: AppHandle, state: State<'_, AppState>, player: u8) -> AppResult<()> {
    use crate::net::table::Table;
    let host_state = state
        .net
        .with_room(|s| match s {
            Some(Room::Host { host_state, .. }) => Some(host_state.clone()),
            _ => None,
        })
        .ok_or_else(|| AppError::new(ErrorCode::Rejected).with("motivo", "no_anfitrion"))?;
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
                if let Err(e) = s.act_for(me, mesa::Action::Eliminate { player, by: None }) {
                    tracing::warn!(error = ?e.code, "no se pudo eliminar al expulsado");
                }
            }
        }),
        None => host_state.notify_room(&table),
    }
    Ok(())
}
