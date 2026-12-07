<script lang="ts">
  // 商品の編集（新しく足すときは original が null）
  import { untrack } from 'svelte'
  import { api, errorText, type Product } from '../../lib/api'
  import Confirm from '../../lib/ui/Confirm.svelte'

  let {
    original,
    onDone,
    onCancel,
  }: { original: Product | null; onDone: () => void; onCancel: () => void } = $props()

  const init = untrack(() => $state.snapshot(original))
  let p = $state<Product>(
    init ?? { code: '', name: '', unit: '枚', price: null, shipping_basis: true, memo: '' },
  )
  let priceText = $state(init?.price ? String(init.price) : '')
  let error = $state('')
  let askDelete = $state(false)

  async function save() {
    error = ''
    const t = priceText.trim().replace(/[,，]/g, '')
    if (t && !/^\d+$/.test(t)) {
      error = '単価は数字で入れてください（空欄なら「単価未設定」）'
      return
    }
    try {
      await api.productSave({ ...p, price: t && Number(t) > 0 ? Number(t) : null }, init?.code ?? null)
      onDone()
    } catch (e) {
      error = errorText(e)
    }
  }

  async function remove() {
    try {
      await api.productDelete(init!.code)
      onDone()
    } catch (e) {
      error = errorText(e)
      askDelete = false
    }
  }
</script>

<div class="stack">
  <div class="grid">
    <label><span class="label">商品番号</span><input class="input" bind:value={p.code} /></label>
    <label><span class="label">単位</span><input class="input" bind:value={p.unit} /></label>
    <label class="wide"><span class="label">品名</span><input class="input" bind:value={p.name} /></label>
    <label>
      <span class="label">税抜単価（円。空欄は単価未設定）</span>
      <input class="input" bind:value={priceText} inputmode="numeric" />
    </label>
    <div>
      <span class="label">送料の判定に入れる</span>
      <div class="toggle">
        <button class="btn" class:primary={p.shipping_basis} onclick={() => (p.shipping_basis = true)}>入れる</button>
        <button class="btn" class:primary={!p.shipping_basis} onclick={() => (p.shipping_basis = false)}>入れない（送料・加工）</button>
      </div>
    </div>
    <label class="wide"><span class="label">メモ</span><input class="input" bind:value={p.memo} /></label>
  </div>
  {#if error}<p class="msg-error">{error}</p>{/if}
  <div class="buttons">
    <button class="btn" onclick={onCancel}>やめる</button>
    {#if init}<button class="btn danger" onclick={() => (askDelete = true)}>この商品を消す</button>{/if}
    <button class="btn primary" onclick={save}>保存する</button>
  </div>
</div>

{#if askDelete && init}
  <Confirm question="この商品を台帳から消しますか？" yesLabel="消す" onYes={remove} onNo={() => (askDelete = false)}>
    {init.code}　{init.name}
    <div class="sub">（今までの納品書の中身は変わりません）</div>
  </Confirm>
{/if}

<style>
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
  .wide {
    grid-column: 1 / -1;
  }
  .toggle {
    display: flex;
    gap: 12px;
  }
  .toggle .btn {
    font-size: 24px;
    padding: 8px 20px;
  }
  .buttons {
    display: flex;
    gap: 20px;
    justify-content: flex-end;
  }
  .sub {
    font-size: 24px;
    font-weight: 400;
  }
</style>
