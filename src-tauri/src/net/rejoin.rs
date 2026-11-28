//! **Volver a una partida en red** de la que se cayó un invitado (se cortó la
//! red, se cerró la app, se durmió el equipo…). El anfitrión ya readmite a
//! quien vuelve por su nodo (`Anfitrion::admitir`) y le manda la partida
//! entera; lo que faltaba era recordar con qué código se entró.
//!
//! Se apunta en `app_settings` al recibir la partida (también al reconectar
//! o tras un traspaso, con el código del anfitrión de ahora) y se olvida
//! cuando ya no hay a qué volver: el anfitrión la cerró, rechazó la vuelta o
//! la persona salió a propósito estando conectada.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::code::Code;
use super::guest::JoinInfo;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::store::db::Db;
use crate::store::settings;

const KEY: &str = "red.vuelta";

/// Lo que se guarda (el código va en texto, como se pega).
#[derive(Serialize, Deserialize)]
struct SavedRejoin {
    #[serde(rename = "codigo")]
    code: String,
    #[serde(rename = "apodo")]
    nickname: String,
    #[serde(rename = "cuando_ms")]
    when_ms: u64,
}

/// La partida a la que se puede volver, para la pantalla.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RejoinInfo {
    #[serde(rename = "apodo")]
    pub nickname: String,
    /// Cuándo se recibió la partida por última vez (ms desde 1970).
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

/// Apunta la unión de un jugador (los espectadores no vuelven: entran a mirar).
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

/// El código y el apodo con los que volver (un código que ya no se lee, nada).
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
