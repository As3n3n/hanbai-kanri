//! 管理者の仕上げ機能：画面の拡大率・印刷に使うプリンタ・バックアップからの復元。

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::{backup, db, settings};

// ---------------- 画面の拡大率 ----------------

pub const ZOOM_MIN: u32 = 100;
pub const ZOOM_MAX: u32 = 200;

/// 保存してある拡大率（％）。なければ 100
pub fn zoom(conn: &Connection) -> rusqlite::Result<u32> {
    Ok(settings::get(conn, settings::UI_ZOOM)?
        .and_then(|v| v.parse().ok())
        .filter(|z| (ZOOM_MIN..=ZOOM_MAX).contains(z))
        .unwrap_or(100))
}

pub fn set_zoom(conn: &Connection, percent: u32) -> Result<(), String> {
    if !(ZOOM_MIN..=ZOOM_MAX).contains(&percent) {
        return Err(format!("拡大率は {ZOOM_MIN}〜{ZOOM_MAX}% にしてください"));
    }
    settings::set(conn, settings::UI_ZOOM, &percent.to_string()).map_err(|e| e.to_string())
}

// ---------------- プリンタ ----------------

/// このパソコンのプリンタの名前（Windows の Get-Printer で調べる）
#[cfg(windows)]
pub fn printers() -> Result<Vec<String>, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-Printer | Select-Object -ExpandProperty Name",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("プリンタを調べられませんでした: {e}"))?;
    if !out.status.success() {
        return Err("プリンタを調べられませんでした".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect())
}

#[cfg(not(windows))]
pub fn printers() -> Result<Vec<String>, String> {
    Ok(Vec::new())
}

// ---------------- バックアップからの復元 ----------------

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct BackupEntry {
    pub path: String,
    /// "2026-12-08 01:15:55"
    pub when: String,
    /// 起動時・終了時など
    pub reason: String,
    pub size_kb: u64,
}

fn reason_label(tag: &str) -> &'static str {
    match tag {
        "startup" => "起動したとき",
        "exit" => "終わったとき",
        "before-update" => "更新の前",
        "before-migration" => "データの版を上げる前",
        "before-import" => "取り込みの前",
        "before-restore" => "復元の前",
        "manual" => "手で取ったもの",
        _ => "",
    }
}

/// "data-20261208-011555-123-startup.db" → ("2026-12-08 01:15:55", "起動したとき")
fn parse_name(name: &str) -> Option<(String, String)> {
    let s = name.strip_prefix("data-")?.strip_suffix(".db")?;
    let mut parts = s.splitn(4, '-');
    let (d, t, _ms, tag) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let dt = chrono::NaiveDateTime::parse_from_str(&format!("{d}{t}"), "%Y%m%d%H%M%S").ok()?;
    Some((
        dt.format("%Y-%m-%d %H:%M:%S").to_string(),
        reason_label(tag).to_string(),
    ))
}

pub fn backups(dir: &Path) -> Result<Vec<BackupEntry>, String> {
    let files = backup::list(dir).map_err(|e| e.to_string())?;
    Ok(files
        .into_iter()
        .filter_map(|p| {
            let name = p.file_name()?.to_str()?.to_string();
            let (when, reason) = parse_name(&name)?;
            let size_kb = std::fs::metadata(&p).map(|m| m.len() / 1024).unwrap_or(0);
            Some(BackupEntry {
                path: p.display().to_string(),
                when,
                reason,
                size_kb,
            })
        })
        .collect())
}

/// 復元に使えるファイルか（SQLite として壊れていない・このアプリで読める版）
pub fn check_backup(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err("ファイルが見つかりません".into());
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "このファイルは開けません".to_string())?;
    let ok: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(|_| "このファイルは販売管理のデータではありません".to_string())?;
    if ok != "ok" {
        return Err("このファイルは壊れています".into());
    }
    let version = db::current_version(&conn).map_err(|e| e.to_string())?;
    if version == 0 {
        return Err("このファイルは販売管理のデータではありません".into());
    }
    if version > db::latest_version() {
        return Err(
            "このファイルはアプリより新しい版のデータです。先にアプリを更新してください".into(),
        );
    }
    let has_settings: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'settings')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if !has_settings {
        return Err("このファイルは販売管理のデータではありません".into());
    }
    Ok(())
}

/// 使っているデータ（db_path）をバックアップの中身で置きかえ、開きなおしたものを返す。
/// 呼ぶ前に今の接続は閉じておくこと
pub fn replace_database(db_path: &Path, from: &Path) -> Result<Connection, String> {
    let tmp: PathBuf = db_path.with_extension("db.restoring");
    std::fs::copy(from, &tmp).map_err(|e| format!("コピーできませんでした: {e}"))?;
    for ext in ["db-wal", "db-shm"] {
        let p = db_path.with_extension(ext);
        if p.exists() {
            std::fs::remove_file(&p)
                .map_err(|e| format!("{} を消せませんでした: {e}", p.display()))?;
        }
    }
    std::fs::rename(&tmp, db_path).map_err(|e| format!("置きかえられませんでした: {e}"))?;
    let mut conn = db::open(db_path).map_err(|e| e.to_string())?;
    db::migrate(&mut conn)?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_range() {
        let conn = crate::db::open_memory();
        assert_eq!(zoom(&conn).unwrap(), 100);
        set_zoom(&conn, 150).unwrap();
        assert_eq!(zoom(&conn).unwrap(), 150);
        assert!(set_zoom(&conn, 99).is_err());
        assert!(set_zoom(&conn, 201).is_err());
    }

    #[test]
    fn names() {
        assert_eq!(
            parse_name("data-20261208-011555-123-before-update.db"),
            Some(("2026-12-08 01:15:55".into(), "更新の前".into()))
        );
        assert_eq!(parse_name("other.db"), None);
    }

    #[test]
    fn restore_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("data.db");
        let backup_dir = dir.path().join("backups");
        let mut conn = crate::db::open(&db_path).unwrap();
        crate::db::migrate(&mut conn).unwrap();
        settings::set(&conn, "k", "前").unwrap();
        let saved = backup::create(&conn, &backup_dir, None, backup::Reason::Manual).unwrap();
        settings::set(&conn, "k", "後").unwrap();

        let list = backups(&backup_dir).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].reason, "手で取ったもの");
        check_backup(&saved).unwrap();

        drop(conn);
        let conn = replace_database(&db_path, &saved).unwrap();
        assert_eq!(settings::get(&conn, "k").unwrap().as_deref(), Some("前"));

        // 販売管理のデータでないファイルは断る
        let other = dir.path().join("other.db");
        Connection::open(&other)
            .unwrap()
            .execute_batch("CREATE TABLE x (a); PRAGMA user_version = 1;")
            .unwrap();
        assert!(check_backup(&other).is_err());
        let text = dir.path().join("t.txt");
        std::fs::write(&text, "hello").unwrap();
        assert!(check_backup(&text).is_err());
        assert!(check_backup(&dir.path().join("none.db")).is_err());
    }
}
