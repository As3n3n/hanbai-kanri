<script lang="ts">
  // 締め・入金の取り消し（新しい順）。入金済みの締めは、先に入金を取り消す
  import { onMount } from 'svelte'
  import { api, errorText, type Invoice, type Payment } from '../../lib/api'
  import { jpDate, yen } from '../../lib/format'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import Confirm from '../../lib/ui/Confirm.svelte'

  let { onBack }: { onBack: () => void } = $props()

  let tab = $state<'invoices' | 'payments'>('invoices')
  let invoices = $state<Invoice[]>([])
  let payments = $state<Payment[]>([])
  let askInvoice = $state<Invoice | null>(null)
  let askPayment = $state<Payment | null>(null)
  let message = $state<{ ok: boolean; text: string } | null>(null)

  async function load() {
    invoices = await api.invoicesRecent()
    payments = await api.paymentsRecent()
  }
  onMount(load)

  async function run(fn: () => Promise<void>, ok: string) {
    askInvoice = null
    askPayment = null
    try {
      await fn()
      message = { ok: true, text: ok }
      await load()
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
  }

  const title = (i: Invoice) =>
    i.kind === 'opening' ? `開始残高（${jpDate(i.closing_date, false)}）` : `${i.number}　${jpDate(i.closing_date, false)}締め`
</script>

<ScreenHeader title="締め・入金の取り消し" {onBack} />
<main class="stack">
  <div class="tabs">
    <button class="btn" class:primary={tab === 'invoices'} aria-pressed={tab === 'invoices'} onclick={() => (tab = 'invoices')}>合計請求書（締め）</button>
    <button class="btn" class:primary={tab === 'payments'} aria-pressed={tab === 'payments'} onclick={() => (tab = 'payments')}>入金</button>
  </div>
  {#if message}<p class={message.ok ? 'msg-ok' : 'msg-error'}>{message.text}</p>{/if}

  {#if tab === 'invoices'}
    <p>取り消すと、入っていた納品書は「まだ請求していない」にもどります。番号は欠番になります。</p>
    {#each invoices as i (i.id)}
      <div class="card item">
        <div class="body">
          <div class="t">{title(i)}</div>
          <div>{i.customer_name}　納品書 {i.note_count} 件　<strong>{yen(i.total)} 円</strong></div>
        </div>
        {#if i.paid_on}
          <span class="paid">入金済み</span>
        {:else}
          <button class="btn small" onclick={() => (askInvoice = i)}>取り消す</button>
        {/if}
      </div>
    {:else}
      <p>合計請求書はまだありません。</p>
    {/each}
  {:else}
    <p>取り消すと、その請求は「未入金」にもどります。</p>
    {#each payments as p (p.id)}
      <div class="card item">
        <div class="body">
          <div class="t">{p.number}　{jpDate(p.date, false)} 入金</div>
          <div>
            {p.invoice.customer_name}　{title(p.invoice)}　<strong>{yen(p.amount)} 円</strong>{#if p.fee > 0}（手数料 {yen(p.fee)} 円）{/if}
          </div>
        </div>
        <button class="btn small" onclick={() => (askPayment = p)}>取り消す</button>
      </div>
    {:else}
      <p>入金の記録はまだありません。</p>
    {/each}
  {/if}
</main>

{#if askInvoice}
  {@const i = askInvoice}
  <Confirm
    question="この締めを取り消しますか？"
    yesLabel="取り消す"
    onYes={() => {
      // ダイアログを閉じると i は null になるので、先に取り出しておく
      const { id, number } = i
      run(() => api.invoiceCancel(id), `${number} を取り消しました。`)
    }}
    onNo={() => (askInvoice = null)}
  >
    <div>{title(i)}</div>
    <div>{i.customer_name}　納品書 {i.note_count} 件　{yen(i.total)} 円</div>
  </Confirm>
{/if}

{#if askPayment}
  {@const p = askPayment}
  <Confirm
    question="この入金を取り消しますか？"
    yesLabel="取り消す"
    onYes={() => {
      const { id, number } = p
      run(() => api.paymentCancel(id), `${number} を取り消しました。`)
    }}
    onNo={() => (askPayment = null)}
  >
    <div>{p.number}　{jpDate(p.date, false)}　{yen(p.amount)} 円</div>
    <div>{p.invoice.customer_name}　{title(p.invoice)}</div>
  </Confirm>
{/if}

<style>
  main {
    max-width: 1200px;
    margin: 24px auto;
    padding: 0 32px 48px;
  }
  p {
    margin: 0;
  }
  .tabs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 14px 22px;
  }
  .body {
    flex: 1;
  }
  .t {
    font-size: 28px;
    font-weight: 700;
  }
  .paid {
    color: var(--ok);
    font-weight: 700;
    padding: 0 16px;
  }
  .small {
    min-height: 64px;
    font-size: 24px;
    padding: 8px 24px;
    background: #fff;
  }
</style>
