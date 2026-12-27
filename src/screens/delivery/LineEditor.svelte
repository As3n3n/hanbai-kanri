<script lang="ts">
  // 1 行の入力：（単価がなければ単価）→ 数量。金額は自動計算。備考も書ける
  import { untrack } from 'svelte'
  import type { Line } from '../../lib/api'
  import { yen } from '../../lib/format'
  import Keypad from '../../lib/ui/Keypad.svelte'

  let {
    initial,
    askPrice,
    onDone,
    onCancel,
  }: {
    initial: Line
    /** 単価が空欄・0円の商品（「単価を入れてください」を先に出す） */
    askPrice: boolean
    onDone: (line: Line) => void
    onCancel: () => void
  } = $props()

  // initial は開いたときの値だけ使う
  const start = untrack(() => $state.snapshot(initial))
  let stage = $state<'price' | 'qty'>(untrack(() => askPrice) ? 'price' : 'qty')
  let priceText = $state(start.price ? String(start.price) : '')
  let qtyText = $state(start.quantity ? String(start.quantity) : '')
  let note = $state(start.note)
  let error = $state('')

  let price = $derived(Number(priceText || 0))
  let qty = $derived(Number(qtyText || 0))

  function priceDone() {
    if (price <= 0) {
      error = '単価を入れてください'
      return
    }
    error = ''
    stage = 'qty'
  }

  function qtyDone() {
    if (qty <= 0) {
      error = '数量を入れてください'
      return
    }
    onDone({ ...start, price, quantity: qty, note: note.trim() })
  }
</script>

{#snippet head()}
  <div class="card head">
    <div class="name">
      {#if start.product_code}<span class="code">{start.product_code}</span>{/if}
      {start.name}
    </div>
  </div>
{/snippet}

<div class="editor">
  {#if stage === 'price'}
    <div class="body">
      <div class="side stack">
        {@render head()}
        {#if askPrice && start.kind === 'manual'}
          <p class="attention">単価を入れてください。</p>
        {:else if askPrice}
          <p class="attention">この商品は台帳に単価がありません。<br />単価を入れてください。</p>
        {:else}
          <p class="attention">この納品書で使う単価を入れてください。</p>
        {/if}
        {#if error}<p class="msg-error">{error}</p>{/if}
        <button class="btn" onclick={onCancel}>やめる</button>
      </div>
      <Keypad bind:value={priceText} label="単価（税抜）" unit={`円／${start.unit || '1つ'}`} enterLabel="次へ（数量）" onEnter={priceDone} />
    </div>
  {:else}
    <div class="body">
      <div class="side stack">
        {@render head()}
        <div class="card soft price">
          <div class="label">単価（税抜）</div>
          <div class="money">{yen(price)} 円{start.unit ? `／${start.unit}` : ''}</div>
          <button class="btn small" onclick={() => (stage = 'price')}>単価を変える</button>
        </div>
        <div class="card soft">
          <div class="label">金額</div>
          <div class="money big">{yen(qty * price)} 円</div>
        </div>
        <label>
          <span class="label">備考（家紋名・色など。なくてもよい）</span>
          <input class="input note" bind:value={note} />
        </label>
        {#if error}<p class="msg-error">{error}</p>{/if}
        <button class="btn" onclick={onCancel}>やめる</button>
      </div>
      <Keypad bind:value={qtyText} label="数量" unit={start.unit} enterLabel="この行を入れる" onEnter={qtyDone} />
    </div>
  {/if}
</div>

<style>
  .editor {
    max-width: 1500px;
    width: 100%;
    margin: 0 auto;
  }
  .head .name {
    font-size: var(--fs-title);
    line-height: 1.3;
    font-weight: 700;
  }
  .code {
    margin-right: 20px;
  }
  .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) var(--keypad-w);
    gap: 32px;
    align-items: start;
  }
  .attention {
    font-size: 32px;
    font-weight: 700;
    margin: 0;
  }
  .soft {
    background: var(--card);
  }
  .money.big {
    font-size: var(--fs-grand);
    line-height: 1.2;
  }
  .small {
    min-height: 64px;
    font-size: 24px;
    grid-column: 2;
    grid-row: 1 / span 2;
  }
  .price {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
  }
  .soft .label {
    margin: 0;
  }
  .note {
    font-size: 28px;
  }
</style>
