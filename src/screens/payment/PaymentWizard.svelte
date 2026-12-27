<script lang="ts">
  // 入金を記録する（要件 1-3）。得意先 → 合計請求書 → 入金日と金額 の 3 段。振込のみ・分割なし
  import { onMount } from 'svelte'
  import { api, errorText, type Invoice, type Recorded, type UnpaidCustomer } from '../../lib/api'
  import { jpDate, today, yen } from '../../lib/format'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import Keypad from '../../lib/ui/Keypad.svelte'
  import Calendar from '../../lib/ui/Calendar.svelte'
  import Confirm from '../../lib/ui/Confirm.svelte'

  let { onHome }: { onHome: () => void } = $props()

  const TOTAL = 3
  const titles = ['得意先を選ぶ', '合計請求書を選ぶ', '入金日と金額']
  let step = $state(1)
  let customers = $state<UnpaidCustomer[] | null>(null)
  let customer = $state<UnpaidCustomer | null>(null)
  let invoices = $state<Invoice[] | null>(null)
  let invoice = $state<Invoice | null>(null)

  let date = $state(today())
  let amountText = $state('')
  let feeText = $state('')
  let hasFee = $state(false)
  /** 右側に出す入力：手数料・金額・日付 */
  let editing = $state<'fee' | 'amount' | 'date' | null>(null)
  let amountEdited = $state(false)
  let askMismatch = $state(false)
  let error = $state('')
  let busy = $state(false)
  let done = $state<Recorded | null>(null)
  let askUndo = $state(false)
  let undone = $state(false)

  let fee = $derived(hasFee ? Number(feeText || '0') : 0)
  let amount = $derived(Number(amountText || '0'))
  let diff = $derived(invoice ? amount + fee - invoice.total : 0)

  async function loadCustomers() {
    customers = (await api.unpaidSummary()).customers
  }
  onMount(loadCustomers)

  async function pickCustomer(c: UnpaidCustomer) {
    customer = c
    invoices = null
    step = 2
    invoices = await api.unpaidInvoices(c.customer_code)
  }

  function pickInvoice(inv: Invoice) {
    invoice = inv
    date = today()
    hasFee = false
    feeText = ''
    amountEdited = false
    amountText = String(inv.total)
    editing = null
    error = ''
    step = 3
  }

  // 金額を自分で変えていなければ、手数料を引いた額を自動で入れる
  $effect(() => {
    if (invoice && !amountEdited) amountText = String(Math.max(0, invoice.total - fee))
  })

  function toggleFee() {
    hasFee = !hasFee
    if (hasFee) editing = 'fee'
    else {
      feeText = ''
      if (editing === 'fee') editing = null
    }
  }

  function register() {
    if (diff !== 0) askMismatch = true
    else save()
  }

  async function save() {
    if (!invoice || busy) return
    askMismatch = false
    busy = true
    error = ''
    try {
      done = await api.paymentRecord(invoice.id, date, amount, fee)
    } catch (e) {
      error = errorText(e)
    } finally {
      busy = false
    }
  }

  async function undo() {
    if (!done) return
    askUndo = false
    try {
      await api.paymentCancel(done.id)
      undone = true
    } catch (e) {
      error = errorText(e)
    }
  }

  function again() {
    step = 1
    customer = null
    invoice = null
    invoices = null
    done = null
    undone = false
    error = ''
    customers = null
    loadCustomers()
  }

  function back() {
    if (step === 1) onHome()
    else {
      editing = null
      step -= 1
    }
  }

  function invoiceTitle(inv: Invoice): string {
    return inv.kind === 'opening'
      ? `開始残高（${jpDate(inv.closing_date, false)} 時点）`
      : `${jpDate(inv.closing_date, false)}締め`
  }
</script>

{#if done && invoice}
  <ScreenHeader title={undone ? '入金を取り消しました' : '入金済みにしました'} />
  <main class="done stack">
    <div class="card result">
      {#if undone}
        <div>入金 {done.number} を取り消しました。{invoiceTitle(invoice)}の請求は「未入金」にもどりました。</div>
      {:else}
        <div class="ok">入金済みにしました（{done.number}）</div>
        <div>{invoice.customer_name} {invoice.honorific}　{invoiceTitle(invoice)}</div>
        <div>入金日 {jpDate(date)}　振り込まれた額 <strong>{yen(amount)} 円</strong>{#if fee > 0}　手数料 {yen(fee)} 円{/if}</div>
      {/if}
    </div>
    {#if error}<p class="msg-error">{error}</p>{/if}
    <div class="row2">
      {#if !undone}
        <button class="btn big" onclick={() => (askUndo = true)}>まちがえたので取り消す</button>
      {:else}
        <span></span>
      {/if}
      <button class="btn big primary" onclick={again}>続けて入金を記録する</button>
    </div>
    <button class="btn big" onclick={onHome}>ホームにもどる</button>
  </main>
{:else}
  <ScreenHeader
    title={titles[step - 1]}
    onBack={back}
    backLabel={step === 1 ? 'ホームにもどる' : 'もどる'}
    step={{ current: step, total: TOTAL }}
  />
  {#if customer && step > 1}
    <div class="who">得意先：<strong>{customer.customer_name} {customer.honorific}</strong></div>
  {/if}

  <main class="fill">
    {#if step === 1}
      {#if customers === null}
        <p>読みこんでいます…</p>
      {:else if customers.length === 0}
        <div class="card empty">未入金の合計請求書はありません。</div>
      {:else}
        <p class="hint">未入金がある得意先です。</p>
        <div class="cards">
          {#each customers as c (c.customer_code)}
            <button class="pick" onclick={() => pickCustomer(c)}>
              <span class="body">
                <span class="name">{c.customer_name} {c.honorific}</span>
                <span class="meta">未入金 {c.count} 件</span>
              </span>
              <span class="amount">{yen(c.total)} 円</span>
            </button>
          {/each}
        </div>
      {/if}
    {:else if step === 2}
      {#if invoices === null}
        <p>読みこんでいます…</p>
      {:else}
        <p class="hint">入金があった合計請求書を押してください。</p>
        <div class="cards one">
          {#each invoices as inv (inv.id)}
            <button class="pick" onclick={() => pickInvoice(inv)}>
              <span class="body">
                <span class="name">{invoiceTitle(inv)}</span>
                <span class="meta">
                  {#if inv.kind === 'opening'}移行したときの未入金{:else}No. {inv.number}　納品書 {inv.note_count} 件{/if}
                </span>
              </span>
              <span class="amount">{yen(inv.total)} 円</span>
            </button>
          {/each}
        </div>
      {/if}
    {:else if step === 3 && invoice}
      <div class="columns">
        <section class="stack">
          <div class="stack fields">
          <div class="card bill">
            <div class="name">{invoiceTitle(invoice)}{#if invoice.number}　No. {invoice.number}{/if}</div>
            <div class="sum"><span>請求額</span><span class="money">{yen(invoice.total)} 円</span></div>
          </div>

          <div class="card field">
            <div class="label">入金日</div>
            <div class="value">{jpDate(date)}</div>
            <button class="btn" onclick={() => (editing = editing === 'date' ? null : 'date')}>日付を変える</button>
          </div>

          <button class="btn" class:primary={hasFee} aria-pressed={hasFee} onclick={toggleFee}>
            {hasFee ? '✔ 振込手数料が引かれていた' : '振込手数料が引かれていた'}
          </button>
          {#if hasFee}
            <div class="card field">
              <div class="label">振込手数料</div>
              <div class="value">{yen(fee)} 円</div>
              <button class="btn" onclick={() => (editing = 'fee')}>手数料を入れる</button>
            </div>
          {/if}

          <div class="card field strong">
            <div class="label">振り込まれた額</div>
            <div class="value big">{yen(amount)} 円</div>
            <button
              class="btn"
              onclick={() => {
                editing = 'amount'
                amountEdited = true
              }}>金額を変える</button
            >
          </div>
          </div>
          {#if diff !== 0}
            <p class="msg-error">請求額より {yen(Math.abs(diff))} 円 {diff < 0 ? '少ない' : '多い'}です。</p>
          {/if}
          {#if error}<p class="msg-error">{error}</p>{/if}
          <button class="btn big primary" disabled={busy} onclick={register}>登録する（入金済みにする）</button>
        </section>

        <section>
          {#if editing === 'date'}
            <Calendar
              value={date}
              onPick={(d) => {
                date = d
                editing = null
              }}
            />
          {:else if editing === 'fee'}
            <Keypad bind:value={feeText} label="引かれていた振込手数料" unit="円" maxLength={5} onEnter={() => (editing = null)} />
          {:else if editing === 'amount'}
            <Keypad
              bind:value={amountText}
              label="振り込まれた額"
              unit="円"
              onEnter={() => (editing = null)}
            />
          {:else}
            <div class="card help">
              <p>金額は請求額が入っています。</p>
              <p>振込手数料が引かれていたときは、左の「振込手数料が引かれていた」を押して手数料を入れてください。振り込まれた額は自動で計算します。</p>
            </div>
          {/if}
        </section>
      </div>
    {/if}
  </main>
{/if}

{#if askMismatch && invoice}
  <Confirm
    question="請求額と合っていませんが、入金済みにしますか？"
    yesLabel="入金済みにする"
    noLabel="やめる（直す）"
    danger={false}
    onYes={save}
    onNo={() => (askMismatch = false)}
  >
    <div>請求額 {yen(invoice.total)} 円</div>
    <div>振り込まれた額 {yen(amount)} 円{#if fee > 0}＋ 手数料 {yen(fee)} 円{/if}</div>
    <div>{yen(Math.abs(diff))} 円 {diff < 0 ? '少ない' : '多い'}</div>
  </Confirm>
{/if}

{#if askUndo && done && invoice}
  <Confirm question="この入金を取り消しますか？" yesLabel="取り消す" onYes={undo} onNo={() => (askUndo = false)}>
    <div>{done.number}　{invoice.customer_name}　{invoiceTitle(invoice)}</div>
    <div>{jpDate(date)}　{yen(amount)} 円</div>
    <div class="sub">その請求は「未入金」にもどります。</div>
  </Confirm>
{/if}

<style>
  .who {
    padding: var(--who-y) var(--pad-x);
    font-size: 26px;
  }
  .hint {
    margin: 0;
  }
  .empty {
    max-width: 1100px;
    font-size: 30px;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
    align-content: start;
    grid-auto-rows: max-content;
    flex: 0 1 auto;
    min-height: 120px;
    overflow-y: auto;
    padding-right: 8px;
  }
  .cards.one {
    grid-template-columns: minmax(0, 1100px);
  }
  .pick {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 20px;
    min-height: 96px;
    padding: var(--card-y) 28px;
    border: none;
    border-radius: var(--radius);
    background: var(--card);
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .pick:active {
    background: var(--card-strong);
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
    font-size: 24px;
  }
  .amount {
    font-size: 36px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 36px;
  }
  /* 「登録する」はいつも下に見えている。上の欄だけが動く */
  .fields {
    gap: var(--gap-s);
    min-height: 0;
    overflow-y: auto;
  }
  .fields > * {
    flex-shrink: 0;
  }
  .bill {
    display: flex;
    flex-direction: column;
    gap: 0;
    padding-block: var(--field-y);
    background: var(--card-strong);
  }
  .sum {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    font-size: 28px;
  }
  .field {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 0 20px;
    padding: var(--field-y) 24px;
    line-height: 1.3;
  }
  .field .label {
    grid-column: 1;
    margin: 0;
  }
  .field .value {
    white-space: nowrap;
    grid-column: 1;
    font-size: 32px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .field .value.big {
    font-size: var(--fs-grand);
    line-height: 1.15;
  }
  .field .btn {
    grid-column: 2;
    grid-row: 1 / span 2;
    padding-inline: 16px;
    white-space: nowrap;
    background: #fff;
  }
  .field.strong {
    background: var(--card-strong);
  }
  .help p {
    margin: 0 0 12px;
  }
  .msg-error {
    margin: 0;
    line-height: 1.2;
    font-size: 28px;
    font-weight: 700;
  }
  .done {
    --w: 1100px;
  }
  .result {
    display: flex;
    flex-direction: column;
    gap: 10px;
    font-size: 28px;
  }
  .result .ok {
    color: var(--ok);
    font-size: 36px;
    font-weight: 700;
  }
  .row2 {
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
