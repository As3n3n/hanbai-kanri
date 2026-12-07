//! 設定（キーと値）。

use rusqlite::{Connection, OptionalExtension};

pub const ADMIN_PASSWORD_HASH: &str = "admin_password_hash";
/// バックアップの追加コピー先（OneDrive など。空なら使わない）
pub const EXTRA_BACKUP_DIR: &str = "extra_backup_dir";

pub fn get(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
        r.get(0)
    })
    .optional()
}

pub fn set(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [key, value],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_and_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        crate::db::migrate(&mut conn).unwrap();
        assert_eq!(get(&conn, "x").unwrap(), None);
        set(&conn, "x", "1").unwrap();
        set(&conn, "x", "2").unwrap();
        assert_eq!(get(&conn, "x").unwrap().as_deref(), Some("2"));
    }
}
