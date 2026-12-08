//! 売れ筋・お得意様の傾向・気づき（管理者メニューで ON にしたときだけ使う）。
//! どれも納品書（delivery_notes / delivery_lines）から計算するだけで、データは増やさない。

use std::collections::BTreeMap;

use chrono::{Datelike, Months, NaiveDate};
use rusqlite::{params, Connection};
use serde::Serialize;

use crate::{billing, ledger, settings};

/// 管理者メニューの「便利機能」の ON・OFF（初期値は OFF）
pub fn enabled(conn: &Connection) -> rusqlite::Result<bool> {
    Ok(settings::get(conn, settings::FEATURE_INSIGHTS)?.as_deref() == Some("1"))
}

pub fn set_enabled(conn: &Connection, on: bool) -> rusqlite::Result<()> {
    settings::set(conn, settings::FEATURE_INSIGHTS, if on { "1" } else { "0" })
}

fn day(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

/// 1 年前の同じ日（2/29 は 2/28 に）
fn year_ago(d: NaiveDate) -> NaiveDate {
    d.checked_sub_months(Months::new(12)).unwrap_or(d)
}

fn days_between(from: &str, to: NaiveDate) -> Option<i64> {
    day(from).map(|d| (to - d).num_days())
}

/// 日付の並び（古い順・同じ日は 1 回）から、平均の間隔（日）
fn avg_interval(dates: &[NaiveDate]) -> Option<i64> {
    if dates.len() < 2 {
        return None;
    }
    let span = (dates[dates.len() - 1] - dates[0]).num_days();
    Some((span as f64 / (dates.len() - 1) as f64).round() as i64)
}

// ---------------- 売れ筋 ----------------

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct BestSeller {
    /// 台帳の商品コード（台帳にない商品は空）
    pub code: String,
    pub name: String,
    pub unit: String,
    pub quantity: i64,
    /// 税抜
    pub amount: i64,
    /// 出した回数（納品書の行の数）
    pub times: i64,
    /// 何軒に出したか
    pub customers: i64,
    /// 1 年前の同じ期間
    pub prev_quantity: i64,
    pub prev_amount: i64,
}

/// 商品ごとの合計：(コード, 品名, 単位, 数量, 金額, 回数, 軒数)。
/// 送料・メモ行は入れない。台帳にない商品は品名でまとめる（品名・単位は最後に出したときのもの）
type Sum = (String, String, String, i64, i64, i64, i64);

fn product_sums(conn: &Connection, from: &str, to: &str) -> rusqlite::Result<Vec<Sum>> {
    let mut stmt = conn.prepare(
        "WITH l AS (
           SELECT CASE WHEN l.kind = 'product' THEN l.product_code ELSE '' END AS code,
                  CASE WHEN l.kind = 'product' THEN l.product_code ELSE l.name END AS k,
                  l.name, l.unit, l.quantity, l.amount, n.customer_code, n.date, l.id
           FROM delivery_lines l JOIN delivery_notes n ON n.id = l.note_id
           WHERE l.kind IN ('product', 'manual') AND n.date BETWEEN ?1 AND ?2
         )
         SELECT code,
                (SELECT x.name FROM l x WHERE x.k = l.k ORDER BY x.date DESC, x.id DESC LIMIT 1),
                (SELECT x.unit FROM l x WHERE x.k = l.k ORDER BY x.date DESC, x.id DESC LIMIT 1),
                SUM(quantity), SUM(amount), COUNT(*), COUNT(DISTINCT customer_code)
         FROM l GROUP BY k",
    )?;
    let rows = stmt.query_map(params![from, to], |r| {
        Ok((
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            r.get(3)?,
            r.get(4)?,
            r.get(5)?,
            r.get(6)?,
        ))
    })?;
    // 加工代など（5001〜）は商品の売れ方ではないので入れない
    let mut out: Vec<Sum> = Vec::new();
    for row in rows {
        let row: Sum = row?;
        if !is_service(&row.0) {
            out.push(row);
        }
    }
    Ok(out)
}

/// 送料・加工代のコード（5001〜）
fn is_service(code: &str) -> bool {
    !code.is_empty() && !ledger::default_shipping_basis(code)
}

/// 期間の売れ筋（金額の多い順）
pub fn best_sellers(
    conn: &Connection,
    from: &str,
    to: &str,
    limit: usize,
) -> Result<Vec<BestSeller>, String> {
    let e = |x: rusqlite::Error| x.to_string();
    let (f, t) = match (day(from), day(to)) {
        (Some(f), Some(t)) => (f, t),
        _ => return Err("日付が正しくありません".into()),
    };
    // 台帳の商品はコード、台帳にない商品は品名で 1 年前と突き合わせる
    let key = |code: &str, name: &str| {
        if code.is_empty() {
            format!("名:{name}")
        } else {
            code.to_string()
        }
    };
    let prev: BTreeMap<String, (i64, i64)> =
        product_sums(conn, &iso(year_ago(f)), &iso(year_ago(t)))
            .map_err(e)?
            .into_iter()
            .map(|(code, name, _, q, a, _, _)| (key(&code, &name), (q, a)))
            .collect();
    let mut list: Vec<BestSeller> = product_sums(conn, from, to)
        .map_err(e)?
        .into_iter()
        .map(|(code, name, unit, quantity, amount, times, customers)| {
            let (prev_quantity, prev_amount) =
                prev.get(&key(&code, &name)).copied().unwrap_or((0, 0));
            BestSeller {
                code,
                name,
                unit,
                quantity,
                amount,
                times,
                customers,
                prev_quantity,
                prev_amount,
            }
        })
        .collect();
    list.sort_by(|a, b| b.amount.cmp(&a.amount).then(b.quantity.cmp(&a.quantity)));
    list.truncate(limit);
    Ok(list)
}

// ---------------- お得意様の傾向 ----------------

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct MonthTotal {
    /// "2026-01"
    pub month: String,
    /// 税込
    pub total: i64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Habit {
    pub code: String,
    pub name: String,
    pub unit: String,
    pub times: i64,
    pub quantity: i64,
    pub last_date: String,
    /// 買う間隔の平均（日）。2 回目からわかる
    pub avg_days: Option<i64>,
    /// 最後に買ってから何日
    pub days_since: i64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct CustomerTrend {
    pub code: String,
    pub name: String,
    /// 今年（1/1〜今日）
    pub year_total: i64,
    /// 去年の同じ時期（1/1〜1 年前の今日）
    pub last_year_total: i64,
    /// 今月までの 12 か月
    pub months: Vec<MonthTotal>,
    pub order_count: i64,
    pub last_date: Option<String>,
    pub days_since_last: Option<i64>,
    /// 注文の間隔の平均（日）
    pub avg_interval: Option<i64>,
    /// よく買う商品（回数の多い順に 10 まで）
    pub habits: Vec<Habit>,
    /// いつもの間隔を過ぎた、よく買う商品（3 回以上買ったもの）
    pub due: Vec<Habit>,
}

fn sum_total(conn: &Connection, code: &str, from: &str, to: &str) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COALESCE(SUM(total), 0) FROM delivery_notes
         WHERE customer_code = ?1 AND date BETWEEN ?2 AND ?3",
        params![code, from, to],
        |r| r.get(0),
    )
}

fn order_dates(conn: &Connection, code: &str) -> rusqlite::Result<Vec<NaiveDate>> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT date FROM delivery_notes WHERE customer_code = ?1 ORDER BY date",
    )?;
    let rows = stmt.query_map([code], |r| r.get::<_, String>(0))?;
    Ok(rows
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .filter_map(|s| day(s))
        .collect())
}

pub fn customer_trend(
    conn: &Connection,
    code: &str,
    today: NaiveDate,
) -> Result<CustomerTrend, String> {
    let e = |x: rusqlite::Error| x.to_string();
    let name: String = conn
        .query_row("SELECT name FROM customers WHERE code = ?1", [code], |r| {
            r.get(0)
        })
        .map_err(|_| "得意先が見つかりません".to_string())?;
    let jan1 = NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap();
    let year_total = sum_total(conn, code, &iso(jan1), &iso(today)).map_err(e)?;
    let last_year_total =
        sum_total(conn, code, &iso(year_ago(jan1)), &iso(year_ago(today))).map_err(e)?;

    // 12 か月（今月をふくむ）
    let first = NaiveDate::from_ymd_opt(today.year(), today.month(), 1)
        .unwrap()
        .checked_sub_months(Months::new(11))
        .unwrap();
    let mut months: Vec<MonthTotal> = (0..12)
        .map(|i| MonthTotal {
            month: first
                .checked_add_months(Months::new(i))
                .unwrap()
                .format("%Y-%m")
                .to_string(),
            total: 0,
        })
        .collect();
    {
        let mut stmt = conn
            .prepare(
                "SELECT substr(date, 1, 7), SUM(total) FROM delivery_notes
                 WHERE customer_code = ?1 AND date BETWEEN ?2 AND ?3 GROUP BY 1",
            )
            .map_err(e)?;
        let rows = stmt
            .query_map(params![code, iso(first), iso(today)], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })
            .map_err(e)?;
        for row in rows {
            let (m, t) = row.map_err(e)?;
            if let Some(slot) = months.iter_mut().find(|x| x.month == m) {
                slot.total = t;
            }
        }
    }

    let dates = order_dates(conn, code).map_err(e)?;
    let order_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM delivery_notes WHERE customer_code = ?1",
            [code],
            |r| r.get(0),
        )
        .map_err(e)?;
    let last_date = dates.last().map(|d| iso(*d));
    let days_since_last = dates.last().map(|d| (today - *d).num_days());

    // 商品ごとの買い方
    let mut stmt = conn
        .prepare(
            "SELECT CASE WHEN l.kind = 'product' THEN l.product_code ELSE '' END,
                    CASE WHEN l.kind = 'product' THEN l.product_code ELSE l.name END AS k,
                    l.name, l.unit, l.quantity, n.date
             FROM delivery_lines l JOIN delivery_notes n ON n.id = l.note_id
             WHERE n.customer_code = ?1 AND l.kind IN ('product', 'manual')
             ORDER BY n.date",
        )
        .map_err(e)?;
    let rows = stmt
        .query_map([code], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
            ))
        })
        .map_err(e)?;
    struct Acc {
        code: String,
        name: String,
        unit: String,
        times: i64,
        quantity: i64,
        dates: Vec<NaiveDate>,
        last: String,
    }
    let mut acc: BTreeMap<String, Acc> = BTreeMap::new();
    for row in rows {
        let (pcode, key, pname, unit, qty, date) = row.map_err(e)?;
        if is_service(&pcode) {
            continue;
        }
        let a = acc.entry(key).or_insert_with(|| Acc {
            code: pcode,
            name: String::new(),
            unit: String::new(),
            times: 0,
            quantity: 0,
            dates: Vec::new(),
            last: String::new(),
        });
        // 名前・単位は最後に出したときのもの
        a.name = pname;
        a.unit = unit;
        a.times += 1;
        a.quantity += qty;
        if let Some(d) = day(&date) {
            if a.dates.last() != Some(&d) {
                a.dates.push(d);
            }
        }
        a.last = date;
    }
    let mut habits: Vec<Habit> = acc
        .into_values()
        .map(|a| Habit {
            avg_days: avg_interval(&a.dates),
            days_since: days_between(&a.last, today).unwrap_or(0),
            code: a.code,
            name: a.name,
            unit: a.unit,
            times: a.times,
            quantity: a.quantity,
            last_date: a.last,
        })
        .collect();
    habits.sort_by(|a, b| b.times.cmp(&a.times).then(b.last_date.cmp(&a.last_date)));
    let mut due: Vec<Habit> = habits
        .iter()
        .filter(|h| h.times >= 3 && h.avg_days.is_some_and(|avg| avg > 0 && h.days_since >= avg))
        .cloned()
        .collect();
    due.sort_by(|a, b| {
        let ra = a.days_since as f64 / a.avg_days.unwrap_or(1) as f64;
        let rb = b.days_since as f64 / b.avg_days.unwrap_or(1) as f64;
        rb.total_cmp(&ra)
    });
    due.truncate(5);
    habits.truncate(10);

    Ok(CustomerTrend {
        code: code.into(),
        name,
        year_total,
        last_year_total,
        months,
        order_count,
        last_date,
        days_since_last,
        avg_interval: avg_interval(&dates),
        habits,
        due,
    })
}

// ---------------- 気づき ----------------

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct QuietCustomer {
    pub code: String,
    pub name: String,
    pub last_date: String,
    pub days_since: i64,
    pub avg_interval: i64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct YearChange {
    pub code: String,
    pub name: String,
    /// 今年（1/1〜今日）
    pub this_year: i64,
    /// 去年の同じ時期
    pub last_year: i64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Hints {
    /// いつもより注文の間があいているお得意様
    pub quiet: Vec<QuietCustomer>,
    /// 去年の同じ時期より増えた・減ったお得意様（差の大きい順に 5 まで。去年が 0 のお得意様は入れない）
    pub up: Vec<YearChange>,
    pub down: Vec<YearChange>,
    /// 今の締めの期間に、よく出ている商品
    pub hot: Vec<BestSeller>,
    /// 今の締めの期間
    pub hot_from: String,
    pub hot_to: String,
}

/// 注文が 3 回以上あり、いつもの間隔の 1.5 倍（少なくとも 30 日）を過ぎたら「間があいている」
const QUIET_MIN_ORDERS: usize = 3;
const QUIET_MIN_DAYS: i64 = 30;

pub fn hints(conn: &Connection, today: NaiveDate) -> Result<Hints, String> {
    let e = |x: rusqlite::Error| x.to_string();
    let customers: Vec<(String, String)> = {
        let mut stmt = conn
            .prepare("SELECT code, name FROM customers ORDER BY code")
            .map_err(e)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(e)?;
        rows.collect::<Result<_, _>>().map_err(e)?
    };

    let mut quiet = Vec::new();
    let mut changes = Vec::new();
    let jan1 = NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap();
    for (code, name) in &customers {
        let dates = order_dates(conn, code).map_err(e)?;
        if dates.len() >= QUIET_MIN_ORDERS {
            if let (Some(avg), Some(last)) = (avg_interval(&dates), dates.last()) {
                let since = (today - *last).num_days();
                let limit = ((avg as f64) * 1.5).round() as i64;
                if since >= limit.max(QUIET_MIN_DAYS) {
                    quiet.push(QuietCustomer {
                        code: code.clone(),
                        name: name.clone(),
                        last_date: iso(*last),
                        days_since: since,
                        avg_interval: avg,
                    });
                }
            }
        }
        let this_year = sum_total(conn, code, &iso(jan1), &iso(today)).map_err(e)?;
        let last_year =
            sum_total(conn, code, &iso(year_ago(jan1)), &iso(year_ago(today))).map_err(e)?;
        // 去年の納品書がないお得意様（使いはじめの年など）は、くらべない
        if last_year > 0 && this_year != last_year {
            changes.push(YearChange {
                code: code.clone(),
                name: name.clone(),
                this_year,
                last_year,
            });
        }
    }
    quiet.sort_by(|a, b| {
        let ra = a.days_since as f64 / a.avg_interval.max(1) as f64;
        let rb = b.days_since as f64 / b.avg_interval.max(1) as f64;
        rb.total_cmp(&ra)
    });
    quiet.truncate(10);

    let mut up: Vec<YearChange> = changes
        .iter()
        .filter(|c| c.this_year > c.last_year)
        .cloned()
        .collect();
    up.sort_by_key(|c| -(c.this_year - c.last_year));
    up.truncate(5);
    let mut down: Vec<YearChange> = changes
        .into_iter()
        .filter(|c| c.this_year < c.last_year)
        .collect();
    down.sort_by_key(|c| c.this_year - c.last_year);
    down.truncate(5);

    // 今日をふくむ締めの期間
    let closing = {
        let l = billing::latest_closing(today, billing::CLOSING_DAY);
        if l == today {
            l
        } else {
            billing::shift_closing(l, 1, billing::CLOSING_DAY)
        }
    };
    let (from, to) = billing::period(closing, billing::CLOSING_DAY);
    let hot = best_sellers(conn, &iso(from), &iso(to), 5)?;

    Ok(Hints {
        quiet,
        up,
        down,
        hot,
        hot_from: iso(from),
        hot_to: iso(to),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::billing::tests::{note, setup};

    fn d(s: &str) -> NaiveDate {
        day(s).unwrap()
    }

    #[test]
    fn switch() {
        let conn = setup();
        assert!(!enabled(&conn).unwrap());
        set_enabled(&conn, true).unwrap();
        assert!(enabled(&conn).unwrap());
        set_enabled(&conn, false).unwrap();
        assert!(!enabled(&conn).unwrap());
    }

    #[test]
    fn sellers_compare_with_last_year() {
        let mut conn = setup();
        note(&mut conn, "008", "2026-11-01", 3);
        note(&mut conn, "110", "2026-11-05", 2);
        note(&mut conn, "008", "2025-11-03", 1);
        let list = best_sellers(&conn, "2026-10-21", "2026-11-20", 10).unwrap();
        assert_eq!(list.len(), 1);
        let s = &list[0];
        assert_eq!(s.code, "101");
        assert_eq!(s.quantity, 5);
        assert_eq!(s.amount, 5 * 1_005);
        assert_eq!(s.times, 2);
        assert_eq!(s.customers, 2);
        assert_eq!(s.prev_quantity, 1);
        assert_eq!(s.prev_amount, 1_005);
        assert!(best_sellers(&conn, "x", "2026-11-20", 10).is_err());
    }

    #[test]
    fn trend_of_customer() {
        let mut conn = setup();
        for date in ["2026-06-01", "2026-07-01", "2026-07-31", "2026-08-30"] {
            note(&mut conn, "008", date, 1);
        }
        note(&mut conn, "008", "2025-12-01", 2);
        let t = customer_trend(&conn, "008", d("2026-12-09")).unwrap();
        assert_eq!(t.name, "テスト商店");
        assert_eq!(t.order_count, 5);
        assert_eq!(t.months.len(), 12);
        assert_eq!(t.months[0].month, "2026-01");
        assert_eq!(t.months[11].month, "2026-12");
        assert!(t.months[5].total > 0);
        assert!(t.year_total > 0 && t.last_year_total > 0);
        assert_eq!(t.last_date.as_deref(), Some("2026-08-30"));
        assert_eq!(t.days_since_last, Some(101));
        assert_eq!(t.habits.len(), 1);
        assert_eq!(t.habits[0].times, 5);
        // 最後に買ってから 101 日。いつもの間隔をとうに過ぎている
        assert_eq!(t.due.len(), 1);
        assert!(customer_trend(&conn, "999", d("2026-12-09")).is_err());
    }

    #[test]
    fn hints_find_quiet_customer_and_changes() {
        let mut conn = setup();
        // 008：30 日ごとに注文していたのが、9 月から止まっている
        for date in ["2026-06-01", "2026-07-01", "2026-07-31", "2026-08-30"] {
            note(&mut conn, "008", date, 1);
        }
        // 110：去年は少なく、今年は多い。今月も注文あり
        note(&mut conn, "110", "2025-05-01", 1);
        note(&mut conn, "110", "2026-12-01", 10);
        let h = hints(&conn, d("2026-12-09")).unwrap();
        assert_eq!(h.quiet.len(), 1);
        assert_eq!(h.quiet[0].code, "008");
        assert_eq!(h.quiet[0].avg_interval, 30);
        // 008 は去年の納品書がないので、くらべない
        assert_eq!(h.up.len(), 1);
        assert_eq!(h.up[0].code, "110");
        assert!(h.down.is_empty());
        assert_eq!(h.hot_from, "2026-11-21");
        assert_eq!(h.hot_to, "2026-12-20");
        assert_eq!(h.hot.len(), 1);
    }

    #[test]
    fn interval() {
        assert_eq!(avg_interval(&[]), None);
        assert_eq!(avg_interval(&[d("2026-01-01")]), None);
        assert_eq!(
            avg_interval(&[d("2026-01-01"), d("2026-01-11"), d("2026-01-31")]),
            Some(15)
        );
        assert_eq!(year_ago(d("2024-02-29")), d("2023-02-28"));
        assert!(is_service("5001"));
        assert!(!is_service("101"));
        assert!(!is_service(""));
    }
}
