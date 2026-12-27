//! 前の伝票をさがす（要件 1-6）と売上明細（要件 1-5）。
//!
//! - 伝票の状態：納品書は「まだ請求していない／未入金／入金済み」、合計請求書は「未入金／入金済み」
//! - 期間のえらび方：今月（締め単位）・先月（締め単位）・今年・期間を指定

use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection};
use serde::Serialize;

use crate::billing::{self, CLOSING_DAY};
use crate::delivery::{self, esc, jp_date, yen, Company, Line};

fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Range {
    pub from: String,
    pub to: String,
}

/// 期間のえらび方 → 日付の範囲。this = 今月（締め単位）、last = 先月（締め単位）、
/// year = 今年、last_year = 去年
pub fn preset(today: NaiveDate, which: &str) -> Result<Range, String> {
    // 今日をふくむ締めの期間（締め日は今日以降で最初の 20 日）
    let current = {
        let l = billing::latest_closing(today, CLOSING_DAY);
        if l == today {
            l
        } else {
            billing::shift_closing(l, 1, CLOSING_DAY)
        }
    };
    let (from, to) = match which {
        "this" => billing::period(current, CLOSING_DAY),
        "last" => billing::period(
            billing::shift_closing(current, -1, CLOSING_DAY),
            CLOSING_DAY,
        ),
        "last_year" => (
            NaiveDate::from_ymd_opt(today.year() - 1, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(today.year() - 1, 12, 31).unwrap(),
        ),
        "year" => (
            NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(today.year(), 12, 31).unwrap(),
        ),
        _ => return Err("期間のえらび方が正しくありません".into()),
    };
    Ok(Range {
        from: iso(from),
        to: iso(to),
    })
}

// ---------------- 前の伝票をさがす ----------------

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Slip {
    /// delivery / estimate / invoice / payment / past_invoice / past_payment（past_ は販売らくだの分）
    pub kind: String,
    pub id: i64,
    pub number: String,
    pub date: String,
    pub customer_code: String,
    pub customer_name: String,
    pub total: i64,
    /// 画面に出す状態（まだ請求していない・未入金・入金済み など）
    pub status: String,
    /// 直せるか（請求済みの納品書・合計請求書・入金は直せない）
    pub editable: bool,
}

const LIMIT: i64 = 3000;

pub fn search(
    conn: &Connection,
    kind: &str,
    customer_code: Option<&str>,
    from: &str,
    to: &str,
) -> Result<Vec<Slip>, String> {
    let sql = match kind {
        "delivery" => {
            "SELECT 'delivery', n.id, n.number, n.date, n.customer_code, n.customer_name, n.total,
                    CASE WHEN n.settled THEN '締め済み（販売らくだ）'
                         WHEN n.invoice_id IS NULL THEN 'まだ請求していない'
                         WHEN p.id IS NULL THEN '請求済み・未入金' ELSE '入金済み' END,
                    n.invoice_id IS NULL AND n.settled = 0
             FROM delivery_notes n LEFT JOIN payments p ON p.invoice_id = n.invoice_id
             WHERE (?1 IS NULL OR n.customer_code = ?1) AND n.date BETWEEN ?2 AND ?3
             ORDER BY n.date DESC, n.number DESC LIMIT ?4"
        }
        "estimate" => {
            "SELECT 'estimate', id, number, date, customer_code, customer_name, total, '', 1
             FROM estimates
             WHERE (?1 IS NULL OR customer_code = ?1) AND date BETWEEN ?2 AND ?3
             ORDER BY date DESC, number DESC LIMIT ?4"
        }
        "invoice" => {
            "SELECT 'invoice', i.id, COALESCE(i.number, '開始残高'), i.closing_date, i.customer_code,
                    i.customer_name, i.total,
                    CASE WHEN p.id IS NULL THEN '未入金' ELSE '入金済み' END, 0
             FROM invoices i LEFT JOIN payments p ON p.invoice_id = i.id
             WHERE (?1 IS NULL OR i.customer_code = ?1) AND i.closing_date BETWEEN ?2 AND ?3
             UNION ALL
             SELECT 'past_invoice', id, number, closing_date, customer_code, customer_name, total,
                    CASE WHEN billed <> total THEN '販売らくだ・繰越あり' ELSE '販売らくだ' END, 0
             FROM past_invoices
             WHERE (?1 IS NULL OR customer_code = ?1) AND closing_date BETWEEN ?2 AND ?3
             ORDER BY 4 DESC, 1, 2 DESC LIMIT ?4"
        }
        "payment" => {
            "SELECT 'payment', p.id, p.number, p.date, p.customer_code, i.customer_name, p.amount,
                    CASE WHEN p.fee > 0 THEN '手数料 ' || p.fee || ' 円' ELSE '' END, 0
             FROM payments p JOIN invoices i ON i.id = p.invoice_id
             WHERE (?1 IS NULL OR p.customer_code = ?1) AND p.date BETWEEN ?2 AND ?3
             UNION ALL
             SELECT 'past_payment', id, number, date, customer_code, customer_name, amount,
                    method || CASE WHEN fee > 0 THEN '　手数料 ' || fee || ' 円' ELSE '' END, 0
             FROM past_payments
             WHERE (?1 IS NULL OR customer_code = ?1) AND date BETWEEN ?2 AND ?3
             ORDER BY 4 DESC, 1, 2 DESC LIMIT ?4"
        }
        _ => return Err("伝票の種類が正しくありません".into()),
    };
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![customer_code, from, to, LIMIT], |r| {
            Ok(Slip {
                kind: r.get(0)?,
                id: r.get(1)?,
                number: r.get(2)?,
                date: r.get(3)?,
                customer_code: r.get(4)?,
                customer_name: r.get(5)?,
                total: r.get(6)?,
                status: r.get(7)?,
                editable: r.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<_>>()
        .map_err(|e| e.to_string())
}

// ---------------- 売上明細 ----------------

#[derive(Clone, Debug, Serialize)]
pub struct SalesNote {
    pub id: i64,
    pub number: String,
    pub date: String,
    pub customer_name: String,
    pub subtotal: i64,
    pub tax: i64,
    pub total: i64,
    /// まだ請求していない／未入金／入金済み
    pub status: String,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SalesReport {
    pub from: String,
    pub to: String,
    /// 空なら全部の得意先
    pub customer_name: String,
    pub notes: Vec<SalesNote>,
    pub count: i64,
    pub subtotal: i64,
    pub tax: i64,
    pub total: i64,
}

pub fn sales(
    conn: &Connection,
    customer_code: Option<&str>,
    from: &str,
    to: &str,
) -> Result<SalesReport, String> {
    let e = |x: rusqlite::Error| x.to_string();
    let mut stmt = conn
        .prepare(
            "SELECT n.id, n.number, n.date, n.customer_name, n.subtotal, n.tax, n.total,
                    CASE WHEN n.settled THEN '締め済み（販売らくだ）'
                         WHEN n.invoice_id IS NULL THEN 'まだ請求していない'
                         WHEN p.id IS NULL THEN '未入金' ELSE '入金済み' END
             FROM delivery_notes n LEFT JOIN payments p ON p.invoice_id = n.invoice_id
             WHERE (?1 IS NULL OR n.customer_code = ?1) AND n.date BETWEEN ?2 AND ?3
             ORDER BY n.date, n.number",
        )
        .map_err(e)?;
    let mut notes = stmt
        .query_map(params![customer_code, from, to], |r| {
            Ok(SalesNote {
                id: r.get(0)?,
                number: r.get(1)?,
                date: r.get(2)?,
                customer_name: r.get(3)?,
                subtotal: r.get(4)?,
                tax: r.get(5)?,
                total: r.get(6)?,
                status: r.get(7)?,
                lines: Vec::new(),
            })
        })
        .map_err(e)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(e)?;
    for n in &mut notes {
        n.lines = delivery::load_lines(conn, "delivery_lines", "note_id", n.id).map_err(e)?;
    }
    let customer_name = match customer_code {
        Some(c) => crate::ledger::get_customer(conn, c)
            .map_err(e)?
            .map(|c| c.name)
            .or_else(|| notes.first().map(|n| n.customer_name.clone()))
            .unwrap_or_default(),
        None => String::new(),
    };
    Ok(SalesReport {
        from: from.into(),
        to: to.into(),
        customer_name,
        count: notes.len() as i64,
        subtotal: notes.iter().map(|n| n.subtotal).sum(),
        tax: notes.iter().map(|n| n.tax).sum(),
        total: notes.iter().map(|n| n.total).sum(),
        notes,
    })
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ProductRow {
    pub note_id: i64,
    pub date: String,
    pub number: String,
    pub customer_name: String,
    pub quantity: i64,
    pub unit: String,
    pub price: i64,
    pub amount: i64,
    pub note: String,
}

/// 商品から探す：この商品をいつ、どこに、いくつ出したか
pub fn product_history(
    conn: &Connection,
    product_code: &str,
    from: &str,
    to: &str,
) -> Result<Vec<ProductRow>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT n.id, n.date, n.number, n.customer_name, l.quantity, l.unit, l.price,
                    l.amount, l.note
             FROM delivery_lines l JOIN delivery_notes n ON n.id = l.note_id
             WHERE l.product_code = ?1 AND l.kind <> 'memo' AND n.date BETWEEN ?2 AND ?3
             ORDER BY n.date DESC, n.number DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![product_code, from, to], |r| {
            Ok(ProductRow {
                note_id: r.get(0)?,
                date: r.get(1)?,
                number: r.get(2)?,
                customer_name: r.get(3)?,
                quantity: r.get(4)?,
                unit: r.get(5)?,
                price: r.get(6)?,
                amount: r.get(7)?,
                note: r.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<_>>()
        .map_err(|e| e.to_string())
}

/// 売上明細の帳票（A4・大きめの文字）
pub fn render_sales(r: &SalesReport, company: &Company) -> String {
    let mut body = String::new();
    for n in &r.notes {
        let who = if r.customer_name.is_empty() {
            format!(r#"<span class="who">{}</span>"#, esc(&n.customer_name))
        } else {
            String::new()
        };
        body.push_str(&format!(
            r#"<section class="note"><div class="nh"><span>{}</span><span>{}</span>{who}<span class="st">{}</span><b>{} 円</b></div><table>"#,
            jp_date(&n.date),
            esc(&n.number),
            esc(&n.status),
            yen(n.total)
        ));
        for l in &n.lines {
            if l.kind == "memo" {
                body.push_str(&format!(
                    r#"<tr><td class="name" colspan="4">{}</td></tr>"#,
                    esc(&l.name)
                ));
            } else {
                let note = if l.note.is_empty() {
                    String::new()
                } else {
                    format!("（{}）", esc(&l.note))
                };
                body.push_str(&format!(
                    r#"<tr><td class="name">{}{note}</td><td class="n">{} {}</td><td class="n">{}</td><td class="n">{}</td></tr>"#,
                    esc(&l.name),
                    yen(l.quantity),
                    esc(&l.unit),
                    yen(l.price),
                    yen(l.amount())
                ));
            }
        }
        body.push_str("</table></section>");
    }
    let title = if r.customer_name.is_empty() {
        "全部の得意先".to_string()
    } else {
        esc(&r.customer_name)
    };
    let head = format!(
        r#"<div class="head"><h1>売上明細</h1><div class="meta"><div>{title}</div><div>{}〜{}</div><div>{}</div></div></div>
<div class="sum"><div><span>納品書</span><b>{} 件</b></div><div><span>税抜</span><b>{} 円</b></div><div><span>消費税</span><b>{} 円</b></div><div class="grand"><span>合計</span><b>{} 円</b></div></div>"#,
        jp_date(&r.from),
        jp_date(&r.to),
        esc(&company.name),
        r.count,
        yen(r.subtotal),
        yen(r.tax),
        yen(r.total)
    );
    include_str!("print_sales.html")
        .replace("{{HEAD}}", &head)
        .replace("{{BODY}}", &body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::billing::tests::{note, setup};

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn presets() {
        let r = preset(d("2026-12-08"), "this").unwrap();
        assert_eq!(
            (r.from.as_str(), r.to.as_str()),
            ("2026-11-21", "2026-12-20")
        );
        let r = preset(d("2026-12-21"), "this").unwrap();
        assert_eq!(
            (r.from.as_str(), r.to.as_str()),
            ("2026-12-21", "2027-01-20")
        );
        let r = preset(d("2026-12-20"), "this").unwrap();
        assert_eq!(r.to, "2026-12-20");
        let r = preset(d("2027-01-05"), "last").unwrap();
        assert_eq!(
            (r.from.as_str(), r.to.as_str()),
            ("2026-11-21", "2026-12-20")
        );
        let r = preset(d("2026-12-08"), "year").unwrap();
        assert_eq!(
            (r.from.as_str(), r.to.as_str()),
            ("2026-01-01", "2026-12-31")
        );
        let r = preset(d("2026-12-08"), "last_year").unwrap();
        assert_eq!(
            (r.from.as_str(), r.to.as_str()),
            ("2025-01-01", "2025-12-31")
        );
        assert!(preset(d("2026-12-08"), "x").is_err());
    }

    #[test]
    fn search_and_sales() {
        let mut conn = setup();
        note(&mut conn, "008", "2026-11-01", 1);
        note(&mut conn, "008", "2026-11-05", 2);
        note(&mut conn, "110", "2026-11-06", 3);
        let made = billing::create(&mut conn, "2026-11-20", &["008".into()]).unwrap();

        let all = search(&conn, "delivery", None, "2026-11-01", "2026-11-30").unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].date, "2026-11-06"); // 新しい順
        assert!(all[0].editable);
        assert_eq!(all[1].status, "請求済み・未入金");
        assert!(!all[1].editable);
        let one = search(&conn, "delivery", Some("110"), "2026-11-01", "2026-11-30").unwrap();
        assert_eq!(one.len(), 1);
        assert_eq!(
            search(&conn, "invoice", None, "2026-11-01", "2026-11-30").unwrap()[0].number,
            "S00001"
        );
        crate::payment::record(&mut conn, made[0].id, "2026-12-01", made[0].total, 0).unwrap();
        let p = search(&conn, "payment", None, "2026-12-01", "2026-12-31").unwrap();
        assert_eq!((p.len(), p[0].customer_name.as_str()), (1, "テスト商店"));
        assert!(search(&conn, "x", None, "2026-12-01", "2026-12-31").is_err());

        // 請求済みの納品書は直せない・消せない
        let billed = all[1].id;
        assert!(delivery::delete(&conn, billed)
            .unwrap_err()
            .contains("先に締めを取り消す"));

        let r = sales(&conn, None, "2026-11-01", "2026-11-30").unwrap();
        assert_eq!(r.count, 3);
        assert_eq!(r.total, 1_105 + 2_211 + 3_316);
        assert_eq!(r.notes[0].status, "入金済み");
        assert_eq!(r.notes[2].status, "まだ請求していない");
        assert_eq!(r.notes[0].lines.len(), 1);
        let r = sales(&conn, Some("110"), "2026-11-01", "2026-11-30").unwrap();
        assert_eq!((r.count, r.customer_name.as_str()), (1, "ダミー呉服店"));
        let html = render_sales(&r, &Company::default());
        assert!(html.contains("売上明細"));
        assert!(html.contains("3,316 円"));

        let h = product_history(&conn, "101", "2026-11-01", "2026-11-30").unwrap();
        assert_eq!(h.len(), 3);
        assert_eq!(
            (h[0].customer_name.as_str(), h[0].quantity),
            ("ダミー呉服店", 3)
        );
    }
}
