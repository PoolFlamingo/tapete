//! **El historial de partidas** (`partidas` y `partida_decks`, migración
//! 0006): cada partida terminada con su resultado y, si quien la guarda la
//! tuvo entera, su registro comprimido para repetirla. Aparte del deck: jugar
//! no cambia su `updated_at`, y al borrar un deck sus partidas se quedan.

use mesa::format::Format;
use mesa::model::WinMethod;
use mesa::{PlayerId, CATALOG_VERSION};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::db::Db;
use super::game_lists;
use crate::error::{AppError, AppResult, ErrorCode};

/// Cómo se jugó.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum GameMode {
    /// Un jugador (con o sin fantasma).
    #[serde(rename = "solitario")]
    Solo,
    /// Varios en este mismo equipo.
    Local,
    /// Por la red.
    #[serde(rename = "enLinea")]
    Online,
}

/// Quién jugó cada asiento y cómo acabó.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryPlayer {
    #[serde(rename = "jugador")]
    pub player: PlayerId,
    #[serde(rename = "nombre")]
    pub name: String,
    pub color: String,
    /// El deck de la biblioteca (vacío si no se sabe: un invitado en red).
    pub deck_id: String,
    /// Cómo se llamaba el deck entonces.
    pub deck: String,
    /// La lista para jugar que se llevó (su id; vacío si fue el deck entero).
    #[serde(default)]
    #[serde(rename = "listaId")]
    pub list_id: String,
    /// Cómo se llamaba la lista entonces (vacío si fue el deck entero).
    #[serde(default)]
    #[serde(rename = "lista")]
    pub list_name: String,
    /// Cuántas cartas tenía la lista, comandantes incluidos (0 si fue el deck
    /// entero).
    #[serde(default)]
    #[serde(rename = "cartasLista")]
    pub list_cards: u32,
    #[serde(rename = "puesto")]
    pub placing: u32,
}

/// Una partida para guardar.
#[derive(Debug, Clone)]
pub struct NewGame {
    pub id: String,
    pub started: i64,
    pub finished: i64,
    pub format: Format,
    pub mode: GameMode,
    pub players: Vec<HistoryPlayer>,
    pub winners: Vec<PlayerId>,
    pub how: WinMethod,
    pub note: String,
    pub rounds: u32,
    pub duration_ms: u64,
    pub log: Option<Vec<u8>>,
    /// Las huellas de las imágenes propias que pinta su repetición (vacío sin
    /// registro): se copian aparte para que la repetición no dependa de la caché.
    pub images: Vec<String>,
}

/// Una fila de la lista de un deck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameRow {
    pub id: String,
    #[ts(type = "number")]
    #[serde(rename = "terminada")]
    pub finished: i64,
    #[serde(rename = "formato")]
    pub format: Format,
    #[serde(rename = "modo")]
    pub mode: GameMode,
    #[serde(rename = "jugadores")]
    pub players: Vec<HistoryPlayer>,
    #[serde(rename = "ganadores")]
    pub winners: Vec<PlayerId>,
    #[serde(rename = "como")]
    pub how: WinMethod,
    #[serde(rename = "nota")]
    pub note: String,
    #[serde(rename = "rondas")]
    pub rounds: u32,
    #[ts(type = "number")]
    #[serde(rename = "duracionMs")]
    pub duration_ms: u64,
    /// El mejor puesto de este deck en la partida.
    #[serde(rename = "puesto")]
    pub placing: u32,
    #[serde(rename = "gano")]
    pub won: bool,
    /// Se puede repetir (se guardó entera y esta versión la entiende).
    #[serde(rename = "repetible")]
    pub replayable: bool,
}

/// Las partidas de un deck y cómo le ha ido.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeckHistory {
    #[serde(rename = "partidas")]
    pub games: u32,
    #[serde(rename = "victorias")]
    pub wins: u32,
    #[serde(rename = "filas")]
    pub rows: Vec<GameRow>,
}

/// Todas las partidas, de la más reciente a la más antigua (una página).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GeneralHistory {
    /// Cuántas partidas hay en total (no solo en esta página).
    pub total: u32,
    /// En cuántas ganó alguno de tus decks.
    #[serde(rename = "victorias")]
    pub wins: u32,
    #[serde(rename = "filas")]
    pub rows: Vec<GameRow>,
}

fn json<T: Serialize>(v: &T) -> AppResult<String> {
    serde_json::to_string(v).map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))
}

/// Guarda una partida terminada (o la reemplaza si se vuelve a terminar).
pub fn save(db: &Db, p: &NewGame) -> AppResult<()> {
    let mut p = p.clone();
    fill_game_lists(db, &mut p);
    let p = &p;
    let mut c = db.conn()?;
    let tx = c.transaction()?;
    tx.execute("DELETE FROM partidas WHERE id = ?1", [&p.id])?;
    tx.execute(
        "INSERT INTO partidas (id, empezada, terminada, formato, modo, jugadores, ganadores,
                               como, nota, rondas, duracion_ms, version_catalogo, registro)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            p.id,
            p.started,
            p.finished,
            json(&p.format)?,
            json(&p.mode)?,
            json(&p.players)?,
            json(&p.winners)?,
            json(&p.how)?,
            p.note,
            p.rounds,
            i64::try_from(p.duration_ms).unwrap_or(i64::MAX),
            CATALOG_VERSION,
            p.log,
        ],
    )?;
    for sha in &p.images {
        tx.execute(
            "INSERT OR IGNORE INTO partida_imagenes (partida_id, sha) VALUES (?1, ?2)",
            params![p.id, sha],
        )?;
    }
    for j in p.players.iter().filter(|j| !j.deck_id.is_empty()) {
        tx.execute(
            "INSERT INTO partida_decks (partida_id, jugador, deck_id, puesto)
             VALUES (?1, ?2, ?3, ?4)",
            params![p.id, j.player.0, j.deck_id, j.placing],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// Apunta cómo se llama cada lista para jugar y cuántas cartas tiene *ahora*,
/// para que el historial lo enseñe aunque luego se renombre o se borre. Si la
/// lista ya no existe o no se puede leer, se guarda solo su id.
fn fill_game_lists(db: &Db, p: &mut NewGame) {
    for j in p.players.iter_mut().filter(|j| !j.list_id.is_empty()) {
        if !j.list_name.is_empty() {
            continue;
        }
        if let Ok(Some(l)) = game_lists::one(db, &j.deck_id, &j.list_id) {
            j.list_cards = (l.commanders.len() + l.cards.len()) as u32;
            j.list_name = l.name;
        }
    }
}

fn from_json<T: for<'a> Deserialize<'a>>(s: &str) -> AppResult<T> {
    serde_json::from_str(s).map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))
}

/// Una fila de `partidas` (con su mejor puesto y si se puede repetir, en las
/// columnas 10 y 11) como `FilaPartida`.
fn row_to_game(r: &rusqlite::Row<'_>) -> rusqlite::Result<GameRow> {
    let sql = |e: AppError| rusqlite::Error::ToSqlConversionFailure(Box::new(e));
    let text = |i: usize| r.get::<_, String>(i);
    let placing: u32 = r.get(10)?;
    Ok(GameRow {
        id: r.get(0)?,
        finished: r.get(1)?,
        format: from_json(&text(2)?).map_err(sql)?,
        mode: from_json(&text(3)?).map_err(sql)?,
        players: from_json(&text(4)?).map_err(sql)?,
        winners: from_json(&text(5)?).map_err(sql)?,
        how: from_json(&text(6)?).map_err(sql)?,
        note: r.get(7)?,
        rounds: r.get(8)?,
        duration_ms: u64::try_from(r.get::<_, i64>(9)?).unwrap_or(0),
        placing,
        won: placing == 1,
        replayable: r.get(11)?,
    })
}

/// Las partidas de un deck, de la más reciente a la más antigua. Cada partida
/// cuenta una vez aunque el deck se haya jugado en dos asientos (vale su
/// mejor puesto).
pub fn of_deck(db: &Db, deck_id: &str) -> AppResult<DeckHistory> {
    let c = db.conn()?;
    let mut st = c.prepare(
        "SELECT p.id, p.terminada, p.formato, p.modo, p.jugadores, p.ganadores, p.como, p.nota,
                p.rondas, p.duracion_ms, MIN(d.puesto),
                (p.registro IS NOT NULL AND p.version_catalogo <= ?2)
         FROM partidas p JOIN partida_decks d ON d.partida_id = p.id
         WHERE d.deck_id = ?1
         GROUP BY p.id
         ORDER BY p.terminada DESC, p.id",
    )?;
    let rows: Vec<GameRow> = st
        .query_map(params![deck_id, CATALOG_VERSION], row_to_game)?
        .collect::<Result<_, _>>()?;
    Ok(DeckHistory {
        games: rows.len() as u32,
        wins: rows.iter().filter(|f| f.won).count() as u32,
        rows,
    })
}

/// Más partidas que esto no se piden de una vez.
pub const MAX_PAGE: u32 = 500;

/// Todas las partidas terminadas, de todos los decks, de la más reciente a la
/// más antigua: `limite` a partir de `desde` (como mucho `MAX_PAGINA`). El
/// puesto de cada una es el mejor de los asientos con un deck de la
/// biblioteca (0 si no hubo ninguno: un invitado en red).
pub fn all(db: &Db, limit: u32, from: u32) -> AppResult<GeneralHistory> {
    let c = db.conn()?;
    let mut st = c.prepare(
        "SELECT p.id, p.terminada, p.formato, p.modo, p.jugadores, p.ganadores, p.como, p.nota,
                p.rondas, p.duracion_ms, COALESCE(MIN(d.puesto), 0),
                (p.registro IS NOT NULL AND p.version_catalogo <= ?1)
         FROM partidas p LEFT JOIN partida_decks d ON d.partida_id = p.id
         GROUP BY p.id
         ORDER BY p.terminada DESC, p.id
         LIMIT ?2 OFFSET ?3",
    )?;
    let rows: Vec<GameRow> = st
        .query_map(
            params![CATALOG_VERSION, limit.min(MAX_PAGE), from],
            row_to_game,
        )?
        .collect::<Result<_, _>>()?;
    let total: u32 = c.query_row("SELECT COUNT(*) FROM partidas", [], |r| r.get(0))?;
    let wins: u32 = c.query_row(
        "SELECT COUNT(DISTINCT partida_id) FROM partida_decks WHERE puesto = 1",
        [],
        |r| r.get(0),
    )?;
    Ok(GeneralHistory { total, wins, rows })
}

/// El registro comprimido de una partida, si se guardó.
pub fn log(db: &Db, id: &str) -> AppResult<Option<Vec<u8>>> {
    Ok(db
        .conn()?
        .query_row("SELECT registro FROM partidas WHERE id = ?1", [id], |r| {
            r.get::<_, Option<Vec<u8>>>(0)
        })
        .optional()?
        .flatten())
}

/// Borra una partida. Devuelve las huellas de las imágenes guardadas para su
/// repetición que ya no usa ninguna otra (para borrar sus copias).
pub fn remove(db: &Db, id: &str) -> AppResult<Vec<String>> {
    let mut c = db.conn()?;
    let tx = c.transaction()?;
    let own_images: Vec<String> = {
        let mut st = tx.prepare("SELECT sha FROM partida_imagenes WHERE partida_id = ?1")?;
        let v = st
            .query_map([id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        v
    };
    tx.execute("DELETE FROM partidas WHERE id = ?1", [id])?;
    let mut unused = Vec::new();
    for sha in own_images {
        let used_one: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM partida_imagenes WHERE sha = ?1)",
            [&sha],
            |r| r.get(0),
        )?;
        if !used_one {
            unused.push(sha);
        }
    }
    tx.commit()?;
    Ok(unused)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::decks;

    fn player(i: u8, deck_id: &str, placing: u32) -> HistoryPlayer {
        HistoryPlayer {
            player: PlayerId(i),
            name: format!("J{i}"),
            color: "#fff".into(),
            deck_id: deck_id.into(),
            deck: format!("Deck {deck_id}"),
            list_id: String::new(),
            list_name: String::new(),
            list_cards: 0,
            placing,
        }
    }

    fn game(id: &str, t: i64, js: Vec<HistoryPlayer>, registry: Option<Vec<u8>>) -> NewGame {
        NewGame {
            id: id.into(),
            started: t - 1_000,
            finished: t,
            format: Format::Commander,
            mode: GameMode::Local,
            winners: js
                .iter()
                .filter(|j| j.placing == 1)
                .map(|j| j.player)
                .collect(),
            players: js,
            how: WinMethod::Combo,
            note: "gg".into(),
            rounds: 7,
            duration_ms: 1_000,
            log: registry,
            images: Vec::new(),
        }
    }

    #[test]
    fn deleting_a_game_orphans_only_unused_images() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("t.db")).unwrap();
        let sha = |c: char| c.to_string().repeat(64);
        let mut a = game("a", 10, vec![player(0, "", 1)], Some(vec![1]));
        a.images = vec![sha('a'), sha('b')];
        let mut b = game("b", 20, vec![player(0, "", 1)], Some(vec![1]));
        b.images = vec![sha('b')];
        save(&db, &a).unwrap();
        save(&db, &b).unwrap();
        assert_eq!(
            remove(&db, "a").unwrap(),
            vec![sha('a')],
            "la «b» la usa otra"
        );
        assert_eq!(remove(&db, "b").unwrap(), vec![sha('b')]);
    }

    #[test]
    fn save_and_read_deck_games() {
        let db = Db::in_memory().unwrap();
        save(
            &db,
            &game(
                "a",
                10,
                vec![player(0, "x", 1), player(1, "y", 2)],
                Some(vec![1, 2]),
            ),
        )
        .unwrap();
        save(
            &db,
            &game("b", 20, vec![player(0, "x", 3), player(1, "y", 1)], None),
        )
        .unwrap();
        save(&db, &game("c", 30, vec![player(0, "y", 1)], None)).unwrap();
        let h = of_deck(&db, "x").unwrap();
        assert_eq!((h.games, h.wins), (2, 1));
        assert_eq!(
            h.rows.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
            vec!["b", "a"],
            "la más reciente primero"
        );
        assert!(h.rows[1].won && h.rows[1].replayable);
        assert!(!h.rows[0].won && !h.rows[0].replayable);
        assert_eq!(h.rows[1].players.len(), 2);
        assert_eq!(h.rows[1].how, WinMethod::Combo);
        assert_eq!(log(&db, "a").unwrap(), Some(vec![1, 2]));
        assert_eq!(log(&db, "b").unwrap(), None);
        assert_eq!(log(&db, "no").unwrap(), None);
        assert_eq!(of_deck(&db, "y").unwrap().games, 3);
        assert_eq!(of_deck(&db, "z").unwrap().games, 0);
    }

    #[test]
    fn deck_in_two_seats_counts_once_with_best_placing() {
        let db = Db::in_memory().unwrap();
        save(
            &db,
            &game("a", 10, vec![player(0, "x", 2), player(1, "x", 1)], None),
        )
        .unwrap();
        let h = of_deck(&db, "x").unwrap();
        assert_eq!((h.games, h.wins), (1, 1));
    }

    #[test]
    fn refinishing_replaces_and_deckless_guests_are_unlinked() {
        let db = Db::in_memory().unwrap();
        save(&db, &game("a", 10, vec![player(0, "x", 2)], None)).unwrap();
        save(&db, &game("a", 12, vec![player(0, "x", 1)], None)).unwrap();
        let h = of_deck(&db, "x").unwrap();
        assert_eq!((h.games, h.wins), (1, 1));
        assert_eq!(h.rows[0].finished, 12);
        save(&db, &game("b", 13, vec![player(0, "", 1)], None)).unwrap();
        let n: i64 = db
            .conn()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM partida_decks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn delete_game_and_delete_deck() {
        let db = Db::in_memory().unwrap();
        let d = decks::create(&db, "Grande", None).unwrap();
        save(&db, &game("a", 10, vec![player(0, &d.id, 1)], None)).unwrap();
        save(&db, &game("b", 20, vec![player(0, &d.id, 2)], None)).unwrap();
        // Al borrar el deck, sus partidas se quedan.
        decks::delete(&db, &d.id).unwrap();
        assert_eq!(of_deck(&db, &d.id).unwrap().games, 2);
        remove(&db, "a").unwrap();
        let h = of_deck(&db, &d.id).unwrap();
        assert_eq!(h.games, 1);
        let deck_rows: i64 = db
            .conn()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM partida_decks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            deck_rows, 1,
            "la fila de partida_decks se va con su partida"
        );
    }

    #[test]
    fn playing_keeps_deck_date() {
        let db = Db::in_memory().unwrap();
        let d = decks::create(&db, "Grande", None).unwrap();
        let date = |db: &Db| -> i64 {
            db.conn()
                .unwrap()
                .query_row("SELECT updated_at FROM decks WHERE id = ?1", [&d.id], |r| {
                    r.get(0)
                })
                .unwrap()
        };
        let before = date(&db);
        save(&db, &game("a", 10, vec![player(0, &d.id, 1)], None)).unwrap();
        of_deck(&db, &d.id).unwrap();
        assert_eq!(date(&db), before);
    }

    #[test]
    fn old_db_at_5_migrates_to_6() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        {
            // Una base que llegó hasta la migración 5.
            let c = rusqlite::Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, applied_at INTEGER NOT NULL);",
            )
            .unwrap();
            for (v, sql) in [
                (1, include_str!("migrations/0001_init.sql")),
                (2, include_str!("migrations/0002_blob_refs.sql")),
                (3, include_str!("migrations/0003_biblioteca.sql")),
                (4, include_str!("migrations/0004_idioma_deck.sql")),
                (5, include_str!("migrations/0005_listas_juego.sql")),
            ] {
                c.execute_batch(sql).unwrap();
                c.execute("INSERT INTO schema_migrations VALUES (?1, 0)", [v])
                    .unwrap();
            }
        }
        let db = Db::open(&path).unwrap();
        save(&db, &game("a", 10, vec![player(0, "x", 1)], None)).unwrap();
        assert_eq!(of_deck(&db, "x").unwrap().games, 1);
    }

    #[test]
    fn all_games_of_all_decks_with_lists() {
        let db = Db::in_memory().unwrap();
        let d = decks::create(&db, "Grande", None).unwrap();
        let list = game_lists::save(
            &db,
            &d.id,
            &mesa::list::GameList {
                id: String::new(),
                name: "Cien".into(),
                commanders: vec!["c1".into()],
                cards: vec!["a".into(), "b".into()],
            },
        )
        .unwrap();
        let mut with_list = player(0, &d.id, 1);
        with_list.list_id = list.id.clone();
        save(
            &db,
            &game("a", 10, vec![with_list, player(1, "y", 2)], None),
        )
        .unwrap();
        save(&db, &game("b", 20, vec![player(0, "y", 3)], Some(vec![1]))).unwrap();
        save(&db, &game("c", 30, vec![player(0, "", 1)], None)).unwrap();

        let h = all(&db, 50, 0).unwrap();
        assert_eq!((h.total, h.wins), (3, 1), "la de c no tiene deck propio");
        assert_eq!(
            h.rows.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
            vec!["c", "b", "a"]
        );
        // El invitado sin deck: sin puesto ni victoria. La repetible, repetible.
        assert_eq!((h.rows[0].placing, h.rows[0].won), (0, false));
        assert!(h.rows[1].replayable && !h.rows[2].replayable);
        // La lista se apuntó con su nombre y su tamaño, y se queda aunque se
        // renombre o se borre después.
        let mine = &h.rows[2].players[0];
        assert_eq!((mine.list_name.as_str(), mine.list_cards), ("Cien", 3));
        assert_eq!(mine.list_id, list.id);
        game_lists::remove(&db, &d.id, &list.id).unwrap();
        assert_eq!(
            all(&db, 50, 0).unwrap().rows[2].players[0].list_name,
            "Cien"
        );
        // El deck entero no lleva lista.
        assert_eq!(h.rows[1].players[0].list_name, "");
    }

    #[test]
    fn general_history_pages() {
        let db = Db::in_memory().unwrap();
        for i in 0..5 {
            save(
                &db,
                &game(
                    &format!("p{i}"),
                    i64::from(i),
                    vec![player(0, "x", 1)],
                    None,
                ),
            )
            .unwrap();
        }
        let h = all(&db, 2, 0).unwrap();
        assert_eq!((h.total, h.rows.len()), (5, 2));
        assert_eq!(h.rows[0].id, "p4");
        let h = all(&db, 2, 4).unwrap();
        assert_eq!(
            h.rows.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
            vec!["p0"]
        );
        assert!(all(&db, 2, 9).unwrap().rows.is_empty());
        assert_eq!(all(&db, 10_000, 0).unwrap().rows.len(), 5);
    }

    #[test]
    fn game_saved_before_lists_still_reads() {
        let db = Db::in_memory().unwrap();
        save(&db, &game("a", 10, vec![player(0, "x", 1)], None)).unwrap();
        // Como la guardaba la fase H: sin los campos de la lista.
        db.conn()
            .unwrap()
            .execute(
                "UPDATE partidas SET jugadores = ?1",
                [r##"[{"jugador":0,"nombre":"J0","color":"#fff","deckId":"x","deck":"Deck x","puesto":1}]"##],
            )
            .unwrap();
        let h = all(&db, 10, 0).unwrap();
        assert_eq!(h.rows[0].players[0].list_name, "");
        assert_eq!(of_deck(&db, "x").unwrap().games, 1);
    }
}
