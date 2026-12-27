//! 画面から呼ぶコマンド（台帳・納品書・管理者の設定）。
//! 管理者用のものは `require_admin` で守る。

use std::path::PathBuf;

use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::delivery::{self, Draft, Line};
use crate::ledger::{self, Customer, Product};
use crate::money::{self, ShippingTier};
use crate::{
    backup, billing, estimate, history, import, insights, maintenance, numbering, past, payment,
    print, settings, AppState, CmdResult,
};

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

// ---------------- 販売らくだの過去の伝票 ----------------

/// 伝票のファイルを選ぶ（いくつでも）
#[tauri::command]
pub async fn past_pick_files(app: AppHandle, state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    state.require_admin()?;
    let picked = app
        .dialog()
        .file()
        .set_title("販売らくだから書き出した伝票のファイルを、まとめて選んでください")
        .add_filter("伝票（CSV）", &["xls", "csv", "txt"])
        .blocking_pick_files();
    Ok(picked
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .map(|p| p.display().to_string())
        .collect())
}

/// commit が false なら、件数と合計を調べるだけ
#[tauri::command]
pub fn past_import(
    state: State<AppState>,
    paths: Vec<String>,
    commit: bool,
) -> CmdResult<past::PastReport> {
    state.require_admin()?;
    let mut files = Vec::new();
    for p in &paths {
        let bytes = std::fs::read(p).map_err(|x| format!("ファイルを読めません: {x}"))?;
        let name = std::path::Path::new(p)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        files.push((name, bytes));
    }
    if commit {
        state.backup(backup::Reason::BeforeImport)?;
    }
    past::import(&mut state.db.lock().unwrap(), &files, commit)
}

#[tauri::command]
pub fn past_invoice_load(state: State<AppState>, id: i64) -> CmdResult<past::PastInvoice> {
    past::load_invoice(&state.db.lock().unwrap(), id)
        .map_err(e)?
        .ok_or_else(|| "合計請求書が見つかりません".into())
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

// ---------------- 納品書を直す・消す ----------------

#[tauri::command]
pub fn delivery_load(state: State<AppState>, id: i64) -> CmdResult<delivery::Note> {
    delivery::load(&state.db.lock().unwrap(), id)
        .map_err(e)?
        .ok_or_else(|| "納品書が見つかりません".into())
}

#[tauri::command]
pub fn delivery_update(
    state: State<AppState>,
    id: i64,
    draft: Draft,
) -> CmdResult<delivery::Saved> {
    delivery::update(&mut state.db.lock().unwrap(), id, &draft)
}

#[tauri::command]
pub fn delivery_delete(state: State<AppState>, id: i64) -> CmdResult<()> {
    delivery::delete(&state.db.lock().unwrap(), id)
}

// ---------------- 見積書 ----------------

#[tauri::command]
pub fn estimate_save(state: State<AppState>, draft: estimate::Draft) -> CmdResult<delivery::Saved> {
    estimate::save(&mut state.db.lock().unwrap(), &draft)
}

#[tauri::command]
pub fn estimate_update(
    state: State<AppState>,
    id: i64,
    draft: estimate::Draft,
) -> CmdResult<delivery::Saved> {
    estimate::update(&mut state.db.lock().unwrap(), id, &draft)
}

#[tauri::command]
pub fn estimate_load(state: State<AppState>, id: i64) -> CmdResult<estimate::Estimate> {
    estimate::load(&state.db.lock().unwrap(), id)
        .map_err(e)?
        .ok_or_else(|| "見積書が見つかりません".into())
}

#[tauri::command]
pub fn estimate_delete(state: State<AppState>, id: i64) -> CmdResult<()> {
    estimate::delete(&state.db.lock().unwrap(), id)
}

#[tauri::command]
pub async fn estimate_print(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    to_pdf: bool,
) -> CmdResult<String> {
    let (html, number, printer) = {
        let conn = state.db.lock().unwrap();
        let est = estimate::load(&conn, id)
            .map_err(e)?
            .ok_or("見積書が見つかりません")?;
        let customer = if est.customer_code.is_empty() {
            None
        } else {
            ledger::get_customer(&conn, &est.customer_code).map_err(e)?
        };
        let company = delivery::company(&conn).map_err(e)?;
        let printer = settings::get(&conn, settings::PRINTER_NAME).map_err(e)?;
        (
            estimate::render(&est, customer.as_ref(), &company),
            est.number,
            printer,
        )
    };
    output(&app, html, &format!("見積書_{number}"), to_pdf, printer).await
}

// ---------------- 前の伝票をさがす・売上明細 ----------------

#[derive(serde::Serialize)]
pub struct InvoiceDetail {
    invoice: billing::Invoice,
    notes: Vec<billing::NoteRow>,
}

#[tauri::command]
pub fn invoice_load(state: State<AppState>, id: i64) -> CmdResult<InvoiceDetail> {
    let conn = state.db.lock().unwrap();
    let invoice = billing::get(&conn, id)
        .map_err(e)?
        .ok_or("合計請求書が見つかりません")?;
    let notes = billing::notes_of(&conn, id).map_err(e)?;
    Ok(InvoiceDetail { invoice, notes })
}

#[tauri::command]
pub fn period_preset(which: String) -> CmdResult<history::Range> {
    history::preset(chrono::Local::now().date_naive(), &which)
}

#[tauri::command]
pub fn slips_search(
    state: State<AppState>,
    kind: String,
    customer_code: Option<String>,
    from: String,
    to: String,
) -> CmdResult<Vec<history::Slip>> {
    history::search(
        &state.db.lock().unwrap(),
        &kind,
        customer_code.as_deref(),
        &from,
        &to,
    )
}

#[tauri::command]
pub fn sales_report(
    state: State<AppState>,
    customer_code: Option<String>,
    from: String,
    to: String,
) -> CmdResult<history::SalesReport> {
    history::sales(
        &state.db.lock().unwrap(),
        customer_code.as_deref(),
        &from,
        &to,
    )
}

#[tauri::command]
pub async fn sales_print(
    app: AppHandle,
    state: State<'_, AppState>,
    customer_code: Option<String>,
    from: String,
    to: String,
    to_pdf: bool,
) -> CmdResult<String> {
    let (html, printer) = {
        let conn = state.db.lock().unwrap();
        let r = history::sales(&conn, customer_code.as_deref(), &from, &to)?;
        let company = delivery::company(&conn).map_err(e)?;
        let printer = settings::get(&conn, settings::PRINTER_NAME).map_err(e)?;
        (history::render_sales(&r, &company), printer)
    };
    output(&app, html, "売上明細", to_pdf, printer).await
}

#[tauri::command]
pub fn product_history(
    state: State<AppState>,
    product_code: String,
    from: String,
    to: String,
) -> CmdResult<Vec<history::ProductRow>> {
    history::product_history(&state.db.lock().unwrap(), &product_code, &from, &to)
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

// ---------------- 管理者：画面の拡大率・プリンタ・復元 ----------------

/// 画面の拡大率をウィンドウに当てる
pub fn apply_zoom(app: &AppHandle, percent: u32) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window("main") {
        if let Err(x) = w.set_zoom(percent as f64 / 100.0) {
            log::warn!("拡大率を変えられませんでした: {x}");
        }
    }
}

// ---------------- 台帳にない名前（納品書から台帳に入れる） ----------------

#[tauri::command]
pub fn customers_unregistered(state: State<AppState>) -> CmdResult<Vec<ledger::NewName>> {
    ledger::unregistered_names(&state.db.lock().unwrap()).map_err(e)
}

#[tauri::command]
pub fn customer_add_quick(
    state: State<AppState>,
    name: String,
    honorific: String,
) -> CmdResult<Customer> {
    ledger::add_customer_quick(&state.db.lock().unwrap(), &name, &honorific)
}

// ---------------- 売れ筋・お得意様の傾向（管理者メニューで ON のときだけ） ----------------

fn require_insights(state: &AppState) -> CmdResult<()> {
    if insights::enabled(&state.db.lock().unwrap()).map_err(e)? {
        Ok(())
    } else {
        Err("この機能は管理者メニューで OFF になっています".into())
    }
}

#[tauri::command]
pub fn insights_enabled(state: State<AppState>) -> CmdResult<bool> {
    insights::enabled(&state.db.lock().unwrap()).map_err(e)
}

#[tauri::command]
pub fn insights_set_enabled(state: State<AppState>, on: bool) -> CmdResult<()> {
    state.require_admin()?;
    insights::set_enabled(&state.db.lock().unwrap(), on).map_err(e)
}

#[tauri::command]
pub fn insights_best_sellers(
    state: State<AppState>,
    from: String,
    to: String,
) -> CmdResult<Vec<insights::BestSeller>> {
    require_insights(&state)?;
    insights::best_sellers(&state.db.lock().unwrap(), &from, &to, 30)
}

#[tauri::command]
pub fn insights_customer(
    state: State<AppState>,
    code: String,
) -> CmdResult<insights::CustomerTrend> {
    require_insights(&state)?;
    insights::customer_trend(
        &state.db.lock().unwrap(),
        &code,
        chrono::Local::now().date_naive(),
    )
}

#[tauri::command]
pub fn insights_hints(state: State<AppState>) -> CmdResult<insights::Hints> {
    require_insights(&state)?;
    insights::hints(&state.db.lock().unwrap(), chrono::Local::now().date_naive())
}

#[tauri::command]
pub fn ui_zoom_get(state: State<AppState>) -> CmdResult<u32> {
    maintenance::zoom(&state.db.lock().unwrap()).map_err(e)
}

#[tauri::command]
pub fn ui_zoom_set(app: AppHandle, state: State<AppState>, percent: u32) -> CmdResult<()> {
    state.require_admin()?;
    maintenance::set_zoom(&state.db.lock().unwrap(), percent)?;
    apply_zoom(&app, percent);
    Ok(())
}

#[derive(serde::Serialize)]
pub struct PrinterInfo {
    /// 印刷に使うプリンタ。None なら Windows の既定のプリンタ
    selected: Option<String>,
    printers: Vec<String>,
}

#[tauri::command]
pub async fn printers_list(state: State<'_, AppState>) -> CmdResult<PrinterInfo> {
    state.require_admin()?;
    let selected = settings::get(&state.db.lock().unwrap(), settings::PRINTER_NAME)
        .map_err(e)?
        .filter(|s| !s.trim().is_empty());
    let printers = tauri::async_runtime::spawn_blocking(maintenance::printers)
        .await
        .map_err(e)??;
    Ok(PrinterInfo { selected, printers })
}

/// name が None なら Windows の既定のプリンタを使う
#[tauri::command]
pub fn printer_set(state: State<AppState>, name: Option<String>) -> CmdResult<()> {
    state.require_admin()?;
    settings::set(
        &state.db.lock().unwrap(),
        settings::PRINTER_NAME,
        name.as_deref().unwrap_or("").trim(),
    )
    .map_err(e)
}

#[tauri::command]
pub fn backups_list(state: State<AppState>) -> CmdResult<Vec<maintenance::BackupEntry>> {
    state.require_admin()?;
    maintenance::backups(&state.backup_dir)
}

/// ほかの場所（USB メモリ・OneDrive など）のバックアップを選ぶ
#[tauri::command]
pub async fn backup_pick_file(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<Option<String>> {
    state.require_admin()?;
    let picked = app
        .dialog()
        .file()
        .set_title("もどしたいバックアップのファイル（data-….db）を選んでください")
        .add_filter("バックアップ", &["db"])
        .blocking_pick_file();
    Ok(picked
        .and_then(|p| p.into_path().ok())
        .map(|p| p.display().to_string()))
}

/// バックアップからもどす。もどす前に今のデータもバックアップする。失敗したら今のデータにもどす
#[tauri::command]
pub fn backup_restore(app: AppHandle, state: State<AppState>, path: String) -> CmdResult<String> {
    state.require_admin()?;
    let from = PathBuf::from(&path);
    maintenance::check_backup(&from)?;
    let before = state.backup(backup::Reason::BeforeRestore)?;
    let db_path = state.data_dir.join("data.db");

    let mut guard = state.db.lock().unwrap();
    // 今の接続を閉じる（WAL を書き戻してからファイルを置きかえる）
    let placeholder = rusqlite::Connection::open_in_memory().map_err(e)?;
    drop(std::mem::replace(&mut *guard, placeholder));
    match maintenance::replace_database(&db_path, &from) {
        Ok(conn) => {
            *guard = conn;
            let zoom = maintenance::zoom(&guard).unwrap_or(100);
            drop(guard);
            apply_zoom(&app, zoom);
            Ok(before.display().to_string())
        }
        Err(err) => {
            // もとにもどす
            match maintenance::replace_database(&db_path, &before) {
                Ok(conn) => *guard = conn,
                Err(again) => log::error!("復元の失敗からもどせませんでした: {again}"),
            }
            Err(format!("もどせませんでした（データは前のままです）：{err}"))
        }
    }
}

/// バックアップをもう 1 か所（USB メモリ・OneDrive など）にも保存する。None ならやめる
#[tauri::command]
pub fn extra_backup_dir_get(state: State<AppState>) -> CmdResult<Option<String>> {
    state.require_admin()?;
    Ok(
        settings::get(&state.db.lock().unwrap(), settings::EXTRA_BACKUP_DIR)
            .map_err(e)?
            .filter(|s| !s.trim().is_empty()),
    )
}

#[tauri::command]
pub async fn extra_backup_dir_pick(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<Option<String>> {
    state.require_admin()?;
    let picked = app
        .dialog()
        .file()
        .set_title("バックアップをもう 1 か所に保存するフォルダを選んでください")
        .blocking_pick_folder();
    let Some(dir) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    let dir = dir.display().to_string();
    settings::set(&state.db.lock().unwrap(), settings::EXTRA_BACKUP_DIR, &dir).map_err(e)?;
    Ok(Some(dir))
}

#[tauri::command]
pub fn extra_backup_dir_clear(state: State<AppState>) -> CmdResult<()> {
    state.require_admin()?;
    settings::set(&state.db.lock().unwrap(), settings::EXTRA_BACKUP_DIR, "").map_err(e)
}
