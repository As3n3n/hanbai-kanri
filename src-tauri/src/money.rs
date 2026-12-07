//! 金額の計算（消費税・送料）。金額はすべて整数（円）。浮動小数点は使わない。

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// 行の金額（数量 × 単価）
pub fn line_amount(quantity: i64, price: i64) -> i64 {
    quantity * price
}

/// 消費税（外税・切り捨て）。伝票ごとに税抜合計から計算する。
/// マイナス（値引き伝票）のときも 0 の方向へ切り捨てる。
pub fn tax(subtotal: i64, rate_percent: i64) -> i64 {
    subtotal * rate_percent / 100
}

/// その日に使う税率（%）。適用開始日が日付以前のもののうち、いちばん新しいもの
pub fn tax_rate_on(conn: &Connection, date: &str) -> rusqlite::Result<i64> {
    Ok(conn
        .query_row(
            "SELECT rate_percent FROM tax_rates WHERE effective_from <= ?1
             ORDER BY effective_from DESC LIMIT 1",
            [date],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(10))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShippingTier {
    pub min_amount: i64,
    pub fee: i64,
    pub product_code: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShippingTable {
    pub id: i64,
    pub effective_from: String,
    /// min_amount の小さい順
    pub tiers: Vec<ShippingTier>,
}

/// 送料の判定：税抜商品代が min_amount 以上の段のうち、いちばん上の段
pub fn pick_tier(tiers: &[ShippingTier], basis: i64) -> Option<&ShippingTier> {
    tiers
        .iter()
        .filter(|t| basis >= t.min_amount)
        .max_by_key(|t| t.min_amount)
        .or_else(|| tiers.iter().min_by_key(|t| t.min_amount))
}

pub fn shipping_tables(conn: &Connection) -> rusqlite::Result<Vec<ShippingTable>> {
    let mut stmt =
        conn.prepare("SELECT id, effective_from FROM shipping_tables ORDER BY effective_from")?;
    let tables = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut tiers_stmt = conn.prepare(
        "SELECT min_amount, fee, product_code FROM shipping_tiers
         WHERE table_id = ?1 ORDER BY min_amount",
    )?;
    tables
        .into_iter()
        .map(|(id, effective_from)| {
            let tiers = tiers_stmt
                .query_map([id], |r| {
                    Ok(ShippingTier {
                        min_amount: r.get(0)?,
                        fee: r.get(1)?,
                        product_code: r.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(ShippingTable {
                id,
                effective_from,
                tiers,
            })
        })
        .collect()
}

/// 伝票の日付で使う送料の表（適用開始日が日付以前でいちばん新しいもの）
pub fn shipping_table_on(conn: &Connection, date: &str) -> rusqlite::Result<Option<ShippingTable>> {
    Ok(shipping_tables(conn)?
        .into_iter()
        .rfind(|t| t.effective_from.as_str() <= date))
}

/// 送料の表を保存する（同じ適用開始日があれば置き換える）
pub fn save_shipping_table(
    conn: &mut Connection,
    effective_from: &str,
    tiers: &[ShippingTier],
) -> Result<(), String> {
    if chrono::NaiveDate::parse_from_str(effective_from, "%Y-%m-%d").is_err() {
        return Err("適用開始日が正しくありません".into());
    }
    if tiers.is_empty() {
        return Err("送料の段が 1 つもありません".into());
    }
    if !tiers.iter().any(|t| t.min_amount == 0) {
        return Err("「0円以上」の段が必要です".into());
    }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "DELETE FROM shipping_tables WHERE effective_from = ?1",
        [effective_from],
    )
    .map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO shipping_tables (effective_from) VALUES (?1)",
        [effective_from],
    )
    .map_err(|e| e.to_string())?;
    let id = tx.last_insert_rowid();
    for t in tiers {
        tx.execute(
            "INSERT INTO shipping_tiers (table_id, min_amount, fee, product_code)
             VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![id, t.min_amount, t.fee, t.product_code.trim()],
        )
        .map_err(|e| {
            format!("送料の段を保存できません（同じ金額の段が 2 つあるかもしれません）: {e}")
        })?;
    }
    tx.commit().map_err(|e| e.to_string())
}

pub fn delete_shipping_table(conn: &Connection, id: i64) -> Result<(), String> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM shipping_tables", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if count <= 1 {
        return Err("送料の表は最低 1 つ必要です".into());
    }
    conn.execute("DELETE FROM shipping_tables WHERE id = ?1", [id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tax_is_floored_per_slip() {
        assert_eq!(tax(0, 10), 0);
        assert_eq!(tax(9, 10), 0);
        assert_eq!(tax(10, 10), 1);
        assert_eq!(tax(12_345, 10), 1_234);
        assert_eq!(tax(29_999, 10), 2_999);
        assert_eq!(tax(30_800, 10), 3_080);
        assert_eq!(tax(1_999, 8), 159); // 159.92 → 159
                                        // 値引き伝票は 0 の方向へ
        assert_eq!(tax(-1_234, 10), -123);
    }

    #[test]
    fn line_amount_is_integer() {
        assert_eq!(line_amount(3, 1_250), 3_750);
        assert_eq!(line_amount(0, 1_250), 0);
    }

    #[test]
    fn tax_rate_by_date() {
        let conn = crate::db::open_memory();
        assert_eq!(tax_rate_on(&conn, "2026-01-01").unwrap(), 10);
        conn.execute(
            "INSERT INTO tax_rates (effective_from, rate_percent) VALUES ('2030-04-01', 12)",
            [],
        )
        .unwrap();
        assert_eq!(tax_rate_on(&conn, "2030-03-31").unwrap(), 10);
        assert_eq!(tax_rate_on(&conn, "2030-04-01").unwrap(), 12);
    }

    fn default_tiers() -> Vec<ShippingTier> {
        let conn = crate::db::open_memory();
        shipping_table_on(&conn, "2026-12-07")
            .unwrap()
            .unwrap()
            .tiers
    }

    #[test]
    fn shipping_boundaries() {
        let tiers = default_tiers();
        let fee = |basis| pick_tier(&tiers, basis).unwrap().clone();
        assert_eq!((fee(1).fee, fee(1).product_code.as_str()), (800, "5003"));
        assert_eq!(
            (fee(29_999).fee, fee(29_999).product_code.as_str()),
            (800, "5003")
        );
        assert_eq!(
            (fee(30_000).fee, fee(30_000).product_code.as_str()),
            (400, "5002")
        );
        assert_eq!(
            (fee(49_999).fee, fee(49_999).product_code.as_str()),
            (400, "5002")
        );
        assert_eq!(
            (fee(50_000).fee, fee(50_000).product_code.as_str()),
            (0, "5001")
        );
        assert_eq!(fee(1_000_000).fee, 0);
        // マイナス（値引きだけの伝票）でも一番下の段
        assert_eq!(fee(-500).fee, 800);
    }

    #[test]
    fn shipping_table_switches_on_effective_date() {
        let mut conn = crate::db::open_memory();
        save_shipping_table(
            &mut conn,
            "2027-04-01",
            &[
                ShippingTier {
                    min_amount: 0,
                    fee: 1000,
                    product_code: "5003".into(),
                },
                ShippingTier {
                    min_amount: 30000,
                    fee: 500,
                    product_code: "5002".into(),
                },
                ShippingTier {
                    min_amount: 60000,
                    fee: 0,
                    product_code: "5001".into(),
                },
            ],
        )
        .unwrap();
        let on = |d: &str| shipping_table_on(&conn, d).unwrap().unwrap();
        assert_eq!(on("2027-03-31").effective_from, "2000-01-01");
        assert_eq!(pick_tier(&on("2027-03-31").tiers, 10_000).unwrap().fee, 800);
        assert_eq!(on("2027-04-01").effective_from, "2027-04-01");
        assert_eq!(
            pick_tier(&on("2027-04-01").tiers, 10_000).unwrap().fee,
            1000
        );
        assert_eq!(pick_tier(&on("2027-04-01").tiers, 55_000).unwrap().fee, 500);
        assert_eq!(pick_tier(&on("2027-04-01").tiers, 60_000).unwrap().fee, 0);
    }

    #[test]
    fn shipping_table_validation() {
        let mut conn = crate::db::open_memory();
        let only_high = [ShippingTier {
            min_amount: 100,
            fee: 0,
            product_code: "5001".into(),
        }];
        assert!(save_shipping_table(&mut conn, "2027-01-01", &only_high).is_err());
        assert!(save_shipping_table(&mut conn, "2027/01/01", &default_tiers()).is_err());
        let id: i64 = conn
            .query_row("SELECT id FROM shipping_tables", [], |r| r.get(0))
            .unwrap();
        assert!(
            delete_shipping_table(&conn, id).is_err(),
            "最後の 1 つは消せない"
        );
    }
}
