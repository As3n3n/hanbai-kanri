<script lang="ts">
  // 見積書をつくる（要件 1-4）。見積先 → 日付・納品期日・有効期限 → 商品 → 備考 → 確認・印刷 の 5 段
  //  売上・請求には入らない。editId を渡すと、その見積書を直す（番号はそのまま）
  import { onMount } from 'svelte'
  import { api, errorText, type Customer, type EstimateDraft, type Line, type Saved } from '../../lib/api'
  import { jpDate, today } from '../../lib/format'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import Confirm from '../../lib/ui/Confirm.svelte'
  import StepCustomer from '../delivery/StepCustomer.svelte'
  import StepDate from '../delivery/StepDate.svelte'
  import StepItems from '../delivery/StepItems.svelte'
  import StepConfirm from '../delivery/StepConfirm.svelte'
  import Done from '../delivery/Done.svelte'

  let {
    onHome,
    editId = null,
    homeLabel = 'ホームにもどる',
  }: { onHome: () => void; editId?: number | null; homeLabel?: string } = $props()

  const TOTAL = 5
  const titles = ['見積先を選ぶ', '日付を決める', '商品を入れる', '備考', '確認して印刷']
  let step = $state(1)
  /** 台帳の得意先。手で書いた名前のときは code が空 */
  let customer = $state<Customer | null>(null)
  let date = $state(today())
  let dueDate = $state<string | null>(null)
  let validUntil = $state<string | null>(null)
  let note = $state('')
  let lines = $state<Line[]>([])
  let saved = $state<(Saved & { toPdf: boolean }) | null>(null)
  let askLeave = $state(false)
  let editing = $state<{ id: number; number: string } | null>(null)
  let loadError = $state('')

  function blankCustomer(name: string, honorific = '様'): Customer {
    return {
      code: '',
      name,
      honorific,
      kana: '',
      dept: '',
      person: '',
      postal: '',
      address1: '',
      address2: '',
      tel: '',
      fax: '',
      email: '',
      closing_day: 20,
      memo: '',
      favorite_order: null,
    }
  }

  onMount(async () => {
    if (editId === null) return
    try {
      const e = await api.estimateLoad(editId)
      customer = (e.customer_code ? await api.customerGet(e.customer_code) : null) ?? {
        ...blankCustomer(e.customer_name, e.honorific),
        code: e.customer_code,
      }
      date = e.date
      dueDate = e.due_date
      validUntil = e.valid_until
      note = e.note
      lines = e.lines
      editing = { id: e.id, number: e.number }
      step = 3
    } catch (e) {
      loadError = errorText(e)
    }
  })

  function save() {
    if (!customer) return Promise.reject('見積先を選んでください')
    const draft: EstimateDraft = {
      customer_code: customer.code,
      customer_name: customer.name,
      honorific: customer.honorific,
      date,
      due_date: dueDate,
      valid_until: validUntil,
      note,
      lines,
    }
    return editing ? api.estimateUpdate(editing.id, draft) : api.estimateSave(draft)
  }

  let extra = $derived([
    ...(validUntil ? [{ label: '有効期限', value: jpDate(validUntil) }] : []),
    ...(note.trim() ? [{ label: '備考', value: note.trim() }] : []),
  ])

  function back() {
    if (step === 1) leave()
    else step -= 1
  }

  function leave() {
    if (lines.length > 0) askLeave = true
    else onHome()
  }

  function reset() {
    editing = null
    step = 1
    customer = null
    date = today()
    dueDate = null
    validUntil = null
    note = ''
    lines = []
    saved = null
  }
</script>

{#if saved}
  <ScreenHeader title={editing ? '見積書を直しました' : '見積書をつくりました'} />
  <Done
    {saved}
    what="見積書"
    print={(id, toPdf) => api.estimatePrint(id, toPdf)}
    onAgain={reset}
    {onHome}
    {homeLabel}
  />
{:else if loadError}
  <ScreenHeader title="見積書を直す" onBack={onHome} backLabel={homeLabel} />
  <p class="msg-error load">{loadError}</p>
{:else}
  <ScreenHeader
    title={editing ? `${editing.number} を直す：${titles[step - 1]}` : titles[step - 1]}
    onBack={back}
    backLabel={step === 1 ? homeLabel : 'もどる'}
    step={{ current: step, total: TOTAL }}
  />
  {#if customer && step > 1}
    <div class="who">
      <span>見積先：<strong>{customer.name} {customer.honorific}</strong></span>
      {#if step > 3}<span>商品 {lines.length} 行</span>{/if}
    </div>
  {/if}

  {#if step === 1}
    <StepCustomer
      lead="どこへの見積書ですか？"
      onPick={(c) => {
        customer = c
        step = 2
      }}
      onFreeName={(name) => {
        customer = blankCustomer(name)
        step = 2
      }}
    />
  {:else if step === 2}
    <StepDate bind:date bind:dueDate bind:validUntil withValidUntil what="見積書" onNext={() => (step = 3)} />
  {:else if step === 3 && customer}
    <StepItems {customer} {date} bind:lines onNext={() => (step = 4)} nextLabel="次へ（備考）" />
  {:else if step === 4}
    <main class="memo stack">
      <label>
        <span class="label">備考（見積書の下に出ます。なければ空のまま）</span>
        <textarea class="input area" bind:value={note} rows="4" placeholder="例：色・柄はご相談のうえ決めます"></textarea>
      </label>
      {#if customer && !customer.code}
        <div class="card hon">
          <span class="label">敬称</span>
          {#each ['様', '御中'] as h (h)}
            <button class="btn" class:primary={customer.honorific === h} aria-pressed={customer.honorific === h} onclick={() => customer && (customer.honorific = h)}>{h}</button>
          {/each}
        </div>
      {/if}
      <button class="btn big primary" onclick={() => (step = 5)}>次へ（確認）</button>
    </main>
  {:else if step === 5 && customer}
    <StepConfirm
      to={`${customer.name} ${customer.honorific}`}
      {date}
      {dueDate}
      {lines}
      {extra}
      {save}
      onSaved={(s, toPdf) => (saved = { ...s, toPdf })}
    />
  {/if}
{/if}

{#if askLeave}
  <Confirm
    question={editing ? '直したところを保存しないで、もどりますか？' : 'つくりかけの見積書を消して、もどりますか？'}
    yesLabel={editing ? '保存しないでもどる' : '消してもどる'}
    noLabel="つづける"
    onYes={onHome}
    onNo={() => (askLeave = false)}
  >
    {#if editing}
      {editing.number}（{customer?.name ?? ''}）はもとのままです
    {:else}
      {customer?.name ?? ''} の見積書（商品 {lines.length} 行）は保存されません
    {/if}
  </Confirm>
{/if}

<style>
  .load {
    padding: 32px;
  }
  .who {
    display: flex;
    gap: 40px;
    padding: 12px 32px;
    font-size: 26px;
  }
  .memo {
    max-width: 1100px;
    margin: 0 auto;
    padding: 24px 32px 48px;
  }
  .area {
    min-height: 200px;
    resize: vertical;
    font: inherit;
  }
  .hon {
    display: flex;
    align-items: center;
    gap: 20px;
  }
  .hon .btn {
    min-width: 160px;
  }
</style>
