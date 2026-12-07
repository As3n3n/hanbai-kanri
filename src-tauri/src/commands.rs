//! 画面から呼ぶコマンド（台帳・納品書・管理者の設定）。
//! 管理者用のものは `require_admin` で守る。

use std::path::PathBuf;

use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::delivery::{self, Draft, Line};
use crate::ledger::{self, Customer, Product};
use crate::money::{self, ShippingTier};
use crate::{backup, billing, import, numbering, payment, print, settings, AppState, CmdResult};

fn e(x: impl ToString) -> String {
    x.to_string()
}

// ---------------- 商品 ----------------

#[tauri::command]
pub fn products_search(state: State<AppState>, query: String) -> CmdResult<Vec<Product>> {
    ledger::search_products(&state.db.lock().unwrap(), &query, 8).map_err(e)
}

#[tauri::command]
pub fn product_find(state: State<AppState>, code: String) -> CmdResult<Option<Product>> {
    ledger::find_product_by_code(&state.db.lock().unwrap(), &code).map_err(e)
}

#[tauri::command]
pub fn product_categories(state: State<AppState>) -> CmdResult<Vec<ledger::Category>> {
    ledger::categories(&state.db.lock().unwrap()).map_err(e)
}

/// category_id が null なら「その他」
#[tauri::command]
pub fn products_in_category(
    state: State<AppState>,
    category_id: Option<i64>,
) -> CmdResult<Vec<Product>> {
    ledger::products_in_category(&state.db.lock().unwrap(), category_id).map_err(e)
}

#[tauri::command]
pub fn products_frequent(state: State<AppState>, customer_code: String) -> CmdResult<Vec<Product>> {
    ledger::frequent_products(&state.db.lock().unwrap(), &customer_code, 12).map_err(e)
}

// ---------------- 得意先 ----------------

#[tauri::command]
pub fn customers_favorites(state: State<AppState>) -> CmdResult<Vec<Customer>> {
    ledger::favorite_customers(&state.db.lock().unwrap()).map_err(e)
}

#[tauri::command]
pub fn customers_list(state: State<AppState>, query: String) -> CmdResult<Vec<Customer>> {
    ledger::list_customers(&state.db.lock().unwrap(), &query).map_err(e)
}

#[tauri::command]
pub fn memo_templates(state: State<AppState>) -> CmdResult<Vec<ledger::MemoTemplate>> {
    ledger::memo_templates(&state.db.lock().unwrap()).map_err(e)
}

// ---------------- 納品書 ----------------

#[tauri::command]
pub fn delivery_totals(
    state: State<AppState>,
    date: String,
    lines: Vec<Line>,
) -> CmdResult<delivery::Totals> {
    delivery::totals(&state.db.lock().unwrap(), &date, &lines).map_err(e)
}

#[tauri::command]
pub fn delivery_shipping(
    state: State<AppState>,
    date: String,
    lines: Vec<Line>,
) -> CmdResult<Option<delivery::ShippingSuggestion>> {
    delivery::suggest_shipping(&state.db.lock().unwrap(), &date, &lines).map_err(e)
}

#[tauri::command]
pub fn delivery_save(state: State<AppState>, draft: Draft) -> CmdResult<delivery::Saved> {
    delivery::save(&mut state.db.lock().unwrap(), &draft)
}

/// 納品書を印刷する。to_pdf なら PDF を作って画面で開く
#[tauri::command]
pub async fn delivery_print(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    to_pdf: bool,
) -> CmdResult<String> {
    let (html, number, printer) = {
        let conn = state.db.lock().unwrap();
        let note = delivery::load(&conn, id)
            .map_err(e)?
            .ok_or("納品書が見つかりません")?;
        let customer = ledger::get_customer(&conn, &note.customer_code).map_err(e)?;
        let company = delivery::company(&conn).map_err(e)?;
        let printer = settings::get(&conn, settings::PRINTER_NAME).map_err(e)?;
        (
            delivery::render(&note, customer.as_ref(), &company),
            note.number,
            printer,
        )
    };
    output(&app, html, &format!("納品書_{number}"), to_pdf, printer).await
}

/// プリンタへ送る。to_pdf なら PDF を作って画面で開く
async fn output(
    app: &AppHandle,
    html: String,
    stem: &str,
    to_pdf: bool,
    printer: Option<String>,
) -> CmdResult<String> {
    if to_pdf {
        let path = pdf_path(stem)?;
        print::print_html(app, html, print::Output::Pdf(path.clone())).await?;
        app.opener()
            .open_path(path.to_string_lossy(), None::<&str>)
            .map_err(|x| format!("PDF を開けませんでした: {x}"))?;
        Ok(path.display().to_string())
    } else {
        print::print_html(app, html, print::Output::Printer(printer)).await?;
        Ok("印刷しました".into())
    }
}

// ---------------- 合計請求書（20日締め） ----------------

#[tauri::command]
pub fn closing_period(date: Option<String>, shift: i32) -> CmdResult<billing::Period> {
    billing::closing_period(chrono::Local::now().date_naive(), date.as_deref(), shift)
}

#[tauri::command]
pub fn closing_candidates(
    state: State<AppState>,
    closing_date: String,
) -> CmdResult<Vec<billing::Candidate>> {
    billing::candidates(&state.db.lock().unwrap(), &closing_date)
}

#[tauri::command]
pub fn closing_create(
    state: State<AppState>,
    closing_date: String,
    customer_codes: Vec<String>,
) -> CmdResult<Vec<billing::Created>> {
    billing::create(
        &mut state.db.lock().unwrap(),
        &closing_date,
        &customer_codes,
    )
}

/// 締めを取り消す（つくった直後の「まちがえた」と、管理者メニューから）
#[tauri::command]
pub fn invoice_cancel(state: State<AppState>, id: i64) -> CmdResult<()> {
    billing::cancel(&mut state.db.lock().unwrap(), id)
}

/// 合計請求書を印刷する（複数枚を 1 回で）
#[tauri::command]
pub async fn invoice_print(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<i64>,
    to_pdf: bool,
) -> CmdResult<String> {
    let (html, stem, printer) = {
        let conn = state.db.lock().unwrap();
        let mut docs = Vec::new();
        for id in &ids {
            let inv = billing::get(&conn, *id)
                .map_err(e)?
                .ok_or("合計請求書が見つかりません")?;
            let notes = billing::notes_of(&conn, *id).map_err(e)?;
            let customer = ledger::get_customer(&conn, &inv.customer_code).map_err(e)?;
            docs.push((inv, notes, customer));
        }
        let Some(first) = docs.first() else {
            return Err("印刷する合計請求書がありません".into());
        };
        let stem = format!(
            "合計請求書_{}{}",
            first.0.number.clone().unwrap_or_default(),
            if docs.len() > 1 { "ほか" } else { "" }
        );
        let company = delivery::company(&conn).map_err(e)?;
        let printer = settings::get(&conn, settings::PRINTER_NAME).map_err(e)?;
        (billing::render(&docs, &company), stem, printer)
    };
    output(&app, html, &stem, to_pdf, printer).await
}

// ---------------- 入金 ----------------

#[tauri::command]
pub fn unpaid_summary(state: State<AppState>) -> CmdResult<payment::UnpaidSummary> {
    payment::unpaid_summary(&state.db.lock().unwrap()).map_err(e)
}

#[tauri::command]
pub fn unpaid_invoices(
    state: State<AppState>,
    customer_code: String,
) -> CmdResult<Vec<billing::Invoice>> {
    billing::unpaid(&state.db.lock().unwrap(), Some(&customer_code)).map_err(e)
}

#[tauri::command]
pub fn payment_record(
    state: State<AppState>,
    invoice_id: i64,
    date: String,
    amount: i64,
    fee: i64,
) -> CmdResult<payment::Recorded> {
    payment::record(
        &mut state.db.lock().unwrap(),
        invoice_id,
        &date,
        amount,
        fee,
    )
}

/// 入金を取り消す（記録した直後の「まちがえた」と、管理者メニューから）
#[tauri::command]
pub fn payment_cancel(state: State<AppState>, id: i64) -> CmdResult<()> {
    payment::cancel(&state.db.lock().unwrap(), id)
}

/// 画面で見る用の PDF は一時フォルダに作る（データのフォルダを散らかさない）
fn pdf_path(stem: &str) -> CmdResult<PathBuf> {
    let dir = std::env::temp_dir().join("hanbai-kanri-pdf");
    std::fs::create_dir_all(&dir).map_err(e)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    Ok(dir.join(format!("{stem}_{stamp}.pdf")))
}

// ---------------- 管理者：CSV の取り込み ----------------

/// 取り込むファイルを選ぶ（管理者だけが使うので Windows のファイル選択画面を使う）
#[tauri::command]
pub async fn import_pick_file(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<Option<String>> {
    state.require_admin()?;
    let picked = app
        .dialog()
        .file()
        .set_title("販売らくだから書き出した台帳のファイルを選んでください")
        .add_filter("台帳（CSV）", &["xls", "csv", "txt"])
        .blocking_pick_file();
    Ok(picked
        .and_then(|p| p.into_path().ok())
        .map(|p| p.display().to_string()))
}

/// kind: "products" | "customers"
#[tauri::command]
pub fn import_ledger(
    state: State<AppState>,
    kind: String,
    path: String,
) -> CmdResult<import::ImportReport> {
    state.require_admin()?;
    let bytes = std::fs::read(&path).map_err(|x| format!("ファイルを読めません: {x}"))?;
    state.backup(backup::Reason::BeforeImport)?;
    let mut conn = state.db.lock().unwrap();
    match kind.as_str() {
        "products" => import::import_products(&mut conn, &bytes),
        "customers" => import::import_customers(&mut conn, &bytes),
        _ => Err("取り込みの種類が正しくありません".into()),
    }
}

// ---------------- 管理者：確認が必要な行 ----------------

#[tauri::command]
pub fn reviews_list(state: State<AppState>) -> CmdResult<Vec<ledger::ReviewItem>> {
    state.require_admin()?;
    ledger::open_reviews(&state.db.lock().unwrap()).map_err(e)
}

#[tauri::command]
pub fn review_resolve(state: State<AppState>, id: i64) -> CmdResult<()> {
    state.require_admin()?;
    ledger::resolve_review(&state.db.lock().unwrap(), id).map_err(e)
}

// ---------------- 管理者：台帳の編集 ----------------

#[tauri::command]
pub fn products_all(state: State<AppState>) -> CmdResult<Vec<Product>> {
    state.require_admin()?;
    ledger::all_products(&state.db.lock().unwrap()).map_err(e)
}

#[tauri::command]
pub fn product_save(
    state: State<AppState>,
    product: Product,
    original_code: Option<String>,
) -> CmdResult<()> {
    state.require_admin()?;
    ledger::save_product(
        &state.db.lock().unwrap(),
        &product,
        original_code.as_deref(),
    )
}

#[tauri::command]
pub fn product_delete(state: State<AppState>, code: String) -> CmdResult<()> {
    state.require_admin()?;
    ledger::delete_product(&state.db.lock().unwrap(), &code)
}

#[tauri::command]
pub fn customer_get(state: State<AppState>, code: String) -> CmdResult<Option<Customer>> {
    ledger::get_customer(&state.db.lock().unwrap(), &code).map_err(e)
}

#[tauri::command]
pub fn customer_save(
    state: State<AppState>,
    customer: Customer,
    original_code: Option<String>,
) -> CmdResult<()> {
    state.require_admin()?;
    ledger::save_customer(
        &state.db.lock().unwrap(),
        &customer,
        original_code.as_deref(),
    )
}

#[tauri::command]
pub fn customer_delete(state: State<AppState>, code: String) -> CmdResult<()> {
    state.require_admin()?;
    ledger::delete_customer(&state.db.lock().unwrap(), &code)
}

#[tauri::command]
pub fn favorites_set(state: State<AppState>, codes: Vec<String>) -> CmdResult<()> {
    state.require_admin()?;
    ledger::set_favorites(&mut state.db.lock().unwrap(), &codes)
}

#[tauri::command]
pub fn category_rename(state: State<AppState>, id: i64, name: String) -> CmdResult<()> {
    state.require_admin()?;
    ledger::rename_category(&state.db.lock().unwrap(), id, &name)
}

#[tauri::command]
pub fn memo_template_add(state: State<AppState>, text: String) -> CmdResult<()> {
    state.require_admin()?;
    ledger::add_memo_template(&state.db.lock().unwrap(), &text)
}

#[tauri::command]
pub fn memo_template_delete(state: State<AppState>, id: i64) -> CmdResult<()> {
    state.require_admin()?;
    ledger::delete_memo_template(&state.db.lock().unwrap(), id)
}

// ---------------- 管理者：自社情報・番号・送料 ----------------

#[tauri::command]
pub fn company_get(state: State<AppState>) -> CmdResult<delivery::Company> {
    state.require_admin()?;
    delivery::company(&state.db.lock().unwrap()).map_err(e)
}

#[tauri::command]
pub fn company_save(state: State<AppState>, company: delivery::Company) -> CmdResult<()> {
    state.require_admin()?;
    delivery::save_company(&state.db.lock().unwrap(), &company).map_err(e)
}

#[tauri::command]
pub fn counters_list(state: State<AppState>) -> CmdResult<Vec<numbering::Counter>> {
    state.require_admin()?;
    numbering::list(&state.db.lock().unwrap()).map_err(e)
}

#[tauri::command]
pub fn counter_set(state: State<AppState>, kind: String, next: i64) -> CmdResult<()> {
    state.require_admin()?;
    numbering::set_next(&state.db.lock().unwrap(), &kind, next)
}

#[tauri::command]
pub fn shipping_tables(state: State<AppState>) -> CmdResult<Vec<money::ShippingTable>> {
    state.require_admin()?;
    money::shipping_tables(&state.db.lock().unwrap()).map_err(e)
}

#[tauri::command]
pub fn shipping_table_save(
    state: State<AppState>,
    effective_from: String,
    tiers: Vec<ShippingTier>,
) -> CmdResult<()> {
    state.require_admin()?;
    money::save_shipping_table(&mut state.db.lock().unwrap(), &effective_from, &tiers)
}

#[tauri::command]
pub fn shipping_table_delete(state: State<AppState>, id: i64) -> CmdResult<()> {
    state.require_admin()?;
    money::delete_shipping_table(&state.db.lock().unwrap(), id)
}

// ---------------- 管理者：締め・入金の取り消し、開始残高 ----------------

#[tauri::command]
pub fn invoices_recent(state: State<AppState>) -> CmdResult<Vec<billing::Invoice>> {
    state.require_admin()?;
    billing::recent(&state.db.lock().unwrap(), 60).map_err(e)
}

#[tauri::command]
pub fn payments_recent(state: State<AppState>) -> CmdResult<Vec<payment::Payment>> {
    state.require_admin()?;
    payment::recent(&state.db.lock().unwrap(), 60).map_err(e)
}

#[tauri::command]
pub fn openings_list(state: State<AppState>) -> CmdResult<Vec<payment::Opening>> {
    state.require_admin()?;
    payment::openings(&state.db.lock().unwrap()).map_err(e)
}

#[tauri::command]
pub fn opening_set(
    state: State<AppState>,
    customer_code: String,
    amount: i64,
    date: String,
) -> CmdResult<()> {
    state.require_admin()?;
    payment::set_opening(&state.db.lock().unwrap(), &customer_code, amount, &date)
}
