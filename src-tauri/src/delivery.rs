//! 納品書：金額の計算・送料の自動行・保存・帳票（A4 に「納品書」と「納品書（控）」の 2 面）。

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::{ledger, money, numbering, settings};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Line {
    /// product / manual / memo / shipping
    pub kind: String,
    pub product_code: String,
    pub name: String,
    pub unit: String,
    pub quantity: i64,
    pub price: i64,
    pub note: String,
}

impl Line {
    pub fn amount(&self) -> i64 {
        if self.kind == "memo" {
            0
        } else {
            money::line_amount(self.quantity, self.price)
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Draft {
    pub customer_code: String,
    pub date: String,
    pub due_date: Option<String>,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Totals {
    pub tax_rate: i64,
    pub subtotal: i64,
    pub tax: i64,
    pub total: i64,
}

pub fn totals(conn: &Connection, date: &str, lines: &[Line]) -> rusqlite::Result<Totals> {
    let tax_rate = money::tax_rate_on(conn, date)?;
    let subtotal: i64 = lines.iter().map(Line::amount).sum();
    let tax = money::tax(subtotal, tax_rate);
    Ok(Totals {
        tax_rate,
        subtotal,
        tax,
        total: subtotal + tax,
    })
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ShippingSuggestion {
    /// 判定に使った税抜商品代
    pub basis: i64,
    /// 使った送料の表の適用開始日
    pub table_from: String,
    pub line: Line,
}

/// 送料の判定に入れる商品代（台帳の商品は「送料の判定に入れる」設定のものだけ。台帳にない商品は入れる）
pub fn shipping_basis(conn: &Connection, lines: &[Line]) -> rusqlite::Result<Option<i64>> {
    let mut basis = 0;
    let mut any = false;
    for l in lines {
        let include = match l.kind.as_str() {
            "product" => ledger::get_product(conn, &l.product_code)?
                .map_or(ledger::default_shipping_basis(&l.product_code), |p| {
                    p.shipping_basis
                }),
            "manual" => true,
            _ => false,
        };
        if include {
            basis += l.amount();
            any = true;
        }
    }
    Ok(any.then_some(basis))
}

/// 自動で入れる送料の行。判定に入る商品がなければ None
pub fn suggest_shipping(
    conn: &Connection,
    date: &str,
    lines: &[Line],
) -> rusqlite::Result<Option<ShippingSuggestion>> {
    let Some(basis) = shipping_basis(conn, lines)? else {
        return Ok(None);
    };
    let Some(table) = money::shipping_table_on(conn, date)? else {
        return Ok(None);
    };
    let Some(tier) = money::pick_tier(&table.tiers, basis) else {
        return Ok(None);
    };
    let product = ledger::get_product(conn, &tier.product_code)?;
    let (name, unit) = match product {
        Some(p) => (p.name, p.unit),
        None if tier.fee == 0 => ("送料無料".to_string(), String::new()),
        None => ("送料".to_string(), String::new()),
    };
    Ok(Some(ShippingSuggestion {
        basis,
        table_from: table.effective_from,
        line: Line {
            kind: "shipping".into(),
            product_code: tier.product_code.clone(),
            name,
            unit,
            quantity: 1,
            price: tier.fee,
            note: String::new(),
        },
    }))
}

fn check_date(s: &str, what: &str) -> Result<(), String> {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map(|_| ())
        .map_err(|_| format!("{what}が正しくありません"))
}

#[derive(Clone, Debug, Serialize)]
pub struct Saved {
    pub id: i64,
    pub number: String,
}

/// 保存の前の確認。得意先（台帳）と金額を返す
fn validate(conn: &Connection, draft: &Draft) -> Result<(ledger::Customer, Totals), String> {
    check_date(&draft.date, "日付")?;
    if let Some(d) = &draft.due_date {
        check_date(d, "納品期日")?;
    }
    check_lines(&draft.lines)?;
    let customer = ledger::get_customer(conn, &draft.customer_code)
        .map_err(|e| e.to_string())?
        .ok_or("得意先が台帳にありません")?;
    let t = totals(conn, &draft.date, &draft.lines).map_err(|e| e.to_string())?;
    Ok((customer, t))
}

/// 行の確認（見積書と共通）
pub fn check_lines(lines: &[Line]) -> Result<(), String> {
    if !lines.iter().any(|l| l.kind != "memo") {
        return Err("商品が 1 行もありません".into());
    }
    for (i, l) in lines.iter().enumerate() {
        if !matches!(l.kind.as_str(), "product" | "manual" | "memo" | "shipping") {
            return Err(format!("{} 行目の種類が正しくありません", i + 1));
        }
        if l.name.trim().is_empty() {
            return Err(format!("{} 行目の品名が空です", i + 1));
        }
    }
    Ok(())
}

/// 行を書き込む（見積書と共通。table は delivery_lines / estimate_lines、owner は note_id / estimate_id）
pub fn insert_lines(
    conn: &Connection,
    table: &str,
    owner: &str,
    id: i64,
    lines: &[Line],
) -> rusqlite::Result<()> {
    conn.execute(&format!("DELETE FROM {table} WHERE {owner} = ?1"), [id])?;
    for (i, l) in lines.iter().enumerate() {
        let (quantity, price) = if l.kind == "memo" {
            (0, 0)
        } else {
            (l.quantity, l.price)
        };
        conn.execute(
            &format!(
                "INSERT INTO {table} ({owner}, line_no, kind, product_code, name, unit,
                   quantity, price, amount, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"
            ),
            params![
                id,
                i as i64 + 1,
                l.kind,
                l.product_code.trim(),
                l.name.trim(),
                l.unit.trim(),
                quantity,
                price,
                l.amount(),
                l.note.trim()
            ],
        )?;
    }
    Ok(())
}

/// 行を読み出す（見積書と共通）
pub fn load_lines(
    conn: &Connection,
    table: &str,
    owner: &str,
    id: i64,
) -> rusqlite::Result<Vec<Line>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT kind, product_code, name, unit, quantity, price, note
         FROM {table} WHERE {owner} = ?1 ORDER BY line_no"
    ))?;
    let rows = stmt.query_map([id], |r| {
        Ok(Line {
            kind: r.get(0)?,
            product_code: r.get(1)?,
            name: r.get(2)?,
            unit: r.get(3)?,
            quantity: r.get(4)?,
            price: r.get(5)?,
            note: r.get(6)?,
        })
    })?;
    rows.collect()
}

pub fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// 納品書を保存する。番号はここで取る
pub fn save(conn: &mut Connection, draft: &Draft) -> Result<Saved, String> {
    let (customer, t) = validate(conn, draft)?;
    let now = now();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let number = numbering::take(&tx, "delivery").map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO delivery_notes (number, customer_code, customer_name, honorific, date,
           due_date, tax_rate, subtotal, tax, total, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)",
        params![
            number,
            customer.code,
            customer.name,
            customer.honorific,
            draft.date,
            draft.due_date,
            t.tax_rate,
            t.subtotal,
            t.tax,
            t.total,
            now
        ],
    )
    .map_err(|e| e.to_string())?;
    let id = tx.last_insert_rowid();
    insert_lines(&tx, "delivery_lines", "note_id", id, &draft.lines).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(Saved { id, number })
}

/// 請求済み（合計請求書に入っている）なら断る
fn check_unbilled(conn: &Connection, id: i64) -> Result<String, String> {
    let row: Option<(String, Option<i64>, bool)> = conn
        .query_row(
            "SELECT number, invoice_id, settled FROM delivery_notes WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    match row {
        None => Err("納品書が見つかりません".into()),
        Some((_, _, true)) => {
            Err("販売らくだから取り込んだ、締め済みの納品書です。直すことはできません".into())
        }
        Some((_, Some(_), _)) => Err(
            "この納品書は請求済み（合計請求書に入っています）です。先に締めを取り消す必要があります"
                .into(),
        ),
        Some((number, None, _)) => Ok(number),
    }
}

/// 納品書を直す（番号はそのまま）。請求済みなら断る
pub fn update(conn: &mut Connection, id: i64, draft: &Draft) -> Result<Saved, String> {
    let number = check_unbilled(conn, id)?;
    let (customer, t) = validate(conn, draft)?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE delivery_notes SET customer_code = ?2, customer_name = ?3, honorific = ?4,
           date = ?5, due_date = ?6, tax_rate = ?7, subtotal = ?8, tax = ?9, total = ?10,
           updated_at = ?11 WHERE id = ?1",
        params![
            id,
            customer.code,
            customer.name,
            customer.honorific,
            draft.date,
            draft.due_date,
            t.tax_rate,
            t.subtotal,
            t.tax,
            t.total,
            now()
        ],
    )
    .map_err(|e| e.to_string())?;
    insert_lines(&tx, "delivery_lines", "note_id", id, &draft.lines).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(Saved { id, number })
}

/// 納品書を消す（番号は欠番）。請求済みなら断る
pub fn delete(conn: &Connection, id: i64) -> Result<(), String> {
    check_unbilled(conn, id)?;
    conn.execute("DELETE FROM delivery_notes WHERE id = ?1", [id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Clone, Debug, Serialize)]
pub struct Note {
    pub id: i64,
    pub number: String,
    pub customer_code: String,
    pub customer_name: String,
    pub honorific: String,
    pub date: String,
    pub due_date: Option<String>,
    pub tax_rate: i64,
    pub subtotal: i64,
    pub tax: i64,
    pub total: i64,
    pub invoice_id: Option<i64>,
    /// 販売らくだから取り込んだ、締め済みのもの
    pub settled: bool,
    pub lines: Vec<Line>,
}

pub fn load(conn: &Connection, id: i64) -> rusqlite::Result<Option<Note>> {
    let note = conn
        .query_row(
            "SELECT id, number, customer_code, customer_name, honorific, date, due_date,
                    tax_rate, subtotal, tax, total, invoice_id, settled
             FROM delivery_notes WHERE id = ?1",
            [id],
            |r| {
                Ok(Note {
                    id: r.get(0)?,
                    number: r.get(1)?,
                    customer_code: r.get(2)?,
                    customer_name: r.get(3)?,
                    honorific: r.get(4)?,
                    date: r.get(5)?,
                    due_date: r.get(6)?,
                    tax_rate: r.get(7)?,
                    subtotal: r.get(8)?,
                    tax: r.get(9)?,
                    total: r.get(10)?,
                    invoice_id: r.get(11)?,
                    settled: r.get(12)?,
                    lines: Vec::new(),
                })
            },
        )
        .optional()?;
    let Some(mut note) = note else {
        return Ok(None);
    };
    note.lines = load_lines(conn, "delivery_lines", "note_id", id)?;
    Ok(Some(note))
}

// ---------------- 帳票 ----------------

/// 1 面に入る行数（入りきらなければ次のページに続ける）
pub const ROWS_PER_PAGE: usize = 12;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Company {
    pub name: String,
    pub postal: String,
    pub address: String,
    pub tel: String,
    pub fax: String,
}

pub fn company(conn: &Connection) -> rusqlite::Result<Company> {
    let g = |k: &str| settings::get(conn, k).map(|v| v.unwrap_or_default());
    Ok(Company {
        name: g(settings::COMPANY_NAME)?,
        postal: g(settings::COMPANY_POSTAL)?,
        address: g(settings::COMPANY_ADDRESS)?,
        tel: g(settings::COMPANY_TEL)?,
        fax: g(settings::COMPANY_FAX)?,
    })
}

pub fn save_company(conn: &Connection, c: &Company) -> rusqlite::Result<()> {
    settings::set(conn, settings::COMPANY_NAME, c.name.trim())?;
    settings::set(conn, settings::COMPANY_POSTAL, c.postal.trim())?;
    settings::set(conn, settings::COMPANY_ADDRESS, c.address.trim())?;
    settings::set(conn, settings::COMPANY_TEL, c.tel.trim())?;
    settings::set(conn, settings::COMPANY_FAX, c.fax.trim())?;
    Ok(())
}

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// 1234567 → "1,234,567"
pub fn yen(n: i64) -> String {
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// "2026-12-07" → "2026年12月7日"
pub fn jp_date(s: &str) -> String {
    match chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        Ok(d) => d.format("%Y年%-m月%-d日").to_string(),
        Err(_) => s.to_string(),
    }
}

/// 帳票の HTML（A4 縦。1 枚に「納品書」と「納品書（控）」）
pub fn render(note: &Note, customer: Option<&ledger::Customer>, company: &Company) -> String {
    let pages: Vec<&[Line]> = if note.lines.is_empty() {
        vec![&[]]
    } else {
        note.lines.chunks(ROWS_PER_PAGE).collect()
    };
    let page_count = pages.len();
    let mut sheets = String::new();
    for (i, lines) in pages.iter().enumerate() {
        let last = i + 1 == page_count;
        let page = if page_count > 1 {
            format!("{} / {} 枚目", i + 1, page_count)
        } else {
            String::new()
        };
        let half = |title: &str| render_half(title, note, customer, company, lines, last, &page);
        sheets.push_str(&format!(
            r#"<div class="sheet">{}<div class="cut"></div>{}</div>"#,
            half("納品書"),
            half("納品書（控）")
        ));
    }
    include_str!("print_delivery.html").replace("{{SHEETS}}", &sheets)
}

fn render_half(
    title: &str,
    note: &Note,
    customer: Option<&ledger::Customer>,
    company: &Company,
    lines: &[Line],
    last: bool,
    page: &str,
) -> String {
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
        rows.push_str(r#"<tr class="empty"><td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>"#);
    }

    let totals = if last {
        format!(
            r#"<div class="totals"><div><span>税抜合計</span><b>{}</b></div><div><span>消費税（{}%）</span><b>{}</b></div><div class="grand"><span>合計</span><b>{} 円</b></div></div>"#,
            yen(note.subtotal),
            note.tax_rate,
            yen(note.tax),
            yen(note.total)
        )
    } else {
        r#"<div class="totals cont">次の紙に続きます</div>"#.to_string()
    };

    let to_lines = {
        let mut v = vec![format!(
            r#"<div class="to-name">{} <span class="hon">{}</span></div>"#,
            esc(&note.customer_name),
            esc(&note.honorific)
        )];
        if let Some(c) = customer {
            let sub: Vec<&str> = [c.dept.as_str(), c.person.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect();
            if !sub.is_empty() {
                v.insert(
                    0,
                    format!(r#"<div class="to-sub">{}</div>"#, esc(&sub.join("　"))),
                );
            }
        }
        v.join("")
    };

    let mut from = format!(r#"<div class="from-name">{}</div>"#, esc(&company.name));
    let addr = [company.postal.as_str(), company.address.as_str()]
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| esc(s))
        .collect::<Vec<_>>()
        .join(" ");
    if !addr.is_empty() {
        let addr = if company.postal.is_empty() {
            addr
        } else {
            format!("〒{addr}")
        };
        from.push_str(&format!("<div>{addr}</div>"));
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

    let due = note
        .due_date
        .as_deref()
        .map(|d| format!("<div>納品期日 {}</div>", jp_date(d)))
        .unwrap_or_default();

    format!(
        r#"<section class="half">
  <div class="head">
    <h1>{title}</h1>
    <div class="meta"><div>No. {number}</div><div>{date}</div>{due}<div>{page}</div></div>
  </div>
  <div class="parties">
    <div class="to">{to_lines}</div>
    <div class="from">{from}</div>
  </div>
  <div class="lead">下記の通り納品いたしました。</div>
  <table>
    <colgroup><col style="width:15mm"><col><col style="width:14mm"><col style="width:11mm"><col style="width:19mm"><col style="width:23mm"><col style="width:34mm"></colgroup>
    <thead><tr><th>番号</th><th>品名</th><th>数量</th><th>単位</th><th>単価</th><th>金額</th><th>備考</th></tr></thead>
    <tbody>{rows}</tbody>
  </table>
  {totals}
</section>"#,
        number = esc(&note.number),
        date = jp_date(&note.date),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(kind: &str, code: &str, qty: i64, price: i64) -> Line {
        Line {
            kind: kind.into(),
            product_code: code.into(),
            name: format!("ダミー{code}"),
            unit: "枚".into(),
            quantity: qty,
            price,
            note: String::new(),
        }
    }

    fn setup() -> Connection {
        let conn = crate::db::open_memory();
        for (code, name, price) in [
            ("101", "ダミー紬", 1000),
            ("5001", "送料無料", 0),
            ("5002", "送料", 400),
            ("5003", "送料", 800),
            ("5010", "加工代", 500),
        ] {
            ledger::save_product(
                &conn,
                &ledger::Product {
                    code: code.into(),
                    name: name.into(),
                    unit: String::new(),
                    price: Some(price),
                    shipping_basis: ledger::default_shipping_basis(code),
                    memo: String::new(),
                },
                None,
            )
            .unwrap();
        }
        ledger::save_customer(
            &conn,
            &ledger::Customer {
                code: "008".into(),
                name: "テスト商店".into(),
                closing_day: 20,
                ..Default::default()
            },
            None,
        )
        .unwrap();
        conn
    }

    #[test]
    fn shipping_uses_goods_only() {
        let conn = setup();
        let sug = |lines: &[Line]| suggest_shipping(&conn, "2026-12-07", lines).unwrap();
        // 29,999 円 → 800 円
        let s = sug(&[line("product", "101", 1, 29_999)]).unwrap();
        assert_eq!(
            (s.basis, s.line.price, s.line.product_code.as_str()),
            (29_999, 800, "5003")
        );
        // 加工代は判定に入れない
        let s = sug(&[
            line("product", "101", 1, 29_999),
            line("product", "5010", 1, 500),
        ])
        .unwrap();
        assert_eq!(s.line.price, 800);
        // 台帳にない商品は入れる → 30,000 円で 400 円
        let s = sug(&[line("product", "101", 1, 29_999), line("manual", "", 1, 1)]).unwrap();
        assert_eq!((s.basis, s.line.price), (30_000, 400));
        // 50,000 円 → 0 円（5001）
        let s = sug(&[line("product", "101", 50, 1_000)]).unwrap();
        assert_eq!((s.line.price, s.line.name.as_str()), (0, "送料無料"));
        // メモ行だけ・加工だけなら送料なし
        assert!(sug(&[line("memo", "", 0, 0)]).is_none());
        assert!(sug(&[line("product", "5010", 1, 500)]).is_none());
    }

    #[test]
    fn totals_tax_per_slip() {
        let conn = setup();
        let lines = vec![
            line("product", "101", 3, 1_005),
            line("memo", "", 9, 9),
            line("shipping", "5003", 1, 800),
        ];
        let t = totals(&conn, "2026-12-07", &lines).unwrap();
        assert_eq!(t.subtotal, 3_815);
        assert_eq!(t.tax, 381);
        assert_eq!(t.total, 4_196);
    }

    #[test]
    fn save_and_load() {
        let mut conn = setup();
        let mut l = line("product", "101", 2, 1_000);
        l.note = "丸に橘・紺".into();
        let draft = Draft {
            customer_code: "008".into(),
            date: "2026-12-07".into(),
            due_date: None,
            lines: vec![
                l,
                Line {
                    kind: "memo".into(),
                    product_code: String::new(),
                    name: "請求書にてご確認下さい".into(),
                    unit: String::new(),
                    quantity: 5,
                    price: 5,
                    note: String::new(),
                },
                line("shipping", "5003", 1, 800),
            ],
        };
        let a = save(&mut conn, &draft).unwrap();
        let b = save(&mut conn, &draft).unwrap();
        assert_eq!(a.number, "N00852");
        assert_eq!(b.number, "N00853");
        let n = load(&conn, a.id).unwrap().unwrap();
        assert_eq!(n.customer_name, "テスト商店");
        assert_eq!(n.honorific, "様");
        assert_eq!((n.subtotal, n.tax, n.total), (2_800, 280, 3_080));
        assert_eq!(n.lines.len(), 3);
        assert_eq!(n.lines[0].note, "丸に橘・紺");
        assert_eq!((n.lines[1].quantity, n.lines[1].price), (0, 0));

        // 台帳の単価をあとで変えても、保存した伝票は変わらない
        conn.execute(
            "UPDATE products SET price = 9999, name = '変更後' WHERE code = '101'",
            [],
        )
        .unwrap();
        let n = load(&conn, a.id).unwrap().unwrap();
        assert_eq!(
            (n.lines[0].name.as_str(), n.lines[0].price),
            ("ダミー101", 1_000)
        );
    }

    #[test]
    fn update_keeps_number_and_refuses_billed() {
        let mut conn = setup();
        let mut draft = Draft {
            customer_code: "008".into(),
            date: "2026-11-10".into(),
            due_date: None,
            lines: vec![line("product", "101", 1, 1_000)],
        };
        let a = save(&mut conn, &draft).unwrap();
        draft.lines.push(line("product", "101", 2, 1_000));
        let b = update(&mut conn, a.id, &draft).unwrap();
        assert_eq!(b.number, a.number);
        let n = load(&conn, a.id).unwrap().unwrap();
        assert_eq!((n.lines.len(), n.subtotal, n.tax), (2, 3_000, 300));

        crate::billing::create(&mut conn, "2026-11-20", &["008".into()]).unwrap();
        let err = update(&mut conn, a.id, &draft).unwrap_err();
        assert!(err.contains("先に締めを取り消す"));
        assert!(delete(&conn, a.id).is_err());
        assert!(update(&mut conn, 999, &draft).is_err());
    }

    #[test]
    fn save_rejects_bad_input() {
        let mut conn = setup();
        let ok = Draft {
            customer_code: "008".into(),
            date: "2026-12-07".into(),
            due_date: None,
            lines: vec![line("product", "101", 1, 1)],
        };
        let mut d = ok.clone();
        d.customer_code = "999".into();
        assert!(save(&mut conn, &d).is_err());
        let mut d = ok.clone();
        d.date = "2026/12/07".into();
        assert!(save(&mut conn, &d).is_err());
        let mut d = ok.clone();
        d.lines = vec![line("memo", "", 0, 0)];
        assert!(save(&mut conn, &d).is_err());
        // 失敗しても番号は進めない（トランザクションの外で失敗）
        assert_eq!(save(&mut conn, &ok).unwrap().number, "N00852");
    }

    #[test]
    fn render_splits_pages_and_escapes() {
        let mut conn = setup();
        let mut lines: Vec<Line> = (0..ROWS_PER_PAGE as i64 + 3)
            .map(|i| line("product", "101", i + 1, 100))
            .collect();
        lines[0].name = "<b>あ&い</b>".into();
        let saved = save(
            &mut conn,
            &Draft {
                customer_code: "008".into(),
                date: "2026-12-07".into(),
                due_date: Some("2026-12-20".into()),
                lines,
            },
        )
        .unwrap();
        let note = load(&conn, saved.id).unwrap().unwrap();
        let html = render(&note, None, &Company::default());
        assert_eq!(html.matches(r#"<div class="sheet">"#).count(), 2);
        assert_eq!(html.matches("<h1>納品書</h1>").count(), 2);
        assert_eq!(html.matches("<h1>納品書（控）</h1>").count(), 2);
        assert!(html.contains("1 / 2 枚目"));
        assert!(html.contains("次の紙に続きます"));
        assert!(html.contains("&lt;b&gt;あ&amp;い&lt;/b&gt;"));
        assert!(html.contains("納品期日 2026年12月20日"));
        assert_eq!(
            html.matches("税抜合計").count(),
            2,
            "合計は最後の紙の 2 面だけ"
        );
    }

    #[test]
    fn formatting() {
        assert_eq!(yen(0), "0");
        assert_eq!(yen(999), "999");
        assert_eq!(yen(1_000), "1,000");
        assert_eq!(yen(1_234_567), "1,234,567");
        assert_eq!(yen(-1_234), "-1,234");
        assert_eq!(jp_date("2026-01-05"), "2026年1月5日");
    }
}
