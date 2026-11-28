//! **Returning to a networked game** a guest dropped from (the network was
//! cut, the app was closed, the computer went to sleep…). The host already readmits
//! whoever returns by their node (`Host::admit`) and sends them the whole
//! game; what was missing was remembering which code was used to enter.
//!
//! It is recorded in `app_settings` on receiving the game (also on reconnecting
//! or after a handover, with the current host's code) and is forgotten
//! when there is nothing to return to any more: the host closed it, rejected the return or
//! the person left on purpose while connected.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::code::Code;
use super::guest::JoinInfo;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::store::db::Db;
use crate::store::settings;

const KEY: &str = "red.vuelta";

/// What is saved (the code goes as text, as pasted).
#[derive(Serialize, Deserialize)]
struct SavedRejoin {
    #[serde(rename = "codigo")]
    code: String,
    #[serde(rename = "apodo")]
    nickname: String,
    #[serde(rename = "cuando_ms")]
    when_ms: u64,
}

/// The game that can be returned to, for the screen.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RejoinInfo {
    #[serde(rename = "apodo")]
    pub nickname: String,
    /// When the game was last received (ms since 1970).
    #[ts(type = "number")]
    #[serde(rename = "cuandoMs")]
    pub when_ms: u64,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Records a player's join (spectators do not return: they come in to watch).
pub fn remember(db: &Db, u: &JoinInfo) -> AppResult<()> {
    let g = SavedRejoin {
        code: u.code.to_text()?,
        nickname: u.nickname.clone(),
        when_ms: now_ms(),
    };
    let j = serde_json::to_string(&g)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    settings::set(db, KEY, &j)
}

pub fn forget(db: &Db) -> AppResult<()> {
    settings::set(db, KEY, "")
}

fn saved_rejoin(db: &Db) -> AppResult<Option<SavedRejoin>> {
    Ok(settings::get(db, KEY)?
        .filter(|v| !v.is_empty())
        .and_then(|v| serde_json::from_str(&v).ok()))
}

pub fn read(db: &Db) -> AppResult<Option<RejoinInfo>> {
    Ok(saved_rejoin(db)?.map(|g| RejoinInfo {
        nickname: g.nickname,
        when_ms: g.when_ms,
    }))
}

/// The code and nickname to return with (a code that can no longer be read, nothing).
pub fn to_rejoin(db: &Db) -> AppResult<Option<(Code, String)>> {
    Ok(saved_rejoin(db)?.and_then(|g| Code::from_text(&g.code).ok().map(|c| (c, g.nickname))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::protocol::RoomRole;

    fn join_info() -> JoinInfo {
        let k = iroh::SecretKey::generate();
        JoinInfo {
            code: Code {
                addr: iroh::EndpointAddr::new(k.public()),
                secret: crate::net::code::new_secret().unwrap(),
            },
            nickname: "Ana".into(),
            role: RoomRole::Player,
            deck: None,
        }
    }

    #[test]
    fn remembered_and_forgotten() {
        let db = Db::in_memory().unwrap();
        assert_eq!(read(&db).unwrap(), None);
        let u = join_info();
        remember(&db, &u).unwrap();
        assert_eq!(read(&db).unwrap().unwrap().nickname, "Ana");
        let (c, nickname) = to_rejoin(&db).unwrap().unwrap();
        assert_eq!(c.secret, u.code.secret);
        assert_eq!(nickname, "Ana");
        forget(&db).unwrap();
        assert_eq!(read(&db).unwrap(), None);
        assert!(to_rejoin(&db).unwrap().is_none());
    }
}
