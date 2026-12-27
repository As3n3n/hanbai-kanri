//! 台帳（商品・得意先）、分類、メモ行の定型文、「確認が必要な行」。

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

// ---------------- 商品 ----------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Product {
    pub code: String,
    pub name: String,
    pub unit: String,
    /// None は「単価未設定」
    pub price: Option<i64>,
    pub shipping_basis: bool,
    pub memo: String,
}

const PRODUCT_COLS: &str = "code, name, unit, price, shipping_basis, memo";

fn product_from_row(r: &Row) -> rusqlite::Result<Product> {
    Ok(Product {
        code: r.get(0)?,
        name: r.get(1)?,
        unit: r.get(2)?,
        price: r.get(3)?,
        shipping_basis: r.get::<_, i64>(4)? != 0,
        memo: r.get(5)?,
    })
}

/// コードの先頭の数字（「301-1」→ 301）。数字で始まらなければ None
pub fn code_number(code: &str) -> Option<i64> {
    let digits: String = code.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// 送料・加工（5001〜）は送料の判定に含めないのが初期値
pub fn default_shipping_basis(code: &str) -> bool {
    !matches!(code_number(code), Some(n) if n >= 5001)
}

pub fn get_product(conn: &Connection, code: &str) -> rusqlite::Result<Option<Product>> {
    conn.query_row(
        &format!("SELECT {PRODUCT_COLS} FROM products WHERE code = ?1"),
        [code],
        product_from_row,
    )
    .optional()
}

/// 番号で商品を探す。台帳になければ別名（古いコード）からも探す
pub fn find_product_by_code(conn: &Connection, code: &str) -> rusqlite::Result<Option<Product>> {
    let code = normalize_code(code);
    if let Some(p) = get_product(conn, &code)? {
        return Ok(Some(p));
    }
    let main: Option<String> = conn
        .query_row(
            "SELECT code FROM product_aliases WHERE alias_code = ?1 ORDER BY id LIMIT 1",
            [&code],
            |r| r.get(0),
        )
        .optional()?;
    match main {
        Some(c) => get_product(conn, &c),
        None => Ok(None),
    }
}

/// 候補：番号が前方一致するもの（短い順）と、品名に含むもの
pub fn search_products(
    conn: &Connection,
    query: &str,
    limit: i64,
) -> rusqlite::Result<Vec<Product>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let code_q = normalize_code(q);
    let mut stmt = conn.prepare(&format!(
        "SELECT {PRODUCT_COLS} FROM products
         WHERE code LIKE ?1 ESCAPE '\\' OR name LIKE ?2 ESCAPE '\\'
         ORDER BY (code = ?3) DESC, (code LIKE ?1 ESCAPE '\\') DESC,
                  CAST(code AS INTEGER), length(code), code
         LIMIT ?4"
    ))?;
    let rows = stmt.query_map(
        params![
            format!("{}%", like_escape(&code_q)),
            format!("%{}%", like_escape(q)),
            code_q,
            limit
        ],
        product_from_row,
    )?;
    rows.collect()
}

fn like_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

pub fn all_products(conn: &Connection) -> rusqlite::Result<Vec<Product>> {
    let mut stmt = conn.prepare(&format!("SELECT {PRODUCT_COLS} FROM products"))?;
    let mut list = stmt
        .query_map([], product_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    sort_products(&mut list);
    Ok(list)
}

/// 番号の数字の順（「301」「301-1」「302」…）。数字でないものは後ろ
pub fn sort_products(list: &mut [Product]) {
    list.sort_by(|a, b| {
        (code_number(&a.code).unwrap_or(i64::MAX), &a.code)
            .cmp(&(code_number(&b.code).unwrap_or(i64::MAX), &b.code))
    });
}

/// 分類の商品。category_id が None なら「その他」（どの分類にも入らないもの）
pub fn products_in_category(
    conn: &Connection,
    category_id: Option<i64>,
) -> rusqlite::Result<Vec<Product>> {
    let cats = categories(conn)?;
    Ok(all_products(conn)?
        .into_iter()
        .filter(|p| category_of(&cats, &p.code) == category_id)
        .collect())
}

pub fn save_product(
    conn: &Connection,
    p: &Product,
    original_code: Option<&str>,
) -> Result<(), String> {
    let code = normalize_code(&p.code);
    let name = p.name.trim();
    if code.is_empty() {
        return Err("商品番号を入れてください".into());
    }
    if name.is_empty() {
        return Err("品名を入れてください".into());
    }
    if matches!(p.price, Some(x) if x < 0) {
        return Err("単価はマイナスにできません".into());
    }
    let exists = |c: &str| get_product(conn, c).map(|x| x.is_some());
    let original = original_code.map(normalize_code);
    if original.as_deref() != Some(code.as_str()) && exists(&code).map_err(|e| e.to_string())? {
        return Err(format!("商品番号 {code} はもう使われています"));
    }
    let values = params![
        code,
        name,
        p.unit.trim(),
        p.price,
        p.shipping_basis as i64,
        p.memo.trim(),
        original
    ];
    let r = if original.is_some() {
        conn.execute(
            "UPDATE products SET code = ?1, name = ?2, unit = ?3, price = ?4,
               shipping_basis = ?5, memo = ?6 WHERE code = ?7",
            values,
        )
    } else {
        conn.execute(
            "INSERT INTO products (code, name, unit, price, shipping_basis, memo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                code,
                name,
                p.unit.trim(),
                p.price,
                p.shipping_basis as i64,
                p.memo.trim()
            ],
        )
    };
    r.map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_product(conn: &Connection, code: &str) -> Result<(), String> {
    conn.execute("DELETE FROM products WHERE code = ?1", [code])
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// この得意先がよく買う商品（過去の納品書の回数が多い順）
pub fn frequent_products(
    conn: &Connection,
    customer_code: &str,
    limit: i64,
) -> rusqlite::Result<Vec<Product>> {
    let mut stmt = conn.prepare(
        "SELECT p.code, p.name, p.unit, p.price, p.shipping_basis, p.memo
         FROM delivery_lines l
         JOIN delivery_notes n ON n.id = l.note_id
         JOIN products p ON p.code = l.product_code
         WHERE n.customer_code = ?1 AND l.kind = 'product'
         GROUP BY p.code
         ORDER BY COUNT(*) DESC, MAX(n.date) DESC
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![customer_code, limit], product_from_row)?;
    rows.collect()
}

// ---------------- 分類 ----------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub code_from: i64,
    pub code_to: Option<i64>,
}

pub fn categories(conn: &Connection) -> rusqlite::Result<Vec<Category>> {
    let mut stmt = conn
        .prepare("SELECT id, name, code_from, code_to FROM product_categories ORDER BY sort, id")?;
    let rows = stmt.query_map([], |r| {
        Ok(Category {
            id: r.get(0)?,
            name: r.get(1)?,
            code_from: r.get(2)?,
            code_to: r.get(3)?,
        })
    })?;
    rows.collect()
}

pub fn category_of(cats: &[Category], code: &str) -> Option<i64> {
    let n = code_number(code)?;
    cats.iter()
        .find(|c| n >= c.code_from && c.code_to.is_none_or(|to| n <= to))
        .map(|c| c.id)
}

pub fn rename_category(conn: &Connection, id: i64, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("分類の名前を入れてください".into());
    }
    conn.execute(
        "UPDATE product_categories SET name = ?2 WHERE id = ?1",
        params![id, name],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

// ---------------- 得意先 ----------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Customer {
    pub code: String,
    pub name: String,
    pub kana: String,
    pub dept: String,
    pub person: String,
    pub honorific: String,
    pub postal: String,
    pub address1: String,
    pub address2: String,
    pub tel: String,
    pub fax: String,
    pub email: String,
    pub closing_day: i64,
    pub memo: String,
    pub favorite_order: Option<i64>,
}

const CUSTOMER_COLS: &str = "code, name, kana, dept, person, honorific, postal, address1, address2,
    tel, fax, email, closing_day, memo, favorite_order";

fn customer_from_row(r: &Row) -> rusqlite::Result<Customer> {
    Ok(Customer {
        code: r.get(0)?,
        name: r.get(1)?,
        kana: r.get(2)?,
        dept: r.get(3)?,
        person: r.get(4)?,
        honorific: r.get(5)?,
        postal: r.get(6)?,
        address1: r.get(7)?,
        address2: r.get(8)?,
        tel: r.get(9)?,
        fax: r.get(10)?,
        email: r.get(11)?,
        closing_day: r.get(12)?,
        memo: r.get(13)?,
        favorite_order: r.get(14)?,
    })
}

pub fn get_customer(conn: &Connection, code: &str) -> rusqlite::Result<Option<Customer>> {
    conn.query_row(
        &format!("SELECT {CUSTOMER_COLS} FROM customers WHERE code = ?1"),
        [code],
        customer_from_row,
    )
    .optional()
}

/// 得意先の一覧。query があれば名前・カナ・番号で絞る
pub fn list_customers(conn: &Connection, query: &str) -> rusqlite::Result<Vec<Customer>> {
    let q = format!("%{}%", like_escape(query.trim()));
    let mut stmt = conn.prepare(&format!(
        "SELECT {CUSTOMER_COLS} FROM customers
         WHERE name LIKE ?1 ESCAPE '\\' OR kana LIKE ?1 ESCAPE '\\' OR code LIKE ?1 ESCAPE '\\'
            OR person LIKE ?1 ESCAPE '\\'
         ORDER BY CASE WHEN kana = '' THEN 1 ELSE 0 END, kana, name"
    ))?;
    let rows = stmt.query_map([q], customer_from_row)?;
    rows.collect()
}

pub fn favorite_customers(conn: &Connection) -> rusqlite::Result<Vec<Customer>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {CUSTOMER_COLS} FROM customers WHERE favorite_order IS NOT NULL
         ORDER BY favorite_order"
    ))?;
    let rows = stmt.query_map([], customer_from_row)?;
    rows.collect()
}

/// お得意様ボタンの並び（コードの順）を設定する。別名のコードも受け付ける
pub fn set_favorites(conn: &mut Connection, codes: &[String]) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute("UPDATE customers SET favorite_order = NULL", [])
        .map_err(|e| e.to_string())?;
    for (i, code) in codes.iter().enumerate() {
        let code = resolve_customer_code(&tx, code).map_err(|e| e.to_string())?;
        if let Some(code) = code {
            tx.execute(
                "UPDATE customers SET favorite_order = ?2 WHERE code = ?1 AND favorite_order IS NULL",
                params![code, i as i64 + 1],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())
}

/// 得意先コードを台帳のコードにする（別名なら元のコードへ）
pub fn resolve_customer_code(conn: &Connection, code: &str) -> rusqlite::Result<Option<String>> {
    let code = code.trim();
    if get_customer(conn, code)?.is_some() {
        return Ok(Some(code.to_string()));
    }
    conn.query_row(
        "SELECT code FROM customer_aliases WHERE alias_code = ?1",
        [code],
        |r| r.get(0),
    )
    .optional()
}

pub fn save_customer(
    conn: &Connection,
    c: &Customer,
    original_code: Option<&str>,
) -> Result<(), String> {
    let code = c.code.trim();
    let name = c.name.trim();
    if code.is_empty() {
        return Err("得意先コードを入れてください".into());
    }
    if name.is_empty() {
        return Err("会社名を入れてください".into());
    }
    if !(1..=31).contains(&c.closing_day) {
        return Err("締め日は 1〜31 にしてください".into());
    }
    if original_code != Some(code)
        && get_customer(conn, code)
            .map_err(|e| e.to_string())?
            .is_some()
    {
        return Err(format!("得意先コード {code} はもう使われています"));
    }
    let honorific = if c.honorific.trim().is_empty() {
        "様"
    } else {
        c.honorific.trim()
    };
    let values = params![
        code,
        name,
        c.kana.trim(),
        c.dept.trim(),
        c.person.trim(),
        honorific,
        c.postal.trim(),
        c.address1.trim(),
        c.address2.trim(),
        c.tel.trim(),
        c.fax.trim(),
        c.email.trim(),
        c.closing_day,
        c.memo.trim(),
    ];
    let r = match original_code {
        Some(orig) => conn.execute(
            "UPDATE customers SET code = ?1, name = ?2, kana = ?3, dept = ?4, person = ?5,
               honorific = ?6, postal = ?7, address1 = ?8, address2 = ?9, tel = ?10, fax = ?11,
               email = ?12, closing_day = ?13, memo = ?14 WHERE code = ?15",
            params![
                code,
                name,
                c.kana.trim(),
                c.dept.trim(),
                c.person.trim(),
                honorific,
                c.postal.trim(),
                c.address1.trim(),
                c.address2.trim(),
                c.tel.trim(),
                c.fax.trim(),
                c.email.trim(),
                c.closing_day,
                c.memo.trim(),
                orig
            ],
        ),
        None => conn.execute(
            "INSERT INTO customers (code, name, kana, dept, person, honorific, postal, address1,
               address2, tel, fax, email, closing_day, memo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            values,
        ),
    };
    r.map_err(|e| e.to_string())?;
    // コードを変えたら、伝票の得意先コードも付け替える（伝票の会社名は当時のまま）
    if let Some(orig) = original_code.filter(|o| *o != code) {
        for table in [
            "delivery_notes",
            "invoices",
            "payments",
            "past_invoices",
            "past_payments",
        ] {
            conn.execute(
                &format!("UPDATE {table} SET customer_code = ?1 WHERE customer_code = ?2"),
                params![code, orig],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn delete_customer(conn: &Connection, code: &str) -> Result<(), String> {
    let used: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM delivery_notes WHERE customer_code = ?1",
            [code],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if used > 0 {
        return Err(format!("この得意先の納品書が {used} 件あるため消せません"));
    }
    let billed: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM invoices WHERE customer_code = ?1",
            [code],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if billed > 0 {
        return Err("この得意先の合計請求書か開始残高があるため消せません".into());
    }
    conn.execute("DELETE FROM customers WHERE code = ?1", [code])
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// 見積書で書いた「台帳にない名前」（まだ台帳に入っていないもの。新しい順）
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct NewName {
    pub name: String,
    pub honorific: String,
    pub last_date: String,
}

pub fn unregistered_names(conn: &Connection) -> rusqlite::Result<Vec<NewName>> {
    let mut stmt = conn.prepare(
        "SELECT e.customer_name, e.honorific, MAX(e.date) FROM estimates e
         WHERE e.customer_code = ''
           AND NOT EXISTS (SELECT 1 FROM customers c WHERE c.name = e.customer_name)
         GROUP BY e.customer_name ORDER BY MAX(e.date) DESC, MAX(e.id) DESC LIMIT 20",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(NewName {
            name: r.get(0)?,
            honorific: r.get(1)?,
            last_date: r.get(2)?,
        })
    })?;
    rows.collect()
}

/// 納品書をつくる途中で、台帳にない名前を台帳に入れる（番号は今ある番号の次）。
/// 同じ名前がもう台帳にあれば、それを返す。その名前で書いた見積書も、この得意先に結びつける
pub fn add_customer_quick(
    conn: &Connection,
    name: &str,
    honorific: &str,
) -> Result<Customer, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("名前を入れてください".into());
    }
    let e = |x: rusqlite::Error| x.to_string();
    let existing: Option<String> = conn
        .query_row("SELECT code FROM customers WHERE name = ?1", [name], |r| {
            r.get(0)
        })
        .optional()
        .map_err(e)?;
    let code = match existing {
        Some(code) => code,
        None => {
            let mut stmt = conn.prepare("SELECT code FROM customers").map_err(e)?;
            let codes: Vec<String> = stmt
                .query_map([], |r| r.get(0))
                .map_err(e)?
                .collect::<Result<_, _>>()
                .map_err(e)?;
            let mut next = codes
                .iter()
                .filter_map(|c| code_number(c))
                .max()
                .unwrap_or(0)
                + 1;
            while codes.iter().any(|c| code_number(c) == Some(next)) {
                next += 1;
            }
            let code = format!("{next:03}");
            save_customer(
                conn,
                &Customer {
                    code: code.clone(),
                    name: name.into(),
                    honorific: honorific.into(),
                    closing_day: 20,
                    memo: "納品書をつくるときに足した得意先（住所などはまだ）".into(),
                    ..Default::default()
                },
                None,
            )?;
            code
        }
    };
    conn.execute(
        "UPDATE estimates SET customer_code = ?1 WHERE customer_code = '' AND customer_name = ?2",
        params![code, name],
    )
    .map_err(e)?;
    get_customer(conn, &code)
        .map_err(e)?
        .ok_or_else(|| "得意先を台帳に入れられませんでした".to_string())
}

// ---------------- メモ行の定型文 ----------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MemoTemplate {
    pub id: i64,
    pub text: String,
}

pub fn memo_templates(conn: &Connection) -> rusqlite::Result<Vec<MemoTemplate>> {
    let mut stmt = conn.prepare("SELECT id, text FROM memo_templates ORDER BY sort, id")?;
    let rows = stmt.query_map([], |r| {
        Ok(MemoTemplate {
            id: r.get(0)?,
            text: r.get(1)?,
        })
    })?;
    rows.collect()
}

/// 定型文を足す（同じ文言があれば何もしない）
pub fn add_memo_template(conn: &Connection, text: &str) -> Result<(), String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("文言を入れてください".into());
    }
    conn.execute(
        "INSERT OR IGNORE INTO memo_templates (text, sort)
         VALUES (?1, (SELECT COALESCE(MAX(sort), 0) + 1 FROM memo_templates))",
        [text],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_memo_template(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM memo_templates WHERE id = ?1", [id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

// ---------------- 確認が必要な行 ----------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReviewItem {
    pub id: i64,
    pub kind: String,
    pub ref_code: String,
    pub message: String,
    /// 対象の商品・得意先の今の名前（消されていれば空）
    pub ref_name: String,
}

pub fn add_review(
    conn: &Connection,
    kind: &str,
    ref_code: &str,
    message: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO review_items (kind, ref_code, message, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![
            kind,
            ref_code,
            message,
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
        ],
    )?;
    Ok(())
}

pub fn open_reviews(conn: &Connection) -> rusqlite::Result<Vec<ReviewItem>> {
    let mut stmt = conn.prepare(
        "SELECT r.id, r.kind, r.ref_code, r.message,
                COALESCE(p.name, c.name, '')
         FROM review_items r
         LEFT JOIN products p ON r.kind = 'product' AND p.code = r.ref_code
         LEFT JOIN customers c ON r.kind = 'customer' AND c.code = r.ref_code
         WHERE r.resolved = 0
         ORDER BY r.kind DESC, r.id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(ReviewItem {
            id: r.get(0)?,
            kind: r.get(1)?,
            ref_code: r.get(2)?,
            message: r.get(3)?,
            ref_name: r.get(4)?,
        })
    })?;
    rows.collect()
}

pub fn resolve_review(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("UPDATE review_items SET resolved = 1 WHERE id = ?1", [id])?;
    Ok(())
}

// ---------------- 文字の整理 ----------------

/// 全角の英数字・記号を半角にし、前後の空白を取る（商品番号用）
pub fn normalize_code(s: &str) -> String {
    to_halfwidth(s).trim().to_string()
}

pub fn to_halfwidth(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            '\u{3000}' => ' ',
            'ー' | '―' | '‐' | '−' => '-',
            _ => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(code: &str, name: &str, price: Option<i64>) -> Product {
        Product {
            code: code.into(),
            name: name.into(),
            unit: "枚".into(),
            price,
            shipping_basis: default_shipping_basis(code),
            memo: String::new(),
        }
    }

    #[test]
    fn code_number_and_categories() {
        let conn = crate::db::open_memory();
        let cats = categories(&conn).unwrap();
        assert_eq!(code_number("301-1"), Some(301));
        assert_eq!(code_number("abc"), None);
        let name_of = |code: &str| {
            category_of(&cats, code)
                .map(|id| cats.iter().find(|c| c.id == id).unwrap().name.clone())
        };
        assert_eq!(name_of("105").as_deref(), Some("紬・縮緬・別紋・紙箱"));
        assert_eq!(name_of("126").as_deref(), Some("紬・縮緬・別紋・紙箱"));
        assert_eq!(name_of("127"), None);
        assert_eq!(name_of("301-1").as_deref(), Some("縮緬（仕入）"));
        assert_eq!(name_of("5003").as_deref(), Some("送料・加工"));
        assert_eq!(name_of("9001").as_deref(), Some("送料・加工"));
        assert!(!default_shipping_basis("5003"));
        assert!(default_shipping_basis("301-1"));
    }

    #[test]
    fn search_by_code_prefix_and_name() {
        let conn = crate::db::open_memory();
        for p in [
            product("301", "縮緬 無地", Some(1000)),
            product("301-1", "縮緬 柄", Some(1200)),
            product("31", "テスト短い", Some(1)),
            product("501", "シャンタン", None),
        ] {
            save_product(&conn, &p, None).unwrap();
        }
        let codes = |q: &str| {
            search_products(&conn, q, 10)
                .unwrap()
                .into_iter()
                .map(|p| p.code)
                .collect::<Vec<_>>()
        };
        assert_eq!(codes("301"), vec!["301", "301-1"]);
        assert_eq!(codes("３０１"), vec!["301", "301-1"], "全角でも探せる");
        assert_eq!(codes("縮緬"), vec!["301", "301-1"]);
        assert_eq!(codes("%"), Vec::<String>::new());
        assert_eq!(codes(""), Vec::<String>::new());
        assert_eq!(get_product(&conn, "501").unwrap().unwrap().price, None);
    }

    #[test]
    fn save_product_rejects_duplicates_and_renames() {
        let conn = crate::db::open_memory();
        save_product(&conn, &product("101", "A", Some(1)), None).unwrap();
        assert!(save_product(&conn, &product("101", "B", Some(1)), None).is_err());
        assert!(save_product(&conn, &product("102", "", Some(1)), None).is_err());
        save_product(&conn, &product("102", "A2", Some(2)), Some("101")).unwrap();
        assert!(get_product(&conn, "101").unwrap().is_none());
        assert_eq!(get_product(&conn, "102").unwrap().unwrap().name, "A2");
    }

    #[test]
    fn favorites_follow_aliases() {
        let mut conn = crate::db::open_memory();
        for (code, name) in [("008", "A商店"), ("110", "B屋")] {
            save_customer(
                &conn,
                &Customer {
                    code: code.into(),
                    name: name.into(),
                    closing_day: 20,
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO customer_aliases (alias_code, code) VALUES ('136', '008')",
            [],
        )
        .unwrap();
        set_favorites(
            &mut conn,
            &["110".into(), "136".into(), "999".into(), "008".into()],
        )
        .unwrap();
        let favs: Vec<_> = favorite_customers(&conn)
            .unwrap()
            .into_iter()
            .map(|c| c.code)
            .collect();
        assert_eq!(favs, vec!["110", "008"]);
        assert_eq!(get_customer(&conn, "008").unwrap().unwrap().honorific, "様");
    }

    #[test]
    fn halfwidth() {
        assert_eq!(normalize_code(" ３０１－１ "), "301-1");
        assert_eq!(to_halfwidth("ＡＢＣ　１"), "ABC 1");
    }

    #[test]
    fn quick_customer_from_estimate_name() {
        let conn = crate::db::open_memory();
        for code in ["008", "110"] {
            save_customer(
                &conn,
                &Customer {
                    code: code.into(),
                    name: format!("店{code}"),
                    closing_day: 20,
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO estimates (number, customer_code, customer_name, honorific, date, tax_rate,
               subtotal, tax, total, created_at, updated_at)
             VALUES ('M1', '', 'テスト呉服店', '御中', '2026-12-01', 10, 0, 0, 0, '', '')",
            [],
        )
        .unwrap();
        let names = unregistered_names(&conn).unwrap();
        assert_eq!(names.len(), 1);
        assert_eq!(names[0].honorific, "御中");

        let c = add_customer_quick(&conn, " テスト呉服店 ", "御中").unwrap();
        assert_eq!(c.code, "111");
        assert_eq!(c.honorific, "御中");
        assert!(unregistered_names(&conn).unwrap().is_empty());
        let linked: String = conn
            .query_row("SELECT customer_code FROM estimates", [], |r| r.get(0))
            .unwrap();
        assert_eq!(linked, "111");
        // 同じ名前なら、新しくはつくらない
        assert_eq!(
            add_customer_quick(&conn, "テスト呉服店", "様")
                .unwrap()
                .code,
            "111"
        );
        assert!(add_customer_quick(&conn, "  ", "様").is_err());
    }
}
