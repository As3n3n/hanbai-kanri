<script lang="ts">
  // バックアップからもどす。もどす前に今のデータも自動でバックアップする
  //  バックアップをもう 1 か所（USB メモリ・OneDrive など）にも保存する設定もここ
  import { onMount } from 'svelte'
  import { api, errorText, type BackupEntry } from '../../lib/api'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import Confirm from '../../lib/ui/Confirm.svelte'

  let { onBack }: { onBack: () => void } = $props()

  let list = $state<BackupEntry[]>([])
  let ask = $state<{ path: string; label: string } | null>(null)
  let busy = $state(false)
  let message = $state<{ ok: boolean; text: string } | null>(null)
  let extraDir = $state<string | null>(null)

  async function load() {
    list = await api.backupsList()
    extraDir = await api.extraBackupDirGet()
  }

  async function pickExtra() {
    try {
      const dir = await api.extraBackupDirPick()
      if (dir) {
        extraDir = dir
        message = { ok: true, text: `これからは次のフォルダにもバックアップを保存します。
${dir}` }
      }
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
  }

  async function clearExtra() {
    await api.extraBackupDirClear()
    extraDir = null
    message = { ok: true, text: 'もう 1 か所への保存をやめました。' }
  }
  onMount(load)

  async function pickFile() {
    message = null
    try {
      const path = await api.backupPickFile()
      if (path) ask = { path, label: path }
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
  }

  async function restore() {
    if (!ask) return
    const { path } = ask
    ask = null
    busy = true
    try {
      const before = await api.backupRestore(path)
      message = {
        ok: true,
        text: `もどしました。もどす前のデータは次のファイルに取ってあります。\n${before}`,
      }
      await load()
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    } finally {
      busy = false
    }
  }
</script>

<ScreenHeader title="バックアップからもどす" {onBack} />
<main class="stack">
  <p>まちがえてデータを消したときなどに、前のバックアップの時点にもどします。もどす前に、今のデータも自動でバックアップします。</p>
  {#if message}<p class={message.ok ? 'msg-ok' : 'msg-error'}>{message.text}</p>{/if}
  {#if busy}<p>もどしています…</p>{/if}
  <div class="card extra">
    <div class="label">バックアップをもう 1 か所にも保存する（パソコンがこわれたときのため）</div>
    <div class="dir">{extraDir ?? 'していません'}</div>
    <div class="row2">
      <button class="btn" onclick={pickExtra}>{extraDir ? 'フォルダを変える' : 'フォルダを選ぶ'}</button>
      {#if extraDir}<button class="btn" onclick={clearExtra}>やめる</button>{/if}
    </div>
  </div>
  <button class="btn big" disabled={busy} onclick={pickFile}>ほかの場所のファイルを選ぶ（USB メモリなど）</button>
  <h2>このパソコンのバックアップ（新しい順）</h2>
  {#each list as b (b.path)}
    <div class="card item">
      <span class="when">{b.when}</span>
      <span class="why">{b.reason}</span>
      <button class="btn small" disabled={busy} onclick={() => (ask = { path: b.path, label: `${b.when}（${b.reason}）` })}>この時点にもどす</button>
    </div>
  {:else}
    <p>バックアップはまだありません。</p>
  {/each}
</main>

{#if ask}
  <Confirm question="この時点のデータにもどしますか？" yesLabel="もどす" onYes={restore} onNo={() => (ask = null)}>
    <div class="what">{ask.label}</div>
    <div class="sub">これより後に入れた納品書・入金などは消えます（もどす前のデータはバックアップに取っておきます）。</div>
  </Confirm>
{/if}

<style>
  main {
    max-width: 1100px;
    margin: 24px auto;
    padding: 0 32px 48px;
  }
  p {
    margin: 0;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  h2 {
    font-size: 30px;
    margin: 16px 0 0;
  }
  .extra {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .dir {
    font-size: 26px;
    font-weight: 700;
    overflow-wrap: anywhere;
  }
  .row2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  .extra .btn {
    background: #fff;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 24px;
    padding: 10px 22px;
  }
  .when {
    font-size: 28px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .why {
    flex: 1;
  }
  .small {
    min-height: 64px;
    font-size: 24px;
    padding: 8px 24px;
    background: #fff;
  }
  .what {
    overflow-wrap: anywhere;
  }
  .sub {
    font-size: 24px;
    font-weight: 400;
    margin-top: 12px;
  }
</style>
