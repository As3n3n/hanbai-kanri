//! 設定（キーと値）。

use rusqlite::{Connection, OptionalExtension};

pub const ADMIN_PASSWORD_HASH: &str = "admin_password_hash";
/// バックアップの追加コピー先（OneDrive など。空なら使わない）
pub const EXTRA_BACKUP_DIR: &str = "extra_backup_dir";
/// 印刷に使うプリンタ名（空なら既定のプリンタ）
pub const PRINTER_NAME: &str = "printer_name";
/// 画面の拡大率（％。100〜200）
pub const UI_ZOOM: &str = "ui_zoom";
/// 売れ筋・お得意様の傾向（"1" で ON）
pub const FEATURE_INSIGHTS: &str = "feature_insights";
/// 自社情報（帳票に差し込む）
pub const COMPANY_NAME: &str = "company.name";
pub const COMPANY_POSTAL: &str = "company.postal";
pub const COMPANY_ADDRESS: &str = "company.address";
pub const COMPANY_TEL: &str = "company.tel";
pub const COMPANY_FAX: &str = "company.fax";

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
