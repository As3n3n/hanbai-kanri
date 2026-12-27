<script lang="ts">
  // 管理者メニュー（孫が使う）。台帳・設定の各画面と、更新・バックアップ・パスワード
  import { onMount } from 'svelte'
  import { api, errorText, type AppInfo, type UpdateInfo } from '../../lib/api'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import ImportLedger from './ImportLedger.svelte'
  import ImportPast from './ImportPast.svelte'
  import Reviews from './Reviews.svelte'
  import Products from './Products.svelte'
  import Customers from './Customers.svelte'
  import Favorites from './Favorites.svelte'
  import Company from './Company.svelte'
  import Counters from './Counters.svelte'
  import ShippingTables from './ShippingTables.svelte'
  import MemoTemplates from './MemoTemplates.svelte'
  import Openings from './Openings.svelte'
  import Cancellations from './Cancellations.svelte'
  import Display from './Display.svelte'
  import Restore from './Restore.svelte'
  import Features from './Features.svelte'

  let { onClose, onUpdateFound }: { onClose: () => void; onUpdateFound: (u: UpdateInfo) => void } = $props()

  let info = $state<AppInfo | null>(null)
  let message = $state<{ ok: boolean; text: string } | null>(null)
  let busy = $state(false)
  let changingPassword = $state(false)
  let newPassword = $state('')
  let sub = $state<string | null>(null)
  let reviewCount = $state(0)

  const menu = [
    { key: 'import', label: '台帳の取り込み（CSV）' },
    { key: 'past', label: '過去の伝票の取り込み' },
    { key: 'reviews', label: '確認が必要な行' },
    { key: 'products', label: '商品台帳' },
    { key: 'customers', label: '得意先台帳' },
    { key: 'favorites', label: 'お得意様ボタン' },
    { key: 'shipping', label: '送料の表' },
    { key: 'company', label: '自社情報' },
    { key: 'counters', label: '番号の続き' },
    { key: 'memos', label: 'メモ定型文・分類の名前' },
    { key: 'openings', label: '開始残高' },
    { key: 'cancel', label: '締め・入金の取り消し' },
    { key: 'display', label: '画面の大きさ・プリンタ' },
    { key: 'restore', label: 'バックアップ（もどす・保存先）' },
    { key: 'features', label: '便利機能の ON・OFF' },
  ]

  async function refresh() {
    info = await api.appInfo()
    reviewCount = (await api.reviewsList()).length
  }

  onMount(refresh)

  function closeSub() {
    sub = null
    refresh()
  }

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

{#if sub === 'import'}
  <ImportLedger onBack={closeSub} onReviews={() => (sub = 'reviews')} />
{:else if sub === 'past'}
  <ImportPast onBack={closeSub} />
{:else if sub === 'reviews'}
  <Reviews onBack={closeSub} />
{:else if sub === 'products'}
  <Products onBack={closeSub} />
{:else if sub === 'customers'}
  <Customers onBack={closeSub} />
{:else if sub === 'favorites'}
  <Favorites onBack={closeSub} />
{:else if sub === 'shipping'}
  <ShippingTables onBack={closeSub} />
{:else if sub === 'company'}
  <Company onBack={closeSub} />
{:else if sub === 'counters'}
  <Counters onBack={closeSub} />
{:else if sub === 'memos'}
  <MemoTemplates onBack={closeSub} />
{:else if sub === 'openings'}
  <Openings onBack={closeSub} />
{:else if sub === 'cancel'}
  <Cancellations onBack={closeSub} />
{:else if sub === 'display'}
  <Display onBack={closeSub} />
{:else if sub === 'restore'}
  <Restore onBack={closeSub} />
{:else if sub === 'features'}
  <Features onBack={closeSub} />
{:else}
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

  <div class="menu">
    {#each menu as m (m.key)}
      <button class="btn" onclick={() => (sub = m.key)}>
        {m.label}{#if m.key === 'reviews' && reviewCount > 0}<span class="badge">{reviewCount} 件</span>{/if}
      </button>
    {/each}
  </div>

  <h2>更新・バックアップ・印刷の確認</h2>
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
{/if}

<style>
  main {
    --w: 960px;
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
  .menu {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  .badge {
    background: var(--danger);
    color: #fff;
    border-radius: 999px;
    padding: 0 16px;
    font-size: 24px;
  }
  h2 {
    font-size: 30px;
    margin: 16px 0 0;
  }
  .row {
    display: grid;
    grid-template-columns: 2fr 1fr;
    gap: 20px;
  }
</style>
