<script lang="ts">
  // 売上明細を見る（要件 1-5）。得意先（全部も可）→ 期間 → 日付ごとの納品書と合計（特大）
  //  「商品から探す」：この商品をいつ、どこに、いくつ出したか
  import { api, errorText, type Product, type ProductRow, type Range, type SalesReport, type UnpaidSummary } from '../../lib/api'
  import { jpDate, yen } from '../../lib/format'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import PeriodPicker from '../../lib/ui/PeriodPicker.svelte'
  import StepCustomer from '../delivery/StepCustomer.svelte'
  import ProductPicker from '../delivery/ProductPicker.svelte'

  let { onHome }: { onHome: () => void } = $props()

  type Mode = 'customer' | 'product'
  let mode = $state<Mode>('customer')
  let step = $state(1)
  /** 得意先（null は全部の得意先） */
  let who = $state<{ code: string | null; name: string }>({ code: null, name: '全部の得意先' })
  let product = $state<Product | null>(null)
  let range = $state<Range | null>(null)
  let rangeLabel = $state('')
  let report = $state<SalesReport | null>(null)
  let rows = $state<ProductRow[] | null>(null)
  let unpaid = $state<UnpaidSummary | null>(null)
  let error = $state('')
  let status = $state<{ busy: boolean; text: string } | null>(null)

  const titles = {
    customer: ['得意先を選ぶ', '期間を選ぶ', '売上明細'],
    product: ['商品を選ぶ', '期間を選ぶ', '商品から探す'],
  }

  let unpaidHere = $derived.by(() => {
    if (!unpaid) return null
    if (who.code === null) return { count: unpaid.count, total: unpaid.total }
    const c = unpaid.customers.find((c) => c.customer_code === who.code)
    return { count: c?.count ?? 0, total: c?.total ?? 0 }
  })
  let qtyTotal = $derived((rows ?? []).reduce((s, r) => s + r.quantity, 0))
  let amountTotal = $derived((rows ?? []).reduce((s, r) => s + r.amount, 0))

  async function show(r: Range, label: string) {
    range = r
    rangeLabel = label
    report = null
    rows = null
    error = ''
    status = null
    step = 3
    try {
      if (mode === 'customer') {
        ;[report, unpaid] = await Promise.all([api.salesReport(who.code, r.from, r.to), api.unpaidSummary()])
      } else if (product) {
        rows = await api.productHistory(product.code, r.from, r.to)
      }
    } catch (e) {
      error = errorText(e)
    }
  }

  async function print(toPdf: boolean) {
    if (!range) return
    status = { busy: true, text: toPdf ? 'PDF をつくっています…' : '印刷しています…' }
    try {
      await api.salesPrint(who.code, range.from, range.to, toPdf)
      status = { busy: false, text: toPdf ? 'PDF を開きました' : '印刷しました' }
    } catch (e) {
      status = { busy: false, text: errorText(e) }
    }
  }

  function back() {
    if (step === 1) {
      if (mode === 'product') mode = 'customer'
      else onHome()
    } else step -= 1
  }

  /** 日付ごとにまとめる */
  let byDate = $derived.by(() => {
    const groups: { date: string; notes: SalesReport['notes'] }[] = []
    for (const n of report?.notes ?? []) {
      const g = groups.at(-1)
      if (g && g.date === n.date) g.notes.push(n)
      else groups.push({ date: n.date, notes: [n] })
    }
    return groups
  })
</script>

<ScreenHeader
  title={titles[mode][step - 1]}
  onBack={back}
  backLabel={step === 1 && mode === 'customer' ? 'ホームにもどる' : 'もどる'}
  step={{ current: step, total: 3 }}
/>
{#if step > 1}
  <div class="who">
    {#if mode === 'customer'}<span>得意先：<strong>{who.name}</strong></span>{:else if product}<span>商品：<strong>{product.code}　{product.name}</strong></span>{/if}
    {#if step > 2}<span>期間：<strong>{rangeLabel}</strong></span>{/if}
  </div>
{/if}

{#if step === 1 && mode === 'customer'}
  <div class="tools">
    <button class="btn big" onclick={() => (mode = 'product')}>商品から探す（いつ、どこに、いくつ出したか）</button>
  </div>
  <StepCustomer
    lead="どの得意先の売上を見ますか？"
    onPick={(c) => {
      who = { code: c.code, name: c.name }
      step = 2
    }}
    onAll={() => {
      who = { code: null, name: '全部の得意先' }
      step = 2
    }}
  />
{:else if step === 1 && mode === 'product'}
  <main>
    <ProductPicker
      customerCode=""
      onPick={(p) => {
        product = p
        step = 2
      }}
      onCancel={() => (mode = 'customer')}
    />
  </main>
{:else if step === 2}
  <PeriodPicker onPick={show} />
{:else}
  <main class="fill">
    {#if error}<p class="msg-error">{error}</p>{/if}
    {#if mode === 'customer'}
      {#if !report}
        {#if !error}<p>読みこんでいます…</p>{/if}
      {:else}
        <div class="summary">
          <div class="card big-total">
            <div class="label">期間の合計（税込）</div>
            <div class="grand">{yen(report.total)} 円</div>
            <div class="sub">納品書 {report.count} 件　税抜 {yen(report.subtotal)} 円　消費税 {yen(report.tax)} 円</div>
          </div>
          <div class="side stack">
            {#if unpaidHere}
              <div class="card unpaid">
                <div class="label">未入金（いま）</div>
                <div class="money">{unpaidHere.count}件　{yen(unpaidHere.total)} 円</div>
              </div>
            {/if}
            <div class="row2">
              <button class="btn" disabled={status?.busy || report.count === 0} onclick={() => print(false)}>印刷する</button>
              <button class="btn" disabled={status?.busy || report.count === 0} onclick={() => print(true)}>画面で見る（PDF）</button>
            </div>
            {#if status}<p class="status">{status.text}</p>{/if}
          </div>
        </div>
        <div class="list stack">
          {#each byDate as g (g.date)}
            <h2>{jpDate(g.date)}</h2>
            {#each g.notes as n (n.id)}
              <div class="card note">
                <div class="nh">
                  <span class="no">{n.number}</span>
                  {#if who.code === null}<span class="nm">{n.customer_name}</span>{/if}
                  <span class="st" class:paid={n.status === '入金済み'}>{n.status}</span>
                  <span class="tot">{yen(n.total)} 円</span>
                </div>
                {#each n.lines as l, i (i)}
                  {#if l.kind === 'memo'}
                    <div class="ln memo">{l.name}</div>
                  {:else}
                    <div class="ln">
                      <span class="ln-name">{l.name}{#if l.note}（{l.note}）{/if}</span>
                      <span>{l.quantity}{l.unit}</span>
                      <span>× {yen(l.price)}円</span>
                      <span class="ln-amt">{yen(l.quantity * l.price)}円</span>
                    </div>
                  {/if}
                {/each}
              </div>
            {/each}
          {:else}
            <div class="card">この期間の納品書はありません。</div>
          {/each}
        </div>
      {/if}
    {:else if rows === null}
      {#if !error}<p>読みこんでいます…</p>{/if}
    {:else}
      <div class="card big-total">
        <div class="label">この期間に出した数</div>
        <div class="grand">{yen(qtyTotal)} {product?.unit ?? ''}</div>
        <div class="sub">{rows.length} 回　金額 {yen(amountTotal)} 円（税抜）</div>
      </div>
      <div class="list stack">
        {#each rows as r, i (i)}
          <div class="card prow">
            <span class="d">{jpDate(r.date)}</span>
            <span class="nm">{r.customer_name}</span>
            <span class="q">{yen(r.quantity)} {r.unit}</span>
            <span class="a">{yen(r.amount)} 円</span>
            {#if r.note}<span class="pn">備考：{r.note}</span>{/if}
          </div>
        {:else}
          <div class="card">この期間には出していません。</div>
        {/each}
      </div>
    {/if}
  </main>
{/if}

<style>
  .who {
    display: flex;
    gap: 40px;
    padding: var(--who-y) var(--pad-x);
    font-size: 26px;
  }
  .tools {
    max-width: calc(1100px + 2 * var(--pad-x));
    width: 100%;
    flex-shrink: 0;
    margin: var(--pad-y) auto 0;
    padding: 0 var(--pad-x);
  }
  .tools .btn {
    width: 100%;
    background: var(--card);
  }
  .summary {
    display: grid;
    grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr);
    gap: 24px;
    align-items: stretch;
  }
  .big-total {
    background: var(--card-strong);
  }
  .grand {
    font-size: var(--fs-grand);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .row2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  .status {
    margin: 0;
    font-weight: 700;
  }
  .list {
    gap: var(--gap-s);
    flex: 1 1 0;
    min-height: 180px;
    overflow-y: auto;
    padding-right: 8px;
  }
  h2 {
    font-size: 30px;
    margin: 8px 0 0;
  }
  .note {
    padding: var(--card-y) 22px;
  }
  .nh {
    display: flex;
    align-items: baseline;
    gap: 24px;
    font-size: 26px;
    font-weight: 700;
    margin-bottom: 6px;
  }
  .st {
    font-size: 22px;
    padding: 2px 14px;
    border-radius: 999px;
    background: #fff;
  }
  .st.paid {
    color: var(--ok);
  }
  .tot {
    margin-left: auto;
    font-size: 32px;
    font-variant-numeric: tabular-nums;
  }
  .ln {
    display: grid;
    grid-template-columns: 1fr 140px 180px 200px;
    gap: 12px;
    padding: 4px 0;
    font-variant-numeric: tabular-nums;
  }
  .ln span:not(.ln-name) {
    text-align: right;
  }
  .ln-name {
    overflow-wrap: anywhere;
  }
  .ln-amt {
    font-weight: 700;
  }
  .memo {
    display: block;
  }
  .prow {
    display: grid;
    grid-template-columns: 300px 1fr 200px 220px;
    gap: 16px;
    align-items: baseline;
    padding: 14px 22px;
    font-size: 26px;
  }
  .prow .q,
  .prow .a {
    text-align: right;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .pn {
    grid-column: 1 / -1;
    font-size: 22px;
  }
</style>
