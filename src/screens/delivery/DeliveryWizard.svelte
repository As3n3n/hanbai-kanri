<script lang="ts">
  // 納品書をつくる（要件 1-1）。得意先 → 日付 → 商品 → 送料 → 確認・印刷 の 5 段
  //  editId を渡すと、その納品書を直す（番号はそのまま。商品の段から始める）
  import { onMount } from 'svelte'
  import { api, errorText, type Customer, type Line, type Saved } from '../../lib/api'
  import { today } from '../../lib/format'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import Confirm from '../../lib/ui/Confirm.svelte'
  import StepCustomer from './StepCustomer.svelte'
  import StepDate from './StepDate.svelte'
  import StepItems from './StepItems.svelte'
  import StepShipping from './StepShipping.svelte'
  import StepConfirm from './StepConfirm.svelte'
  import Done from './Done.svelte'

  let {
    onHome,
    editId = null,
    homeLabel = 'ホームにもどる',
  }: { onHome: () => void; editId?: number | null; homeLabel?: string } = $props()

  const TOTAL = 5
  let step = $state(1)
  let customer = $state<Customer | null>(null)
  let date = $state(today())
  let dueDate = $state<string | null>(null)
  let lines = $state<Line[]>([])
  /** 送料の行。auto は自動のまま、edited は金額を変えた、removed は消した */
  let shipping = $state<{ line: Line | null; mode: 'auto' | 'edited' | 'removed' }>({
    line: null,
    mode: 'auto',
  })
  let saved = $state<(Saved & { toPdf: boolean }) | null>(null)
  let askLeave = $state(false)
  let editing = $state<{ id: number; number: string } | null>(null)
  let loadError = $state('')

  onMount(async () => {
    if (editId === null) return
    try {
      const n = await api.deliveryLoad(editId)
      const c = await api.customerGet(n.customer_code)
      customer = c ?? {
        code: n.customer_code,
        name: n.customer_name,
        honorific: n.honorific,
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
      date = n.date
      dueDate = n.due_date
      lines = n.lines.filter((l) => l.kind !== 'shipping')
      const ship = n.lines.find((l) => l.kind === 'shipping')
      // 保存したときの送料が自動の金額と同じなら「自動」のまま（商品を直すと決めなおす）
      const auto = await api.deliveryShipping(n.date, lines)
      if (!ship) shipping = auto ? { line: null, mode: 'removed' } : { line: null, mode: 'auto' }
      else if (auto && auto.line.price === ship.price && auto.line.product_code === ship.product_code)
        shipping = { line: ship, mode: 'auto' }
      else shipping = { line: ship, mode: 'edited' }
      editing = { id: n.id, number: n.number }
      step = 3
    } catch (e) {
      loadError = errorText(e)
    }
  })

  function saveDraft() {
    if (!customer) return Promise.reject('得意先を選んでください')
    const draft = { customer_code: customer.code, date, due_date: dueDate, lines: allLines }
    return editing ? api.deliveryUpdate(editing.id, draft) : api.deliverySave(draft)
  }

  const titles = ['得意先を選ぶ', '日付を決める', '商品を入れる', '送料', '確認して印刷']

  let allLines = $derived(shipping.line ? [...lines, shipping.line] : lines)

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
    lines = []
    shipping = { line: null, mode: 'auto' }
    saved = null
  }
</script>

{#if saved}
  <ScreenHeader title={editing ? '納品書を直しました' : '納品書をつくりました'} />
  <Done {saved} onAgain={reset} {onHome} {homeLabel} />
{:else if loadError}
  <ScreenHeader title="納品書を直す" onBack={onHome} backLabel={homeLabel} />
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
      <span>得意先：<strong>{customer.name} {customer.honorific}</strong></span>
      {#if step > 3}<span>商品 {lines.length} 行</span>{/if}
    </div>
  {/if}

  {#if step === 1}
    <StepCustomer
      allowNew
      onPick={(c) => {
        customer = c
        step = 2
      }}
    />
  {:else if step === 2}
    <StepDate bind:date bind:dueDate onNext={() => (step = 3)} />
  {:else if step === 3 && customer}
    <StepItems {customer} {date} bind:lines onNext={() => (step = 4)} />
  {:else if step === 4}
    <StepShipping {date} {lines} bind:shipping onNext={() => (step = 5)} />
  {:else if step === 5 && customer}
    <StepConfirm
      to={`${customer.name} ${customer.honorific}`}
      {date}
      {dueDate}
      lines={allLines}
      save={saveDraft}
      onSaved={(s, toPdf) => (saved = { ...s, toPdf })}
    />
  {/if}
{/if}

{#if askLeave}
  <Confirm
    question={editing ? '直したところを保存しないで、もどりますか？' : 'つくりかけの納品書を消して、もどりますか？'}
    yesLabel={editing ? '保存しないでもどる' : '消してもどる'}
    noLabel="つづける"
    onYes={onHome}
    onNo={() => (askLeave = false)}
  >
    {#if editing}
      {editing.number}（{customer?.name ?? ''}）はもとのままです
    {:else}
      {customer?.name ?? ''} の納品書（商品 {lines.length} 行）は保存されません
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
    padding: var(--who-y) var(--pad-x);
    font-size: 26px;
    background: var(--bg);
  }
</style>
