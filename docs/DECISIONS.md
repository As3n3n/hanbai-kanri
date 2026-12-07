# 決めたこと・確認したことの記録

| 日付 | 内容 | 決めた人 |
|---|---|---|
| 2026-12-07 | GitHub リポジトリは public 1つ。更新は GitHub Releases の latest.json から（トークン不要） | 依頼者 |
| 2026-12-07 | アプリ名「販売管理」、アプリID `jp.as3n.hanbai`。データは `%APPDATA%\jp.as3n.hanbai\data.db` | 依頼者 / Claude |
| 2026-12-07 | WebView2 のダイアログなし印刷の検証は Phase 1 で行う | 依頼者 |
| 2026-12-07 | Tauri は 2 系に固定（crates.io の最新は 3.0 alpha だが、要件どおり 2 を使う） | Claude |
| 2026-12-07 | フロントは Svelte 5 + Vite + TypeScript（SvelteKit なし） | Claude |
| 2026-12-07 | DB は rusqlite（bundled）。マイグレーションは `PRAGMA user_version` で番号管理。当てる前にバックアップ | Claude |
| 2026-12-07 | バックアップは `VACUUM INTO` で作成。起動時・終了時・更新前・マイグレーション前。30世代 | Claude |
| 2026-12-07 | 管理者パスワードは初回に管理者メニューで設定（argon2 でハッシュ化） | Claude |
| 2026-12-07 | インストーラは NSIS・ユーザー単位（管理者権限なしで更新できる） | Claude |
| 2026-12-07 | Releases のファイル名は英字（`hanbai-kanri_<版>_x64-setup.exe`）。日本語名だと GitHub で文字が落ち、latest.json が作られなかったため | Claude |
| 2026-12-07 | 遠隔アップデートを実機で確認：v0.1.0 をインストール → v0.1.1 を公開 → 起動時に「更新しますか？」→ はい → 更新前バックアップ → 自動で再起動して 0.1.1 | Claude |
| 2026-12-07 | **印刷方式：WebView2 の Print / PrintToPdf を Tauri の `with_webview` から呼ぶ方式で確定。** 隠しウィンドウに帳票 HTML（独自プロトコル `printdoc`）を読み込み、ダイアログなしで既定のプリンタへ送る／PDF に保存する。Brother MFC-L2880DW と PDF で確認（A4 2面・続きページ・ヘッダー/フッターなし） | Claude |
| 2026-12-07 | 帳票の余白は CSS の `@page` と帳票側の余白で決め、WebView2 の余白は 0 にする | Claude |
