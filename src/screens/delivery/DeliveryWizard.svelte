<script lang="ts">
  // 納品書をつくる（要件 1-1）。得意先 → 日付 → 商品 → 送料 → 確認・印刷 の 5 段
  import type { Customer, Line, Saved } from '../../lib/api'
  import { today } from '../../lib/format'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import Confirm from '../../lib/ui/Confirm.svelte'
  import StepCustomer from './StepCustomer.svelte'
  import StepDate from './StepDate.svelte'
  import StepItems from './StepItems.svelte'
  import StepShipping from './StepShipping.svelte'
  import StepConfirm from './StepConfirm.svelte'
  import Done from './Done.svelte'

  let { onHome }: { onHome: () => void } = $props()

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
  <ScreenHeader title="納品書をつくりました" />
  <Done {saved} onAgain={reset} {onHome} />
{:else}
  <ScreenHeader
    title={titles[step - 1]}
    onBack={back}
    backLabel={step === 1 ? 'ホームにもどる' : 'もどる'}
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
      {customer}
      {date}
      {dueDate}
      lines={allLines}
      onSaved={(s, toPdf) => (saved = { ...s, toPdf })}
    />
  {/if}
{/if}

{#if askLeave}
  <Confirm
    question="つくりかけの納品書を消して、ホームにもどりますか？"
    yesLabel="消してもどる"
    noLabel="つづける"
    onYes={onHome}
    onNo={() => (askLeave = false)}
  >
    {customer?.name ?? ''} の納品書（商品 {lines.length} 行）は保存されません
  </Confirm>
{/if}

<style>
  .who {
    display: flex;
    gap: 40px;
    padding: 12px 32px;
    font-size: 26px;
    background: var(--bg);
  }
</style>
