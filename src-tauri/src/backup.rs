//! 自動バックアップ（起動時・終了時・アップデート前・マイグレーション前）。
//!
//! `VACUUM INTO` で、使用中でも壊れない 1 ファイルのコピーを作る。
//! ファイル名に日時を入れ、名前順＝古い順になるようにして、新しい 30 個だけ残す。

use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};

pub const KEEP: usize = 30;
const PREFIX: &str = "data-";
const SUFFIX: &str = ".db";

#[derive(Clone, Copy, Debug)]
pub enum Reason {
    Startup,
    Exit,
    BeforeUpdate,
    BeforeMigration,
    BeforeImport,
    BeforeRestore,
    Manual,
}

impl Reason {
    fn tag(self) -> &'static str {
        match self {
            Reason::Startup => "startup",
            Reason::Exit => "exit",
            Reason::BeforeUpdate => "before-update",
            Reason::BeforeMigration => "before-migration",
            Reason::BeforeImport => "before-import",
            Reason::BeforeRestore => "before-restore",
            Reason::Manual => "manual",
        }
    }
}

/// バックアップを作り、古いものを消す。追加フォルダが指定されていればそこにもコピーする。
/// 追加フォルダへのコピー失敗は本体の失敗にしない（ログだけ残す）。
pub fn create(
    conn: &Connection,
    backup_dir: &Path,
    extra_dir: Option<&Path>,
    reason: Reason,
) -> Result<PathBuf, String> {
    fs::create_dir_all(backup_dir)
        .map_err(|e| format!("バックアップ用フォルダを作れません: {e}"))?;
    let name = format!(
        "{PREFIX}{}-{}{SUFFIX}",
        chrono::Local::now().format("%Y%m%d-%H%M%S-%3f"),
        reason.tag()
    );
    let dest = backup_dir.join(&name);
    conn.execute("VACUUM INTO ?1", [dest.to_string_lossy()])
        .map_err(|e| format!("バックアップに失敗しました: {e}"))?;
    prune(backup_dir, KEEP).map_err(|e| e.to_string())?;

    if let Some(extra) = extra_dir {
        let copied = fs::create_dir_all(extra)
            .and_then(|_| fs::copy(&dest, extra.join(&name)))
            .and_then(|_| prune(extra, KEEP));
        if let Err(e) = copied {
            log::warn!(
                "追加フォルダへのバックアップに失敗: {}: {e}",
                extra.display()
            );
        }
    }
    log::info!("backup created: {}", dest.display());
    Ok(dest)
}

/// バックアップファイルを新しい順に返す
pub fn list(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = match fs::read_dir(dir) {
        Ok(rd) => rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| is_backup_file(p))
            .collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
        Err(e) => return Err(e),
    };
    files.sort();
    files.reverse();
    Ok(files)
}

fn is_backup_file(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with(PREFIX) && n.ends_with(SUFFIX))
}

fn prune(dir: &Path, keep: usize) -> std::io::Result<()> {
    for old in list(dir)?.into_iter().skip(keep) {
        fs::remove_file(old)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_newest() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = crate::db::open(&dir.path().join("main.db")).unwrap();
        crate::db::migrate(&mut conn).unwrap();
        let bdir = dir.path().join("backups");
        let extra = dir.path().join("extra");
        for _ in 0..(KEEP + 3) {
            create(&conn, &bdir, Some(&extra), Reason::Manual).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(list(&bdir).unwrap().len(), KEEP);
        assert_eq!(list(&extra).unwrap().len(), KEEP);
        // バックアップは開けて、中身が入っている
        let newest = &list(&bdir).unwrap()[0];
        let b = Connection::open(newest).unwrap();
        assert_eq!(
            crate::db::current_version(&b).unwrap(),
            crate::db::latest_version()
        );
    }

    #[test]
    fn ignores_other_files() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("memo.txt"), "x").unwrap();
        assert!(list(dir.path()).unwrap().is_empty());
        assert!(list(&dir.path().join("none")).unwrap().is_empty());
    }
}
