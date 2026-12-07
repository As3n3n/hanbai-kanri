<script lang="ts">
  // 送料の表（適用開始日付き）。伝票の日付で、その日に使う表を選ぶ
  import { onMount } from 'svelte'
  import { api, errorText, type ShippingTable, type ShippingTier } from '../../lib/api'
  import { jpDate, today, yen } from '../../lib/format'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import Confirm from '../../lib/ui/Confirm.svelte'

  let { onBack }: { onBack: () => void } = $props()

  let tables = $state<ShippingTable[]>([])
  let editing = $state<{ from: string; tiers: { min: string; fee: string; code: string }[] } | null>(null)
  let askDelete = $state<ShippingTable | null>(null)
  let message = $state<{ ok: boolean; text: string } | null>(null)

  async function load() {
    tables = await api.shippingTables()
  }
  onMount(load)

  function startNew() {
    const base = tables.at(-1)
    editing = {
      from: today(),
      tiers: (base?.tiers ?? [{ min_amount: 0, fee: 800, product_code: '5003' }]).map((t) => ({
        min: String(t.min_amount),
        fee: String(t.fee),
        code: t.product_code,
      })),
    }
    message = null
  }

  function startEdit(t: ShippingTable) {
    editing = {
      from: t.effective_from,
      tiers: t.tiers.map((x) => ({ min: String(x.min_amount), fee: String(x.fee), code: x.product_code })),
    }
    message = null
  }

  async function save() {
    if (!editing) return
    const tiers: ShippingTier[] = editing.tiers.map((t) => ({
      min_amount: Number(t.min),
      fee: Number(t.fee),
      product_code: t.code.trim(),
    }))
    if (tiers.some((t) => !Number.isInteger(t.min_amount) || !Number.isInteger(t.fee) || !t.product_code)) {
      message = { ok: false, text: '金額は数字、商品番号は必ず入れてください' }
      return
    }
    try {
      await api.shippingTableSave(editing.from, tiers)
      editing = null
      message = { ok: true, text: '保存しました。' }
      await load()
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
  }

  async function remove() {
    if (!askDelete) return
    try {
      await api.shippingTableDelete(askDelete.id)
      await load()
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
    askDelete = null
  }
</script>

<ScreenHeader title={editing ? '送料の表を入れる' : '送料の表'} onBack={editing ? () => (editing = null) : onBack} />
<main class="stack">
  {#if message}<p class={message.ok ? 'msg-ok' : 'msg-error'}>{message.text}</p>{/if}
  {#if editing}
    <label>
      <span class="label">この日から使う（例：2027-04-01）</span>
      <input class="input" bind:value={editing.from} />
    </label>
    <p>判定は納品書 1 枚の商品代（税抜。送料・加工を除く）です。</p>
    {#each editing.tiers as t, i (i)}
      <div class="card tier">
        <label><span class="label">この金額以上</span><input class="input" inputmode="numeric" bind:value={t.min} /></label>
        <label><span class="label">送料</span><input class="input" inputmode="numeric" bind:value={t.fee} /></label>
        <label><span class="label">商品番号</span><input class="input" bind:value={t.code} /></label>
        <button class="btn small" onclick={() => editing && (editing.tiers = editing.tiers.filter((_, k) => k !== i))}>消す</button>
      </div>
    {/each}
    <button class="btn" onclick={() => editing && (editing.tiers = [...editing.tiers, { min: '', fee: '', code: '' }])}>段を足す</button>
    <button class="btn big primary" onclick={save}>保存する</button>
  {:else}
    {#each tables as t (t.id)}
      <div class="card">
        <h2>{jpDate(t.effective_from, false)} から</h2>
        {#each t.tiers as x, i (i)}
          {@const next = t.tiers[i + 1]}
          <div class="line">
            商品代 {yen(x.min_amount)}円以上{next ? `${yen(next.min_amount)}円未満` : ''}
            → <strong>送料 {yen(x.fee)}円</strong>（{x.product_code}）
          </div>
        {/each}
        <div class="buttons">
          <button class="btn small" onclick={() => startEdit(t)}>直す</button>
          {#if tables.length > 1}<button class="btn small" onclick={() => (askDelete = t)}>消す</button>{/if}
        </div>
      </div>
    {/each}
    <button class="btn big primary" onclick={startNew}>新しい送料の表を入れる（値上げなど）</button>
  {/if}
</main>

{#if askDelete}
  <Confirm question="この送料の表を消しますか？" yesLabel="消す" onYes={remove} onNo={() => (askDelete = null)}>
    {jpDate(askDelete.effective_from, false)} から使う送料の表
  </Confirm>
{/if}

<style>
  main {
    max-width: 1100px;
    margin: 24px auto;
    padding: 0 32px 48px;
  }
  p {
    margin: 0;
  }
  h2 {
    font-size: 30px;
    margin: 0 0 8px;
  }
  .tier {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr auto;
    gap: 16px;
    align-items: end;
  }
  .tier .input {
    background: #fff;
  }
  .buttons {
    display: flex;
    gap: 12px;
    margin-top: 12px;
  }
  .small {
    min-height: 64px;
    font-size: 24px;
    padding: 8px 24px;
    background: #fff;
  }
</style>
