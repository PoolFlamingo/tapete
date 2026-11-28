//! Ajustes sueltos de la app (clave → valor): el último deck abierto, etc.

use rusqlite::OptionalExtension;

use super::db::Db;
use crate::error::AppResult;

pub fn get(db: &Db, key: &str) -> AppResult<Option<String>> {
    Ok(db
        .conn()?
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            [key],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn set(db: &Db, key: &str, value: &str) -> AppResult<()> {
    db.conn()?.execute(
        "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        (key, value),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_read_a_setting() {
        let db = Db::in_memory().unwrap();
        assert_eq!(get(&db, "x").unwrap(), None);
        set(&db, "x", "1").unwrap();
        set(&db, "x", "2").unwrap();
        assert_eq!(get(&db, "x").unwrap().as_deref(), Some("2"));
    }
}
