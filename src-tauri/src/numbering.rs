//! 伝票番号（納品書 N00852〜、見積書 M00046〜 など）。
//!
//! 番号を取ったら必ず次へ進める。保存に失敗しても戻さない（同じ番号は二度と使わない。欠番はよい）。

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Counter {
    pub kind: String,
    pub prefix: String,
    pub next: i64,
    pub width: i64,
}

pub fn format(prefix: &str, n: i64, width: i64) -> String {
    format!("{prefix}{n:0width$}", width = width.max(0) as usize)
}

/// 次の番号を取り、カウンタを 1 つ進める（呼び出し側のトランザクションの中で使う）
pub fn take(conn: &Connection, kind: &str) -> rusqlite::Result<String> {
    let (prefix, next, width): (String, i64, i64) = conn.query_row(
        "UPDATE counters SET next = next + 1 WHERE kind = ?1 RETURNING prefix, next - 1, width",
        [kind],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok(format(&prefix, next, width))
}

pub fn list(conn: &Connection) -> rusqlite::Result<Vec<Counter>> {
    let mut stmt = conn.prepare("SELECT kind, prefix, next, width FROM counters ORDER BY rowid")?;
    let rows = stmt.query_map([], |r| {
        Ok(Counter {
            kind: r.get(0)?,
            prefix: r.get(1)?,
            next: r.get(2)?,
            width: r.get(3)?,
        })
    })?;
    rows.collect()
}

/// 管理者が番号の続きを変える。すでに使った番号と重なる設定は断る
pub fn set_next(conn: &Connection, kind: &str, next: i64) -> Result<(), String> {
    if next < 1 {
        return Err("番号は 1 以上にしてください".into());
    }
    let (prefix, width): (String, i64) = conn
        .query_row(
            "SELECT prefix, width FROM counters WHERE kind = ?1",
            [kind],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    let used = used_numbers(conn, kind).map_err(|e| e.to_string())?;
    let candidate = format(&prefix, next, width);
    if used
        .iter()
        .filter_map(|u| u.strip_prefix(prefix.as_str())?.parse::<i64>().ok())
        .any(|n| n >= next)
    {
        return Err(format!(
            "{candidate} 以降の番号はもう使われています。もっと大きい番号にしてください"
        ));
    }
    conn.execute(
        "UPDATE counters SET next = ?2 WHERE kind = ?1",
        rusqlite::params![kind, next],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn used_numbers(conn: &Connection, kind: &str) -> rusqlite::Result<Vec<String>> {
    let table = match kind {
        "delivery" => "delivery_notes",
        "estimate" => "estimates",
        "invoice" => "invoices WHERE number IS NOT NULL",
        "payment" => "payments",
        _ => return Ok(Vec::new()),
    };
    let mut stmt = conn.prepare(&format!("SELECT number FROM {table}"))?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_with_zero_padding() {
        assert_eq!(format("N", 852, 5), "N00852");
        assert_eq!(format("M", 46, 5), "M00046");
        assert_eq!(format("N", 123_456, 5), "N123456");
    }

    #[test]
    fn takes_sequential_numbers_starting_from_rakuda() {
        let conn = crate::db::open_memory();
        assert_eq!(take(&conn, "delivery").unwrap(), "N00852");
        assert_eq!(take(&conn, "delivery").unwrap(), "N00853");
        assert_eq!(take(&conn, "estimate").unwrap(), "M00046");
        assert_eq!(take(&conn, "delivery").unwrap(), "N00854");
    }

    #[test]
    fn rolled_back_number_is_not_reused_unless_tx_rolls_back() {
        // トランザクションごと取り消された場合だけ同じ番号になる（伝票も残らないので重複しない）
        let mut conn = crate::db::open_memory();
        {
            let tx = conn.transaction().unwrap();
            assert_eq!(take(&tx, "delivery").unwrap(), "N00852");
        } // rollback
        assert_eq!(take(&conn, "delivery").unwrap(), "N00852");
        assert_eq!(take(&conn, "delivery").unwrap(), "N00853");
    }

    #[test]
    fn set_next_refuses_used_numbers() {
        let conn = crate::db::open_memory();
        conn.execute(
            "INSERT INTO delivery_notes (number, customer_code, customer_name, honorific, date,
               tax_rate, subtotal, tax, total, created_at, updated_at)
             VALUES ('N00900', '1', 'x', '様', '2026-01-01', 10, 0, 0, 0, '', '')",
            [],
        )
        .unwrap();
        assert!(set_next(&conn, "delivery", 900).is_err());
        assert!(set_next(&conn, "delivery", 850).is_err());
        assert!(set_next(&conn, "delivery", 0).is_err());
        set_next(&conn, "delivery", 901).unwrap();
        assert_eq!(take(&conn, "delivery").unwrap(), "N00901");
    }
}
