//! 見積書（要件 1-4）。売上・請求には入れない。A4 1 枚・ハンコ枠 3 つ。
//! 得意先は台帳から選ぶか、名前を手で書く。明細行は納品書と同じ形（商品番号入力も手入力も可）。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::delivery::{self, esc, jp_date, yen, Company, Line, Saved};
use crate::{ledger, money, numbering};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Draft {
    /// 台帳の得意先なら得意先コード。手で書いたときは空
    pub customer_code: String,
    pub customer_name: String,
    pub honorific: String,
    pub date: String,
    pub due_date: Option<String>,
    pub valid_until: Option<String>,
    pub note: String,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Estimate {
    pub id: i64,
    pub number: String,
    pub customer_code: String,
    pub customer_name: String,
    pub honorific: String,
    pub date: String,
    pub due_date: Option<String>,
    pub valid_until: Option<String>,
    pub note: String,
    pub tax_rate: i64,
    pub subtotal: i64,
    pub tax: i64,
    pub total: i64,
    pub lines: Vec<Line>,
}

fn check_date(s: &str, what: &str) -> Result<(), String> {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map(|_| ())
        .map_err(|_| format!("{what}が正しくありません"))
}

struct Checked {
    code: String,
    name: String,
    honorific: String,
    totals: delivery::Totals,
}

fn validate(conn: &Connection, d: &Draft) -> Result<Checked, String> {
    check_date(&d.date, "日付")?;
    for (v, what) in [(&d.due_date, "納品期日"), (&d.valid_until, "有効期限")] {
        if let Some(v) = v {
            check_date(v, what)?;
        }
    }
    delivery::check_lines(&d.lines)?;
    let code = d.customer_code.trim().to_string();
    let (name, honorific) = if code.is_empty() {
        let name = d.customer_name.trim();
        if name.is_empty() {
            return Err("見積先の名前を入れてください".into());
        }
        let h = d.honorific.trim();
        (
            name.to_string(),
            if h.is_empty() { "様" } else { h }.to_string(),
        )
    } else {
        let c = ledger::get_customer(conn, &code)
            .map_err(|e| e.to_string())?
            .ok_or("得意先が台帳にありません")?;
        (c.name, c.honorific)
    };
    let tax_rate = money::tax_rate_on(conn, &d.date).map_err(|e| e.to_string())?;
    let subtotal: i64 = d.lines.iter().map(Line::amount).sum();
    let tax = money::tax(subtotal, tax_rate);
    Ok(Checked {
        code,
        name,
        honorific,
        totals: delivery::Totals {
            tax_rate,
            subtotal,
            tax,
            total: subtotal + tax,
        },
    })
}

pub fn save(conn: &mut Connection, d: &Draft) -> Result<Saved, String> {
    let c = validate(conn, d)?;
    let now = delivery::now();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let number = numbering::take(&tx, "estimate").map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO estimates (number, customer_code, customer_name, honorific, date, due_date,
           valid_until, note, tax_rate, subtotal, tax, total, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)",
        params![
            number,
            c.code,
            c.name,
            c.honorific,
            d.date,
            d.due_date,
            d.valid_until,
            d.note.trim(),
            c.totals.tax_rate,
            c.totals.subtotal,
            c.totals.tax,
            c.totals.total,
            now
        ],
    )
    .map_err(|e| e.to_string())?;
    let id = tx.last_insert_rowid();
    delivery::insert_lines(&tx, "estimate_lines", "estimate_id", id, &d.lines)
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(Saved { id, number })
}

pub fn update(conn: &mut Connection, id: i64, d: &Draft) -> Result<Saved, String> {
    let number: String = conn
        .query_row("SELECT number FROM estimates WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or("見積書が見つかりません")?;
    let c = validate(conn, d)?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE estimates SET customer_code = ?2, customer_name = ?3, honorific = ?4, date = ?5,
           due_date = ?6, valid_until = ?7, note = ?8, tax_rate = ?9, subtotal = ?10, tax = ?11,
           total = ?12, updated_at = ?13 WHERE id = ?1",
        params![
            id,
            c.code,
            c.name,
            c.honorific,
            d.date,
            d.due_date,
            d.valid_until,
            d.note.trim(),
            c.totals.tax_rate,
            c.totals.subtotal,
            c.totals.tax,
            c.totals.total,
            delivery::now()
        ],
    )
    .map_err(|e| e.to_string())?;
    delivery::insert_lines(&tx, "estimate_lines", "estimate_id", id, &d.lines)
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(Saved { id, number })
}

pub fn delete(conn: &Connection, id: i64) -> Result<(), String> {
    let n = conn
        .execute("DELETE FROM estimates WHERE id = ?1", [id])
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err("見積書が見つかりません".into());
    }
    Ok(())
}

pub fn load(conn: &Connection, id: i64) -> rusqlite::Result<Option<Estimate>> {
    let e = conn
        .query_row(
            "SELECT id, number, customer_code, customer_name, honorific, date, due_date,
                    valid_until, note, tax_rate, subtotal, tax, total
             FROM estimates WHERE id = ?1",
            [id],
            |r| {
                Ok(Estimate {
                    id: r.get(0)?,
                    number: r.get(1)?,
                    customer_code: r.get(2)?,
                    customer_name: r.get(3)?,
                    honorific: r.get(4)?,
                    date: r.get(5)?,
                    due_date: r.get(6)?,
                    valid_until: r.get(7)?,
                    note: r.get(8)?,
                    tax_rate: r.get(9)?,
                    subtotal: r.get(10)?,
                    tax: r.get(11)?,
                    total: r.get(12)?,
                    lines: Vec::new(),
                })
            },
        )
        .optional()?;
    let Some(mut e) = e else { return Ok(None) };
    e.lines = delivery::load_lines(conn, "estimate_lines", "estimate_id", id)?;
    Ok(Some(e))
}

// ---------------- 帳票 ----------------

/// 1 枚に入る行数（入りきらなければ次の紙に続ける）
pub const ROWS_PER_PAGE: usize = 20;

pub fn render(e: &Estimate, customer: Option<&ledger::Customer>, company: &Company) -> String {
    let pages: Vec<&[Line]> = if e.lines.is_empty() {
        vec![&[]]
    } else {
        e.lines.chunks(ROWS_PER_PAGE).collect()
    };
    let count = pages.len();
    let mut sheets = String::new();
    for (i, lines) in pages.iter().enumerate() {
        sheets.push_str(&render_sheet(e, customer, company, lines, i + 1, count));
    }
    include_str!("print_estimate.html").replace("{{SHEETS}}", &sheets)
}

fn render_sheet(
    e: &Estimate,
    customer: Option<&ledger::Customer>,
    company: &Company,
    lines: &[Line],
    page: usize,
    pages: usize,
) -> String {
    let last = page == pages;
    let mut rows = String::new();
    for l in lines {
        if l.kind == "memo" {
            rows.push_str(&format!(
                r#"<tr><td></td><td class="memo" colspan="6">{}</td></tr>"#,
                esc(&l.name)
            ));
        } else {
            rows.push_str(&format!(
                r#"<tr><td class="c">{}</td><td class="name">{}</td><td class="n">{}</td><td class="c">{}</td><td class="n">{}</td><td class="n">{}</td><td class="note">{}</td></tr>"#,
                esc(&l.product_code),
                esc(&l.name),
                yen(l.quantity),
                esc(&l.unit),
                yen(l.price),
                yen(l.amount()),
                esc(&l.note)
            ));
        }
    }
    for _ in lines.len()..ROWS_PER_PAGE {
        rows.push_str(
            r#"<tr class="empty"><td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>"#,
        );
    }
    let foot = if last {
        format!(
            r#"<div class="totals"><div><span>税抜合計</span><b>{}</b></div><div><span>消費税（{}%）</span><b>{}</b></div><div class="grand"><span>合計</span><b>{} 円</b></div></div>"#,
            yen(e.subtotal),
            e.tax_rate,
            yen(e.tax),
            yen(e.total)
        )
    } else {
        r#"<div class="totals cont">次の紙に続きます</div>"#.to_string()
    };
    let remarks = if last && !e.note.trim().is_empty() {
        format!(
            r#"<div class="remarks"><span>備考</span><div>{}</div></div>"#,
            esc(e.note.trim()).replace('\n', "<br>")
        )
    } else {
        String::new()
    };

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
        esc(&e.customer_name),
        esc(&e.honorific)
    ));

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

    let mut meta = format!(
        "<div>No. {}</div><div>{}</div>",
        esc(&e.number),
        jp_date(&e.date)
    );
    if pages > 1 {
        meta.push_str(&format!("<div>{page} / {pages} 枚目</div>"));
    }
    let mut terms = String::new();
    if let Some(d) = &e.due_date {
        terms.push_str(&format!("<div><span>納品期日</span>{}</div>", jp_date(d)));
    }
    if let Some(d) = &e.valid_until {
        terms.push_str(&format!("<div><span>有効期限</span>{}</div>", jp_date(d)));
    }

    format!(
        r#"<div class="sheet">
  <div class="head">
    <h1>御見積書</h1>
    <div class="meta">{meta}</div>
  </div>
  <div class="parties">
    <div class="to">{to}</div>
    <div class="right">
      <div class="from">{from}</div>
      <div class="stamps"><div></div><div></div><div></div></div>
    </div>
  </div>
  <div class="lead">下記の通り御見積り申し上げます。</div>
  <div class="summary">
    <div class="amount"><span>御見積金額</span><b>{total} 円</b><small>（税込）</small></div>
    <div class="terms">{terms}</div>
  </div>
  <table>
    <colgroup><col style="width:16mm"><col><col style="width:15mm"><col style="width:12mm"><col style="width:20mm"><col style="width:24mm"><col style="width:32mm"></colgroup>
    <thead><tr><th>番号</th><th>品名</th><th>数量</th><th>単位</th><th>単価</th><th>金額</th><th>備考</th></tr></thead>
    <tbody>{rows}</tbody>
  </table>
  {foot}
  {remarks}
</div>"#,
        total = yen(e.total),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(name: &str, qty: i64, price: i64) -> Line {
        Line {
            kind: "manual".into(),
            product_code: String::new(),
            name: name.into(),
            unit: "枚".into(),
            quantity: qty,
            price,
            note: String::new(),
        }
    }

    fn draft() -> Draft {
        Draft {
            customer_code: String::new(),
            customer_name: "ダミー様".into(),
            honorific: String::new(),
            date: "2026-12-08".into(),
            due_date: Some("2026-12-25".into()),
            valid_until: Some("2027-01-31".into()),
            note: "色は相談".into(),
            lines: vec![line("ダミー紋入れ", 3, 1_005)],
        }
    }

    #[test]
    fn save_update_delete() {
        let mut conn = crate::db::open_memory();
        let a = save(&mut conn, &draft()).unwrap();
        assert_eq!(a.number, "M00046");
        let e = load(&conn, a.id).unwrap().unwrap();
        assert_eq!((e.subtotal, e.tax, e.total), (3_015, 301, 3_316));
        assert_eq!(e.honorific, "様");
        assert_eq!(e.valid_until.as_deref(), Some("2027-01-31"));

        let mut d = draft();
        d.lines.push(line("ダミー加工", 1, 1_000));
        let b = update(&mut conn, a.id, &d).unwrap();
        assert_eq!(b.number, "M00046");
        let e = load(&conn, a.id).unwrap().unwrap();
        assert_eq!((e.lines.len(), e.subtotal), (2, 4_015));

        // 見積書は売上・請求に入らない
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM delivery_notes", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);

        let html = render(&e, None, &Company::default());
        assert!(html.contains("下記の通り御見積り申し上げます。"));
        assert!(html.contains("有効期限"));
        assert_eq!(
            html.matches(r#"<div class="stamps"><div></div><div></div><div></div></div>"#)
                .count(),
            1
        );
        assert!(!html.contains("取引方法"));

        delete(&conn, a.id).unwrap();
        assert!(load(&conn, a.id).unwrap().is_none());
        assert_eq!(save(&mut conn, &draft()).unwrap().number, "M00047");
    }

    #[test]
    fn rejects_bad_input() {
        let mut conn = crate::db::open_memory();
        let mut d = draft();
        d.customer_name = " ".into();
        assert!(save(&mut conn, &d).is_err());
        let mut d = draft();
        d.customer_code = "999".into();
        assert!(save(&mut conn, &d).is_err());
        let mut d = draft();
        d.valid_until = Some("1/31".into());
        assert!(save(&mut conn, &d).is_err());
    }
}
