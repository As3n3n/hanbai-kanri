<script lang="ts">
  // 管理者メニュー（孫が使う）。Phase 0 では版の表示・更新確認・バックアップ・パスワード変更
  import { onMount } from 'svelte'
  import { api, errorText, type AppInfo, type UpdateInfo } from '../../lib/api'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'

  let { onClose, onUpdateFound }: { onClose: () => void; onUpdateFound: (u: UpdateInfo) => void } = $props()

  let info = $state<AppInfo | null>(null)
  let message = $state<{ ok: boolean; text: string } | null>(null)
  let busy = $state(false)
  let changingPassword = $state(false)
  let newPassword = $state('')

  onMount(async () => {
    info = await api.appInfo()
  })

  async function run(fn: () => Promise<string | null>) {
    busy = true
    message = null
    try {
      const text = await fn()
      if (text) message = { ok: true, text }
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    } finally {
      busy = false
    }
  }

  const checkUpdate = () =>
    run(async () => {
      const u = await api.checkUpdate()
      if (u) {
        onUpdateFound(u)
        return null
      }
      return `いまの版（${info?.version}）が最新です。`
    })

  const backupNow = () =>
    run(async () => {
      const r = await api.backupNow()
      return `バックアップしました（保存されている数：${r.count}）\n${r.path}`
    })

  const printTest = (toPdf: boolean) =>
    run(async () => {
      const r = await api.printTest(toPdf)
      return toPdf ? `PDF を作りました\n${r}` : r
    })

  const savePassword = () =>
    run(async () => {
      await api.adminSetPassword(newPassword)
      newPassword = ''
      changingPassword = false
      return 'パスワードを変えました。'
    })

  async function close() {
    await api.adminLogout()
    onClose()
  }
</script>

<ScreenHeader title="管理者メニュー" onBack={close} backLabel="とじる" />
<main class="stack">
  {#if info}
    <div class="card info">
      <div>このアプリの版：<strong>{info.version}</strong></div>
      <div>データの版：{info.db_version}</div>
      <div class="path">データの場所：{info.data_dir}</div>
    </div>
  {/if}

  {#if message}
    <div class="card"><p class={message.ok ? 'msg-ok' : 'msg-error'}>{message.text}</p></div>
  {/if}

  <button class="btn big primary" disabled={busy} onclick={checkUpdate}>更新を確認</button>
  <button class="btn big" disabled={busy} onclick={backupNow}>今すぐバックアップ</button>
  <div class="row">
    <button class="btn big" disabled={busy} onclick={() => printTest(false)}>テスト印刷（プリンタ）</button>
    <button class="btn big" disabled={busy} onclick={() => printTest(true)}>テストPDF</button>
  </div>

  {#if changingPassword}
    <div class="card stack">
      <label>
        <span class="label">新しいパスワード（4文字以上）</span>
        <input class="input" type="password" bind:value={newPassword} autocomplete="off" />
      </label>
      <div class="row">
        <button class="btn primary" disabled={busy} onclick={savePassword}>このパスワードにする</button>
        <button class="btn" onclick={() => (changingPassword = false)}>やめる</button>
      </div>
    </div>
  {:else}
    <button class="btn big" onclick={() => (changingPassword = true)}>パスワードを変える</button>
  {/if}
</main>

<style>
  main {
    max-width: 960px;
    margin: 32px auto;
    padding: 0 32px 48px;
  }
  .info {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .path {
    font-size: 22px;
    word-break: break-all;
  }
  p {
    margin: 0;
    white-space: pre-line;
    word-break: break-all;
  }
  .row {
    display: grid;
    grid-template-columns: 2fr 1fr;
    gap: 20px;
  }
</style>
