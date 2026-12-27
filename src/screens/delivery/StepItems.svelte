<script lang="ts">
  // 3. 商品を入れる（この画面が中心）
  //  - 商品番号を入れて Enter（または「決定」）。候補を品名付きで下に出す
  //  - 一覧から選ぶ / 台帳にない商品を書く / メモ行を追加
  //  - 入れた行は大きなカードで縦に並べる（直す・消す）
  import { api, errorText, type Customer, type Line, type Product } from '../../lib/api'
  import { lineAmount, yen } from '../../lib/format'
  import Confirm from '../../lib/ui/Confirm.svelte'
  import LineEditor from './LineEditor.svelte'
  import MemoEditor from './MemoEditor.svelte'
  import ProductButton from './ProductButton.svelte'
  import ProductPicker from './ProductPicker.svelte'

  let {
    customer,
    lines = $bindable(),
    onNext,
    nextLabel = '次へ（送料）',
  }: { customer: Customer; date: string; lines: Line[]; onNext: () => void; nextLabel?: string } = $props()

  type Mode =
    | { kind: 'main' }
    | { kind: 'pick' }
    | { kind: 'edit'; line: Line; index: number | null; askPrice: boolean }
    | { kind: 'manual' }
    | { kind: 'memo'; index: number | null; text: string }
  let mode = $state<Mode>({ kind: 'main' })

  let code = $state('')
  let codeField = $state<HTMLInputElement>()
  // 行を入れて戻ってきたら、すぐ次の番号を打てるようにする
  $effect(() => {
    if (mode.kind === 'main') codeField?.focus()
  })
  let candidates = $state<Product[]>([])
  let error = $state('')
  let deleteIndex = $state<number | null>(null)

  let manualName = $state('')
  let manualUnit = $state('枚')
  const UNITS = ['枚', '本', '個', '反', '箱', '式']

  let subtotal = $derived(lines.reduce((s, l) => s + lineAmount(l), 0))

  async function onCodeInput() {
    error = ''
    candidates = code.trim() ? await api.productsSearch(code) : []
  }

  async function decide() {
    if (!code.trim()) return
    try {
      const p = await api.productFind(code)
      if (p) startProduct(p)
      else error = `番号「${code}」の商品は台帳にありません`
    } catch (e) {
      error = errorText(e)
    }
  }

  function startProduct(p: Product) {
    mode = {
      kind: 'edit',
      index: null,
      askPrice: !p.price,
      line: {
        kind: 'product',
        product_code: p.code,
        name: p.name,
        unit: p.unit,
        price: p.price ?? 0,
        quantity: 0,
        note: '',
      },
    }
  }

  function editLine(i: number) {
    const l = lines[i]
    if (l.kind === 'memo') mode = { kind: 'memo', index: i, text: l.name }
    else mode = { kind: 'edit', index: i, askPrice: false, line: { ...l } }
  }

  function put(line: Line, index: number | null) {
    if (index === null) lines = [...lines, line]
    else lines = lines.map((l, i) => (i === index ? line : l))
    mode = { kind: 'main' }
    code = ''
    candidates = []
    error = ''
  }

  function startManual() {
    if (!manualName.trim()) {
      error = '品名を入れてください'
      return
    }
    error = ''
    mode = {
      kind: 'edit',
      index: null,
      askPrice: true,
      line: {
        kind: 'manual',
        product_code: '',
        name: manualName.trim(),
        unit: manualUnit.trim(),
        price: 0,
        quantity: 0,
        note: '',
      },
    }
    manualName = ''
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      e.preventDefault()
      decide()
    }
  }
</script>

<main class:fill={mode.kind === 'main'}>
  {#if mode.kind === 'edit'}
    <LineEditor
      initial={mode.line}
      askPrice={mode.askPrice}
      onDone={(l) => mode.kind === 'edit' && put(l, mode.index)}
      onCancel={() => (mode = { kind: 'main' })}
    />
  {:else if mode.kind === 'pick'}
    <ProductPicker
      customerCode={customer.code}
      onPick={startProduct}
      onCancel={() => (mode = { kind: 'main' })}
    />
  {:else if mode.kind === 'memo'}
    <MemoEditor
      initial={mode.text}
      onDone={(text) =>
        mode.kind === 'memo' &&
        put(
          { kind: 'memo', product_code: '', name: text, unit: '', quantity: 0, price: 0, note: '' },
          mode.index,
        )}
      onCancel={() => (mode = { kind: 'main' })}
    />
  {:else if mode.kind === 'manual'}
    <div class="manual stack">
      <h2>台帳にない商品を書く</h2>
      <label>
        <span class="label">品名</span>
        <input class="input" bind:value={manualName} />
      </label>
      <div>
        <span class="label">単位</span>
        <div class="units">
          {#each UNITS as u (u)}
            <button class="btn unit" class:primary={manualUnit === u} onclick={() => (manualUnit = u)}>
              {u}
            </button>
          {/each}
          <input class="input unit-input" bind:value={manualUnit} aria-label="単位を書く" />
        </div>
      </div>
      {#if error}<p class="msg-error">{error}</p>{/if}
      <div class="row2">
        <button class="btn" onclick={() => (mode = { kind: 'main' })}>やめる</button>
        <button class="btn primary" onclick={startManual}>次へ（単価と数量）</button>
      </div>
    </div>
  {:else}
    <div class="columns">
      <section class="entry">
        <label>
          <span class="label">商品番号</span>
          <span class="code-row">
            <input
              bind:this={codeField}
              class="input code"
              bind:value={code}
              oninput={onCodeInput}
              onkeydown={onKey}
              inputmode="numeric"
              autocomplete="off"
            />
            <button class="btn primary" onclick={decide}>決定</button>
          </span>
        </label>
        {#if error}<p class="msg-error">{error}</p>{/if}
        {#if candidates.length > 0}
          <div class="stack candidates">
            {#each candidates as p (p.code)}
              <ProductButton product={p} onclick={() => startProduct(p)} />
            {/each}
          </div>
        {/if}
        <div class="stack ways">
        <button class="btn" onclick={() => (mode = { kind: 'pick' })}>番号を忘れたとき（一覧から選ぶ）</button>
        <button class="btn" onclick={() => ((error = ''), (mode = { kind: 'manual' }))}>台帳にない商品を書く</button>
        <button class="btn" onclick={() => (mode = { kind: 'memo', index: null, text: '' })}>メモ行を追加</button>
        </div>
      </section>

      <section class="lines">
        <h2>入れた商品（{lines.length} 行）</h2>
        <div class="stack list">
          {#each lines as l, i (i)}
            <div class="card line">
              {#if l.kind === 'memo'}
                <div class="memo">メモ：{l.name}</div>
              {:else}
                <div class="title">
                  {#if l.product_code}<span class="lcode">{l.product_code}</span>{/if}{l.name}
                </div>
                <div class="calc">
                  {l.quantity}{l.unit} × {yen(l.price)}円 ＝ <strong>{yen(lineAmount(l))}円</strong>
                </div>
                {#if l.note}<div class="note">備考：{l.note}</div>{/if}
              {/if}
              <div class="actions">
                <button class="btn small" onclick={() => editLine(i)}>直す</button>
                <button class="btn small" onclick={() => (deleteIndex = i)}>消す</button>
              </div>
            </div>
          {:else}
            <p class="empty">まだありません。左で商品番号を入れてください。</p>
          {/each}
        </div>
        <div class="sum">
          <span>税抜の小計</span>
          <span class="money">{yen(subtotal)} 円</span>
        </div>
        <button
          class="btn big primary"
          disabled={!lines.some((l) => l.kind !== 'memo')}
          onclick={onNext}
        >
          {nextLabel}
        </button>
      </section>
    </div>
  {/if}
</main>

{#if deleteIndex !== null}
  {@const l = lines[deleteIndex]}
  <Confirm
    question="この行を消しますか？"
    yesLabel="消す"
    onYes={() => {
      lines = lines.filter((_, i) => i !== deleteIndex)
      deleteIndex = null
    }}
    onNo={() => (deleteIndex = null)}
  >
    {#if l.kind === 'memo'}
      メモ：{l.name}
    {:else}
      {l.name}　{l.quantity}{l.unit}　{yen(lineAmount(l))}円
    {/if}
  </Confirm>
{/if}

<style>
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.1fr);
    gap: 36px;
  }
  .code-row {
    display: flex;
    gap: 16px;
  }
  .code {
    font-size: 44px;
    font-weight: 700;
  }
  .code-row .btn {
    min-width: 160px;
  }
  .entry,
  .lines {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
    min-height: 0;
  }
  /* 候補が出ても、下の 3 つのボタンは動かない */
  .candidates {
    gap: var(--gap-s);
    flex: 0 1 auto;
    min-height: 72px;
    overflow-y: auto;
  }
  .candidates > :global(*) {
    flex-shrink: 0;
  }
  .ways {
    flex-shrink: 0;
    margin-top: auto;
  }
  h2 {
    font-size: 30px;
    margin: 0;
  }
  .list {
    gap: var(--gap-s);
    flex: 1 1 0;
    min-height: 100px;
    overflow-y: auto;
    padding-right: 8px;
  }
  .line {
    flex-shrink: 0;
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 4px 16px;
    padding: var(--card-y) 20px;
  }
  .line .title,
  .line .memo {
    font-size: 28px;
    font-weight: 700;
  }
  .lcode {
    margin-right: 16px;
  }
  .calc {
    grid-column: 1;
    font-size: 26px;
  }
  .note {
    grid-column: 1;
  }
  .actions {
    grid-column: 2;
    grid-row: 1 / span 3;
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .small {
    min-height: 64px;
    font-size: 24px;
    padding: 8px 24px;
    background: #fff;
  }
  .empty {
    margin: 0;
  }
  .sum {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    padding: 0 8px;
  }
  .manual {
    max-width: 900px;
  }
  .units {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
  }
  .unit {
    min-width: 96px;
  }
  .unit-input {
    width: 200px;
  }
  .row2 {
    display: grid;
    grid-template-columns: 1fr 2fr;
    gap: 20px;
  }
</style>
