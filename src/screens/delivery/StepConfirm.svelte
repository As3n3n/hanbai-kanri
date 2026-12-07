<script lang="ts">
  // 5. 確認：得意先・行の一覧・税抜合計・消費税・合計を特大文字で。保存して印刷する
  import { onMount } from 'svelte'
  import { api, errorText, type Customer, type Line, type Saved, type Totals } from '../../lib/api'
  import { jpDate, lineAmount, yen } from '../../lib/format'

  let {
    customer,
    date,
    dueDate,
    lines,
    onSaved,
  }: {
    customer: Customer
    date: string
    dueDate: string | null
    lines: Line[]
    onSaved: (s: Saved, toPdf: boolean) => void
  } = $props()

  let totals = $state<Totals | null>(null)
  let busy = $state(false)
  let error = $state('')

  onMount(async () => {
    try {
      totals = await api.deliveryTotals(date, lines)
    } catch (e) {
      error = errorText(e)
    }
  })

  async function save(toPdf: boolean) {
    busy = true
    error = ''
    try {
      const s = await api.deliverySave({
        customer_code: customer.code,
        date,
        due_date: dueDate,
        lines,
      })
      onSaved(s, toPdf)
    } catch (e) {
      error = errorText(e)
      busy = false
    }
  }
</script>

<main>
  <div class="columns">
    <section class="stack">
      <div class="card head">
        <div class="to">{customer.name} {customer.honorific}</div>
        <div>日付：{jpDate(date)}</div>
        {#if dueDate}<div>納品期日：{jpDate(dueDate)}</div>{/if}
      </div>
      <div class="stack list">
        {#each lines as l, i (i)}
          <div class="card line">
            {#if l.kind === 'memo'}
              <div>メモ：{l.name}</div>
            {:else}
              <div class="name">{l.name}{#if l.note}<span class="note">（{l.note}）</span>{/if}</div>
              <div class="amount">
                {l.quantity}{l.unit} × {yen(l.price)}円 ＝ <strong>{yen(lineAmount(l))}円</strong>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    </section>

    <section class="stack">
      {#if totals}
        <div class="card sums">
          <div class="sum"><span>税抜合計</span><span class="money">{yen(totals.subtotal)} 円</span></div>
          <div class="sum"><span>消費税（{totals.tax_rate}%）</span><span class="money">{yen(totals.tax)} 円</span></div>
          <div class="sum total"><span>合計</span><span class="grand">{yen(totals.total)} 円</span></div>
        </div>
      {/if}
      {#if error}<p class="msg-error">{error}</p>{/if}
      <button class="btn big primary" disabled={busy || !totals} onclick={() => save(false)}>
        保存して印刷する
      </button>
      <button class="btn big" disabled={busy || !totals} onclick={() => save(true)}>
        保存して画面で見る（PDF）
      </button>
      <p class="hint">間違いがあれば、左上の「もどる」で直せます。</p>
    </section>
  </div>
</main>

<style>
  main {
    padding: 20px 32px 40px;
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr);
    gap: 36px;
    align-items: start;
  }
  .head .to {
    font-size: 36px;
    font-weight: 700;
  }
  .list {
    gap: 12px;
    max-height: calc(100vh - 400px);
    overflow-y: auto;
    padding-right: 8px;
  }
  .line {
    padding: 14px 22px;
  }
  .line .name {
    font-weight: 700;
  }
  .note {
    font-weight: 400;
  }
  .sums {
    display: flex;
    flex-direction: column;
    gap: 12px;
    background: var(--card-strong);
  }
  .sum {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 16px;
    font-size: 28px;
  }
  .total {
    margin-top: 8px;
    font-weight: 700;
  }
  .grand {
    font-size: 56px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .hint {
    margin: 0;
  }
</style>
