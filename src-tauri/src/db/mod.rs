//! SQLite の接続とマイグレーション。
//!
//! マイグレーションは `PRAGMA user_version` で何番まで当てたかを記録し、
//! 未適用のものだけを番号順に 1 つずつトランザクションで当てる。
//! 一度リリースしたマイグレーションの中身は書き換えないこと（新しい番号を足す）。

use rusqlite::Connection;
use std::path::Path;

/// (番号, SQL)。番号は 1 から連番。
const MIGRATIONS: &[(u32, &str)] = &[
    (1, include_str!("migrations/0001_init.sql")),
    (2, include_str!("migrations/0002_ledger_delivery.sql")),
    (3, include_str!("migrations/0003_billing.sql")),
    (4, include_str!("migrations/0004_estimates.sql")),
    (5, include_str!("migrations/0005_past_slips.sql")),
];

pub fn latest_version() -> u32 {
    MIGRATIONS.last().map(|m| m.0).unwrap_or(0)
}

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    configure(&conn)?;
    Ok(conn)
}

fn configure(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = FULL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;",
    )
}

/// テスト用：マイグレーション済みのメモリ上の DB
#[cfg(test)]
pub fn open_memory() -> Connection {
    let mut conn = Connection::open_in_memory().unwrap();
    configure(&conn).unwrap();
    migrate(&mut conn).unwrap();
    conn
}

pub fn current_version(conn: &Connection) -> rusqlite::Result<u32> {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
}

/// 未適用のマイグレーションがあるか（あれば当てる前にバックアップを取る）
pub fn needs_migration(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(current_version(conn)? < latest_version())
}

/// 未適用のマイグレーションを当てる。アプリより新しい DB は開かない。
pub fn migrate(conn: &mut Connection) -> Result<(), String> {
    let current = current_version(conn).map_err(|e| e.to_string())?;
    if current > latest_version() {
        return Err(format!(
            "データの版（{current}）がアプリの版（{}）より新しいため開けません。アプリを更新してください。",
            latest_version()
        ));
    }
    for (version, sql) in MIGRATIONS.iter().filter(|(v, _)| *v > current) {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute_batch(sql)
            .map_err(|e| format!("マイグレーション {version} に失敗: {e}"))?;
        tx.pragma_update(None, "user_version", version)
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        log::info!("migration {version} applied");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_sequential() {
        for (i, (v, _)) in MIGRATIONS.iter().enumerate() {
            assert_eq!(
                *v as usize,
                i + 1,
                "マイグレーション番号は 1 からの連番にする"
            );
        }
    }

    #[test]
    fn migrate_fresh_and_twice() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = open(&dir.path().join("t.db")).unwrap();
        assert!(needs_migration(&conn).unwrap());
        migrate(&mut conn).unwrap();
        assert_eq!(current_version(&conn).unwrap(), latest_version());
        // 2 回目は何もしない
        migrate(&mut conn).unwrap();
        let rate: i64 = conn
            .query_row("SELECT rate_percent FROM tax_rates", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rate, 10);
    }

    #[test]
    fn refuses_newer_db() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = open(&dir.path().join("t.db")).unwrap();
        conn.pragma_update(None, "user_version", latest_version() + 1)
            .unwrap();
        assert!(migrate(&mut conn).is_err());
    }
}
