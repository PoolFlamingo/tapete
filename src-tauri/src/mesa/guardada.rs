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

use super::sesion::{ConfigMesa, Sesion};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::store::blobs::escribir_atomico;

/// Cada cuántos eventos se guarda sola.
pub const CADA: u32 = 50;
/// O, con algo sin guardar, cada cuánto tiempo (ms): un cierre brusco no
/// pierde más que esto.
pub const CADA_MS: u64 = 20_000;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartidaGuardada {
    pub version_catalogo: u32,
    pub config: ConfigMesa,
    pub mazos: Vec<TableDeck>,
    pub inicial: Game,
    pub eventos: Vec<Event>,
    pub guardada_ms: u64,
    /// El marcador, si se juega al mejor de varias.
    #[serde(default)]
    pub encuentro: Option<Match>,
}

/// Lo que la pantalla enseña de la partida guardada antes de seguirla.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResumenGuardada {
    pub mazos: Vec<String>,
    pub deck_ids: Vec<String>,
    pub turno: u32,
    pub ronda: u32,
    #[ts(type = "number")]
    pub guardada_ms: u64,
}

pub fn ruta(data: &Path) -> PathBuf {
    data.join("partidas").join("actual.json.gz")
}

/// Lo que hace falta de la sesión para volver a abrirla (o repetirla).
pub fn de_sesion(s: &Sesion) -> PartidaGuardada {
    PartidaGuardada {
        version_catalogo: CATALOG_VERSION,
        config: s.config.clone(),
        mazos: s.mazos.clone(),
        inicial: s.registro.initial.clone(),
        eventos: s.registro.events.clone(),
        guardada_ms: super::sesion::ahora_ms(),
        encuentro: s.encuentro.clone(),
    }
}

/// La partida en JSON comprimido (el formato del fichero y del historial).
pub fn codificar(g: &PartidaGuardada) -> AppResult<Vec<u8>> {
    let json =
        serde_json::to_vec(g).map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&json)?;
    Ok(gz.finish()?)
}

/// Lo contrario de `codificar`. Una partida de una versión más nueva del
/// catálogo no se puede leer (`Unsupported`, `motivo: version`).
pub fn decodificar(bytes: &[u8]) -> AppResult<PartidaGuardada> {
    let mut json = Vec::new();
    GzDecoder::new(bytes).read_to_end(&mut json)?;
    let g: PartidaGuardada = serde_json::from_slice(&json)
        .map_err(|e| AppError::new(ErrorCode::InvalidInput).with("detalle", e))?;
    if g.version_catalogo > CATALOG_VERSION {
        return Err(AppError::new(ErrorCode::Unsupported).with("motivo", "version"));
    }
    Ok(g)
}

pub fn guardar(data: &Path, s: &Sesion) -> AppResult<()> {
    escribir_atomico(&ruta(data), &codificar(&de_sesion(s))?)
}

pub fn leer(data: &Path) -> AppResult<Option<PartidaGuardada>> {
    let Ok(bytes) = std::fs::read(ruta(data)) else {
        return Ok(None);
    };
    decodificar(&bytes).map(Some)
}

pub fn borrar(data: &Path) {
    let _ = std::fs::remove_file(ruta(data));
}

pub fn resumen(g: &PartidaGuardada) -> AppResult<ResumenGuardada> {
    let r = Log::rebuild(g.inicial.clone(), g.eventos.clone(), UndoMode::Unlimited)?;
    let t = &r.game().turn;
    Ok(ResumenGuardada {
        mazos: g.mazos.iter().map(|m| m.name.clone()).collect(),
        deck_ids: g
            .config
            .jugadores
            .iter()
            .map(|j| j.deck_id.clone())
            .collect(),
        turno: t.number,
        ronda: t.round,
        guardada_ms: g.guardada_ms,
    })
}

/// La sesión de una partida guardada.
pub fn sesion(g: PartidaGuardada) -> AppResult<Sesion> {
    let r = Log::rebuild(g.inicial, g.eventos, UndoMode::Unlimited)?;
    let mut s = Sesion::con_registro(g.config, g.mazos, r);
    s.encuentro = g.encuentro;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesa::sesion::tests::{config, mazo};
    use mesa::action::Action;

    #[test]
    fn guardar_y_seguir_deja_la_misma_huella() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Sesion::nueva(config(), vec![mazo()]).unwrap();
        s.accion(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        for _ in 0..5 {
            s.accion(Action::Draw { n: 1 }, None).unwrap();
            s.accion(Action::PassTurn, None).unwrap();
        }
        guardar(dir.path(), &s).unwrap();
        let g = leer(dir.path()).unwrap().unwrap();
        assert_eq!(resumen(&g).unwrap().mazos, vec!["Prueba"]);
        let otra = sesion(g).unwrap();
        assert_eq!(
            mesa::fingerprint(otra.partida()),
            mesa::fingerprint(s.partida())
        );
        borrar(dir.path());
        assert!(leer(dir.path()).unwrap().is_none());
    }
}
