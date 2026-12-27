//! 台帳 CSV の取り込み（販売らくだの書き出し。Shift_JIS のカンマ区切り、拡張子は `.csv.xls`）。
//!
//! 列は見出しの名前で探す（列の順番に依存しない）。整理のルールは要件 4-1。
//! 直せないもの・直したものは「確認が必要な行」（review_items）に入れる。

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::ledger::{self, add_review, normalize_code, to_halfwidth};

/// お得意様ボタンの初期値（要件 4-1）
pub const DEFAULT_FAVORITES: [&str; 6] = ["008", "110", "136", "107", "099", "103"];
/// 番号のない商品に振る番号の始まり
const GENERATED_CODE_FROM: i64 = 9001;

#[derive(Debug, Default, Serialize)]
pub struct ImportReport {
    /// 取り込んだ（新しく入れた・上書きした）件数
    pub imported: usize,
    /// 1 件にまとめたときに別名になった件数
    pub aliases: usize,
    /// メモ行の定型文へ移した件数
    pub memo_templates: usize,
    /// 取り込まなかった行（会社名が空など）
    pub skipped: usize,
    /// 単価未設定の商品
    pub unpriced: usize,
    /// 今回「確認が必要な行」に入れた件数
    pub needs_review: usize,
}

// ---------------- CSV の読み込み ----------------

/// バイト列を文字にする。BOM 付き UTF-8 ならそのまま、そうでなければ Shift_JIS（CP932）
pub fn decode(bytes: &[u8]) -> Result<String, String> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8(rest.to_vec()).map_err(|_| "文字コードを読めません".into());
    }
    let (text, _, had_errors) = encoding_rs::SHIFT_JIS.decode(bytes);
    if !had_errors {
        return Ok(text.into_owned());
    }
    // Shift_JIS として読めなければ UTF-8 を試す
    String::from_utf8(bytes.to_vec())
        .map_err(|_| "文字コードを読めません（Shift_JIS の CSV を選んでください）".into())
}

/// 見出し付きの表。列は見出し名で引く
pub struct Table {
    headers: HashMap<String, usize>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    pub fn parse(text: &str) -> Result<Table, String> {
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .from_reader(text.as_bytes());
        let mut records = reader.records();
        let header = records
            .next()
            .ok_or("ファイルが空です")?
            .map_err(|e| format!("CSV を読めません: {e}"))?;
        let mut headers = HashMap::new();
        for (i, h) in header.iter().enumerate() {
            // 同じ見出しが 2 つあれば最初の列を使う
            headers.entry(clean_header(h)).or_insert(i);
        }
        let mut rows = Vec::new();
        for rec in records {
            let rec = rec.map_err(|e| format!("CSV を読めません: {e}"))?;
            let row: Vec<String> = rec.iter().map(|s| s.to_string()).collect();
            if row.iter().all(|s| s.trim().is_empty()) {
                continue;
            }
            rows.push(row);
        }
        Ok(Table { headers, rows })
    }

    pub fn require(&self, names: &[&str]) -> Result<(), String> {
        let missing: Vec<_> = names
            .iter()
            .filter(|n| !self.headers.contains_key(**n))
            .copied()
            .collect();
        if missing.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "見出しに「{}」がありません。選んだファイルが正しいか確認してください",
                missing.join("」「")
            ))
        }
    }

    pub fn get<'a>(&self, row: &'a [String], name: &str) -> &'a str {
        self.headers
            .get(name)
            .and_then(|&i| row.get(i))
            .map(|s| s.trim())
            .unwrap_or("")
    }
}

fn clean_header(h: &str) -> String {
    h.trim_start_matches('\u{feff}').trim().to_string()
}

// ---------------- 商品台帳 ----------------

struct ProductRow {
    code: String,
    name: String,
    unit: String,
    price: Option<i64>,
    memo: String,
    notes: Vec<String>,
}

/// 「枚..」→「枚」
fn clean_unit(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '.' | '．' | '…' | '‥'))
        .collect::<String>()
        .trim()
        .to_string()
}

/// 単価。空欄・0 は None（単価未設定）。読めないときは Err（理由）
fn parse_price(s: &str) -> Result<Option<i64>, String> {
    let t: String = to_halfwidth(s)
        .chars()
        .filter(|c| !matches!(c, ',' | ' ' | '円' | '¥' | '\\'))
        .collect();
    if t.is_empty() {
        return Ok(None);
    }
    let (int_part, frac) = t.split_once('.').unwrap_or((&t, ""));
    if !frac.chars().all(|c| c == '0') {
        return Err(format!("単価「{s}」に小数があります"));
    }
    let n: i64 = int_part
        .parse()
        .map_err(|_| format!("単価「{s}」を数字として読めません"))?;
    if n < 0 {
        return Err(format!("単価「{s}」がマイナスです"));
    }
    Ok(if n == 0 { None } else { Some(n) })
}

/// 商品番号らしい文字か（数字・英字・ハイフン）
fn looks_like_code(s: &str) -> bool {
    !s.is_empty()
        && s.chars().any(|c| c.is_ascii_digit())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

pub fn import_products(conn: &mut Connection, bytes: &[u8]) -> Result<ImportReport, String> {
    let table = Table::parse(&decode(bytes)?)?;
    table.require(&["商品コード", "商品名", "単位", "税抜単価"])?;

    let mut report = ImportReport::default();
    let mut memos: Vec<String> = Vec::new();
    let mut rows: Vec<ProductRow> = Vec::new();
    let mut needs_code: Vec<ProductRow> = Vec::new();

    for raw in &table.rows {
        let raw_code = table.get(raw, "商品コード");
        let code = normalize_code(raw_code);
        let name = table.get(raw, "商品名").to_string();
        let raw_unit = table.get(raw, "単位");
        let mut notes = Vec::new();
        let price = match parse_price(table.get(raw, "税抜単価")) {
            Ok(p) => p,
            Err(msg) => {
                notes.push(format!("{msg}。単価未設定にしました"));
                None
            }
        };
        let unit = clean_unit(raw_unit);
        let row = |code: String, name: String, notes: Vec<String>| ProductRow {
            code,
            name,
            unit: unit.clone(),
            price,
            memo: table.get(raw, "メモ欄").to_string(),
            notes,
        };

        if code.is_empty() {
            if name.is_empty() {
                report.skipped += 1;
            } else if price.is_none() && unit.is_empty() {
                // 文字だけの行 → メモ行の定型文へ
                memos.push(name);
            } else {
                notes.push("商品番号が空欄でした".into());
                needs_code.push(row(String::new(), name, notes));
            }
        } else if !looks_like_code(&code) {
            // 商品名が商品コード欄に入っている
            notes.push(format!("商品コード欄に「{raw_code}」と入っていました"));
            let name = if name.is_empty() {
                raw_code.to_string()
            } else {
                format!("{raw_code} {name}")
            };
            needs_code.push(row(String::new(), name, notes));
        } else if name.is_empty() {
            notes.push("品名が空欄でした".into());
            rows.push(row(code.clone(), format!("（品名なし {code}）"), notes));
        } else {
            rows.push(row(code, name, notes));
        }
    }

    // 番号のない商品に 9001〜 を振る（前回の取り込みで同じ品名に振った番号があれば使う）
    let mut used: HashSet<String> = rows.iter().map(|r| r.code.clone()).collect();
    for mut r in needs_code {
        let existing: Option<String> = conn
            .query_row(
                "SELECT code FROM products WHERE name = ?1 AND CAST(code AS INTEGER) >= ?2
                   AND code GLOB '[0-9]*' ORDER BY code LIMIT 1",
                params![r.name, GENERATED_CODE_FROM],
                |x| x.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let code = match existing {
            Some(c) => c,
            None => next_free_code(conn, &used, GENERATED_CODE_FROM)?,
        };
        r.notes.push(format!("番号 {code} を付けました"));
        used.insert(code.clone());
        r.code = code;
        rows.push(r);
    }

    // 同じ番号が複数ある → 1 件にまとめ、残りは別名にする
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<ProductRow>> = HashMap::new();
    for r in rows {
        if !groups.contains_key(&r.code) {
            order.push(r.code.clone());
        }
        groups.entry(r.code.clone()).or_default().push(r);
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    for code in order {
        let mut group = groups.remove(&code).unwrap();
        // 単価の入っている最初の行を本体にする
        let main_idx = group.iter().position(|r| r.price.is_some()).unwrap_or(0);
        let mut main = group.remove(main_idx);
        let others: Vec<ProductRow> = group;

        if !others.is_empty() {
            let mut names: Vec<String> = Vec::new();
            for o in &others {
                if o.name != main.name && !names.contains(&o.name) {
                    names.push(o.name.clone());
                }
                if o.price != main.price {
                    main.notes.push(format!(
                        "まとめた「{}」の単価は {} でした",
                        o.name,
                        o.price.map_or("空欄".to_string(), |p| format!("{p}円"))
                    ));
                }
            }
            main.notes.push(format!(
                "番号 {code} が {} 件ありました。「{}」を使い、{}",
                others.len() + 1,
                main.name,
                if names.is_empty() {
                    "同じ内容の行はまとめました".to_string()
                } else {
                    format!("「{}」は別名にしました", names.join("」「"))
                }
            ));
        }

        let shipping_basis = ledger::default_shipping_basis(&code);
        tx.execute(
            "INSERT INTO products (code, name, unit, price, shipping_basis, memo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(code) DO UPDATE SET
               name = excluded.name, unit = excluded.unit, price = excluded.price,
               memo = excluded.memo",
            params![
                code,
                main.name,
                main.unit,
                main.price,
                shipping_basis as i64,
                main.memo
            ],
        )
        .map_err(|e| e.to_string())?;
        report.imported += 1;
        if main.price.is_none() {
            report.unpriced += 1;
        }

        for o in others.iter().filter(|o| o.name != main.name) {
            let n = tx
                .execute(
                    "INSERT OR IGNORE INTO product_aliases (alias_code, alias_name, code)
                     VALUES (?1, ?2, ?3)",
                    params![code, o.name, code],
                )
                .map_err(|e| e.to_string())?;
            report.aliases += n;
        }

        if !main.notes.is_empty() {
            report.needs_review += add_review_once(&tx, "product", &code, &main.notes.join("。"))?;
        }
    }

    for m in memos {
        let before = ledger::memo_templates(&tx)
            .map_err(|e| e.to_string())?
            .len();
        ledger::add_memo_template(&tx, &m)?;
        let after = ledger::memo_templates(&tx)
            .map_err(|e| e.to_string())?
            .len();
        report.memo_templates += after - before;
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(report)
}

fn next_free_code(conn: &Connection, used: &HashSet<String>, from: i64) -> Result<String, String> {
    let mut n = from;
    loop {
        let code = n.to_string();
        if !used.contains(&code)
            && ledger::get_product(conn, &code)
                .map_err(|e| e.to_string())?
                .is_none()
        {
            return Ok(code);
        }
        n += 1;
    }
}

/// 同じ内容の「確認が必要な行」がすでにあれば足さない（取り込みをやり直したとき）
fn add_review_once(
    conn: &Connection,
    kind: &str,
    code: &str,
    message: &str,
) -> Result<usize, String> {
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM review_items WHERE kind = ?1 AND ref_code = ?2 AND message = ?3)",
            params![kind, code, message],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if exists {
        return Ok(0);
    }
    add_review(conn, kind, code, message).map_err(|e| e.to_string())?;
    Ok(1)
}

// ---------------- 得意先台帳 ----------------

/// 郵便番号を「123-4567」にする。数字が 7 つでなければ None
pub fn normalize_postal(s: &str) -> Option<String> {
    let digits: String = to_halfwidth(s)
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    (digits.len() == 7).then(|| format!("{}-{}", &digits[..3], &digits[3..]))
}

/// 会社名の比較用（空白を除く・全角英数を半角に）
pub fn name_key(s: &str) -> String {
    to_halfwidth(s)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

pub fn import_customers(conn: &mut Connection, bytes: &[u8]) -> Result<ImportReport, String> {
    let table = Table::parse(&decode(bytes)?)?;
    table.require(&["得意先コード", "会社名"])?;

    let mut report = ImportReport::default();
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<(ledger::Customer, Vec<String>)>> = HashMap::new();

    for raw in &table.rows {
        let name = table.get(raw, "会社名");
        if name.is_empty() {
            report.skipped += 1;
            continue;
        }
        let mut notes = Vec::new();
        let raw_postal = table.get(raw, "郵便番号");
        let postal = if raw_postal.is_empty() {
            String::new()
        } else {
            match normalize_postal(raw_postal) {
                Some(p) => {
                    if p != raw_postal {
                        notes.push(format!("郵便番号「{raw_postal}」を「{p}」に直しました"));
                    }
                    p
                }
                None => {
                    notes.push(format!("郵便番号「{raw_postal}」を確認してください"));
                    raw_postal.to_string()
                }
            }
        };
        let honorific = match table.get(raw, "敬称") {
            "" => "様".to_string(),
            h => h.to_string(),
        };
        let c = ledger::Customer {
            code: normalize_code(table.get(raw, "得意先コード")),
            name: name.to_string(),
            kana: table.get(raw, "会社名カナ").to_string(),
            dept: table.get(raw, "部署名").to_string(),
            person: table.get(raw, "個人名").to_string(),
            honorific,
            postal,
            address1: table.get(raw, "住所欄A").to_string(),
            address2: table.get(raw, "住所欄B").to_string(),
            tel: table.get(raw, "TEL欄").to_string(),
            fax: table.get(raw, "FAX欄").to_string(),
            email: table.get(raw, "メールアドレス").to_string(),
            // すべて 20 日締めにそろえる（売掛残高は取り込まない）
            closing_day: 20,
            memo: table.get(raw, "メモ欄").to_string(),
            favorite_order: None,
        };
        let key = name_key(name);
        if !groups.contains_key(&key) {
            order.push(key.clone());
        }
        groups.entry(key).or_default().push((c, notes));
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut used_codes: HashSet<String> = HashSet::new();
    for key in order {
        let mut group = groups.remove(&key).unwrap();
        // 本体のコード：お得意様のコードがあればそれ、なければいちばん新しい（大きい）番号
        let main_idx = group
            .iter()
            .position(|(c, _)| DEFAULT_FAVORITES.contains(&c.code.as_str()))
            .unwrap_or_else(|| {
                (0..group.len())
                    .max_by_key(|&i| {
                        let c = &group[i].0.code;
                        (ledger::code_number(c).unwrap_or(-1), c.clone())
                    })
                    .unwrap()
            });
        let (mut main, mut notes) = group.remove(main_idx);

        // まとめる側の空欄を、ほかの行の内容で埋める
        let mut alias_codes: Vec<String> = Vec::new();
        for (o, o_notes) in &group {
            fill_blanks(&mut main, o);
            notes.extend(o_notes.iter().cloned());
            if !o.code.is_empty() && o.code != main.code && !alias_codes.contains(&o.code) {
                alias_codes.push(o.code.clone());
            }
        }
        if !group.is_empty() {
            notes.push(if alias_codes.is_empty() {
                format!(
                    "同じ会社名の行が {} 件ありました。1 件にまとめました",
                    group.len() + 1
                )
            } else {
                format!(
                    "同じ会社名の行が {} 件ありました。コード {} にまとめ、{} は別名にしました",
                    group.len() + 1,
                    main.code,
                    alias_codes.join("・")
                )
            });
        }

        if main.code.is_empty() || used_codes.contains(&main.code) {
            let old = main.code.clone();
            main.code = next_free_customer_code(&tx, &used_codes)?;
            notes.push(if old.is_empty() {
                format!("得意先コードが空欄でした。{} を付けました", main.code)
            } else {
                format!(
                    "コード {old} がほかの会社と重なっていたため {} にしました",
                    main.code
                )
            });
        }
        used_codes.insert(main.code.clone());

        tx.execute(
            "INSERT INTO customers (code, name, kana, dept, person, honorific, postal, address1,
               address2, tel, fax, email, closing_day, memo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(code) DO UPDATE SET
               name = excluded.name, kana = excluded.kana, dept = excluded.dept,
               person = excluded.person, honorific = excluded.honorific, postal = excluded.postal,
               address1 = excluded.address1, address2 = excluded.address2, tel = excluded.tel,
               fax = excluded.fax, email = excluded.email, closing_day = excluded.closing_day,
               memo = excluded.memo",
            params![
                main.code,
                main.name,
                main.kana,
                main.dept,
                main.person,
                main.honorific,
                main.postal,
                main.address1,
                main.address2,
                main.tel,
                main.fax,
                main.email,
                main.closing_day,
                main.memo
            ],
        )
        .map_err(|e| e.to_string())?;
        report.imported += 1;

        for a in &alias_codes {
            // 別名のコードが台帳に本体として残っていれば消す（前回の取り込み分）
            tx.execute(
                "DELETE FROM customers WHERE code = ?1
                   AND NOT EXISTS (SELECT 1 FROM delivery_notes WHERE customer_code = ?1)",
                [a],
            )
            .map_err(|e| e.to_string())?;
            report.aliases += tx
                .execute(
                    "INSERT INTO customer_aliases (alias_code, code) VALUES (?1, ?2)
                     ON CONFLICT(alias_code) DO UPDATE SET code = excluded.code",
                    params![a, main.code],
                )
                .map_err(|e| e.to_string())?;
        }

        if !notes.is_empty() {
            report.needs_review += add_review_once(&tx, "customer", &main.code, &notes.join("。"))?;
        }
    }

    // お得意様ボタンがまだ決まっていなければ初期値を入れる
    let has_favorites: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM customers WHERE favorite_order IS NOT NULL)",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if !has_favorites {
        let mut n = 1;
        for code in DEFAULT_FAVORITES {
            if let Some(code) =
                ledger::resolve_customer_code(&tx, code).map_err(|e| e.to_string())?
            {
                n += tx
                    .execute(
                        "UPDATE customers SET favorite_order = ?2
                         WHERE code = ?1 AND favorite_order IS NULL",
                        params![code, n],
                    )
                    .map_err(|e| e.to_string())? as i64;
            }
        }
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(report)
}

fn fill_blanks(main: &mut ledger::Customer, other: &ledger::Customer) {
    for (dst, src) in [
        (&mut main.kana, &other.kana),
        (&mut main.dept, &other.dept),
        (&mut main.person, &other.person),
        (&mut main.postal, &other.postal),
        (&mut main.address1, &other.address1),
        (&mut main.address2, &other.address2),
        (&mut main.tel, &other.tel),
        (&mut main.fax, &other.fax),
        (&mut main.email, &other.email),
        (&mut main.memo, &other.memo),
    ] {
        if dst.is_empty() && !src.is_empty() {
            *dst = src.clone();
        }
    }
}

fn next_free_customer_code(conn: &Connection, used: &HashSet<String>) -> Result<String, String> {
    let mut n = GENERATED_CODE_FROM;
    loop {
        let code = n.to_string();
        if !used.contains(&code)
            && ledger::get_customer(conn, &code)
                .map_err(|e| e.to_string())?
                .is_none()
        {
            return Ok(code);
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ダミーデータを Shift_JIS にする（本物の台帳は使わない）
    fn sjis(text: &str) -> Vec<u8> {
        let (bytes, _, errors) = encoding_rs::SHIFT_JIS.encode(text);
        assert!(!errors);
        bytes.into_owned()
    }

    const PRODUCT_HEADER: &str = "商品コード,商品名,単位,税抜単価,税込単価８％,税込単価１０％,税抜単価A,税込単価８％A,税込単価１０％A,税区分,メモ欄\r\n";

    #[test]
    fn decode_sjis_and_utf8_bom() {
        assert_eq!(decode(&sjis("縮緬,枚")).unwrap(), "縮緬,枚");
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice("縮緬".as_bytes());
        assert_eq!(decode(&bom).unwrap(), "縮緬");
    }

    #[test]
    fn products_cleanup_rules() {
        let mut conn = crate::db::open_memory();
        let csv = format!(
            "{PRODUCT_HEADER}\
             101,テスト紬 白,枚..,\"1,200\",1296,1320,0,0,0,1,\r\n\
             307,テスト縮緬 A,枚,800,864,880,0,0,0,1,\r\n\
             307,テスト縮緬Ａ,枚,800,864,880,0,0,0,1,\r\n\
             307,テスト縮緬 A,枚,800,864,880,0,0,0,1,\r\n\
             ３０８,全角番号,本,500,,,,,,,\r\n\
             309,単価なし,枚,,,,,,,,\r\n\
             310,単価ゼロ,,0,,,,,,,\r\n\
             ,請求書にてご確認下さい,,,,,,,,,\r\n\
             ,○/○分仕切り落ち分,,,,,,,,,\r\n\
             ,番号なし加工,枚,300,,,,,,,\r\n\
             テスト品名だけ,,枚,700,,,,,,,\r\n\
             5003,送料,式,800,,,,,,,\r\n\
             ,,,,,,,,,,\r\n"
        );
        let r = import_products(&mut conn, &sjis(&csv)).unwrap();
        assert_eq!(r.memo_templates, 2);
        assert_eq!(r.aliases, 1, "表記ゆれ 1 つが別名");
        assert_eq!(r.unpriced, 2);

        let p = |code: &str| ledger::get_product(&conn, code).unwrap().unwrap();
        assert_eq!(p("101").unit, "枚");
        assert_eq!(p("101").price, Some(1200));
        assert_eq!(p("307").name, "テスト縮緬 A");
        assert_eq!(p("308").name, "全角番号");
        assert_eq!(p("309").price, None);
        assert_eq!(p("310").price, None);
        assert!(!p("5003").shipping_basis);
        assert!(p("101").shipping_basis);
        // 番号のないもの → 9001〜
        assert_eq!(p("9001").name, "番号なし加工");
        assert_eq!(p("9002").name, "テスト品名だけ");
        // 別名から引ける
        let alias: String = conn
            .query_row(
                "SELECT alias_name FROM product_aliases WHERE alias_code = '307'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(alias, "テスト縮緬Ａ");

        let reviews = ledger::open_reviews(&conn).unwrap();
        let codes: Vec<_> = reviews.iter().map(|r| r.ref_code.as_str()).collect();
        assert!(codes.contains(&"307"));
        assert!(codes.contains(&"9001"));
        assert!(codes.contains(&"9002"));
        assert!(!codes.contains(&"101"));
        assert_eq!(r.needs_review, reviews.len());

        let memos: Vec<_> = ledger::memo_templates(&conn)
            .unwrap()
            .into_iter()
            .map(|m| m.text)
            .collect();
        assert_eq!(memos, vec!["請求書にてご確認下さい", "○/○分仕切り落ち分"]);

        // もう一度取り込んでも増えない
        let r2 = import_products(&mut conn, &sjis(&csv)).unwrap();
        assert_eq!(r2.needs_review, 0);
        assert_eq!(r2.memo_templates, 0);
        assert_eq!(r2.aliases, 0);
        assert!(ledger::get_product(&conn, "9003").unwrap().is_none());
        assert_eq!(ledger::open_reviews(&conn).unwrap().len(), reviews.len());
    }

    #[test]
    fn products_missing_header_is_an_error() {
        let mut conn = crate::db::open_memory();
        let err = import_products(&mut conn, &sjis("コード,名前\r\n1,a\r\n")).unwrap_err();
        assert!(err.contains("商品コード"));
    }

    #[test]
    fn price_parsing() {
        assert_eq!(parse_price("1,200").unwrap(), Some(1200));
        assert_eq!(parse_price("１２００").unwrap(), Some(1200));
        assert_eq!(parse_price("1200.00").unwrap(), Some(1200));
        assert_eq!(parse_price("0").unwrap(), None);
        assert_eq!(parse_price("").unwrap(), None);
        assert!(parse_price("12.5").is_err());
        assert!(parse_price("abc").is_err());
    }

    const CUSTOMER_HEADER: &str = "得意先コード,会社名カナ,会社名,部署名カナ,部署名,個人名カナ,個人名,敬称,郵便番号,住所欄A,住所欄B,TEL欄,FAX欄,メールアドレス,税書式,使用単価,締め日,売掛残高,メモ欄,自社担当者\r\n";

    #[test]
    fn customers_cleanup_rules() {
        let mut conn = crate::db::open_memory();
        // 列の順番を入れ替えても読めることも確かめる（見出しで対応）
        let csv = format!(
            "{CUSTOMER_HEADER}\
             008,テストショウテン,テスト商店,,,,,,652-..0042,テスト県テスト市1-1,,000-000-0000,,,0,0,末日,123456,,\r\n\
             012,テストヤ,テスト屋,,,,,御中,1234567,,,,,,0,0,10,0,,\r\n\
             099,テストヤ,テスト屋,,,,,,,テスト町2-2,,,,,0,0,20,0,,\r\n\
             110,,ダミー呉服,,,,,,12-34,,,,,,0,0,20,0,,\r\n\
             111,,,,,,,,,,,,,,0,0,20,0,,\r\n\
             110,,ダミー呉服 別店,,,,,,,,,,,,0,0,20,0,,\r\n"
        );
        let r = import_customers(&mut conn, &sjis(&csv)).unwrap();
        assert_eq!(r.skipped, 1, "会社名が空の行は取り込まない");
        assert_eq!(r.aliases, 1);

        let c = |code: &str| ledger::get_customer(&conn, code).unwrap().unwrap();
        assert_eq!(c("008").postal, "652-0042");
        assert_eq!(c("008").honorific, "様");
        assert_eq!(c("008").closing_day, 20, "すべて20日締め");
        // テスト屋：099 がお得意様なので 099 にまとめ、012 は別名
        assert_eq!(c("099").honorific, "様");
        assert_eq!(c("099").postal, "123-4567", "空欄はまとめた行から埋める");
        assert_eq!(c("099").address1, "テスト町2-2");
        assert!(ledger::get_customer(&conn, "012").unwrap().is_none());
        assert_eq!(
            ledger::resolve_customer_code(&conn, "012")
                .unwrap()
                .as_deref(),
            Some("099")
        );
        assert_eq!(c("110").name, "ダミー呉服");
        // 同じコードで別の会社 → 新しい番号
        let moved = ledger::list_customers(&conn, "別店").unwrap();
        assert_eq!(moved[0].code, "9001");

        let reviews = ledger::open_reviews(&conn).unwrap();
        let msg = |code: &str| {
            reviews
                .iter()
                .filter(|r| r.ref_code == code)
                .map(|r| r.message.clone())
                .collect::<String>()
        };
        assert!(msg("008").contains("652-0042"));
        assert!(msg("099").contains("012"));
        assert!(msg("110").contains("12-34"));
        assert!(msg("9001").contains("110"));

        // お得意様の初期値（台帳にあるものだけ、決めた順に）
        let favs: Vec<_> = ledger::favorite_customers(&conn)
            .unwrap()
            .into_iter()
            .map(|c| c.code)
            .collect();
        assert_eq!(favs, vec!["008", "110", "099"]);
    }

    #[test]
    fn postal() {
        assert_eq!(normalize_postal("652-..0042").as_deref(), Some("652-0042"));
        assert_eq!(
            normalize_postal("〒６５２－００４２").as_deref(),
            Some("652-0042")
        );
        assert_eq!(normalize_postal("12-34"), None);
    }
}
