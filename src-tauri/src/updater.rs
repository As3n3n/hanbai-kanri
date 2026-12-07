//! 遠隔アップデート（GitHub Releases の latest.json を見る）。
//!
//! 画面からは「確認」と「更新する」の 2 つだけを呼ぶ。
//! 更新する前に必ずバックアップを取る。

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::UpdaterExt;

use crate::{backup, AppState, CmdResult};

#[derive(Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    pub notes: Option<String>,
}

#[derive(Serialize, Clone)]
struct Progress {
    downloaded: u64,
    total: Option<u64>,
}

#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<Option<UpdateInfo>> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let update = updater.check().await.map_err(|e| {
        format!(
            "更新の確認ができませんでした（インターネットにつながっているか確認してください）: {e}"
        )
    })?;
    let info = update.as_ref().map(|u| UpdateInfo {
        version: u.version.clone(),
        current_version: u.current_version.clone(),
        notes: u.body.clone(),
    });
    *state.pending_update.lock().unwrap() = update;
    Ok(info)
}

#[tauri::command]
pub async fn install_update(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    let update = state
        .pending_update
        .lock()
        .unwrap()
        .take()
        .ok_or("先に更新の確認をしてください")?;

    state.backup(backup::Reason::BeforeUpdate)?;

    let mut downloaded: u64 = 0;
    let progress_app = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = progress_app.emit("update-progress", Progress { downloaded, total });
            },
            || {},
        )
        .await
        .map_err(|e| format!("更新に失敗しました: {e}"))?;

    // Windows ではインストーラが起動した時点でアプリは終了する。念のため再起動も呼ぶ。
    app.restart();
}
