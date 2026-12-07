//! 合計請求書（20日締め）：締め期間・請求先の候補・作成・取り消し・帳票。
//!
//! - 対象期間は「前月21日〜当月20日」。期間より前の、まだ請求していない納品書（前回「今回は出さない」に
//!   した分）も、次の締めでいっしょに請求する
//! - 金額は入っている納品書の合計。消費税も各納品書の税額の合計（伝票ごとに計算した税を足す）
//! - 番号（S00001〜）は取ったら戻さない。取り消しても欠番になるだけ

use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::delivery::{esc, jp_date, yen, Company};
use crate::{ledger, numbering};

/// いまは全得意先が 20 日締め（得意先ごとの締め日は将来のために台帳に持っている）
pub const CLOSING_DAY: u32 = 20;

fn parse(s: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| format!("日付が正しくありません：{s}"))
}

fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let first_next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    first_next.unwrap().pred_opt().unwrap().day()
}

/// その月の締め日（31 日締めなど、その月にない日は月末にする）
fn closing_in(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day.min(days_in_month(year, month))).unwrap()
}

/// 締め日を months か月ずらす
pub fn shift_closing(date: NaiveDate, months: i32, day: u32) -> NaiveDate {
    let m = date.year() * 12 + date.month0() as i32 + months;
    closing_in(m.div_euclid(12), m.rem_euclid(12) as u32 + 1, day)
}

/// 締め日 → 対象期間（前回の締め日の翌日〜締め日）
pub fn period(closing: NaiveDate, day: u32) -> (NaiveDate, NaiveDate) {
    let prev = shift_closing(closing, -1, day);
    (prev + Duration::days(1), closing)
}

/// 今日から見て直近の締め日（今日が締め日ならその日）
pub fn latest_closing(today: NaiveDate, day: u32) -> NaiveDate {
    let this = closing_in(today.year(), today.month(), day);
    if today >= this {
        this
    } else {
        shift_closing(this, -1, day)
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Period {
    pub closing_date: String,
    pub from: String,
    pub to: String,
    /// これより先の締め日には進めない（今日以降で最初の締め日）
    pub is_latest: bool,
}

/// 締め日を選ぶ画面用。date が None なら直近の締め日。shift で前後の月へ
pub fn closing_period(today: NaiveDate, date: Option<&str>, shift: i32) -> Result<Period, String> {
    let base = match date {
        Some(s) => parse(s)?,
        None => latest_closing(today, CLOSING_DAY),
    };
    let limit = {
        let l = latest_closing(today, CLOSING_DAY);
        if l == today {
            l
        } else {
            shift_closing(l, 1, CLOSING_DAY)
        }
    };
    let closing = shift_closing(base, shift, CLOSING_DAY).min(limit);
    let (from, to) = period(closing, CLOSING_DAY);
    Ok(Period {
        closing_date: iso(closing),
        from: iso(from),
        to: iso(to),
        is_latest: closing >= limit,
    })
}

// ---------------- 請求先の候補 ----------------

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Candidate {
    pub customer_code: String,
    pub customer_name: String,
    pub honorific: String,
    pub count: i64,
    pub subtotal: i64,
    pub tax: i64,
    pub total: i64,
    /// 対象期間より前の納品書（前回出さなかった分）が入っているか
    pub has_earlier: bool,
}

/// 締め日までの、まだ請求していない納品書がある得意先
pub fn candidates(conn: &Connection, closing_date: &str) -> Result<Vec<Candidate>, String> {
    let closing = parse(closing_date)?;
    let (from, to) = period(closing, CLOSING_DAY);
    let mut stmt = conn
        .prepare(
            "SELECT n.customer_code,
                    COALESCE(c.name, MAX(n.customer_name)),
                    COALESCE(c.honorific, MAX(n.honorific)),
                    COUNT(*), SUM(n.subtotal), SUM(n.tax), SUM(n.total),
                    MIN(n.date) < ?2
             FROM delivery_notes n LEFT JOIN customers c ON c.code = n.customer_code
             WHERE n.invoice_id IS NULL AND n.date <= ?1
             GROUP BY n.customer_code
             ORDER BY c.favorite_order IS NULL, c.favorite_order,
                      CAST(n.customer_code AS INTEGER), n.customer_code",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![iso(to), iso(from)], |r| {
            Ok(Candidate {
                customer_code: r.get(0)?,
                customer_name: r.get(1)?,
                honorific: r.get(2)?,
                count: r.get(3)?,
                subtotal: r.get(4)?,
                tax: r.get(5)?,
                total: r.get(6)?,
                has_earlier: r.get(7)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<_>>()
        .map_err(|e| e.to_string())
}

// ---------------- 作成・取り消し ----------------

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Created {
    pub id: i64,
    pub number: String,
    pub customer_name: String,
    pub count: i64,
    pub total: i64,
}

/// 選んだ得意先の合計請求書をつくる（全部で 1 つのトランザクション）
pub fn create(
    conn: &mut Connection,
    closing_date: &str,
    customer_codes: &[String],
) -> Result<Vec<Created>, String> {
    if customer_codes.is_empty() {
        return Err("請求先を 1 つ以上えらんでください".into());
    }
    let closing = parse(closing_date)?;
    let (from, to) = period(closing, CLOSING_DAY);
    let (from, to) = (iso(from), iso(to));
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let candidates = candidates(conn, closing_date)?;

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut created = Vec::new();
    for code in customer_codes {
        let Some(c) = candidates.iter().find(|c| &c.customer_code == code) else {
            return Err(format!(
                "得意先 {code} には、請求していない納品書がありません"
            ));
        };
        let number = numbering::take(&tx, "invoice").map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO invoices (kind, number, customer_code, customer_name, honorific,
               closing_date, period_from, period_to, subtotal, tax, total, created_at)
             VALUES ('invoice', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                number,
                c.customer_code,
                c.customer_name,
                c.honorific,
                closing_date,
                from,
                to,
                c.subtotal,
                c.tax,
                c.total,
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        let id = tx.last_insert_rowid();
        let n = tx
            .execute(
                "UPDATE delivery_notes SET invoice_id = ?1
                 WHERE customer_code = ?2 AND invoice_id IS NULL AND date <= ?3",
                params![id, c.customer_code, to],
            )
            .map_err(|e| e.to_string())?;
        debug_assert_eq!(n as i64, c.count);
        created.push(Created {
            id,
            number,
            customer_name: c.customer_name.clone(),
            count: c.count,
            total: c.total,
        });
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(created)
}

/// 締めを取り消す。納品書は「まだ請求していない」に戻る。入金済みなら断る
pub fn cancel(conn: &mut Connection, invoice_id: i64) -> Result<(), String> {
    let kind: Option<String> = conn
        .query_row(
            "SELECT kind FROM invoices WHERE id = ?1",
            [invoice_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    match kind.as_deref() {
        None => return Err("合計請求書が見つかりません".into()),
        Some("opening") => {
            return Err("開始残高は管理者メニューの「開始残高」で直してください".into())
        }
        _ => {}
    }
    if is_paid(conn, invoice_id).map_err(|e| e.to_string())? {
        return Err("入金済みの合計請求書です。先に入金を取り消してください".into());
    }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE delivery_notes SET invoice_id = NULL WHERE invoice_id = ?1",
        [invoice_id],
    )
    .map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM invoices WHERE id = ?1", [invoice_id])
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())
}

pub fn is_paid(conn: &Connection, invoice_id: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM payments WHERE invoice_id = ?1)",
        [invoice_id],
        |r| r.get(0),
    )
}

// ---------------- 読み出し ----------------

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Invoice {
    pub id: i64,
    /// invoice / opening
    pub kind: String,
    pub number: Option<String>,
    pub customer_code: String,
    pub customer_name: String,
    pub honorific: String,
    pub closing_date: String,
    pub period_from: Option<String>,
    pub period_to: Option<String>,
    pub subtotal: i64,
    pub tax: i64,
    pub total: i64,
    /// 入金済みなら入金日
    pub paid_on: Option<String>,
    pub note_count: i64,
}

const INVOICE_SELECT: &str = "SELECT i.id, i.kind, i.number, i.customer_code, i.customer_name,
        i.honorific, i.closing_date, i.period_from, i.period_to, i.subtotal, i.tax, i.total,
        p.date, (SELECT COUNT(*) FROM delivery_notes n WHERE n.invoice_id = i.id)
     FROM invoices i LEFT JOIN payments p ON p.invoice_id = i.id";

pub fn invoice_from_row(r: &rusqlite::Row) -> rusqlite::Result<Invoice> {
    Ok(Invoice {
        id: r.get(0)?,
        kind: r.get(1)?,
        number: r.get(2)?,
        customer_code: r.get(3)?,
        customer_name: r.get(4)?,
        honorific: r.get(5)?,
        closing_date: r.get(6)?,
        period_from: r.get(7)?,
        period_to: r.get(8)?,
        subtotal: r.get(9)?,
        tax: r.get(10)?,
        total: r.get(11)?,
        paid_on: r.get(12)?,
        note_count: r.get(13)?,
    })
}

pub fn get(conn: &Connection, id: i64) -> rusqlite::Result<Option<Invoice>> {
    conn.query_row(
        &format!("{INVOICE_SELECT} WHERE i.id = ?1"),
        [id],
        invoice_from_row,
    )
    .optional()
}

/// 新しい順（管理者の「締めの取り消し」用）
pub fn recent(conn: &Connection, limit: i64) -> rusqlite::Result<Vec<Invoice>> {
    let mut stmt = conn.prepare(&format!(
        "{INVOICE_SELECT} WHERE i.kind = 'invoice' ORDER BY i.id DESC LIMIT ?1"
    ))?;
    let rows = stmt.query_map([limit], invoice_from_row)?;
    rows.collect()
}

/// 未入金の合計請求書（開始残高も入る）。得意先 → 締め日の古い順
pub fn unpaid(conn: &Connection, customer_code: Option<&str>) -> rusqlite::Result<Vec<Invoice>> {
    let mut stmt = conn.prepare(&format!(
        "{INVOICE_SELECT} WHERE p.id IS NULL AND (?1 IS NULL OR i.customer_code = ?1)
         ORDER BY CAST(i.customer_code AS INTEGER), i.customer_code, i.closing_date, i.id"
    ))?;
    let rows = stmt.query_map([customer_code], invoice_from_row)?;
    rows.collect()
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct NoteRow {
    pub date: String,
    pub number: String,
    pub subtotal: i64,
    pub tax: i64,
    pub total: i64,
}

pub fn notes_of(conn: &Connection, invoice_id: i64) -> rusqlite::Result<Vec<NoteRow>> {
    let mut stmt = conn.prepare(
        "SELECT date, number, subtotal, tax, total FROM delivery_notes
         WHERE invoice_id = ?1 ORDER BY date, number",
    )?;
    let rows = stmt.query_map([invoice_id], |r| {
        Ok(NoteRow {
            date: r.get(0)?,
            number: r.get(1)?,
            subtotal: r.get(2)?,
            tax: r.get(3)?,
            total: r.get(4)?,
        })
    })?;
    rows.collect()
}

// ---------------- 帳票 ----------------

/// 1 枚に入る納品書の行数（入りきらなければ次の紙に続ける）
pub const ROWS_PER_PAGE: usize = 22;

/// 1 枚目の日付表示 "2026-11-20" → "11月20日"
fn md(s: &str) -> String {
    match NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        Ok(d) => d.format("%-m月%-d日").to_string(),
        Err(_) => s.to_string(),
    }
}

/// 合計請求書の HTML（得意先ごとに 1 枚。複数ページ可）。複数の請求書を 1 回で印刷できる
pub fn render(
    docs: &[(Invoice, Vec<NoteRow>, Option<ledger::Customer>)],
    company: &Company,
) -> String {
    let mut sheets = String::new();
    for (inv, notes, customer) in docs {
        let pages: Vec<&[NoteRow]> = if notes.is_empty() {
            vec![&[]]
        } else {
            notes.chunks(ROWS_PER_PAGE).collect()
        };
        let count = pages.len();
        for (i, rows) in pages.iter().enumerate() {
            sheets.push_str(&render_sheet(
                inv,
                rows,
                customer.as_ref(),
                company,
                i + 1,
                count,
            ));
        }
    }
    include_str!("print_invoice.html").replace("{{SHEETS}}", &sheets)
}

fn render_sheet(
    inv: &Invoice,
    rows: &[NoteRow],
    customer: Option<&ledger::Customer>,
    company: &Company,
    page: usize,
    pages: usize,
) -> String {
    let last = page == pages;
    let mut body = String::new();
    for n in rows {
        body.push_str(&format!(
            r#"<tr><td class="c">{}</td><td class="c">{}</td><td class="n">{}</td></tr>"#,
            jp_date(&n.date),
            esc(&n.number),
            yen(n.subtotal)
        ));
    }
    for _ in rows.len()..ROWS_PER_PAGE {
        body.push_str(r#"<tr class="empty"><td></td><td></td><td></td></tr>"#);
    }

    let foot = if last {
        format!(
            r#"<div class="totals"><div><span>税抜合計</span><b>{}</b></div><div><span>消費税</span><b>{}</b></div><div class="grand"><span>ご請求額</span><b>{} 円</b></div></div>"#,
            yen(inv.subtotal),
            yen(inv.tax),
            yen(inv.total)
        )
    } else {
        r#"<div class="totals cont">次の紙に続きます</div>"#.to_string()
    };

    // 宛先（郵便番号・住所・会社名・部署・担当）
    let mut to = String::new();
    if let Some(c) = customer {
        if !c.postal.is_empty() {
            to.push_str(&format!(r#"<div class="addr">〒{}</div>"#, esc(&c.postal)));
        }
        for a in [&c.address1, &c.address2] {
            if !a.is_empty() {
                to.push_str(&format!(r#"<div class="addr">{}</div>"#, esc(a)));
            }
        }
    }
    to.push_str(&format!(
        r#"<div class="to-name">{} <span class="hon">{}</span></div>"#,
        esc(&inv.customer_name),
        esc(&inv.honorific)
    ));
    if let Some(c) = customer {
        let sub: Vec<&str> = [c.dept.as_str(), c.person.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        if !sub.is_empty() {
            to.push_str(&format!(
                r#"<div class="to-sub">{}</div>"#,
                esc(&sub.join("　"))
            ));
        }
    }

    let mut from = format!(r#"<div class="from-name">{}</div>"#, esc(&company.name));
    if !company.postal.is_empty() || !company.address.is_empty() {
        let postal = if company.postal.is_empty() {
            String::new()
        } else {
            format!("〒{} ", esc(&company.postal))
        };
        from.push_str(&format!("<div>{postal}{}</div>", esc(&company.address)));
    }
    let telfax = [("TEL", &company.tel), ("FAX", &company.fax)]
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| format!("{k} {}", esc(v)))
        .collect::<Vec<_>>()
        .join("　");
    if !telfax.is_empty() {
        from.push_str(&format!("<div>{telfax}</div>"));
    }

    let period = match (&inv.period_from, &inv.period_to) {
        (Some(f), Some(t)) => format!("<div>対象 {}〜{}</div>", md(f), md(t)),
        _ => String::new(),
    };
    let page_label = if pages > 1 {
        format!("<div>{page} / {pages} 枚目</div>")
    } else {
        String::new()
    };

    format!(
        r#"<div class="sheet">
  <div class="head">
    <h1>合計請求書</h1>
    <div class="meta"><div>No. {number}</div><div>{closing}締め</div>{period}{page_label}</div>
  </div>
  <div class="parties">
    <div class="to">{to}</div>
    <div class="from">{from}</div>
  </div>
  <div class="lead">下記の通りご請求申し上げます。</div>
  <div class="amount"><span>ご請求額</span><b>{total} 円</b></div>
  <table>
    <colgroup><col style="width:45mm"><col style="width:45mm"><col></colgroup>
    <thead><tr><th>日付</th><th>納品書No.</th><th>税抜金額</th></tr></thead>
    <tbody>{body}</tbody>
  </table>
  {foot}
</div>"#,
        number = esc(inv.number.as_deref().unwrap_or("")),
        closing = jp_date(&inv.closing_date),
        total = yen(inv.total),
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::delivery::{self, Draft, Line};

    fn d(s: &str) -> NaiveDate {
        parse(s).unwrap()
    }

    #[test]
    fn closing_periods() {
        // 通常：前月21日〜当月20日
        assert_eq!(
            period(d("2026-11-20"), 20),
            (d("2026-10-21"), d("2026-11-20"))
        );
        // 年またぎ
        assert_eq!(
            period(d("2027-01-20"), 20),
            (d("2026-12-21"), d("2027-01-20"))
        );
        // 2月（20日締め・月末締め・うるう年）
        assert_eq!(
            period(d("2027-02-20"), 20),
            (d("2027-01-21"), d("2027-02-20"))
        );
        assert_eq!(
            period(d("2027-03-20"), 20),
            (d("2027-02-21"), d("2027-03-20"))
        );
        assert_eq!(
            period(d("2027-02-28"), 31),
            (d("2027-02-01"), d("2027-02-28"))
        );
        assert_eq!(
            period(d("2027-03-31"), 31),
            (d("2027-03-01"), d("2027-03-31"))
        );
        assert_eq!(
            period(d("2028-02-29"), 31),
            (d("2028-02-01"), d("2028-02-29"))
        );
        // ずらす
        assert_eq!(shift_closing(d("2026-12-20"), 1, 20), d("2027-01-20"));
        assert_eq!(shift_closing(d("2027-01-20"), -1, 20), d("2026-12-20"));
        assert_eq!(shift_closing(d("2027-01-31"), 1, 31), d("2027-02-28"));
    }

    #[test]
    fn latest_and_limits() {
        assert_eq!(latest_closing(d("2026-12-08"), 20), d("2026-11-20"));
        assert_eq!(latest_closing(d("2026-12-20"), 20), d("2026-12-20"));
        assert_eq!(latest_closing(d("2026-12-21"), 20), d("2026-12-20"));
        assert_eq!(latest_closing(d("2027-01-05"), 20), d("2026-12-20"));

        let p = closing_period(d("2026-12-08"), None, 0).unwrap();
        assert_eq!(
            (p.closing_date.as_str(), p.from.as_str(), p.is_latest),
            ("2026-11-20", "2026-10-21", false)
        );
        // 今月の 20 日までは進める。その先へは行かない
        let p = closing_period(d("2026-12-08"), Some("2026-11-20"), 1).unwrap();
        assert_eq!((p.closing_date.as_str(), p.is_latest), ("2026-12-20", true));
        let p = closing_period(d("2026-12-08"), Some("2026-12-20"), 1).unwrap();
        assert_eq!(p.closing_date, "2026-12-20");
        // 締め日当日はその日が最後
        let p = closing_period(d("2026-12-20"), None, 1).unwrap();
        assert_eq!((p.closing_date.as_str(), p.is_latest), ("2026-12-20", true));
    }

    pub(crate) fn setup() -> Connection {
        let conn = crate::db::open_memory();
        ledger::save_product(
            &conn,
            &ledger::Product {
                code: "101".into(),
                name: "ダミー紬".into(),
                unit: "反".into(),
                price: Some(1_000),
                shipping_basis: true,
                memo: String::new(),
            },
            None,
        )
        .unwrap();
        for (code, name) in [("008", "テスト商店"), ("110", "ダミー呉服店")] {
            ledger::save_customer(
                &conn,
                &ledger::Customer {
                    code: code.into(),
                    name: name.into(),
                    closing_day: 20,
                    postal: "100-0001".into(),
                    address1: "テスト県ダミー市1-2-3".into(),
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        }
        conn
    }

    pub(crate) fn note(conn: &mut Connection, customer: &str, date: &str, qty: i64) -> i64 {
        delivery::save(
            conn,
            &Draft {
                customer_code: customer.into(),
                date: date.into(),
                due_date: None,
                lines: vec![Line {
                    kind: "product".into(),
                    product_code: "101".into(),
                    name: "ダミー紬".into(),
                    unit: "反".into(),
                    quantity: qty,
                    price: 1_005,
                    note: String::new(),
                }],
            },
        )
        .unwrap()
        .id
    }

    #[test]
    fn create_and_cancel() {
        let mut conn = setup();
        note(&mut conn, "008", "2026-10-15", 1); // 前回出さなかった分
        note(&mut conn, "008", "2026-10-21", 3); // 期間の初日
        note(&mut conn, "008", "2026-11-20", 1); // 締め日
        note(&mut conn, "008", "2026-11-21", 9); // 次の期間
        note(&mut conn, "110", "2026-11-01", 2);

        let c = candidates(&conn, "2026-11-20").unwrap();
        assert_eq!(c.len(), 2);
        let a = &c[0];
        assert_eq!(a.customer_code, "008");
        assert_eq!(a.count, 3);
        // 税は伝票ごと：1,005→100、3,015→301、1,005→100
        assert_eq!((a.subtotal, a.tax, a.total), (5_025, 501, 5_526));
        assert!(a.has_earlier);
        assert!(!c[1].has_earlier);

        // 008 だけ出す（110 は次回へ）
        let made = create(&mut conn, "2026-11-20", &["008".into()]).unwrap();
        assert_eq!(made.len(), 1);
        assert_eq!(made[0].number, "S00001");
        assert_eq!((made[0].count, made[0].total), (3, 5_526));
        let inv = get(&conn, made[0].id).unwrap().unwrap();
        assert_eq!(inv.period_from.as_deref(), Some("2026-10-21"));
        assert_eq!(inv.note_count, 3);
        assert_eq!(notes_of(&conn, inv.id).unwrap()[0].date, "2026-10-15");

        // 次の締めでは 110 の繰り越し分と 008 の次の期間の分
        let c = candidates(&conn, "2026-12-20").unwrap();
        let codes: Vec<_> = c
            .iter()
            .map(|c| (c.customer_code.as_str(), c.count))
            .collect();
        assert_eq!(codes, vec![("008", 1), ("110", 1)]);
        assert!(c[1].has_earlier);
        // 同じ締め日で 008 はもう候補に出ない
        let c = candidates(&conn, "2026-11-20").unwrap();
        assert_eq!(c.len(), 1);
        assert!(create(&mut conn, "2026-11-20", &["008".into()]).is_err());

        // 取り消すと納品書は未請求に戻り、番号は欠番になる
        cancel(&mut conn, made[0].id).unwrap();
        assert!(get(&conn, made[0].id).unwrap().is_none());
        assert_eq!(candidates(&conn, "2026-11-20").unwrap().len(), 2);
        let again = create(&mut conn, "2026-11-20", &["008".into(), "110".into()]).unwrap();
        assert_eq!(again[0].number, "S00002");
        assert_eq!(again[1].number, "S00003");
        assert_eq!(unpaid(&conn, None).unwrap().len(), 2);
    }

    #[test]
    fn create_is_all_or_nothing() {
        let mut conn = setup();
        note(&mut conn, "008", "2026-11-01", 1);
        let r = create(&mut conn, "2026-11-20", &["008".into(), "999".into()]);
        assert!(r.is_err());
        assert_eq!(candidates(&conn, "2026-11-20").unwrap().len(), 1);
        assert!(recent(&conn, 10).unwrap().is_empty());
        assert!(create(&mut conn, "2026-11-20", &[]).is_err());
    }

    #[test]
    fn render_pages() {
        let mut conn = setup();
        for i in 0..ROWS_PER_PAGE + 2 {
            note(&mut conn, "008", &format!("2026-11-{:02}", i % 20 + 1), 1);
        }
        let made = create(&mut conn, "2026-11-20", &["008".into()]).unwrap();
        let inv = get(&conn, made[0].id).unwrap().unwrap();
        let notes = notes_of(&conn, inv.id).unwrap();
        let customer = ledger::get_customer(&conn, "008").unwrap();
        let html = render(&[(inv, notes, customer)], &Company::default());
        assert_eq!(html.matches(r#"<div class="sheet">"#).count(), 2);
        assert!(html.contains("1 / 2 枚目"));
        assert!(html.contains("次の紙に続きます"));
        assert!(html.contains("2026年11月20日締め"));
        assert!(html.contains("対象 10月21日〜11月20日"));
        assert!(html.contains("〒100-0001"));
        assert_eq!(html.matches("税抜合計").count(), 1);
    }
}
