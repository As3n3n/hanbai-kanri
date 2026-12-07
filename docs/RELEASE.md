# リリース（遠隔アップデート）の手順

## しくみ
1. `vX.Y.Z` のタグを push すると、GitHub Actions（`.github/workflows/release.yml`）が windows-latest でビルドする
2. 署名付きのインストーラ（`*-setup.exe` と `.sig`）と `latest.json` が Releases に公開される
3. アプリは起動時に `https://github.com/<owner>/<repo>/releases/latest/download/latest.json` を読み、新しい版があれば「新しい版があります。更新しますか？」を出す
4. 「はい」を押すと、**先にバックアップを取ってから**ダウンロードとインストールをし、自動でもう一度ひらく

## 新しい版を出す
```sh
# 1. 版を上げる（package.json の version だけ変えればよい。tauri.conf.json はそれを読む）
npm version patch --no-git-tag-version   # 0.1.0 → 0.1.1
# 2. src-tauri/Cargo.toml の version も同じにそろえる
# 3. docs/CHANGELOG.md に変更点を書く
git commit -am "v0.1.1"
git tag v0.1.1
git push origin main --tags
```
タグと `package.json` の版が違うと、ワークフローは止まります。

## 署名鍵（とても大事）
- 秘密鍵：`%USERPROFILE%\.tauri\hanbai-kanri.key`（パスワード：同じ場所の `hanbai-kanri.key.password.txt`）
- 公開鍵：`src-tauri/tauri.conf.json` の `plugins.updater.pubkey`
- GitHub の Secrets：`TAURI_SIGNING_PRIVATE_KEY`（鍵ファイルの中身）、`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`
- **秘密鍵とパスワードをなくすと、インストール済みのアプリに二度と更新を配れなくなります。** パスワード管理ソフトや USB メモリなど、PC の外にも保管してください。リポジトリには絶対に入れないこと
