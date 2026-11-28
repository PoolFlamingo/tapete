//! **The images of a networked game** (E8, E9).
//!
//! - **Custom** (uploaded, touched up or designed cards, own playmats and
//!   backs): they travel over the network, requested by their SHA-256 fingerprint. Each
//!   guest requests them from the host over its connection (one stream per
//!   image); the host, if it does not have it, requests it from its owner and keeps
//!   it. That way nobody needs anyone's address but the
//!   host's (the mesh between everyone arrives with Phase F).
//! - **From Scryfall**: they do not travel; each one downloads them from `cards.scryfall.io`
//!   (the card's `url`, checked by `sources::ExternalFetcher`).
//!
//! They are requested **when the screen asks for them** (`pbimg://…/m/`, through the
//! protocol handler): what is in sight arrives first.
//!
//! On arriving, the limit and the fingerprint are checked and it is sanitized (decoded and
//! re-encoded with `sanitize_image_to`). The sanitized one is saved where
//! the own one is (`mesa/<2 hex>/<sha256>.jpg`, the one the screen sees) and the
//! received bytes in `mesa/r/` (those giving the fingerprint, to pass them to
//! another). Everything is cache: if deleted, it is requested again.
//!
//! Only images of the current game are served: whoever knows the node cannot
//! ask for anything else.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use iroh::endpoint::{Connection, RecvStream, SendStream};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use table_engine::model::{CardOrigin, Game, ImageRef};
use table_engine::view::TableView;
use table_engine::PlayerId;

use super::host::Host;
use super::node::net_error;
use super::protocol::{read_frame, write_frame};
use super::table::Table;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::store::blobs::{is_fingerprint, write_atomic};
use crate::table::images::{custom_path_in, scryfall_path_in};

/// The most a card and a playmat may weigh on arrival.
pub const CARD_CAP: usize = 4 * 1024 * 1024;
pub const PLAYMAT_CAP: usize = 8 * 1024 * 1024;
/// The maximum dimension after sanitizing.
const CARD_MAX: (u32, u32) = (745, 1040);
const PLAYMAT_MAX: (u32, u32) = (2560, 1600);
/// How long an image is waited for before giving up.
const TIMEOUT: Duration = Duration::from_secs(30);
/// Scryfall downloads at once.
const AT_ONCE: usize = 4;

/// The request for an image (a frame with its JSON).
#[derive(Debug, Serialize, Deserialize)]
struct ImageRequest {
    sha256: String,
}

/// What is known about a custom image in the game: whose it is and whether it is
/// a playmat (another limit and another size).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageOwner {
    pub owner: PlayerId,
    pub playmat: bool,
}

fn faces(o: &CardOrigin) -> impl Iterator<Item = &ImageRef> {
    o.faces.iter().chain(std::iter::once(&o.back))
}

fn is_custom(r: &ImageRef, sha: &str) -> bool {
    matches!(r, ImageRef::Custom { sha256, .. } if sha256 == sha)
}

fn scryfall_url<'a>(r: &'a ImageRef, id: &str, face: u8) -> Option<&'a str> {
    match r {
        ImageRef::Scryfall {
            id: i,
            face: c,
            url,
        } if i == id && *c == face => Some(url),
        _ => None,
    }
}

/// Whose the custom image `sha` in the game is (or `None`: it is not there).
pub fn in_game(p: &Game, sha: &str) -> Option<ImageOwner> {
    for j in &p.players {
        if j.playmat.as_ref().is_some_and(|t| is_custom(t, sha)) {
            return Some(ImageOwner {
                owner: j.id,
                playmat: true,
            });
        }
        if is_custom(&j.back, sha) || j.tokens.iter().flat_map(faces).any(|r| is_custom(r, sha)) {
            return Some(ImageOwner {
                owner: j.id,
                playmat: false,
            });
        }
    }
    p.cards
        .values()
        .find(|c| faces(&c.origin).any(|r| is_custom(r, sha)))
        .map(|c| ImageOwner {
            owner: c.owner,
            playmat: false,
        })
}

/// The same in a spectator's view (only what they see).
pub fn in_view(v: &TableView, sha: &str) -> Option<ImageOwner> {
    for j in &v.players {
        if j.playmat.as_ref().is_some_and(|t| is_custom(t, sha)) {
            return Some(ImageOwner {
                owner: j.id,
                playmat: true,
            });
        }
        if is_custom(&j.back, sha) {
            return Some(ImageOwner {
                owner: j.id,
                playmat: false,
            });
        }
    }
    v.cards
        .iter()
        .find(|c| {
            is_custom(&c.back, sha)
                || c.origin
                    .as_ref()
                    .is_some_and(|o| faces(o).any(|r| is_custom(r, sha)))
        })
        .map(|c| ImageOwner {
            owner: c.owner,
            playmat: false,
        })
}

/// The `url` of a Scryfall image of the game.
pub fn url_in_game(p: &Game, id: &str, face: u8) -> Option<String> {
    p.players
        .iter()
        .flat_map(|j| {
            j.tokens
                .iter()
                .flat_map(faces)
                .chain(std::iter::once(&j.back))
        })
        .chain(p.cards.values().flat_map(|c| faces(&c.origin)))
        .find_map(|r| scryfall_url(r, id, face))
        .map(str::to_string)
}

pub fn url_in_view(v: &TableView, id: &str, face: u8) -> Option<String> {
    v.cards
        .iter()
        .flat_map(|c| {
            c.origin
                .iter()
                .flat_map(faces)
                .chain(std::iter::once(&c.back))
        })
        .chain(v.players.iter().map(|j| &j.back))
        .find_map(|r| scryfall_url(r, id, face))
        .map(str::to_string)
}

/// Whose a custom image in what this app has open is.
pub fn find<M: Table>(table: &M, sha: &str) -> Option<ImageOwner> {
    // The current one and, in a replay, that of the point being watched (a token that
    // is no longer there).
    table
        .with_session(|s| {
            s.as_ref()
                .and_then(|s| in_game(s.game(), sha).or_else(|| in_game(s.on_screen(), sha)))
        })
        .or_else(|| table.spectator_view(|m| m.as_ref().and_then(|m| in_view(&m.view, sha))))
}

fn find_url<M: Table>(table: &M, id: &str, face: u8) -> Option<String> {
    table
        .with_session(|s| {
            s.as_ref().and_then(|s| {
                url_in_game(s.game(), id, face).or_else(|| url_in_game(s.on_screen(), id, face))
            })
        })
        .or_else(|| {
            table.spectator_view(|m| m.as_ref().and_then(|m| url_in_view(&m.view, id, face)))
        })
}

/// The received bytes (those giving the fingerprint) of someone else's image.
pub fn raw_path(folder: &Path, sha: &str) -> PathBuf {
    let two = sha.get(..2).unwrap_or("00");
    folder.join("r").join(two).join(format!("{sha}.jpg"))
}

fn fingerprint(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// The bytes with fingerprint `sha`, if this app has them: the received ones or,
/// if it is its own, the one it prepared.
fn raw_bytes(folder: &Path, sha: &str) -> Option<Vec<u8>> {
    if let Ok(b) = std::fs::read(raw_path(folder, sha)) {
        return Some(b);
    }
    std::fs::read(custom_path_in(folder, sha))
        .ok()
        .filter(|b| fingerprint(b) == sha)
}

/// Whether the image can already be shown.
pub fn have_it(folder: &Path, sha: &str) -> bool {
    custom_path_in(folder, sha).exists()
}

/// One lock per image and folder: two asking for the same one wait for the
/// first (with the folder, several tables in one process do not wait for each
/// other: the host brings the one a guest asks for).
fn lock_for(folder: &Path, key: &str) -> Arc<tokio::sync::Mutex<()>> {
    static IN_FLIGHT: OnceLock<Mutex<BTreeMap<String, Arc<tokio::sync::Mutex<()>>>>> =
        OnceLock::new();
    let m = IN_FLIGHT.get_or_init(Mutex::default);
    let mut g = match m.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    };
    // Those nobody waits for any more, out.
    g.retain(|_, c| Arc::strong_count(c) > 1);
    g.entry(format!("{}|{key}", folder.display()))
        .or_default()
        .clone()
}

/// Sanitizes and saves a received image with the fingerprint checked.
async fn save(folder: &Path, sha: &str, bytes: Vec<u8>, playmat: bool) -> AppResult<()> {
    let (w, h) = if playmat { PLAYMAT_MAX } else { CARD_MAX };
    let folder = folder.to_path_buf();
    let sha = sha.to_string();
    tokio::task::spawn_blocking(move || {
        let cleaned = crate::sources::sanitize_image_to(&bytes, w, h)?;
        write_atomic(&raw_path(&folder, &sha), &bytes)?;
        write_atomic(&custom_path_in(&folder, &sha), &cleaned)
    })
    .await
    .map_err(|_| AppError::new(ErrorCode::Internal))?
}

/// Requests image `sha` over connection `conn` and saves it.
pub async fn fetch(conn: &Connection, folder: &Path, sha: &str, playmat: bool) -> AppResult<()> {
    if !is_fingerprint(sha) {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    let lock = lock_for(folder, sha);
    let _g = lock.lock().await;
    if have_it(folder, sha) {
        return Ok(());
    }
    let cap = if playmat { PLAYMAT_CAP } else { CARD_CAP };
    let bytes = tokio::time::timeout(TIMEOUT, async {
        let (mut tx, mut rx) = conn.open_bi().await.map_err(net_error)?;
        let request_bytes = serde_json::to_vec(&ImageRequest {
            sha256: sha.to_string(),
        })
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
        write_frame(&mut tx, &request_bytes, 256)
            .await
            .map_err(net_error)?;
        let _ = tx.finish();
        read_frame(&mut rx, cap).await.map_err(net_error)
    })
    .await
    .map_err(|_| AppError::new(ErrorCode::Network).with("reason", "no_reply"))??;
    if bytes.is_empty() {
        return Err(AppError::new(ErrorCode::NotFound).with("image", sha));
    }
    if fingerprint(&bytes) != sha {
        tracing::warn!(
            sha,
            "an image arrived with another fingerprint: discarding it"
        );
        return Err(AppError::new(ErrorCode::Image).with("reason", "fingerprint"));
    }
    save(folder, sha, bytes, playmat).await
}

/// Serves an image stream: reads what is requested and sends it (or an empty one if
/// it does not have it or it is not part of the game). On the host, what it does not have it
/// first requests from its owner.
async fn serve_one<M: Table>(
    mut tx: SendStream,
    mut rx: RecvStream,
    table: M,
    host_state: Option<Arc<Host>>,
) -> AppResult<()> {
    let request_bytes = tokio::time::timeout(Duration::from_secs(5), read_frame(&mut rx, 256))
        .await
        .map_err(|_| AppError::new(ErrorCode::Network))?
        .map_err(net_error)?;
    let ImageRequest { sha256: sha } = serde_json::from_slice(&request_bytes)
        .map_err(|_| AppError::new(ErrorCode::InvalidInput))?;
    let folder = table.folder();
    let mut bytes = Vec::new();
    if is_fingerprint(&sha) {
        if let Some(from) = find(&table, &sha) {
            if raw_bytes(&folder, &sha).is_none() {
                if let Some(conn) = host_state
                    .as_ref()
                    .and_then(|a| a.connection_of(from.owner))
                {
                    if let Err(e) = fetch(&conn, &folder, &sha, from.playmat).await {
                        tracing::info!(code = ?e.code, "could not fetch an image from its owner");
                    }
                }
            }
            bytes = raw_bytes(&folder, &sha).unwrap_or_default();
        }
    }
    write_frame(&mut tx, &bytes, PLAYMAT_CAP)
        .await
        .map_err(net_error)?;
    let _ = tx.finish();
    // Let them arrive before dropping the stream.
    let _ = tx.stopped().await;
    Ok(())
}

/// Serves the image streams opened by the other side of `conn`.
pub async fn serve_connection<M: Table>(conn: Connection, table: M, host_state: Option<Arc<Host>>) {
    while let Ok((tx, rx)) = conn.accept_bi().await {
        let table = table.clone();
        let host_state = host_state.clone();
        tokio::spawn(async move {
            if let Err(e) = serve_one(tx, rx, table, host_state).await {
                tracing::info!(code = ?e.code, "could not serve an image");
            }
        });
    }
}

/// Whoever connects directly through `proxy-builder/img/1` (Phase F: the mesh).
pub async fn serve<M: Table>(conn: Connection, table: M) {
    serve_connection(conn, table, None).await;
}

/// A Scryfall image of the game: downloaded from its `url`.
pub async fn download_scryfall<M: Table>(table: &M, id: &str, face: u8) -> AppResult<()> {
    static PERMITS: OnceLock<tokio::sync::Semaphore> = OnceLock::new();
    let folder = table.folder();
    let path = scryfall_path_in(&folder, id, face);
    let lock = lock_for(&folder, &format!("s-{id}-{face}"));
    let _g = lock.lock().await;
    if path.exists() {
        return Ok(());
    }
    let url = find_url(table, id, face).ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
    let _permit = PERMITS
        .get_or_init(|| tokio::sync::Semaphore::new(AT_ONCE))
        .acquire()
        .await
        .map_err(|_| AppError::new(ErrorCode::Internal))?;
    let bytes = crate::sources::ExternalFetcher::new()?
        .download(&url, CARD_CAP)
        .await?;
    tokio::task::spawn_blocking(move || {
        let cleaned = crate::sources::sanitize_image_to(&bytes, CARD_MAX.0, CARD_MAX.1)?;
        write_atomic(&path, &cleaned)
    })
    .await
    .map_err(|_| AppError::new(ErrorCode::Internal))?
}

/// The custom images of a game (of all players): faces,
/// tokens, backs and playmats, each with whether it is a playmat.
pub fn custom_images_of(p: &Game) -> Vec<(String, bool)> {
    let mut out: BTreeMap<String, bool> = BTreeMap::new();
    let mut insert = |r: &ImageRef, playmat: bool| {
        if let ImageRef::Custom { sha256, .. } = r {
            out.entry(sha256.clone()).or_insert(playmat);
        }
    };
    for j in &p.players {
        if let Some(t) = &j.playmat {
            insert(t, true);
        }
        insert(&j.back, false);
        for f in &j.tokens {
            faces(f).for_each(|r| insert(r, false));
        }
    }
    for c in p.cards.values() {
        faces(&c.origin).for_each(|r| insert(r, false));
    }
    out.into_iter().collect()
}

/// On the guest: brings in advance, without hurry and a few at a time, all the
/// custom images of the game it does not have yet. That way the others'
/// cards are already there when they play them (before, they arrived when the screen asked,
/// with the card empty for a while). It waits until it has the game; whatever fails is
/// requested again when the screen asks for it.
pub async fn preload_guest<M: Table>(table: M, conn: Connection) {
    let mut custom_ones = Vec::new();
    for _ in 0..60 {
        custom_ones = table.with_session(|s| {
            s.as_ref()
                .map(|s| custom_images_of(s.game()))
                .unwrap_or_default()
        });
        if !custom_ones.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let folder = table.folder();
    let missing: Vec<(String, bool)> = custom_ones
        .into_iter()
        .filter(|(sha, _)| !have_it(&folder, sha))
        .collect();
    use futures::StreamExt;
    futures::stream::iter(missing)
        .for_each_concurrent(AT_ONCE, |(sha, playmat)| {
            let conn = conn.clone();
            let folder = folder.clone();
            async move {
                let _ = fetch(&conn, &folder, &sha, playmat).await;
            }
        })
        .await;
}

/// On the host: the same as `preload_guest`, but each image is requested
/// from its owner. Without this, the host only had those it had got to see, and
/// the replay of the game showed a card back instead of the others'
/// cards that never came out (the history only copies what is in the cache). Images
/// are saved by their fingerprint: the same deck again takes no more space.
pub async fn preload_host<M: Table>(table: M, host_state: Arc<Host>) {
    let folder = table.folder();
    let missing: Vec<(String, bool, PlayerId)> = table.with_session(|s| {
        s.as_ref()
            .map(|s| {
                let p = s.game();
                custom_images_of(p)
                    .into_iter()
                    .filter(|(sha, _)| !have_it(&folder, sha))
                    .filter_map(|(sha, playmat)| in_game(p, &sha).map(|d| (sha, playmat, d.owner)))
                    .collect()
            })
            .unwrap_or_default()
    });
    use futures::StreamExt;
    futures::stream::iter(missing)
        .for_each_concurrent(AT_ONCE, |(sha, playmat, owner)| {
            // If its owner is not connected, it will be requested when the screen asks for it.
            let conn = host_state.connection_of(owner);
            let folder = folder.clone();
            async move {
                if let Some(conn) = conn {
                    let _ = fetch(&conn, &folder, &sha, playmat).await;
                }
            }
        })
        .await;
}

/// What is needed to bring a custom image: the connection to request it
/// over.
pub enum ImageSource {
    /// This app is the host: from its owner.
    Host(Arc<Host>),
    /// This app is a guest: from the host.
    Guest(Connection),
}

/// Brings a custom image of the game that the screen wants to see.
pub async fn fetch_custom<M: Table>(table: &M, source: ImageSource, sha: &str) -> AppResult<()> {
    let from = find(table, sha).ok_or_else(|| AppError::new(ErrorCode::NotFound))?;
    let conn = match source {
        ImageSource::Host(a) => a
            .connection_of(from.owner)
            .ok_or_else(|| AppError::new(ErrorCode::NotFound))?,
        ImageSource::Guest(c) => c,
    };
    fetch(&conn, &table.folder(), sha, from.playmat).await
}

/// The screen asks for a table image that is not there: the Scryfall one is
/// always downloaded from its `url`; the custom one, over the network if there is a networked game.
pub async fn ensure<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    img: &crate::table::images::TableImage,
) -> AppResult<()> {
    use tauri::Manager;
    let table = super::table::AppTable(app.clone());
    // The Scryfall ones go through nobody: also without a room (a history
    // replay, a deleted cache).
    if let crate::table::images::TableImage::Scryfall(id, face) = img {
        return download_scryfall(&table, id, *face).await;
    }
    let current_state = app.state::<crate::state::AppState>();
    let source = current_state.net.with_room(|s| match s {
        Some(super::Room::Host { host_state, .. }) => Some(ImageSource::Host(host_state.clone())),
        Some(super::Room::Guest { connection, .. }) => {
            connection.connection().map(ImageSource::Guest)
        }
        None => None,
    });
    let Some(source) = source else {
        return Err(AppError::new(ErrorCode::NotFound));
    };
    match img {
        crate::table::images::TableImage::Custom(sha) => fetch_custom(&table, source, sha).await,
        crate::table::images::TableImage::Scryfall(..) => Ok(()),
    }
}
