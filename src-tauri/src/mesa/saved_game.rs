//! **La partida en curso, en un fichero**: `app_data_dir/partidas/actual.json.gz`
//! (el registro entero comprimido). Se guarda al salir y cada pocos
//! eventos, y al volver a «Jugar» se puede seguir. No va en la base de
//! datos: el historial de las terminadas es otra cosa (Fase H).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use mesa::matches::Match;
use mesa::setup::TableDeck;
use mesa::{Event, Game, Log, UndoMode, CATALOG_VERSION};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::session::{Session, TableConfig};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::store::blobs::escribir_atomico;

/// Cada cuántos eventos se guarda sola.
pub const EVERY: u32 = 50;
/// O, con algo sin guardar, cada cuánto tiempo (ms): un cierre brusco no
/// pierde más que esto.
pub const EVERY_MS: u64 = 20_000;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedGame {
    #[serde(rename = "versionCatalogo")]
    pub catalog_version: u32,
    pub config: TableConfig,
    #[serde(rename = "mazos")]
    pub decks: Vec<TableDeck>,
    #[serde(rename = "inicial")]
    pub initial: Game,
    #[serde(rename = "eventos")]
    pub events: Vec<Event>,
    #[serde(rename = "guardadaMs")]
    pub saved_ms: u64,
    /// El marcador, si se juega al mejor de varias.
    #[serde(default)]
    #[serde(rename = "encuentro")]
    pub current_match: Option<Match>,
}

/// Lo que la pantalla enseña de la partida guardada antes de seguirla.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SavedGameSummary {
    #[serde(rename = "mazos")]
    pub decks: Vec<String>,
    pub deck_ids: Vec<String>,
    #[serde(rename = "turno")]
    pub turn: u32,
    #[serde(rename = "ronda")]
    pub round: u32,
    #[ts(type = "number")]
    #[serde(rename = "guardadaMs")]
    pub saved_ms: u64,
}

pub fn path(data: &Path) -> PathBuf {
    data.join("partidas").join("actual.json.gz")
}

/// Lo que hace falta de la sesión para volver a abrirla (o repetirla).
pub fn from_session(s: &Session) -> SavedGame {
    SavedGame {
        catalog_version: CATALOG_VERSION,
        config: s.config.clone(),
        decks: s.decks.clone(),
        initial: s.log.initial.clone(),
        events: s.log.events.clone(),
        saved_ms: super::session::now_ms(),
        current_match: s.current_match.clone(),
    }
}

/// La partida en JSON comprimido (el formato del fichero y del historial).
pub fn encode(g: &SavedGame) -> AppResult<Vec<u8>> {
    let json =
        serde_json::to_vec(g).map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&json)?;
    Ok(gz.finish()?)
}

/// Lo contrario de `codificar`. Una partida de una versión más nueva del
/// catálogo no se puede leer (`Unsupported`, `motivo: version`).
pub fn decode(bytes: &[u8]) -> AppResult<SavedGame> {
    let mut json = Vec::new();
    GzDecoder::new(bytes).read_to_end(&mut json)?;
    let g: SavedGame = serde_json::from_slice(&json)
        .map_err(|e| AppError::new(ErrorCode::InvalidInput).with("detalle", e))?;
    if g.catalog_version > CATALOG_VERSION {
        return Err(AppError::new(ErrorCode::Unsupported).with("motivo", "version"));
    }
    Ok(g)
}

pub fn save(data: &Path, s: &Session) -> AppResult<()> {
    escribir_atomico(&path(data), &encode(&from_session(s))?)
}

pub fn read(data: &Path) -> AppResult<Option<SavedGame>> {
    let Ok(bytes) = std::fs::read(path(data)) else {
        return Ok(None);
    };
    decode(&bytes).map(Some)
}

pub fn erase(data: &Path) {
    let _ = std::fs::remove_file(path(data));
}

pub fn summary(g: &SavedGame) -> AppResult<SavedGameSummary> {
    let r = Log::rebuild(g.initial.clone(), g.events.clone(), UndoMode::Unlimited)?;
    let t = &r.game().turn;
    Ok(SavedGameSummary {
        decks: g.decks.iter().map(|m| m.name.clone()).collect(),
        deck_ids: g.config.players.iter().map(|j| j.deck_id.clone()).collect(),
        turn: t.number,
        round: t.round,
        saved_ms: g.saved_ms,
    })
}

/// La sesión de una partida guardada.
pub fn session(g: SavedGame) -> AppResult<Session> {
    let r = Log::rebuild(g.initial, g.events, UndoMode::Unlimited)?;
    let mut s = Session::with_log(g.config, g.decks, r);
    s.current_match = g.current_match;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesa::session::tests::{config, test_deck};
    use mesa::action::Action;

    #[test]
    fn save_and_resume_keeps_fingerprint() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        s.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        for _ in 0..5 {
            s.action(Action::Draw { n: 1 }, None).unwrap();
            s.action(Action::PassTurn, None).unwrap();
        }
        save(dir.path(), &s).unwrap();
        let g = read(dir.path()).unwrap().unwrap();
        assert_eq!(summary(&g).unwrap().decks, vec!["Prueba"]);
        let another = session(g).unwrap();
        assert_eq!(
            mesa::fingerprint(another.game()),
            mesa::fingerprint(s.game())
        );
        erase(dir.path());
        assert!(read(dir.path()).unwrap().is_none());
    }
}
