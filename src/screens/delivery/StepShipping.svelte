<script lang="ts">
  // 4. 送料（自動）。「送料を消す」「金額を変える」ができる
  import { onMount } from 'svelte'
  import { api, errorText, type Line, type ShippingSuggestion } from '../../lib/api'
  import { jpDate, yen } from '../../lib/format'
  import Confirm from '../../lib/ui/Confirm.svelte'
  import Keypad from '../../lib/ui/Keypad.svelte'

  type Shipping = { line: Line | null; mode: 'auto' | 'edited' | 'removed' }
  let {
    date,
    lines,
    shipping = $bindable(),
    onNext,
  }: { date: string; lines: Line[]; shipping: Shipping; onNext: () => void } = $props()

  let suggestion = $state<ShippingSuggestion | null>(null)
  let loaded = $state(false)
  let error = $state('')
  let editing = $state(false)
  let feeText = $state('')
  let askRemove = $state(false)

  onMount(async () => {
    try {
      suggestion = await api.deliveryShipping(date, lines)
      // 自動のままなら、商品を入れなおしたあとの金額で毎回決めなおす
      if (shipping.mode === 'auto') shipping = { line: suggestion?.line ?? null, mode: 'auto' }
    } catch (e) {
      error = errorText(e)
    }
    loaded = true
  })

  function backToAuto() {
    shipping = { line: suggestion?.line ?? null, mode: 'auto' }
  }

  function startEdit() {
    feeText = String(shipping.line?.price ?? suggestion?.line.price ?? '')
    editing = true
  }

  function saveFee() {
    const base = shipping.line ?? suggestion?.line
    if (!base) return
    shipping = { line: { ...base, price: Number(feeText || 0) }, mode: 'edited' }
    editing = false
  }
</script>

<main>
  {#if error}<p class="msg-error">{error}</p>{/if}
  {#if !loaded}
    <p>計算しています…</p>
  {:else if editing}
    <div class="edit">
      <div class="stack">
        <p class="lead">送料の金額を入れてください</p>
        <button class="btn" onclick={() => (editing = false)}>やめる</button>
      </div>
      <Keypad bind:value={feeText} label="送料（税抜）" unit="円" enterLabel="この金額にする" onEnter={saveFee} />
    </div>
  {:else}
    {#if suggestion}
      <div class="card">
        <div class="label">送料を決めるもとの金額（商品代・税抜）</div>
        <div class="money">{yen(suggestion.basis)} 円</div>
      </div>
    {/if}

    {#if shipping.line}
      <div class="card result">
        <div>
          <div class="label">
            送料の行
            {#if shipping.mode === 'edited'}（金額を変えました）{:else}（自動で入れました）{/if}
          </div>
          <div class="fee">
            {shipping.line.name}　<span class="money">{yen(shipping.line.price)} 円</span>
          </div>
        </div>
      </div>
      <div class="buttons">
        <button class="btn" onclick={startEdit}>金額を変える</button>
        <button class="btn" onclick={() => (askRemove = true)}>送料を消す</button>
        {#if shipping.mode === 'edited'}
          <button class="btn" onclick={backToAuto}>自動の金額にもどす</button>
        {/if}
      </div>
    {:else if shipping.mode === 'removed'}
      <div class="card result"><div class="fee">送料の行は入れません</div></div>
      <div class="buttons">
        <button class="btn" onclick={backToAuto}>送料を入れなおす</button>
      </div>
    {:else}
      <div class="card result"><div class="fee">送料のかかる商品がないので、送料の行は入りません</div></div>
    {/if}

    {#if suggestion}
      <p class="small-note">送料の表：{jpDate(suggestion.table_from, false)}から使う表</p>
    {/if}
    <button class="btn big primary" onclick={onNext}>次へ（確認）</button>
  {/if}
</main>

{#if askRemove && shipping.line}
  <Confirm
    question="送料の行を消しますか？"
    yesLabel="消す"
    onYes={() => {
      shipping = { line: null, mode: 'removed' }
      askRemove = false
    }}
    onNo={() => (askRemove = false)}
  >
    {shipping.line.name}　{yen(shipping.line.price)}円
  </Confirm>
{/if}

<style>
  main {
    max-width: 1000px;
    margin: 0 auto;
    padding: 24px 32px 48px;
    display: flex;
    flex-direction: column;
    gap: 24px;
  }
  .lead {
    font-size: 32px;
    font-weight: 700;
    margin: 0;
  }
  .edit {
    display: grid;
    grid-template-columns: 1fr 520px;
    gap: 32px;
  }
  .result {
    background: var(--card-strong);
  }
  .fee {
    font-size: 34px;
    font-weight: 700;
  }
  .buttons {
    display: flex;
    gap: 20px;
    flex-wrap: wrap;
  }
  .small-note {
    margin: 0;
  }
</style>
