//! Opening the database and applying the migrations.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;

use crate::error::{AppError, AppResult, ErrorCode};

/// Migrations in order. 🛑 They are only added at the end; one that has already gone out in a
/// version is never edited.
const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("migrations/0001_init.sql")),
    (2, include_str!("migrations/0002_blob_refs.sql")),
    (3, include_str!("migrations/0003_biblioteca.sql")),
    (4, include_str!("migrations/0004_idioma_deck.sql")),
    (5, include_str!("migrations/0005_listas_juego.sql")),
    (6, include_str!("migrations/0006_partidas.sql")),
    (7, include_str!("migrations/0007_icono_etiqueta.sql")),
    (8, include_str!("migrations/0008_partida_imagenes.sql")),
    (9, include_str!("migrations/0009_linaje.sql")),
    (10, include_str!("migrations/0010_amigos.sql")),
    (11, include_str!("migrations/0011_amigos_alias.sql")),
    (12, include_str!("migrations/0012_clase_deck.sql")),
    (13, include_str!("migrations/0013_english_names.sql")),
    (14, include_str!("migrations/0014_english_settings.sql")),
    (15, include_str!("migrations/0015_price_basis.sql")),
    (
        16,
        include_str!("migrations/0016_price_basis_by_currency.sql"),
    ),
    (17, include_str!("migrations/0017_deck_combos.sql")),
    (18, include_str!("migrations/0018_deck_missing_cards.sql")),
    (19, include_str!("migrations/0019_experimental_decks.sql")),
];

/// The migration that renames the tables 4.1 wrote. A database from before it is copied first:
/// 4.1 cannot open a renamed one.
const ENGLISH_NAMES: i64 = 13;

/// The connection, protected by a lock (rusqlite is not `Sync`). Long jobs release the lock between
/// steps.
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: &Path) -> AppResult<Db> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(path)?;
        copy_before_renaming(&conn, path)?;
        Self::prepare(conn)
    }

    /// In-memory database, for the tests.
    pub fn in_memory() -> AppResult<Db> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut conn: Connection) -> AppResult<Db> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        migrate(&mut conn)?;
        Ok(Db {
            conn: Mutex::new(conn),
        })
    }

    pub fn conn(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| AppError::new(ErrorCode::Internal).with("detail", "database lock"))
    }
}

/// Where the copy of the database as 4.1 left it is kept.
pub fn old_names_copy(path: &Path) -> std::path::PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".before-v13");
    path.with_file_name(name)
}

/// Copies a database made before [`ENGLISH_NAMES`] next to it. Without a good copy there is no
/// migration: the error is returned and the database stays as it was.
fn copy_before_renaming(conn: &Connection, path: &Path) -> AppResult<()> {
    let has_history: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations')",
        [],
        |r| r.get(0),
    )?;
    if !has_history {
        return Ok(());
    }
    let version: Option<i64> =
        conn.query_row("SELECT MAX(version) FROM schema_migrations", [], |r| {
            r.get(0)
        })?;
    if !version.is_some_and(|v| v < ENGLISH_NAMES) {
        return Ok(());
    }
    let copy = old_names_copy(path);
    let mut part = copy.clone().into_os_string();
    part.push(".part");
    let part = std::path::PathBuf::from(part);
    match std::fs::remove_file(&part) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    let target = part.to_str().ok_or_else(|| {
        AppError::new(ErrorCode::Io).with("detail", "the data folder path is not UTF-8")
    })?;
    // A consistent copy, including what is still in the WAL.
    conn.execute("VACUUM INTO ?1", [target])?;
    let check: String =
        Connection::open(&part)?.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if check != "ok" {
        return Err(AppError::new(ErrorCode::Io).with("detail", "the database copy is damaged"));
    }
    std::fs::OpenOptions::new()
        .write(true)
        .open(&part)?
        .sync_all()?;
    std::fs::rename(&part, &copy)?;
    Ok(())
}

fn migrate(conn: &mut Connection) -> AppResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at INTEGER NOT NULL);",
    )?;
    for (version, sql) in MIGRATIONS {
        let already_done: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
            [version],
            |r| r.get(0),
        )?;
        if already_done {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            (version, super::now_ms()),
        )?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 4.2.6 database (migration 15, both currencies in one row) gets the table by currency, and
    /// the prices it had are asked for again: the app no longer failed with `Db` on counting them.
    #[test]
    fn the_4_2_6_price_table_is_rebuilt() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, applied_at INTEGER NOT NULL);",
        )
        .unwrap();
        for (version, sql) in MIGRATIONS.iter().filter(|(v, _)| *v <= 15) {
            conn.execute_batch(sql).unwrap();
            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, 0)",
                [version],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO scryfall_price_basis (oracle_id, basis, eur, usd, fetched_at)
             VALUES ('o', 'cheapest', '1.00', '2.00', 0)",
            [],
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM scryfall_price_basis", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(rows, 0);
        conn.execute(
            "INSERT INTO scryfall_price_basis (oracle_id, pick, currency, price, fetched_at)
             VALUES ('o', 'cheapest', 'eur', '1.00', 0)",
            [],
        )
        .unwrap();
    }

    #[test]
    fn opening_twice_applies_migration_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        drop(Db::open(&path).unwrap());
        let db = Db::open(&path).unwrap();
        let c = db.conn().unwrap();
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, MIGRATIONS.len() as i64);
        let ok: String = c
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ok, "ok");
    }

    /// Every row of every table, as text, by table name.
    fn dump(path: &Path) -> std::collections::BTreeMap<String, Vec<Vec<String>>> {
        let c = Connection::open(path).unwrap();
        let tables: Vec<String> = c
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        tables
            .into_iter()
            .map(|t| {
                let mut st = c.prepare(&format!("SELECT * FROM {t}")).unwrap();
                let n = st.column_count();
                let mut rows: Vec<Vec<String>> = st
                    .query_map([], |r| {
                        (0..n)
                            .map(|i| {
                                r.get::<_, rusqlite::types::Value>(i)
                                    .map(|v| format!("{v:?}"))
                            })
                            .collect()
                    })
                    .unwrap()
                    .map(Result::unwrap)
                    .collect();
                rows.sort();
                (t, rows)
            })
            .collect()
    }

    /// The names and values of 4.1 as they must read after the migration.
    fn renamed(
        old: std::collections::BTreeMap<String, Vec<Vec<String>>>,
    ) -> std::collections::BTreeMap<String, Vec<Vec<String>>> {
        const TABLES: [(&str, &str); 8] = [
            ("deck_listas", "deck_game_lists"),
            ("partidas", "games"),
            ("partida_decks", "game_decks"),
            ("partida_imagenes", "game_images"),
            ("deck_linaje", "deck_lineage"),
            ("amigos_mensajes", "friend_messages"),
            ("amigos_claves", "friend_keys"),
            ("amigos_alias", "friend_aliases"),
        ];
        const VALUES: [(&str, &str); 11] = [
            ("texto", "text"),
            ("invitacion", "invitation"),
            ("pendiente", "pending"),
            ("enviado", "sent"),
            ("entregado", "delivered"),
            ("fallido", "failed"),
            ("recibido", "received"),
            ("dados", "dice"),
            ("mesa", "table"),
            ("red", "net"),
            ("amigos_mensajes", "friend_messages"),
        ];
        // Only these columns hold values that change; text a person wrote never does.
        let columns = |table: &str| -> &[usize] {
            match table {
                "friend_messages" => &[3, 7],
                "blob_refs" => &[0, 1],
                "sqlite_sequence" => &[0],
                _ => &[],
            }
        };
        const KEYS: [(&str, &str); 15] = [
            ("app.icono", "app.icon"),
            ("red.vuelta", "net.rejoin"),
            ("red.apodo", "net.nickname"),
            ("red.avatar", "net.avatar"),
            ("amigos.activo", "friends.active"),
            ("amigos.cursor", "friends.cursor"),
            ("amigos.hola", "friends.hello"),
            ("amigos.codigo", "friends.code"),
            ("mesa.dados", "table.dice"),
            ("mesa.tapete", "table.playmat"),
            ("mesa.tapete.deck-uno", "table.playmat.deck-uno"),
            ("optimizar.descartadas", "optimize.dismissed"),
            ("carpeta_importar", "import_folder"),
            ("carpeta_exportar", "export_folder"),
            (
                "mesa.sparring.Swords to Plowshares",
                "table.sparring.Swords to Plowshares",
            ),
        ];
        let value = |cell: &str| {
            VALUES
                .iter()
                .find(|(o, _)| cell == format!("Text({o:?})"))
                .map_or(cell.to_string(), |(_, n)| format!("Text({n:?})"))
        };
        old.into_iter()
            .map(|(table, mut rows)| {
                let name = TABLES
                    .iter()
                    .find(|(o, _)| *o == table)
                    .map_or(table.clone(), |(_, n)| (*n).to_string());
                for row in &mut rows {
                    for &i in columns(&name) {
                        row[i] = value(&row[i]);
                    }
                    if name == "app_settings" {
                        if let Some((_, new)) =
                            KEYS.iter().find(|(o, _)| row[0] == format!("Text({o:?})"))
                        {
                            row[0] = format!("Text({new:?})");
                        }
                    }
                }
                rows.sort();
                (name, rows)
            })
            .collect()
    }

    #[test]
    fn a_4_1_database_is_copied_and_renamed_without_losing_rows() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        std::fs::copy(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/compat-4.1/data/library.db"
            ),
            &path,
        )
        .unwrap();
        let old = dump(&path);
        for table in [
            "decks",
            "deck_listas",
            "partidas",
            "partida_decks",
            "partida_imagenes",
            "deck_linaje",
            "amigos_mensajes",
            "amigos_claves",
            "amigos_alias",
            "blob_refs",
        ] {
            assert!(!old[table].is_empty(), "{table} has no sample rows");
        }

        drop(Db::open(&path).unwrap());
        let copy = old_names_copy(&path);
        assert_eq!(dump(&copy), old, "the copy is the database as it was");

        let mut expected = renamed(old);
        let mut now = dump(&path);
        drop(Db::open(&path).unwrap());
        assert_eq!(dump(&path), now, "a second start changes nothing");
        let applied = now.remove("schema_migrations").unwrap();
        assert_eq!(applied.len(), MIGRATIONS.len());
        expected.remove("schema_migrations");
        // The column added after 4.1: no deck is experimental.
        for row in expected.get_mut("decks").unwrap() {
            row.push("Integer(0)".into());
        }
        // The tables created after 4.1, empty.
        for table in [
            "scryfall_price_basis",
            "deck_combos",
            "deck_dismissed_combos",
            "deck_missing_cards",
        ] {
            let rows = now.remove(table);
            assert!(rows.is_some_and(|rows| rows.is_empty()), "{table}");
        }
        assert_eq!(now, expected);
        // No key of the sample is left in Spanish (and none was missed above).
        for row in &now["app_settings"] {
            assert!(
                !row[0].contains("mesa.") && !row[0].contains("red."),
                "{row:?}"
            );
        }

        let db = Db::open(&path).unwrap();
        {
            let c = db.conn().unwrap();
            let check: String = c
                .query_row("PRAGMA integrity_check", [], |r| r.get(0))
                .unwrap();
            assert_eq!(check, "ok");
            let broken = c
                .prepare("PRAGMA foreign_key_check")
                .unwrap()
                .query_map([], |_| Ok(()))
                .unwrap()
                .count();
            assert_eq!(broken, 0);
            // The children still point to their renamed parent, so deleting cascades.
            c.execute("DELETE FROM games", []).unwrap();
            let left: i64 = c
                .query_row(
                    "SELECT (SELECT COUNT(*) FROM game_decks) + (SELECT COUNT(*) FROM game_images)",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(left, 0);
            // Message ids go on from where they were: an old one is never used again.
            let last: i64 = c
                .query_row("SELECT MAX(id) FROM friend_messages", [], |r| r.get(0))
                .unwrap();
            c.execute("DELETE FROM friend_messages WHERE id = ?1", [last])
                .unwrap();
            c.execute(
                "INSERT INTO friend_messages (friend, mine, kind, body, sent, received_order, status)
                 VALUES ('x', 1, 'text', 'x', 1, 1, 'pending')",
                [],
            )
            .unwrap();
            assert!(c.last_insert_rowid() > last);
        }
        drop(db);
        // Later starts do not replace the copy with the renamed database.
        assert!(dump(&copy).contains_key("partidas"));
    }

    #[test]
    fn a_new_database_is_not_copied() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        drop(Db::open(&path).unwrap());
        drop(Db::open(&path).unwrap());
        assert!(!old_names_copy(&path).exists());
    }
}
