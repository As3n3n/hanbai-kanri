mod admin;
mod backup;
mod billing;
mod commands;
mod db;
mod delivery;
mod envelope;
mod estimate;
mod history;
mod import;
mod insights;
mod ledger;
mod maintenance;
mod money;
mod numbering;
mod past;
mod payment;
mod print;
mod settings;
mod updater;

use rusqlite::Connection;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{Manager, RunEvent, State};

pub type CmdResult<T> = Result<T, String>;

pub struct AppState {
    db: Mutex<Connection>,
    data_dir: PathBuf,
    backup_dir: PathBuf,
    admin_unlocked: AtomicBool,
    pending_update: Mutex<Option<tauri_plugin_updater::Update>>,
}

impl AppState {
    fn backup(&self, reason: backup::Reason) -> CmdResult<PathBuf> {
        let conn = self.db.lock().unwrap();
        let extra = settings::get(&conn, settings::EXTRA_BACKUP_DIR)
            .map_err(|e| e.to_string())?
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from);
        backup::create(&conn, &self.backup_dir, extra.as_deref(), reason)
    }

    fn require_admin(&self) -> CmdResult<()> {
        if self.admin_unlocked.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err("管理者のパスワードを入れてください".into())
        }
    }
}

/// DB を開き、必要ならマイグレーション前にバックアップを取ってから当てる
fn open_database(data_dir: &Path, backup_dir: &Path) -> CmdResult<Connection> {
    std::fs::create_dir_all(data_dir).map_err(|e| format!("データ用フォルダを作れません: {e}"))?;
    let db_path = data_dir.join("data.db");
    let is_new = !db_path.exists();
    let mut conn = db::open(&db_path).map_err(|e| e.to_string())?;
    if !is_new && db::needs_migration(&conn).map_err(|e| e.to_string())? {
        backup::create(&conn, backup_dir, None, backup::Reason::BeforeMigration)?;
    }
    db::migrate(&mut conn)?;
    Ok(conn)
}

// ---------------- 画面から呼ぶコマンド ----------------

#[derive(Serialize)]
struct AppInfo {
    version: String,
    db_version: u32,
    data_dir: String,
}

#[tauri::command]
fn app_info(app: tauri::AppHandle, state: State<AppState>) -> CmdResult<AppInfo> {
    let conn = state.db.lock().unwrap();
    Ok(AppInfo {
        version: app.package_info().version.to_string(),
        db_version: db::current_version(&conn).map_err(|e| e.to_string())?,
        data_dir: state.data_dir.display().to_string(),
    })
}

#[derive(Serialize)]
struct AdminStatus {
    password_set: bool,
    unlocked: bool,
}

#[tauri::command]
fn admin_status(state: State<AppState>) -> CmdResult<AdminStatus> {
    let conn = state.db.lock().unwrap();
    Ok(AdminStatus {
        password_set: admin::is_password_set(&conn).map_err(|e| e.to_string())?,
        unlocked: state.admin_unlocked.load(Ordering::SeqCst),
    })
}

/// パスワードがまだないときは誰でも設定できる（初回）。あとは管理者として入っているときだけ。
#[tauri::command]
fn admin_set_password(state: State<AppState>, password: String) -> CmdResult<()> {
    let conn = state.db.lock().unwrap();
    if admin::is_password_set(&conn).map_err(|e| e.to_string())? {
        state.require_admin()?;
    }
    admin::set_password(&conn, &password)?;
    state.admin_unlocked.store(true, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
fn admin_login(state: State<AppState>, password: String) -> CmdResult<bool> {
    let ok = admin::verify(&state.db.lock().unwrap(), &password)?;
    state.admin_unlocked.store(ok, Ordering::SeqCst);
    Ok(ok)
}

#[tauri::command]
fn admin_logout(state: State<AppState>) {
    state.admin_unlocked.store(false, Ordering::SeqCst);
}

#[derive(Serialize)]
struct BackupResult {
    path: String,
    count: usize,
}

#[tauri::command]
fn backup_now(state: State<AppState>) -> CmdResult<BackupResult> {
    state.require_admin()?;
    let path = state.backup(backup::Reason::Manual)?;
    let count = backup::list(&state.backup_dir)
        .map_err(|e| e.to_string())?
        .len();
    Ok(BackupResult {
        path: path.display().to_string(),
        count,
    })
}

/// 印刷の検証用。to_pdf なら PDF を作ってその場所を返す。そうでなければ既定のプリンタへ送る
#[tauri::command]
async fn print_test(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    to_pdf: bool,
) -> CmdResult<String> {
    state.require_admin()?;
    let now = chrono::Local::now();
    let html = print::test_page_html(&now.format("%Y年%m月%d日 %H:%M:%S").to_string());
    if to_pdf {
        let dir = state.data_dir.join("pdf");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("test-{}.pdf", now.format("%Y%m%d-%H%M%S")));
        print::print_html(&app, html, print::Output::Pdf(path.clone())).await?;
        Ok(path.display().to_string())
    } else {
        print::print_html(&app, html, print::Output::Printer(None)).await?;
        Ok("既定のプリンタに送りました".into())
    }
}

// ---------------- 起動 ----------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // 2 つ目を起動しようとしたら、新しく開かずに今の画面を前に出す
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(print::PrintJobs::default())
        .register_uri_scheme_protocol(print::SCHEME, |ctx, req| {
            let jobs = ctx.app_handle().state::<print::PrintJobs>();
            match jobs.serve(req.uri().path()) {
                Some(html) => tauri::http::Response::builder()
                    .header("Content-Type", "text/html; charset=utf-8")
                    .body(html.into_bytes())
                    .unwrap(),
                None => tauri::http::Response::builder()
                    .status(404)
                    .body(Vec::new())
                    .unwrap(),
            }
        })
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let backup_dir = data_dir.join("backups");
            let conn = open_database(&data_dir, &backup_dir)?;
            let state = AppState {
                db: Mutex::new(conn),
                data_dir,
                backup_dir,
                admin_unlocked: AtomicBool::new(false),
                pending_update: Mutex::new(None),
            };
            if let Err(e) = state.backup(backup::Reason::Startup) {
                log::error!("起動時のバックアップに失敗: {e}");
            }
            let zoom = maintenance::zoom(&state.db.lock().unwrap()).unwrap_or(100);
            app.manage(state);
            if zoom != 100 {
                commands::apply_zoom(app.handle(), zoom);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            admin_status,
            admin_set_password,
            admin_login,
            admin_logout,
            backup_now,
            print_test,
            commands::products_search,
            commands::product_find,
            commands::product_categories,
            commands::products_in_category,
            commands::products_frequent,
            commands::customers_favorites,
            commands::customers_list,
            commands::customer_get,
            commands::memo_templates,
            commands::delivery_totals,
            commands::delivery_shipping,
            commands::delivery_save,
            commands::delivery_print,
            commands::closing_period,
            commands::closing_candidates,
            commands::closing_create,
            commands::invoice_cancel,
            commands::invoice_print,
            commands::unpaid_summary,
            commands::unpaid_invoices,
            commands::payment_record,
            commands::payment_cancel,
            commands::delivery_load,
            commands::delivery_update,
            commands::delivery_delete,
            commands::estimate_save,
            commands::estimate_update,
            commands::estimate_load,
            commands::estimate_delete,
            commands::estimate_print,
            commands::invoice_load,
            commands::period_preset,
            commands::slips_search,
            commands::sales_report,
            commands::sales_print,
            commands::product_history,
            commands::import_pick_file,
            commands::import_ledger,
            commands::past_pick_files,
            commands::past_import,
            commands::past_invoice_load,
            commands::reviews_list,
            commands::review_resolve,
            commands::products_all,
            commands::product_save,
            commands::product_delete,
            commands::customer_save,
            commands::customer_delete,
            commands::favorites_set,
            commands::category_rename,
            commands::memo_template_add,
            commands::memo_template_delete,
            commands::company_get,
            commands::company_save,
            commands::counters_list,
            commands::counter_set,
            commands::shipping_tables,
            commands::shipping_table_save,
            commands::shipping_table_delete,
            commands::invoices_recent,
            commands::payments_recent,
            commands::openings_list,
            commands::opening_set,
            commands::customers_unregistered,
            commands::customer_add_quick,
            commands::insights_enabled,
            commands::insights_set_enabled,
            commands::insights_best_sellers,
            commands::insights_customer,
            commands::insights_hints,
            commands::ui_zoom_get,
            commands::ui_zoom_set,
            commands::printers_list,
            commands::printer_set,
            commands::backups_list,
            commands::backup_pick_file,
            commands::backup_restore,
            commands::extra_backup_dir_get,
            commands::extra_backup_dir_pick,
            commands::extra_backup_dir_clear,
            updater::check_update,
            updater::install_update,
        ])
        .build(tauri::generate_context!())
        .expect("アプリを起動できませんでした");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app.try_state::<AppState>() {
                if let Err(e) = state.backup(backup::Reason::Exit) {
                    log::error!("終了時のバックアップに失敗: {e}");
                }
            }
        }
    });
}
