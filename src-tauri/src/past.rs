//! 販売らくだの過去の伝票の取り込み（要件 4-2）。
//!
//! - 一覧の「エクスポート → 明細有」で書き出した CSV。伝票の種類は見出しで見分ける
//! - 納品書は締め済みとして入れる（請求・未入金の計算に入れない）。ただし最後の締め日より後で、
//!   まだ請求書に入っていないものは「まだ請求していない」にする（次の締めで請求できるように）
//! - 合計請求書と入金は見るだけの記録。いまの未入金とは別に持つ
//! - やり直すと、前に取り込んだ分を入れかえる。このアプリでつくった伝票には触らない

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;

use crate::delivery::{self, Line};
use crate::import::{decode, name_key, Table};
use crate::{ledger, money};

const NO_CUSTOMER: &str = "（得意先の記入なし）";

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Group {
    /// ファイルにあった枚数と合計（販売らくだの一覧の「表示枚数」「表示合計金額」と比べる）
    pub found: usize,
    pub found_total: i64,
    /// 取り込む枚数
    pub imported: usize,
    /// 金額も中身もない伝票
    pub empty: usize,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct OpenNote {
    pub number: String,
    pub date: String,
    pub customer_name: String,
    pub total: i64,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct PastReport {
    pub deliveries: Option<Group>,
    pub invoices: Option<Group>,
    pub payments: Option<Group>,
    /// 最後の締め日
    pub last_closing: Option<String>,
    /// まだ請求していない納品書として入れるもの
    pub open_notes: Vec<OpenNote>,
    /// 番号が重なっていたので枝番を付けたもの
    pub renumbered: Vec<String>,
    /// このアプリにもうある番号（取り込まない）
    pub conflicts: Vec<String>,
    /// 台帳にない得意先
    pub unknown_customers: Vec<String>,
    /// 数量×単価が金額と合わず、金額のほうに合わせた行の数
    pub adjusted_lines: usize,
    /// 使わなかったファイル
    pub ignored: Vec<String>,
    /// 次の納品書の番号（変わったときだけ）
    pub next_number: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Kind {
    Delivery,
    Invoice,
    Payment,
}

fn detect(t: &Table) -> Result<Kind, String> {
    let has = |names: &[&str]| t.require(names).is_ok();
    if !has(&["伝票番号", "発行日", "得意先コード", "会社名"]) {
        return Err("販売らくだの伝票のファイルではありません".into());
    }
    if has(&["今回御請求額", "締切日"]) {
        return Ok(Kind::Invoice);
    }
    if has(&["内訳", "金額", "合計金額"]) {
        return Ok(Kind::Payment);
    }
    if !has(&["商品名"]) {
        return Err("「明細有」で書き出したファイルを選んでください".into());
    }
    if has(&["振込先銀行A"]) {
        return Err("請求書のファイルは使いません（納品書と合計請求書から取り込みます）".into());
    }
    let estimates = t
        .rows
        .iter()
        .filter(|r| t.get(r, "伝票番号").starts_with('M'))
        .count();
    if estimates * 2 > t.rows.len() || has(&["有効期限"]) {
        return Err("見積書の取り込みにはまだ対応していません".into());
    }
    t.require(&[
        "商品コード",
        "数量",
        "単位",
        "単価",
        "金額",
        "明細備考",
        "税抜金額",
        "消費税額",
        "税込金額",
    ])?;
    Ok(Kind::Delivery)
}

/// 金額の欄。空なら 0
fn yen(s: &str) -> Result<i64, String> {
    let s = s.replace(',', "");
    if s.is_empty() {
        return Ok(0);
    }
    s.parse().map_err(|_| format!("金額「{s}」を読めません"))
}

/// "2022/03/20"・"22/03/20" → "2022-03-20"
fn date(s: &str) -> Result<String, String> {
    let full = if s.find('/') == Some(2) {
        format!("20{s}")
    } else {
        s.to_string()
    };
    chrono::NaiveDate::parse_from_str(&full, "%Y/%m/%d")
        .map(|d| d.format("%Y-%m-%d").to_string())
        .map_err(|_| format!("日付「{s}」を読めません"))
}

type Row = Vec<String>;

/// 続いている行を伝票ごとに分ける（番号が重なっていても、日付・得意先・金額が違えば別の伝票）
fn slips<'a>(t: &'a Table, total: &str) -> Vec<Vec<&'a Row>> {
    let key = |r: &'a Row| {
        ["伝票番号", "発行日", "得意先コード", "会社名", total].map(|c| t.get(r, c).to_string())
    };
    let mut out: Vec<Vec<&Row>> = Vec::new();
    let mut last = None;
    for r in &t.rows {
        let k = key(r);
        if last.as_ref() != Some(&k) {
            out.push(Vec::new());
            last = Some(k);
        }
        out.last_mut().unwrap().push(r);
    }
    out
}

struct Customers {
    by_name: HashMap<String, (String, String)>,
    unknown: Vec<String>,
}

impl Customers {
    fn load(conn: &Connection) -> rusqlite::Result<Self> {
        let by_name = ledger::list_customers(conn, "")?
            .into_iter()
            .map(|c| (name_key(&c.name), (c.code, c.honorific)))
            .collect();
        Ok(Customers {
            by_name,
            unknown: Vec::new(),
        })
    }

    /// 伝票の得意先 → (台帳のコード, 伝票の会社名, 敬称)。会社名・コード・別名の順にさがす
    fn resolve(
        &mut self,
        conn: &Connection,
        t: &Table,
        r: &Row,
    ) -> Result<(String, String, String), String> {
        let raw = ledger::normalize_code(t.get(r, "得意先コード"));
        let name = match t.get(r, "会社名") {
            "" => t.get(r, "個人名"),
            n => n,
        };
        let honorific = t.get(r, "敬称");
        let or_default = |h: &str| if h.is_empty() { "様" } else { h }.to_string();
        if raw.is_empty() && name.is_empty() {
            return Ok((String::new(), NO_CUSTOMER.into(), String::new()));
        }
        if let Some((code, h)) = self.by_name.get(&name_key(name)) {
            let h = if honorific.is_empty() { h } else { honorific };
            return Ok((code.clone(), name.into(), or_default(h)));
        }
        let mut code = None;
        if !raw.is_empty() {
            code = ledger::resolve_customer_code(conn, &raw).map_err(|e| e.to_string())?;
        }
        let shown = if name.is_empty() { &raw } else { name };
        if code.is_none() {
            let label = format!("{raw} {name}").trim().to_string();
            if !self.unknown.contains(&label) {
                self.unknown.push(label);
            }
        }
        Ok((
            code.unwrap_or_else(|| raw.clone()),
            shown.into(),
            or_default(honorific),
        ))
    }
}

/// 商品コードらしいか（"304"・"301-1"）。販売らくだではコードの欄に品名の一部が入っていることがある
fn is_code(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_digit()) && s.chars().all(|c| c.is_ascii_digit() || c == '-')
}

fn find_product(conn: &Connection, code: &str, name: &str) -> rusqlite::Result<Option<String>> {
    if let Some(p) = ledger::get_product(conn, code)? {
        return Ok(Some(p.code));
    }
    conn.query_row(
        "SELECT code FROM product_aliases WHERE alias_code = ?1
         ORDER BY alias_name = ?2 DESC, id LIMIT 1",
        [code, name],
        |r| r.get(0),
    )
    .optional()
}

/// 納品書の 1 行。中身がなければ None。2 つめは金額に合わせて直したか
fn line(conn: &Connection, t: &Table, r: &Row) -> Result<Option<(Line, bool)>, String> {
    let g = |c: &str| t.get(r, c);
    let code = ledger::normalize_code(g("商品コード"));
    let code = code.trim_end_matches('.').to_string();
    let (q, p, a) = (g("数量"), g("単価"), g("金額"));
    let mut name = g("商品名").to_string();
    let mut note = g("明細備考").to_string();
    let numeric = is_code(&code);
    if !numeric || name.is_empty() {
        name = format!("{code} {name}").trim().to_string();
    }
    if name.is_empty() {
        if [q, p, a, &note].iter().all(|s| s.is_empty()) {
            return Ok(None);
        }
        name = "（品名なし）".into();
    }
    let make = |kind: &str, product_code: String, name, unit: &str, quantity, price, note| Line {
        kind: kind.into(),
        product_code,
        name,
        unit: unit.into(),
        quantity,
        price,
        note,
    };
    if [q, p, a].iter().all(|s| s.is_empty()) {
        if !note.is_empty() {
            name = format!("{name}　{note}");
        }
        return Ok(Some((
            make("memo", String::new(), name, "", 0, 0, String::new()),
            false,
        )));
    }

    let amount = yen(a)?;
    let raw_price = yen(p)?;
    // 小数の数量や、金額だけ手で直した行は「1 × 金額」にして、元の数を備考に残す
    let (quantity, price, adjusted) = match q.parse::<i64>() {
        Ok(n) if n * raw_price == amount => (n, raw_price, false),
        _ if q.is_empty() && amount == 0 => (0, raw_price, false),
        _ => (1, amount, true),
    };
    // 数量か単価の片方が空なだけなら、直したことにしない
    let adjusted = adjusted && !(matches!(q, "" | "1") && (p.is_empty() || raw_price == amount));
    if adjusted {
        let old = format!("元の記録 {q} × {p}");
        note = format!("{note} {old}").trim().to_string();
    }
    let known = if numeric {
        find_product(conn, &code, &name).map_err(|e| e.to_string())?
    } else {
        None
    };
    let is_shipping = name.starts_with("送料");
    let (kind, code) = match known {
        _ if is_shipping => ("shipping", code),
        Some(c) => ("product", c),
        None => ("manual", String::new()),
    };
    Ok(Some((
        make(kind, code, name, g("単位"), quantity, price, note),
        adjusted,
    )))
}

fn sql(e: rusqlite::Error) -> String {
    e.to_string()
}

/// 取り込む。commit が false なら、結果だけ調べて何も変えない
pub fn import(
    conn: &mut Connection,
    files: &[(String, Vec<u8>)],
    commit: bool,
) -> Result<PastReport, String> {
    let mut report = PastReport::default();
    let mut tables: HashMap<Kind, Table> = HashMap::new();
    for (name, bytes) in files {
        let table = decode(bytes).and_then(|s| Table::parse(&s));
        match table.and_then(|t| detect(&t).map(|k| (k, t))) {
            Ok((k, t)) => {
                if tables.insert(k, t).is_some() {
                    return Err(format!(
                        "同じ種類の伝票のファイルが 2 つあります（{name}）。1 つずつ選んでください"
                    ));
                }
            }
            Err(e) => report.ignored.push(format!("{name}：{e}")),
        }
    }
    if tables.is_empty() {
        return Err(format!(
            "取り込める伝票がありません。{}",
            report.ignored.join("／")
        ));
    }
    if tables.contains_key(&Kind::Delivery) != tables.contains_key(&Kind::Invoice) {
        return Err(
            "納品書と合計請求書は、いっしょに選んでください（どの納品書が請求済みかを調べるため）"
                .into(),
        );
    }
    let ready: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM customers) AND EXISTS (SELECT 1 FROM products)",
            [],
            |r| r.get(0),
        )
        .map_err(sql)?;
    if !ready {
        return Err("先に商品台帳と得意先台帳を取り込んでください".into());
    }

    let tx = conn.transaction().map_err(sql)?;
    let mut customers = Customers::load(&tx).map_err(sql)?;
    if let Some(t) = tables.get(&Kind::Payment) {
        report.payments = Some(payments(&tx, t, &mut customers)?);
    }
    if let (Some(inv), Some(del)) = (tables.get(&Kind::Invoice), tables.get(&Kind::Delivery)) {
        let billed = invoices(&tx, inv, &mut customers, &mut report)?;
        deliveries(&tx, del, &billed, &mut customers, &mut report)?;
    }
    report.unknown_customers = customers.unknown;
    if commit {
        tx.commit().map_err(sql)?;
    }
    Ok(report)
}

fn payments(tx: &Transaction, t: &Table, customers: &mut Customers) -> Result<Group, String> {
    tx.execute("DELETE FROM past_payments", []).map_err(sql)?;
    let mut g = Group::default();
    for rows in slips(t, "合計金額") {
        let first = rows[0];
        let number = t.get(first, "伝票番号");
        let e = |m: String| format!("入金 {number}：{m}");
        let total = yen(t.get(first, "合計金額")).map_err(e)?;
        g.found += 1;
        g.found_total += total;
        let (mut fee, mut parts) = (0, Vec::new());
        for r in &rows {
            let amount = yen(t.get(r, "金額")).map_err(e)?;
            match t.get(r, "内訳") {
                _ if amount == 0 => {}
                "振込手数料" => fee += amount,
                m => parts.push((m, amount)),
            }
        }
        if total == 0 && fee == 0 && parts.is_empty() {
            g.empty += 1;
            continue;
        }
        let method = match parts.as_slice() {
            [(m, _)] => m.to_string(),
            many => many
                .iter()
                .map(|(m, a)| format!("{m} {} 円", delivery::yen(*a)))
                .collect::<Vec<_>>()
                .join("・"),
        };
        let (code, name, _) = customers.resolve(tx, t, first)?;
        tx.execute(
            "INSERT INTO past_payments (number, customer_code, customer_name, date, amount, fee, method)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                number,
                code,
                name,
                date(t.get(first, "発行日")).map_err(e)?,
                total - fee,
                fee,
                method
            ],
        )
        .map_err(sql)?;
        g.imported += 1;
    }
    Ok(g)
}

/// 請求書に入っている納品書 → 過去の合計請求書の id
#[derive(Default)]
struct Billed {
    by_date: HashMap<(String, String), i64>,
    numbers: HashSet<String>,
    last_closing: String,
}

fn invoices(
    tx: &Transaction,
    t: &Table,
    customers: &mut Customers,
    report: &mut PastReport,
) -> Result<Billed, String> {
    tx.execute("UPDATE delivery_notes SET past_invoice_id = NULL", [])
        .map_err(sql)?;
    tx.execute("DELETE FROM past_invoices", []).map_err(sql)?;
    let mut g = Group::default();
    let mut billed = Billed::default();
    for rows in slips(t, "今回御請求額") {
        let first = rows[0];
        let number = t.get(first, "伝票番号");
        let e = |m: String| format!("合計請求書 {number}：{m}");
        let n = |c: &str| yen(t.get(first, c)).map_err(e);
        let closing = date(t.get(first, "締切日")).map_err(e)?;
        let (code, name, _) = customers.resolve(tx, t, first)?;
        tx.execute(
            "INSERT INTO past_invoices (number, customer_code, customer_name, closing_date,
               prev_billed, received, fee, carryover, subtotal, tax, total, billed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                number,
                code,
                name,
                closing,
                n("前回御請求額")?,
                n("御入金額")?,
                n("手数料額")?,
                n("繰越金額")?,
                n("税抜金額")?,
                n("消費税額")?,
                n("税込金額")?,
                n("今回御請求額")?
            ],
        )
        .map_err(sql)?;
        let id = tx.last_insert_rowid();
        g.found += 1;
        g.imported += 1;
        g.found_total += n("今回御請求額")?;
        for r in &rows {
            let note = t.get(r, "明細伝票番号");
            if note.is_empty() {
                continue;
            }
            billed.numbers.insert(note.to_string());
            if let Ok(d) = date(t.get(r, "明細発行日")) {
                billed.by_date.insert((note.to_string(), d), id);
            }
        }
        billed.last_closing = billed.last_closing.max(closing);
    }
    report.last_closing = Some(billed.last_closing.clone()).filter(|s| !s.is_empty());
    report.invoices = Some(g);
    Ok(billed)
}

fn deliveries(
    tx: &Transaction,
    t: &Table,
    billed: &Billed,
    customers: &mut Customers,
    report: &mut PastReport,
) -> Result<(), String> {
    // 前に取り込んだ分を入れかえる。このアプリで請求した・直したものは残す
    tx.execute(
        "DELETE FROM delivery_notes
         WHERE imported = 1 AND invoice_id IS NULL AND (settled = 1 OR updated_at = created_at)",
        [],
    )
    .map_err(sql)?;
    let mut existing: HashSet<String> = tx
        .prepare("SELECT number FROM delivery_notes")
        .and_then(|mut s| s.query_map([], |r| r.get(0))?.collect())
        .map_err(sql)?;
    let kept = existing.clone();
    let mut g = Group::default();
    let mut max_number = 0;
    for rows in slips(t, "税込金額") {
        let first = rows[0];
        let raw = t.get(first, "伝票番号");
        let e = |m: String| format!("納品書 {raw}：{m}");
        let n = |c: &str| yen(t.get(first, c)).map_err(e);
        let (subtotal, tax, total) = (n("税抜金額")?, n("消費税額")?, n("税込金額")?);
        g.found += 1;
        g.found_total += total;

        let mut lines = Vec::new();
        for r in &rows {
            if let Some((l, adjusted)) = line(tx, t, r).map_err(e)? {
                report.adjusted_lines += adjusted as usize;
                lines.push(l);
            }
        }
        if lines.is_empty() && total == 0 {
            g.empty += 1;
            continue;
        }
        let sum: i64 = lines.iter().map(Line::amount).sum();
        if sum != subtotal {
            return Err(e(format!(
                "行の合計 {sum} 円と税抜金額 {subtotal} 円が合いません"
            )));
        }
        let slip_note = t.get(first, "伝票備考");
        if !slip_note.is_empty() && !slip_note.contains("消費税率") {
            lines.push(Line {
                kind: "memo".into(),
                product_code: String::new(),
                name: format!("備考：{slip_note}"),
                unit: String::new(),
                quantity: 0,
                price: 0,
                note: String::new(),
            });
        }
        if kept.contains(raw) {
            report.conflicts.push(raw.to_string());
            continue;
        }
        let number = if existing.contains(raw) || raw.is_empty() {
            let base = if raw.is_empty() { "番号なし" } else { raw };
            let new = (2..)
                .map(|i| format!("{base}-{i}"))
                .find(|x| !existing.contains(x))
                .unwrap();
            report.renumbered.push(format!("{base} → {new}"));
            new
        } else {
            raw.to_string()
        };
        existing.insert(number.clone());
        if let Some(n) = raw.strip_prefix('N').and_then(|s| s.parse::<i64>().ok()) {
            max_number = max_number.max(n);
        }

        let day = date(t.get(first, "発行日")).map_err(e)?;
        let (code, name, honorific) = customers.resolve(tx, t, first)?;
        let past_invoice = billed.by_date.get(&(raw.to_string(), day.clone()));
        let open = day > billed.last_closing
            && past_invoice.is_none()
            && !billed.numbers.contains(raw)
            && !code.is_empty();
        if open {
            report.open_notes.push(OpenNote {
                number: number.clone(),
                date: day.clone(),
                customer_name: name.clone(),
                total,
            });
        }
        tx.execute(
            "INSERT INTO delivery_notes (number, customer_code, customer_name, honorific, date,
               tax_rate, subtotal, tax, total, created_at, updated_at, imported, settled,
               past_invoice_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10, 1, ?11, ?12)",
            params![
                number,
                code,
                name,
                honorific,
                day,
                money::tax_rate_on(tx, &day).map_err(sql)?,
                subtotal,
                tax,
                total,
                delivery::now(),
                !open,
                past_invoice
            ],
        )
        .map_err(sql)?;
        let id = tx.last_insert_rowid();
        delivery::insert_lines(tx, "delivery_lines", "note_id", id, &lines).map_err(sql)?;
        g.imported += 1;
    }
    // 次につくる納品書の番号が、取り込んだ番号と重ならないようにする
    let changed = tx
        .execute(
            "UPDATE counters SET next = ?1 WHERE kind = 'delivery' AND next < ?1",
            [max_number + 1],
        )
        .map_err(sql)?;
    if changed > 0 {
        report.next_number = Some(format!("N{:05}", max_number + 1));
    }
    report.deliveries = Some(g);
    Ok(())
}

// ---------------- 過去の合計請求書を見る ----------------

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct PastInvoice {
    pub prev_billed: i64,
    pub received: i64,
    pub fee: i64,
    pub carryover: i64,
    pub subtotal: i64,
    pub tax: i64,
    pub total: i64,
    pub billed: i64,
    pub notes: Vec<crate::billing::NoteRow>,
}

pub fn load_invoice(conn: &Connection, id: i64) -> rusqlite::Result<Option<PastInvoice>> {
    let inv = conn
        .query_row(
            "SELECT prev_billed, received, fee, carryover, subtotal, tax, total, billed
             FROM past_invoices WHERE id = ?1",
            [id],
            |r| {
                Ok(PastInvoice {
                    prev_billed: r.get(0)?,
                    received: r.get(1)?,
                    fee: r.get(2)?,
                    carryover: r.get(3)?,
                    subtotal: r.get(4)?,
                    tax: r.get(5)?,
                    total: r.get(6)?,
                    billed: r.get(7)?,
                    notes: Vec::new(),
                })
            },
        )
        .optional()?;
    let Some(mut inv) = inv else {
        return Ok(None);
    };
    inv.notes = crate::billing::notes_where(conn, "past_invoice_id", id)?;
    Ok(Some(inv))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::billing::{self, tests::setup};
    use crate::{history, payment};

    const DEL: &str = "伝票番号,発行日,得意先コード,会社名,個人名,敬称,伝票備考,税抜金額,消費税額,税込金額,商品コード,商品名,数量,単位,単価,金額,明細備考\n";
    const INV: &str = "伝票番号,発行日,締切日,得意先コード,会社名,個人名,敬称,前回御請求額,御入金額,手数料額,繰越金額,今回御請求額,税抜金額,消費税額,税込金額,明細発行日,明細伝票番号,商品名\n";
    const PAY: &str = "伝票番号,発行日,得意先コード,会社名,個人名,敬称,合計金額,内訳,金額\n";

    fn files() -> Vec<(String, Vec<u8>)> {
        let del = format!(
            "{DEL}\
N00900,2026/11/05,008,テスト商店,,様,すべて消費税率10%,2800,280,3080,101,ダミー紬,2,反,1000,2000,紺\n\
N00900,2026/11/05,008,テスト商店,,様,すべて消費税率10%,2800,280,3080,5003,送料　,1,,800,800,\n\
N00900,2026/11/06,110,ダミー呉服店,,,,1200,120,1320,神社幕,特注,0.6,枚,2000,1200,\n\
N00900,2026/11/06,110,ダミー呉服店,,,,1200,120,1320,,お急ぎ下さい,,,,,\n\
N00901,2026/11/07,,,,,,-500,-50,-550,777,返品,-1,枚,500,-500,\n\
N00902,2026/11/08,,,,,,,,,,,,,,,\n\
N00903,2026/11/25,110,ダミー呉服店,,様,全て旧価格,1000,100,1100,101,ダミー紬,1,反,1000,1000,\n\
N00904,2026/11/26,999,知らない店,,様,,5000,500,5500,101,ダミー紬,1,反,1000,5000,\n"
        );
        let inv = format!(
            "{INV}\
G00001,2026/11/20,2026/11/20,008,テスト商店,,様,1000,500,0,500,3580,2800,280,3080,26/11/05,N00900,【 伝票合計 】\n\
G00001,2026/11/20,2026/11/20,008,テスト商店,,様,1000,500,0,500,3580,2800,280,3080,,,ダミー紬\n"
        );
        let pay = format!(
            "{PAY}\
R00001,2026/12/01,008,テスト商店,,様,3580,振込,3415\n\
R00001,2026/12/01,008,テスト商店,,様,3580,振込手数料,165\n\
R00002,2026/12/02,008,テスト商店,,様,,振込,\n"
        );
        [("納品書", del), ("合計請求書", inv), ("入金", pay)]
            .into_iter()
            .map(|(n, s)| {
                let (b, _, bad) = encoding_rs::SHIFT_JIS.encode(&s);
                assert!(!bad);
                (n.to_string(), b.into_owned())
            })
            .collect()
    }

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn preview_changes_nothing() {
        let mut conn = setup();
        let r = import(&mut conn, &files(), false).unwrap();
        assert_eq!(r.deliveries.unwrap().imported, 5);
        for t in ["delivery_notes", "past_invoices", "past_payments"] {
            assert_eq!(count(&conn, t), 0);
        }
    }

    #[test]
    fn imports_past_slips() {
        let mut conn = setup();
        let r = import(&mut conn, &files(), true).unwrap();
        assert_eq!(
            r.deliveries,
            Some(Group {
                found: 6,
                found_total: 3080 + 1320 - 550 + 1100 + 5500,
                imported: 5,
                empty: 1
            })
        );
        let p = r.payments.clone().unwrap();
        assert_eq!((p.found, p.found_total, p.empty), (2, 3580, 1));
        assert_eq!(r.renumbered, ["N00900 → N00900-2"]);
        assert_eq!(r.unknown_customers, ["999 知らない店"]);
        assert_eq!(r.adjusted_lines, 2);
        assert_eq!(r.next_number.as_deref(), Some("N00905"));
        assert_eq!(r.last_closing.as_deref(), Some("2026-11-20"));
        let open: Vec<_> = r.open_notes.iter().map(|n| n.number.as_str()).collect();
        assert_eq!(open, ["N00903", "N00904"]);

        // 前の伝票をさがす
        let all = history::search(&conn, "delivery", None, "2026-11-01", "2026-11-30").unwrap();
        let find = |n: &str| all.iter().find(|s| s.number == n).unwrap();
        assert!(!find("N00900").editable);
        assert_eq!(find("N00900").status, "締め済み（販売らくだ）");
        assert_eq!(find("N00901").customer_name, NO_CUSTOMER);
        assert!(find("N00903").editable);
        let err = delivery::delete(&conn, find("N00900").id).unwrap_err();
        assert!(err.contains("販売らくだ"));

        // 行：小数の数量は 1 × 金額。コードの欄の文字は品名に。送料・メモ・備考
        let n = delivery::load(&conn, find("N00900-2").id).unwrap().unwrap();
        assert_eq!(n.lines[0].name, "神社幕 特注");
        assert_eq!((n.lines[0].quantity, n.lines[0].price), (1, 1200));
        assert!(n.lines[0].note.contains("0.6 × 2000"));
        assert_eq!(n.lines[1].kind, "memo");
        let n = delivery::load(&conn, find("N00900").id).unwrap().unwrap();
        assert_eq!(n.lines.len(), 2);
        assert_eq!(n.lines[0].product_code, "101");
        assert_eq!(n.lines[1].kind, "shipping");
        let n = delivery::load(&conn, find("N00903").id).unwrap().unwrap();
        assert_eq!(n.lines[1].name, "備考：全て旧価格");

        // 過去の合計請求書と入金
        let inv = history::search(&conn, "invoice", None, "2026-11-01", "2026-11-30").unwrap();
        assert_eq!((inv[0].kind.as_str(), inv[0].total), ("past_invoice", 3080));
        let detail = load_invoice(&conn, inv[0].id).unwrap().unwrap();
        assert_eq!((detail.billed, detail.carryover), (3580, 500));
        assert_eq!(detail.notes.len(), 1);
        let pay = history::search(&conn, "payment", None, "2026-12-01", "2026-12-31").unwrap();
        assert_eq!((pay.len(), pay[0].total), (1, 3415));
        assert_eq!(pay[0].status, "振込　手数料 165 円");

        // 未入金には出ない。締めの対象になるのは最後の締め日より後の分だけ
        assert_eq!(payment::unpaid_summary(&conn).unwrap().count, 0);
        let c = billing::candidates(&conn, "2026-12-20").unwrap();
        let codes: Vec<_> = c
            .iter()
            .map(|c| (c.customer_code.as_str(), c.count))
            .collect();
        assert_eq!(codes, [("110", 1), ("999", 1)]);
    }

    #[test]
    fn importing_again_replaces_but_keeps_own_slips() {
        let mut conn = setup();
        import(&mut conn, &files(), true).unwrap();
        let made = billing::create(&mut conn, "2026-12-20", &["110".into()]).unwrap();
        assert_eq!((made[0].count, made[0].total), (1, 1100));
        let own = billing::tests::note(&mut conn, "008", "2026-12-21", 1);

        let r = import(&mut conn, &files(), true).unwrap();
        assert_eq!(r.conflicts, ["N00903"]);
        assert_eq!(count(&conn, "delivery_notes"), 6);
        assert_eq!(count(&conn, "past_payments"), 1);
        assert_eq!(count(&conn, "past_invoices"), 1);
        assert!(delivery::load(&conn, own).unwrap().is_some());
        assert_eq!(billing::notes_of(&conn, made[0].id).unwrap().len(), 1);
    }

    #[test]
    fn refuses_wrong_files() {
        let mut conn = setup();
        let f = files();
        assert!(import(&mut conn, &f[..1], false)
            .unwrap_err()
            .contains("いっしょに"));
        let other = vec![("x".to_string(), b"a,b\n1,2\n".to_vec())];
        assert!(import(&mut conn, &other, false).is_err());
        let r = import(&mut conn, &f[2..], false).unwrap();
        assert!(r.deliveries.is_none() && r.payments.is_some());
        let mut empty = crate::db::open_memory();
        assert!(import(&mut empty, &f, false).unwrap_err().contains("台帳"));
    }
}
