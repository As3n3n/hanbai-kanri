<script lang="ts">
  // 合計請求書をつくる（要件 1-2）。締め日 → 請求先を選ぶ → 確認して印刷 の 3 段
  import { onMount } from 'svelte'
  import { api, errorText, type Candidate, type CreatedInvoice, type Period } from '../../lib/api'
  import { jpDate, yen } from '../../lib/format'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import InvoiceDone from './InvoiceDone.svelte'

  let { onHome }: { onHome: () => void } = $props()

  const TOTAL = 3
  const titles = ['締め日を決める', '請求先を選ぶ', '確認して印刷']
  let step = $state(1)
  let period = $state<Period | null>(null)
  let candidates = $state<Candidate[] | null>(null)
  let selected = $state<Record<string, boolean>>({})
  let error = $state('')
  let busy = $state(false)
  let created = $state<{ list: CreatedInvoice[]; toPdf: boolean } | null>(null)

  let chosen = $derived((candidates ?? []).filter((c) => selected[c.customer_code]))
  let grand = $derived(chosen.reduce((s, c) => s + c.total, 0))

  onMount(async () => {
    period = await api.closingPeriod(null, 0)
  })

  async function shift(n: number) {
    if (!period) return
    period = await api.closingPeriod(period.closing_date, n)
  }

  async function toCustomers() {
    if (!period) return
    error = ''
    candidates = null
    step = 2
    try {
      candidates = await api.closingCandidates(period.closing_date)
      // 初期値は全部選択
      selected = Object.fromEntries(candidates.map((c) => [c.customer_code, true]))
    } catch (e) {
      error = errorText(e)
    }
  }

  function setAll(on: boolean) {
    selected = Object.fromEntries((candidates ?? []).map((c) => [c.customer_code, on]))
  }

  async function create(toPdf: boolean) {
    if (!period || busy) return
    busy = true
    error = ''
    try {
      const list = await api.closingCreate(
        period.closing_date,
        chosen.map((c) => c.customer_code),
      )
      created = { list, toPdf }
    } catch (e) {
      error = errorText(e)
    } finally {
      busy = false
    }
  }

  function back() {
    if (step === 1) onHome()
    else step -= 1
  }

  /** 取り消したあとは、請求先を選ぶ画面にもどる */
  function afterCancel() {
    created = null
    toCustomers()
  }
</script>

{#if created && period}
  <ScreenHeader title="合計請求書をつくりました" />
  <InvoiceDone
    list={created.list}
    toPdf={created.toPdf}
    closingDate={period.closing_date}
    onCancelled={afterCancel}
    {onHome}
  />
{:else}
  <ScreenHeader
    title={titles[step - 1]}
    onBack={back}
    backLabel={step === 1 ? 'ホームにもどる' : 'もどる'}
    step={{ current: step, total: TOTAL }}
  />
  {#if period && step > 1}
    <div class="who">締め日：<strong>{jpDate(period.closing_date)}</strong></div>
  {/if}

  <main class:fill={step > 1}>
    {#if step === 1}
      {#if period}
        <div class="period stack">
          <div class="card closing">
            <div class="label">締め日</div>
            <div class="date">{jpDate(period.closing_date)} 締め</div>
            <div class="range">
              対象：{jpDate(period.from, false)} 〜 {jpDate(period.to, false)} の納品書
            </div>
            <div class="sub">（前回「今回は出さない」にした分も、いっしょに入ります）</div>
          </div>
          <div class="row2">
            <button class="btn big" onclick={() => shift(-1)}>← 1か月前の締め日</button>
            <button class="btn big" disabled={period.is_latest} onclick={() => shift(1)}>1か月あとの締め日 →</button>
          </div>
          <button class="btn big primary" onclick={toCustomers}>この締め日で次へ（請求先を選ぶ）</button>
        </div>
      {/if}
    {:else if step === 2}
      {#if error}<p class="msg-error">{error}</p>{/if}
      {#if candidates === null}
        {#if !error}<p>読みこんでいます…</p>{/if}
      {:else if candidates.length === 0}
        <div class="card empty stack">
          <div>この締め日までの、まだ請求していない納品書はありません。</div>
          <button class="btn big" onclick={() => (step = 1)}>締め日を選びなおす</button>
        </div>
      {:else}
        <div class="toolbar">
          <div class="count">
            <strong>{chosen.length}</strong> / {candidates.length} 軒を出します
          </div>
          <button class="btn" onclick={() => setAll(true)}>全部えらぶ</button>
          <button class="btn" onclick={() => setAll(false)}>全部はずす</button>
        </div>
        <p class="hint">カードを押すと「出す」「出さない」が切りかわります。出さない分は次の締めに回ります。</p>
        <div class="cards">
          {#each candidates as c (c.customer_code)}
            {@const on = !!selected[c.customer_code]}
            <button
              class="pick"
              class:on
              aria-pressed={on}
              onclick={() => (selected[c.customer_code] = !on)}
            >
              <span class="check">
                <span class="box">{on ? '✔' : ''}</span>
                <span class="state">{on ? '出す' : '出さない'}</span>
              </span>
              <span class="body">
                <span class="name">{c.customer_name} {c.honorific}</span>
                <span class="meta">納品書 {c.count} 件</span>
                {#if c.has_earlier}<span class="meta">前回までの分も入っています</span>{/if}
              </span>
              <span class="amount">{yen(c.total)} 円</span>
            </button>
          {/each}
        </div>
        <button class="btn big primary next" disabled={chosen.length === 0} onclick={() => (step = 3)}>
          次へ（確認）
        </button>
      {/if}
    {:else if step === 3}
      <div class="columns">
        <section class="stack list">
          {#each chosen as c (c.customer_code)}
            <div class="card confirm">
              <div class="name">{c.customer_name} {c.honorific}</div>
              <div class="nums">
                <span>納品書 {c.count} 件</span>
                <span>税抜 {yen(c.subtotal)} 円</span>
                <span>消費税 {yen(c.tax)} 円</span>
              </div>
              <div class="bill">請求額 <strong>{yen(c.total)} 円</strong></div>
            </div>
          {/each}
        </section>
        <section class="stack">
          <div class="card sums">
            <div class="sum"><span>合計請求書</span><span class="money">{chosen.length} 枚</span></div>
            <div class="sum total"><span>請求額の合計</span><span class="grand">{yen(grand)} 円</span></div>
          </div>
          {#if error}<p class="msg-error">{error}</p>{/if}
          <button class="btn big primary" disabled={busy} onclick={() => create(false)}>
            つくって印刷する
          </button>
          <button class="btn big" disabled={busy} onclick={() => create(true)}>
            つくって画面で見る（PDF）
          </button>
          <p class="hint">間違いがあれば、左上の「もどる」で直せます。</p>
        </section>
      </div>
    {/if}
  </main>
{/if}

<style>
  .who {
    padding: var(--who-y) var(--pad-x);
    font-size: 26px;
  }
  .period {
    max-width: 1100px;
    margin: 0 auto;
  }
  .closing {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: var(--card-y) 36px;
  }
  .closing .date {
    font-size: 56px;
    font-weight: 700;
  }
  .closing .range {
    font-size: 30px;
  }
  .sub {
    margin: 0;
  }
  .row2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
  .empty {
    max-width: 1100px;
    font-size: 30px;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 20px;
  }
  .toolbar .count {
    flex: 1;
    font-size: 30px;
  }
  .toolbar .count strong {
    font-size: 44px;
  }
  .toolbar .btn {
    min-width: 220px;
  }
  .hint {
    margin: 0;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-content: start;
    grid-auto-rows: max-content;
    gap: var(--gap-s);
    flex: 0 1 auto;
    min-height: 120px;
    overflow-y: auto;
    padding-right: 8px;
  }
  /* 選んでいるかは、色だけでなく ✔ と「出す／出さない」の文字でも示す */
  .pick {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: 20px;
    min-height: 104px;
    padding: var(--card-y) 24px;
    border: none;
    border-radius: var(--radius);
    background: var(--card);
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .pick.on {
    background: #dce8f6;
  }
  .check {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    min-width: 96px;
  }
  .box {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 64px;
    height: 64px;
    border-radius: 12px;
    background: #fff;
    font-size: 44px;
    font-weight: 700;
  }
  .on .box {
    background: var(--primary);
    color: var(--on-primary);
  }
  .state {
    font-size: 22px;
    font-weight: 700;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .name {
    font-size: 30px;
    font-weight: 700;
  }
  .meta {
    font-size: 22px;
  }
  .amount {
    font-size: 32px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .next {
    width: 100%;
    flex-shrink: 0;
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr);
    gap: 36px;
  }
  .list {
    gap: var(--gap-s);
    overflow-y: auto;
    padding-right: 8px;
  }
  .confirm {
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex-shrink: 0;
    padding: var(--card-y) 24px;
  }
  .nums {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 28px;
  }
  .bill {
    text-align: right;
    font-size: 26px;
  }
  .bill strong {
    font-size: 36px;
    font-variant-numeric: tabular-nums;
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
    font-size: var(--fs-grand);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
</style>
