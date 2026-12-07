<script lang="ts">
  // つくったあと：そのまま印刷（または PDF を開く）。まちがえたときは確認つきで取り消せる
  import { onMount } from 'svelte'
  import { api, errorText, type CreatedInvoice } from '../../lib/api'
  import { jpDate, yen } from '../../lib/format'
  import Confirm from '../../lib/ui/Confirm.svelte'

  let {
    list,
    toPdf,
    closingDate,
    onCancelled,
    onHome,
  }: {
    list: CreatedInvoice[]
    toPdf: boolean
    closingDate: string
    onCancelled: () => void
    onHome: () => void
  } = $props()

  let status = $state<{ busy: boolean; ok: boolean; text: string }>({ busy: true, ok: false, text: '' })
  let askCancel = $state(false)

  async function print(pdf: boolean) {
    status = { busy: true, ok: false, text: pdf ? 'PDF をつくっています…' : '印刷しています…' }
    try {
      await api.invoicePrint(
        list.map((c) => c.id),
        pdf,
      )
      status = { busy: false, ok: true, text: pdf ? 'PDF を開きました' : `${list.length} 枚 印刷しました` }
    } catch (e) {
      status = { busy: false, ok: false, text: errorText(e) }
    }
  }

  async function cancelAll() {
    askCancel = false
    try {
      for (const c of list) await api.invoiceCancel(c.id)
      onCancelled()
    } catch (e) {
      status = { busy: false, ok: false, text: errorText(e) }
    }
  }

  onMount(() => print(toPdf))
</script>

<main class="stack">
  <div class="card saved">
    <div>{jpDate(closingDate)}締めの合計請求書を <strong>{list.length} 枚</strong> つくりました。</div>
    <ul>
      {#each list as c (c.id)}
        <li><span class="no">{c.number}</span><span class="nm">{c.customer_name}</span><span class="am">{yen(c.total)} 円</span></li>
      {/each}
    </ul>
  </div>
  <div class="card status" class:ok={status.ok} class:ng={!status.busy && !status.ok}>
    {#if !status.busy && !status.ok}<div class="mark">うまくいきませんでした</div>{/if}
    <div>{status.text}</div>
  </div>
  <div class="row">
    <button class="btn big" disabled={status.busy} onclick={() => print(false)}>もう一度印刷する</button>
    <button class="btn big" disabled={status.busy} onclick={() => print(true)}>画面で見る（PDF）</button>
  </div>
  <div class="row">
    <button class="btn big" disabled={status.busy} onclick={() => (askCancel = true)}>まちがえたので取り消す</button>
    <button class="btn big primary" onclick={onHome}>ホームにもどる</button>
  </div>
</main>

{#if askCancel}
  <Confirm
    question="この締めを取り消しますか？"
    yesLabel="取り消す"
    onYes={cancelAll}
    onNo={() => (askCancel = false)}
  >
    {#each list as c (c.id)}
      <div>{c.number}　{c.customer_name}　{yen(c.total)} 円</div>
    {/each}
    <div class="sub">納品書は「まだ請求していない」にもどります。番号 {list[0]?.number} などは使わずに欠番になります。</div>
  </Confirm>
{/if}

<style>
  main {
    max-width: 1100px;
    margin: 0 auto;
    padding: 32px;
  }
  .saved {
    font-size: 32px;
  }
  ul {
    list-style: none;
    margin: 12px 0 0;
    padding: 0;
    max-height: 260px;
    overflow-y: auto;
  }
  li {
    display: grid;
    grid-template-columns: 180px 1fr auto;
    gap: 20px;
    font-size: 26px;
    padding: 4px 0;
  }
  .am {
    font-variant-numeric: tabular-nums;
  }
  .status {
    font-size: 32px;
    font-weight: 700;
    white-space: pre-line;
  }
  .status.ok {
    color: var(--ok);
  }
  .status.ng {
    color: var(--danger);
  }
  .mark {
    font-size: 36px;
  }
  .row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
  .sub {
    font-size: 24px;
    font-weight: 400;
    margin-top: 12px;
  }
</style>
