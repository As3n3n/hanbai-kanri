//! 入金と開始残高。
//!
//! - 入金はすべて振込。分割払いはないので、合計請求書 1 枚に入金 1 件で「入金済み」にする
//! - 振込手数料が引かれていたときは、振り込まれた額（amount）と手数料（fee）を分けて持つ
//! - 開始残高（移行時点の未入金額）は kind = opening の合計請求書として持ち、ふつうの請求書と同じように入金できる

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::billing::{self, Invoice};
use crate::{ledger, numbering};

fn check_date(s: &str) -> Result<(), String> {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map(|_| ())
        .map_err(|_| "入金日が正しくありません".to_string())
}

fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Recorded {
    pub id: i64,
    pub number: String,
}

/// 入金を記録する → その合計請求書が「入金済み」になる
pub fn record(
    conn: &mut Connection,
    invoice_id: i64,
    date: &str,
    amount: i64,
    fee: i64,
) -> Result<Recorded, String> {
    check_date(date)?;
    if amount < 0 || fee < 0 {
        return Err("金額が正しくありません".into());
    }
    let inv = billing::get(conn, invoice_id)
        .map_err(|e| e.to_string())?
        .ok_or("合計請求書が見つかりません")?;
    if inv.paid_on.is_some() {
        return Err("この合計請求書はもう入金済みです".into());
    }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let number = numbering::take(&tx, "payment").map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO payments (number, invoice_id, customer_code, date, amount, fee, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            number,
            invoice_id,
            inv.customer_code,
            date,
            amount,
            fee,
            now()
        ],
    )
    .map_err(|e| e.to_string())?;
    let id = tx.last_insert_rowid();
    tx.commit().map_err(|e| e.to_string())?;
    Ok(Recorded { id, number })
}

/// 入金を取り消す → 合計請求書は未入金にもどる（番号は欠番）
pub fn cancel(conn: &Connection, payment_id: i64) -> Result<(), String> {
    let n = conn
        .execute("DELETE FROM payments WHERE id = ?1", [payment_id])
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err("入金の記録が見つかりません".into());
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Payment {
    pub id: i64,
    pub number: String,
    pub date: String,
    pub amount: i64,
    pub fee: i64,
    pub invoice: Invoice,
}

/// 新しい順（管理者の「入金の取り消し」用）
pub fn recent(conn: &Connection, limit: i64) -> rusqlite::Result<Vec<Payment>> {
    let mut stmt = conn.prepare(
        "SELECT id, number, date, amount, fee, invoice_id FROM payments ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = stmt
        .query_map([limit], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::new();
    for (id, number, date, amount, fee, invoice_id) in rows {
        if let Some(invoice) = billing::get(conn, invoice_id)? {
            out.push(Payment {
                id,
                number,
                date,
                amount,
                fee,
                invoice,
            });
        }
    }
    Ok(out)
}

// ---------------- 未入金のまとめ（ホーム画面） ----------------

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct UnpaidCustomer {
    pub customer_code: String,
    pub customer_name: String,
    pub honorific: String,
    pub count: i64,
    pub total: i64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct UnpaidSummary {
    pub count: i64,
    pub total: i64,
    pub customers: Vec<UnpaidCustomer>,
}

pub fn unpaid_summary(conn: &Connection) -> rusqlite::Result<UnpaidSummary> {
    let list = billing::unpaid(conn, None)?;
    let mut customers: Vec<UnpaidCustomer> = Vec::new();
    for inv in &list {
        match customers
            .iter_mut()
            .find(|c| c.customer_code == inv.customer_code)
        {
            Some(c) => {
                c.count += 1;
                c.total += inv.total;
            }
            None => customers.push(UnpaidCustomer {
                customer_code: inv.customer_code.clone(),
                customer_name: inv.customer_name.clone(),
                honorific: inv.honorific.clone(),
                count: 1,
                total: inv.total,
            }),
        }
    }
    Ok(UnpaidSummary {
        count: list.len() as i64,
        total: list.iter().map(|i| i.total).sum(),
        customers,
    })
}

// ---------------- 開始残高（管理者） ----------------

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Opening {
    pub customer_code: String,
    pub customer_name: String,
    pub invoice_id: Option<i64>,
    pub amount: i64,
    pub date: Option<String>,
    pub paid_on: Option<String>,
}

/// 全得意先と、その開始残高（ない得意先は 0 円）
pub fn openings(conn: &Connection) -> rusqlite::Result<Vec<Opening>> {
    let mut stmt = conn.prepare(
        "SELECT c.code, c.name, i.id, COALESCE(i.total, 0), i.closing_date, p.date
         FROM customers c
         LEFT JOIN invoices i ON i.customer_code = c.code AND i.kind = 'opening'
         LEFT JOIN payments p ON p.invoice_id = i.id
         ORDER BY CAST(c.code AS INTEGER), c.code",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Opening {
            customer_code: r.get(0)?,
            customer_name: r.get(1)?,
            invoice_id: r.get(2)?,
            amount: r.get(3)?,
            date: r.get(4)?,
            paid_on: r.get(5)?,
        })
    })?;
    rows.collect()
}

/// 開始残高を入れる・直す。0 円なら消す。入金済みのものは直せない
pub fn set_opening(
    conn: &Connection,
    customer_code: &str,
    amount: i64,
    date: &str,
) -> Result<(), String> {
    check_date(date).map_err(|_| "日付が正しくありません".to_string())?;
    if amount < 0 {
        return Err("金額は 0 円以上にしてください".into());
    }
    let customer = ledger::get_customer(conn, customer_code)
        .map_err(|e| e.to_string())?
        .ok_or("得意先が台帳にありません")?;
    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM invoices WHERE customer_code = ?1 AND kind = 'opening'",
            [customer_code],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(id) = existing {
        if billing::is_paid(conn, id).map_err(|e| e.to_string())? {
            return Err(
                "この開始残高は入金済みです。直すときは先に入金を取り消してください".into(),
            );
        }
        if amount == 0 {
            conn.execute("DELETE FROM invoices WHERE id = ?1", [id])
        } else {
            conn.execute(
                "UPDATE invoices SET customer_name = ?2, honorific = ?3, closing_date = ?4,
                   subtotal = ?5, tax = 0, total = ?5 WHERE id = ?1",
                params![id, customer.name, customer.honorific, date, amount],
            )
        }
        .map_err(|e| e.to_string())?;
    } else if amount > 0 {
        conn.execute(
            "INSERT INTO invoices (kind, number, customer_code, customer_name, honorific,
               closing_date, subtotal, tax, total, created_at)
             VALUES ('opening', NULL, ?1, ?2, ?3, ?4, ?5, 0, ?5, ?6)",
            params![
                customer.code,
                customer.name,
                customer.honorific,
                date,
                amount,
                now()
            ],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::billing::tests::{note, setup};

    #[test]
    fn record_and_cancel_payment() {
        let mut conn = setup();
        note(&mut conn, "008", "2026-11-01", 2); // 2,010 + 201
        note(&mut conn, "110", "2026-11-02", 1);
        let made = billing::create(&mut conn, "2026-11-20", &["008".into(), "110".into()]).unwrap();
        let s = unpaid_summary(&conn).unwrap();
        assert_eq!((s.count, s.total), (2, 2_211 + 1_105));
        assert_eq!(s.customers.len(), 2);

        // 振込手数料 440 円を引かれて入金
        let p = record(&mut conn, made[0].id, "2026-12-05", 2_211 - 440, 440).unwrap();
        assert_eq!(p.number, "P00001");
        let inv = billing::get(&conn, made[0].id).unwrap().unwrap();
        assert_eq!(inv.paid_on.as_deref(), Some("2026-12-05"));
        let s = unpaid_summary(&conn).unwrap();
        assert_eq!((s.count, s.total), (1, 1_105));
        assert_eq!(s.customers[0].customer_code, "110");
        // 二重の入金はできない・入金済みは締めを取り消せない
        assert!(record(&mut conn, made[0].id, "2026-12-05", 1, 0).is_err());
        assert!(billing::cancel(&mut conn, made[0].id).is_err());

        let list = recent(&conn, 10).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].amount, list[0].fee), (1_771, 440));

        // 入金を取り消すと未入金にもどり、締めも取り消せる。番号は欠番
        cancel(&conn, p.id).unwrap();
        assert_eq!(unpaid_summary(&conn).unwrap().count, 2);
        let p2 = record(&mut conn, made[0].id, "2026-12-06", 2_211, 0).unwrap();
        assert_eq!(p2.number, "P00002");
        cancel(&conn, p2.id).unwrap();
        billing::cancel(&mut conn, made[0].id).unwrap();
        assert!(cancel(&conn, p2.id).is_err());
        assert!(record(&mut conn, 9999, "2026-12-06", 1, 0).is_err());
        assert!(record(&mut conn, made[1].id, "12/6", 1, 0).is_err());
    }

    #[test]
    fn opening_balance() {
        let mut conn = setup();
        set_opening(&conn, "008", 50_000, "2026-12-01").unwrap();
        let o = openings(&conn).unwrap();
        assert_eq!(o.len(), 2);
        assert_eq!((o[0].customer_code.as_str(), o[0].amount), ("008", 50_000));
        assert_eq!(o[1].amount, 0);
        let u = billing::unpaid(&conn, Some("008")).unwrap();
        assert_eq!(u.len(), 1);
        assert_eq!((u[0].kind.as_str(), u[0].number.clone()), ("opening", None));

        // 直す（1 つのまま）
        set_opening(&conn, "008", 45_000, "2026-12-01").unwrap();
        assert_eq!(billing::unpaid(&conn, None).unwrap()[0].total, 45_000);
        // 開始残高は締めの取り消しでは消さない
        assert!(billing::cancel(&mut conn, u[0].id).is_err());

        // 入金したら直せない
        let p = record(&mut conn, u[0].id, "2026-12-10", 45_000, 0).unwrap();
        assert!(set_opening(&conn, "008", 1, "2026-12-01").is_err());
        assert_eq!(
            openings(&conn).unwrap()[0].paid_on.as_deref(),
            Some("2026-12-10")
        );
        cancel(&conn, p.id).unwrap();

        // 0 円にすると消える
        set_opening(&conn, "008", 0, "2026-12-01").unwrap();
        assert!(billing::unpaid(&conn, None).unwrap().is_empty());
        assert!(set_opening(&conn, "999", 1, "2026-12-01").is_err());
        assert!(set_opening(&conn, "008", -1, "2026-12-01").is_err());
    }
}
