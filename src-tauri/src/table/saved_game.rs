//! **The game in progress, in a file**: `app_data_dir/partidas/actual.json.gz`
//! (the whole log compressed). It is saved on leaving and every few
//! events, and on returning to "Play" it can be resumed. It does not go in the
//! database: the history of finished ones is another thing (Phase H).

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
use crate::store::blobs::write_atomic;

/// Every how many events it saves itself.
pub const EVERY: u32 = 50;
/// Or, with something unsaved, every how long (ms): an abrupt close does not
/// lose more than this.
pub const EVERY_MS: u64 = 20_000;

#[derive(Debug, Serialize, Deserialize)]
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
    /// The score, if playing best of several.
    #[serde(default)]
    #[serde(rename = "encuentro")]
    pub current_match: Option<Match>,
}

/// What the screen shows of the saved game before resuming it.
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

/// What is needed of the session to open it again (or replay it).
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

/// The game as compressed JSON (the format of the file and of the history).
pub fn encode(g: &SavedGame) -> AppResult<Vec<u8>> {
    let json =
        serde_json::to_vec(g).map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&json)?;
    Ok(gz.finish()?)
}

/// The opposite of `encode`. A game from a newer version of the
/// catalogue cannot be read (`Unsupported`, `motivo: version`).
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
    write_atomic(&path(data), &encode(&from_session(s))?)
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

/// The session of a saved game.
pub fn session(g: SavedGame) -> AppResult<Session> {
    let r = Log::rebuild(g.initial, g.events, UndoMode::Unlimited)?;
    let mut s = Session::with_log(g.config, g.decks, r);
    s.current_match = g.current_match;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::session::tests::{config, test_deck};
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
