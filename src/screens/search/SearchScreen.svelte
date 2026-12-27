<script lang="ts">
  // 前の伝票をさがす（要件 1-6）。種類 → 得意先 → 期間 → 一覧 → 開く（印刷しなおす・直す）
  //  請求済みの納品書を直すときは「先に締めを取り消す必要があります」と案内する
  import {
    api,
    errorText,
    type Estimate,
    type InvoiceDetail,
    type Note,
    type PastInvoice,
    type Range,
    type Slip,
    type SlipKind,
  } from '../../lib/api'
  import { jpDate, lineAmount, yen } from '../../lib/format'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import PeriodPicker from '../../lib/ui/PeriodPicker.svelte'
  import Confirm from '../../lib/ui/Confirm.svelte'
  import StepCustomer from '../delivery/StepCustomer.svelte'
  import DeliveryWizard from '../delivery/DeliveryWizard.svelte'
  import EstimateWizard from '../estimate/EstimateWizard.svelte'

  let { onHome }: { onHome: () => void } = $props()

  const KINDS: { key: SlipKind; label: string }[] = [
    { key: 'delivery', label: '納品書' },
    { key: 'estimate', label: '見積書' },
    { key: 'invoice', label: '合計請求書' },
    { key: 'payment', label: '入金' },
  ]
  const kindLabel = (k: Slip['kind']) => KINDS.find((x) => x.key === k.replace('past_', ''))?.label ?? ''
  const titles = ['伝票の種類を選ぶ', '得意先を選ぶ', '期間を選ぶ', '伝票を選ぶ']

  let step = $state(1)
  let kind = $state<SlipKind>('delivery')
  let who = $state<{ code: string | null; name: string }>({ code: null, name: '全部の得意先' })
  let range = $state<Range | null>(null)
  let rangeLabel = $state('')
  let slips = $state<Slip[] | null>(null)
  let error = $state('')

  /** 開いている伝票 */
  let open = $state<
    | { slip: Slip; note?: Note; estimate?: Estimate; invoice?: InvoiceDetail; past?: PastInvoice }
    | null
  >(null)
  let status = $state<{ busy: boolean; ok: boolean; text: string } | null>(null)
  let blocked = $state(false)
  let askDelete = $state(false)
  /** 直している伝票（納品書・見積書） */
  let editing = $state<{ kind: 'delivery' | 'estimate'; id: number } | null>(null)

  async function search() {
    if (!range) return
    slips = null
    error = ''
    try {
      slips = await api.slipsSearch(kind, who.code, range.from, range.to)
    } catch (e) {
      error = errorText(e)
    }
  }

  async function openSlip(s: Slip) {
    status = null
    blocked = false
    error = ''
    try {
      if (s.kind === 'delivery') open = { slip: s, note: await api.deliveryLoad(s.id) }
      else if (s.kind === 'estimate') open = { slip: s, estimate: await api.estimateLoad(s.id) }
      else if (s.kind === 'invoice') open = { slip: s, invoice: await api.invoiceLoad(s.id) }
      else if (s.kind === 'past_invoice') open = { slip: s, past: await api.pastInvoiceLoad(s.id) }
      else open = { slip: s }
    } catch (e) {
      error = errorText(e)
    }
  }

  /** 一覧の上に出す、この期間の合計（開始残高はその期間の売上ではないので入れない） */
  const SUM_LABELS: Record<SlipKind, string> = {
    delivery: '売上の合計（税込）',
    estimate: '見積の合計（税込）',
    invoice: '請求額の合計（税込）',
    payment: '入金の合計',
  }
  let counted = $derived((slips ?? []).filter((s) => !(s.kind === 'invoice' && s.number === '開始残高')))
  let periodTotal = $derived(counted.reduce((sum, s) => sum + s.total, 0))

  const canPrint = (s: Slip) => s.kind !== 'payment' && !s.kind.startsWith('past_') && !(s.kind === 'invoice' && s.number === '開始残高')

  async function print(toPdf: boolean) {
    if (!open) return
    const s = open.slip
    status = { busy: true, ok: false, text: toPdf ? 'PDF をつくっています…' : '印刷しています…' }
    try {
      if (s.kind === 'delivery') await api.deliveryPrint(s.id, toPdf)
      else if (s.kind === 'estimate') await api.estimatePrint(s.id, toPdf)
      else if (s.kind === 'invoice') await api.invoicePrint([s.id], toPdf)
      status = { busy: false, ok: true, text: toPdf ? 'PDF を開きました' : '印刷しました' }
    } catch (e) {
      status = { busy: false, ok: false, text: errorText(e) }
    }
  }

  function edit() {
    if (!open) return
    const s = open.slip
    if (s.kind === 'delivery' && !s.editable) {
      blocked = true
      return
    }
    if (s.kind === 'delivery' || s.kind === 'estimate') editing = { kind: s.kind, id: s.id }
  }

  async function remove() {
    if (!open) return
    const s = open.slip
    askDelete = false
    try {
      if (s.kind === 'delivery') await api.deliveryDelete(s.id)
      else if (s.kind === 'estimate') await api.estimateDelete(s.id)
      open = null
      await search()
    } catch (e) {
      status = { busy: false, ok: false, text: errorText(e) }
    }
  }

  async function afterEdit() {
    editing = null
    if (open) {
      const s = open.slip
      await search()
      const again = slips?.find((x) => x.kind === s.kind && x.id === s.id)
      if (again) await openSlip(again)
      else open = null
    }
  }

  function back() {
    if (open) open = null
    else if (step === 1) onHome()
    else step -= 1
  }
</script>

{#if editing?.kind === 'delivery'}
  <DeliveryWizard editId={editing.id} onHome={afterEdit} homeLabel="伝票さがしにもどる" />
{:else if editing?.kind === 'estimate'}
  <EstimateWizard editId={editing.id} onHome={afterEdit} homeLabel="伝票さがしにもどる" />
{:else}
  <ScreenHeader
    title={open ? `${kindLabel(open.slip.kind)} ${open.slip.number}` : titles[step - 1]}
    onBack={back}
    backLabel={open ? '一覧にもどる' : step === 1 ? 'ホームにもどる' : 'もどる'}
    step={open ? undefined : { current: step, total: 4 }}
  />
  {#if step > 1 && !open}
    <div class="who">
      <span>種類：<strong>{kindLabel(kind)}</strong></span>
      {#if step > 2}<span>得意先：<strong>{who.name}</strong></span>{/if}
      {#if step > 3}<span>期間：<strong>{rangeLabel}</strong></span>{/if}
    </div>
  {/if}

  {#if open}
    {@const s = open.slip}
    <main class="fill">
    <div class="columns">
      <section class="stack">
        <div class="card head">
          <div class="to">{s.customer_name}</div>
          <div>{s.kind.endsWith('invoice') ? '締め日' : '日付'}：{jpDate(s.date)}</div>
          {#if s.status}<div>状態：<strong>{s.status}</strong></div>{/if}
          {#if open.estimate?.valid_until}<div>有効期限：{jpDate(open.estimate.valid_until)}</div>{/if}
          {#if open.note?.due_date}<div>納品期日：{jpDate(open.note.due_date)}</div>{/if}
          {#if open.estimate?.due_date}<div>納品期日：{jpDate(open.estimate.due_date)}</div>{/if}
        </div>
        <div class="stack lines">
          {#each open.note?.lines ?? open.estimate?.lines ?? [] as l, i (i)}
            <div class="card line">
              {#if l.kind === 'memo'}
                <div>メモ：{l.name}</div>
              {:else}
                <div class="name">{l.name}{#if l.note}<span class="nt">（{l.note}）</span>{/if}</div>
                <div class="amount">{l.quantity}{l.unit} × {yen(l.price)}円 ＝ <strong>{yen(lineAmount(l))}円</strong></div>
              {/if}
            </div>
          {/each}
          {#each open.invoice?.notes ?? open.past?.notes ?? [] as n (n.number)}
            <div class="card line inv">
              <span>{jpDate(n.date)}</span><span>{n.number}</span><span class="r">税抜 {yen(n.subtotal)} 円</span>
            </div>
          {/each}
          {#if open.estimate?.note}
            <div class="card line">備考：{open.estimate.note}</div>
          {/if}
        </div>
      </section>
      <section class="stack">
        <div class="card sums">
          {#if open.note || open.estimate || open.invoice || open.past}
            {@const t = open.note ?? open.estimate ?? open.invoice?.invoice ?? open.past}
            {#if t}
              <div class="sum"><span>税抜合計</span><span class="money">{yen(t.subtotal)} 円</span></div>
              <div class="sum"><span>消費税</span><span class="money">{yen(t.tax)} 円</span></div>
              <div class="sum total"><span>合計</span><span class="grand">{yen(t.total)} 円</span></div>
            {/if}
            {#if open.past && open.past.billed !== open.past.total}
              <div class="sum"><span>前回の請求額</span><span class="money">{yen(open.past.prev_billed)} 円</span></div>
              <div class="sum"><span>入金（手数料を含む）</span><span class="money">{yen(open.past.received + open.past.fee)} 円</span></div>
              <div class="sum"><span>繰越</span><span class="money">{yen(open.past.carryover)} 円</span></div>
              <div class="sum total"><span>御請求額</span><span class="grand">{yen(open.past.billed)} 円</span></div>
            {/if}
          {:else}
            <div class="sum total"><span>{s.kind === 'past_payment' ? '受け取った額' : '振り込まれた額'}</span><span class="grand">{yen(s.total)} 円</span></div>
          {/if}
        </div>
        {#if canPrint(s)}
          <button class="btn big primary" disabled={status?.busy} onclick={() => print(false)}>印刷しなおす</button>
          <button class="btn big" disabled={status?.busy} onclick={() => print(true)}>画面で見る（PDF）</button>
        {/if}
        {#if (s.kind === 'delivery' || s.kind === 'estimate') && !open.note?.settled}
          <div class="row2">
            <button class="btn big" onclick={edit}>直す</button>
            {#if s.editable}
              <button class="btn big" onclick={() => (askDelete = true)}>この{kindLabel(s.kind)}を消す</button>
            {/if}
          </div>
        {/if}
        {#if blocked}
          <div class="card warn" {@attach (el) => el.scrollIntoView({ block: 'nearest' })}>
            この納品書は請求済み（合計請求書に入っています）です。<br />
            直すには、<strong>先に締めを取り消す必要があります</strong>。<br />
            管理者メニューの「締め・入金の取り消し」から取り消してください。
          </div>
        {/if}
        {#if open.note?.settled || s.kind.startsWith('past_')}
          <p class="hint">販売らくだから取り込んだ、前の記録です。見るだけで、直すことはできません。</p>
        {/if}
        {#if s.kind === 'invoice' || s.kind === 'payment'}
          <p class="hint">取り消すときは、管理者メニューの「締め・入金の取り消し」を使います。</p>
        {/if}
        {#if status}
          <p class={status.ok ? 'msg-ok' : status.busy ? '' : 'msg-error'}>{status.text}</p>
        {/if}
      </section>
    </div>
    </main>
  {:else if step === 1}
    <main class="kinds stack">
      <p class="lead">どの伝票をさがしますか？</p>
      {#each KINDS as k (k.key)}
        <button
          class="btn big"
          onclick={() => {
            kind = k.key
            step = 2
          }}>{k.label}</button
        >
      {/each}
    </main>
  {:else if step === 2}
    <StepCustomer
      lead="どの得意先の伝票ですか？"
      onPick={(c) => {
        who = { code: c.code, name: c.name }
        step = 3
      }}
      onAll={() => {
        who = { code: null, name: '全部の得意先' }
        step = 3
      }}
    />
  {:else if step === 3}
    <PeriodPicker
      onPick={(r, label) => {
        range = r
        rangeLabel = label
        step = 4
        search()
      }}
    />
  {:else}
    <main class="fill">
      {#if error}<p class="msg-error">{error}</p>{/if}
      {#if slips === null}
        {#if !error}<p>さがしています…</p>{/if}
      {:else}
        <div class="card period-sum">
          <span class="label">この期間の{SUM_LABELS[kind]}</span>
          <span class="period-total">{yen(periodTotal)} 円</span>
          <span class="period-count">{counted.length} 件</span>
        </div>
        <p class="hint">
          {slips.length} 件。押すと開きます（新しい順）。{#if counted.length < slips.length}開始残高は合計に入れていません。{/if}
        </p>
        <div class="list">
          {#each slips as s (s.kind + s.id)}
            <button class="pick" onclick={() => openSlip(s)}>
              <span class="d">{jpDate(s.date)}</span>
              <span class="body">
                <span class="nm">{s.customer_name}</span>
                <span class="meta">{s.number}{#if s.status}　{s.status}{/if}</span>
              </span>
              <span class="amount">{yen(s.total)} 円</span>
            </button>
          {:else}
            <div class="card">見つかりませんでした。</div>
          {/each}
        </div>
      {/if}
    </main>
  {/if}
{/if}

{#if askDelete && open}
  {@const s = open.slip}
  <Confirm question={`この${kindLabel(s.kind)}を消しますか？`} yesLabel="消す" onYes={remove} onNo={() => (askDelete = false)}>
    <div>{s.number}　{s.customer_name}</div>
    <div>{jpDate(s.date)}　{yen(s.total)} 円</div>
    <div class="sub">番号 {s.number} はもう使いません（欠番になります）。</div>
  </Confirm>
{/if}

<style>
  .who {
    display: flex;
    gap: 40px;
    padding: var(--who-y) var(--pad-x);
    font-size: 26px;
  }
  .kinds {
    --w: 1000px;
  }
  .lead {
    font-size: 30px;
    margin: 0;
  }
  .hint {
    margin: 0;
  }
  .period-sum {
    display: flex;
    align-items: baseline;
    gap: 32px;
    background: var(--card-strong);
  }
  .period-sum .label {
    font-size: 28px;
    font-weight: 700;
  }
  .period-total {
    margin-left: auto;
    font-size: var(--fs-grand);
    line-height: 1.2;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .period-count {
    font-size: 28px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: var(--gap-s);
    flex: 0 1 auto;
    min-height: 120px;
    overflow-y: auto;
    padding-right: 8px;
  }
  .pick {
    display: grid;
    grid-template-columns: 340px 1fr auto;
    align-items: center;
    gap: 20px;
    flex-shrink: 0;
    min-height: 84px;
    padding: 8px 28px;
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
  .d {
    font-size: 26px;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .nm {
    font-size: 28px;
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
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr);
    gap: 36px;
  }
  .head .to {
    font-size: var(--fs-title);
    font-weight: 700;
  }
  .lines {
    gap: var(--gap-s);
    flex: 0 1 auto;
    min-height: 100px;
    overflow-y: auto;
    padding-right: 8px;
  }
  .line {
    flex-shrink: 0;
    padding: var(--card-y) 22px;
  }
  .line .name {
    font-weight: 700;
  }
  .nt {
    font-weight: 400;
  }
  .inv {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr;
    font-variant-numeric: tabular-nums;
  }
  .r {
    text-align: right;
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
    font-weight: 700;
  }
  .grand {
    font-size: var(--fs-grand);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .row2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
  .warn {
    background: #fbe9e7;
    color: var(--danger);
    font-weight: 700;
    line-height: 1.6;
  }
  .sub {
    font-size: 24px;
    font-weight: 400;
    margin-top: 12px;
  }
</style>
