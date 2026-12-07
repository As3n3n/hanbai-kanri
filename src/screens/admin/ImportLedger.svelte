<script lang="ts">
  // 台帳の取り込み（販売らくだから書き出した CSV。Shift_JIS、拡張子 .csv.xls でもよい）
  import { api, errorText, type ImportReport } from '../../lib/api'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import Confirm from '../../lib/ui/Confirm.svelte'

  let { onBack, onReviews }: { onBack: () => void; onReviews: () => void } = $props()

  type Kind = 'products' | 'customers'
  const NAMES: Record<Kind, string> = { products: '商品台帳', customers: '得意先台帳' }

  let pending = $state<{ kind: Kind; path: string } | null>(null)
  let result = $state<{ kind: Kind; report: ImportReport } | null>(null)
  let busy = $state(false)
  let error = $state('')

  async function pick(kind: Kind) {
    error = ''
    result = null
    try {
      const path = await api.importPickFile()
      if (path) pending = { kind, path }
    } catch (e) {
      error = errorText(e)
    }
  }

  async function run() {
    if (!pending) return
    const { kind, path } = pending
    pending = null
    busy = true
    try {
      result = { kind, report: await api.importLedger(kind, path) }
    } catch (e) {
      error = errorText(e)
    }
    busy = false
  }
</script>

<ScreenHeader title="台帳の取り込み" {onBack} />
<main class="stack">
  <div class="card">
    <p>販売らくだから書き出した台帳のファイル（〇〇.csv.xls）を選んでください。</p>
    <p>同じ番号のものは上書きします。取り込む前に自動でバックアップを取ります。</p>
  </div>
  <div class="row">
    <button class="btn big" disabled={busy} onclick={() => pick('products')}>商品台帳を取り込む</button>
    <button class="btn big" disabled={busy} onclick={() => pick('customers')}>得意先台帳を取り込む</button>
  </div>
  {#if busy}<p>取り込んでいます…</p>{/if}
  {#if error}<div class="card"><p class="msg-error">{error}</p></div>{/if}
  {#if result}
    {@const r = result.report}
    <div class="card report">
      <p class="msg-ok">{NAMES[result.kind]}を取り込みました。</p>
      <ul>
        <li>取り込んだ件数：{r.imported} 件</li>
        <li>まとめて別名にした件数：{r.aliases} 件</li>
        {#if result.kind === 'products'}
          <li>メモ行の定型文へ移した件数：{r.memo_templates} 件</li>
          <li>単価未設定の商品：{r.unpriced} 件</li>
        {:else}
          <li>会社名が空で取り込まなかった行：{r.skipped} 件</li>
        {/if}
        <li><strong>確認が必要な行：{r.needs_review} 件</strong></li>
      </ul>
    </div>
    {#if r.needs_review > 0}
      <button class="btn big primary" onclick={onReviews}>確認が必要な行を見る</button>
    {/if}
  {/if}
</main>

{#if pending}
  <Confirm
    question={`${NAMES[pending.kind]}として取り込みますか？`}
    yesLabel="取り込む"
    noLabel="やめる"
    danger={false}
    onYes={run}
    onNo={() => (pending = null)}
  >
    <span class="path">{pending.path}</span>
  </Confirm>
{/if}

<style>
  main {
    max-width: 1000px;
    margin: 24px auto;
    padding: 0 32px 48px;
  }
  p {
    margin: 0 0 8px;
  }
  .row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
  .report ul {
    margin: 8px 0 0;
    padding-left: 1.2em;
  }
  .path {
    word-break: break-all;
    font-size: 26px;
  }
</style>
