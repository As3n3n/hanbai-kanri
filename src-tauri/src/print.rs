//! 帳票の印刷（ダイアログなし）と PDF 保存。
//!
//! しくみ：
//! 1. 帳票の HTML を `printdoc://` の独自プロトコルで配る
//! 2. 画面に出さないウィンドウでその HTML を開く
//! 3. 読み込みが終わったら WebView2 の `ICoreWebView2_16::Print`（プリンタ）または
//!    `ICoreWebView2_7::PrintToPdf`（PDF）を呼ぶ。どちらも印刷ダイアログは出ない
//! 4. 終わったらウィンドウを閉じる
//!
//! 用紙は A4 縦。余白は帳票側の CSS（`@page`）で決めるので、WebView2 の余白は 0 にする。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::oneshot;

pub const SCHEME: &str = "printdoc";

/// 印刷待ちの HTML（ウィンドウのラベル → HTML）
#[derive(Default)]
pub struct PrintJobs {
    html: Mutex<HashMap<String, String>>,
    seq: AtomicU64,
    /// 同時に 2 つ印刷しない
    busy: tokio::sync::Mutex<()>,
}

impl PrintJobs {
    /// `printdoc://localhost/<label>` へのリクエストに HTML を返す
    pub fn serve(&self, path: &str) -> Option<String> {
        let label = path.trim_start_matches('/');
        self.html.lock().unwrap().get(label).cloned()
    }
}

pub enum Output {
    /// プリンタへ送る。None なら既定のプリンタ
    Printer(Option<String>),
    /// PDF ファイルに保存する
    Pdf(PathBuf),
}

pub async fn print_html(app: &AppHandle, html: String, output: Output) -> Result<(), String> {
    let jobs = app.state::<PrintJobs>();
    let _guard = jobs.busy.lock().await;
    let label = format!("print{}", jobs.seq.fetch_add(1, Ordering::SeqCst));
    jobs.html.lock().unwrap().insert(label.clone(), html);

    let result = run_job(app, &label, output).await;

    jobs.html.lock().unwrap().remove(&label);
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.destroy();
    }
    result
}

async fn run_job(app: &AppHandle, label: &str, output: Output) -> Result<(), String> {
    // Windows では独自プロトコルは http://<scheme>.localhost/ になる
    let url = format!("http://{SCHEME}.localhost/{label}")
        .parse()
        .map_err(|e| format!("{e}"))?;

    let (loaded_tx, loaded_rx) = oneshot::channel::<()>();
    let loaded_tx = Mutex::new(Some(loaded_tx));
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
        .title("印刷")
        .visible(false)
        .inner_size(900.0, 1200.0)
        .on_page_load(move |_, payload| {
            if payload.event() == PageLoadEvent::Finished {
                if let Some(tx) = loaded_tx.lock().unwrap().take() {
                    let _ = tx.send(());
                }
            }
        })
        .build()
        .map_err(|e| format!("印刷用の画面を作れませんでした: {e}"))?;

    tokio::time::timeout(Duration::from_secs(20), loaded_rx)
        .await
        .map_err(|_| "帳票の読み込みに時間がかかりすぎました".to_string())?
        .map_err(|_| "帳票を読み込めませんでした".to_string())?;
    // 文字（フォント）の準備を待つ
    tokio::time::sleep(Duration::from_millis(300)).await;

    let (done_tx, done_rx) = oneshot::channel::<Result<(), String>>();
    window
        .with_webview(move |wv| {
            #[cfg(windows)]
            {
                if let Err(e) = win::start(&wv, output, done_tx) {
                    log::error!("print start failed: {e}");
                }
            }
            #[cfg(not(windows))]
            {
                let _ = (wv, output);
                let _ = done_tx.send(Err("Windows 以外では印刷できません".into()));
            }
        })
        .map_err(|e| e.to_string())?;

    tokio::time::timeout(Duration::from_secs(120), done_rx)
        .await
        .map_err(|_| {
            "印刷が終わりませんでした（プリンタの電源や用紙を確認してください）".to_string()
        })?
        .map_err(|_| "印刷の結果を受け取れませんでした".to_string())?
}

/// 印刷の検証用ページ（ダミーデータ）。A4 2 枚：1 枚目は上下 2 面、2 枚目は続きのページ。
/// 四隅の小さな四角で、紙の端からの位置（5mm）が正しく出るかを確かめる。
pub fn test_page_html(stamp: &str) -> String {
    fn half(title: &str, stamp: &str, rows: std::ops::Range<u32>, page: &str) -> String {
        let mut body = String::new();
        let mut sum: i64 = 0;
        for i in rows.clone() {
            let qty = (i % 5 + 1) as i64;
            let price = 1_000 * (i as i64 % 7 + 1);
            sum += qty * price;
            body.push_str(&format!(
                "<tr><td>{code}</td><td>テスト商品 {i}（ダミー）</td><td class=n>{qty}</td><td>枚</td>\
                 <td class=n>{price}</td><td class=n>{amount}</td><td>備考 {i}</td></tr>",
                code = 100 + i,
                amount = qty * price,
            ));
        }
        let tax = sum / 10;
        format!(
            r#"<section class="half">
  <div class="head"><h1>{title}</h1><div class="meta">No. N99999（テスト）<br>{stamp}<br>{page}</div></div>
  <div class="to">テスト得意先 様</div>
  <table>
    <tr><th style="width:13mm">番号</th><th>品名</th><th style="width:12mm">数量</th><th style="width:10mm">単位</th>
        <th style="width:18mm">単価</th><th style="width:22mm">金額</th><th style="width:30mm">備考</th></tr>
    {body}
  </table>
  <div class="total"><span>税抜 {sum} 円</span><span>消費税 {tax} 円</span><span>合計 <b>{total} 円</b></span></div>
  <div class="note">これは印刷の確かめ用です。四隅の四角が紙の端から約5mmの位置に出ていれば正常です。</div>
</section>"#,
            total = sum + tax,
        )
    }
    let marks = r#"<div class="mark tl"></div><div class="mark tr"></div><div class="mark bl"></div><div class="mark br"></div>"#;
    let cut = r#"<div class="cut"><span>きりとり</span></div>"#;
    let sheet1 = format!(
        "<div class=sheet>{marks}{a}{cut}{b}</div>",
        a = half("納品書", stamp, 1..11, "1 / 2"),
        b = half("納品書（控）", stamp, 1..11, "1 / 2"),
    );
    let sheet2 = format!(
        "<div class=sheet>{marks}{a}{cut}{b}</div>",
        a = half("納品書", stamp, 11..15, "2 / 2（続き）"),
        b = half("納品書（控）", stamp, 11..15, "2 / 2（続き）"),
    );
    include_str!("print_test.html").replace("{{SHEETS}}", &(sheet1 + &sheet2))
}

#[cfg(windows)]
mod win {
    use super::Output;
    use tauri::webview::PlatformWebview;
    use tokio::sync::oneshot;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::{PrintCompletedHandler, PrintToPdfCompletedHandler};
    use windows_core::{Interface, HSTRING};

    /// A4（インチ）
    const A4_WIDTH_IN: f64 = 8.27;
    const A4_HEIGHT_IN: f64 = 11.69;

    /// 印刷を始める。結果は `done` に送る（失敗して送れなかった場合はここで送る）
    pub fn start(
        wv: &PlatformWebview,
        output: Output,
        done: oneshot::Sender<Result<(), String>>,
    ) -> windows_core::Result<()> {
        let done = std::sync::Arc::new(std::sync::Mutex::new(Some(done)));
        let fail = {
            let done = done.clone();
            move |msg: String| {
                if let Some(tx) = done.lock().unwrap().take() {
                    let _ = tx.send(Err(msg));
                }
            }
        };

        let r = unsafe { start_inner(wv, output, done.clone()) };
        if let Err(e) = &r {
            fail(format!("印刷を始められませんでした: {e}"));
        }
        r
    }

    type Done = std::sync::Arc<std::sync::Mutex<Option<oneshot::Sender<Result<(), String>>>>>;

    fn send(done: &Done, r: Result<(), String>) {
        if let Some(tx) = done.lock().unwrap().take() {
            let _ = tx.send(r);
        }
    }

    unsafe fn start_inner(
        wv: &PlatformWebview,
        output: Output,
        done: Done,
    ) -> windows_core::Result<()> {
        let core = wv.controller().CoreWebView2()?;
        let env6: ICoreWebView2Environment6 = wv.environment().cast()?;
        let settings = env6.CreatePrintSettings()?;
        settings.SetOrientation(COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT)?;
        settings.SetPageWidth(A4_WIDTH_IN)?;
        settings.SetPageHeight(A4_HEIGHT_IN)?;
        settings.SetMarginTop(0.0)?;
        settings.SetMarginBottom(0.0)?;
        settings.SetMarginLeft(0.0)?;
        settings.SetMarginRight(0.0)?;
        settings.SetScaleFactor(1.0)?;
        settings.SetShouldPrintBackgrounds(true)?;
        settings.SetShouldPrintHeaderAndFooter(false)?;

        match output {
            Output::Printer(name) => {
                let settings2: ICoreWebView2PrintSettings2 = settings.cast()?;
                settings2.SetMediaSize(COREWEBVIEW2_PRINT_MEDIA_SIZE_DEFAULT)?;
                if let Some(name) = name.filter(|n| !n.is_empty()) {
                    settings2.SetPrinterName(&HSTRING::from(name))?;
                }
                let core16: ICoreWebView2_16 = core.cast()?;
                let handler = PrintCompletedHandler::create(Box::new(move |hr, status| {
                    let r = match (hr, status) {
                        (Err(e), _) => Err(format!("印刷に失敗しました: {e}")),
                        (Ok(()), s) if s == COREWEBVIEW2_PRINT_STATUS_SUCCEEDED => Ok(()),
                        (Ok(()), s) if s == COREWEBVIEW2_PRINT_STATUS_PRINTER_UNAVAILABLE => {
                            Err("プリンタが見つかりません（電源・接続を確認してください）".into())
                        }
                        (Ok(()), _) => Err("印刷に失敗しました".into()),
                    };
                    send(&done, r);
                    Ok(())
                }));
                core16.Print(&settings, &handler)?;
            }
            Output::Pdf(path) => {
                let core7: ICoreWebView2_7 = core.cast()?;
                let handler = PrintToPdfCompletedHandler::create(Box::new(move |hr, ok| {
                    let r = match hr {
                        Err(e) => Err(format!("PDF を作れませんでした: {e}")),
                        Ok(()) if ok => Ok(()),
                        Ok(()) => Err("PDF を作れませんでした".into()),
                    };
                    send(&done, r);
                    Ok(())
                }));
                let path = HSTRING::from(path.as_os_str());
                core7.PrintToPdf(&path, &settings, &handler)?;
            }
        }
        Ok(())
    }
}
