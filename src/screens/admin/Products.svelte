<script lang="ts">
  // 商品台帳の編集
  import { onMount } from 'svelte'
  import { api, errorText, type Product } from '../../lib/api'
  import { yen } from '../../lib/format'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import ProductForm from './ProductForm.svelte'

  let { onBack }: { onBack: () => void } = $props()

  let all = $state<Product[]>([])
  let query = $state('')
  let editing = $state<{ product: Product | null } | null>(null)
  let error = $state('')

  let shown = $derived(
    query.trim()
      ? all.filter((p) => p.code.includes(query.trim()) || p.name.includes(query.trim()))
      : all,
  )

  async function load() {
    try {
      all = await api.productsAll()
    } catch (e) {
      error = errorText(e)
    }
  }
  onMount(load)
</script>

<ScreenHeader
  title={editing ? (editing.product ? '商品を直す' : '商品を足す') : `商品台帳（${all.length} 件）`}
  onBack={editing ? () => (editing = null) : onBack}
/>
<main class="stack">
  {#if editing}
    <ProductForm
      original={editing.product}
      onDone={async () => {
        editing = null
        await load()
      }}
      onCancel={() => (editing = null)}
    />
  {:else}
    <div class="top">
      <label class="grow">
        <span class="label">番号か品名でさがす</span>
        <input class="input" bind:value={query} />
      </label>
      <button class="btn primary" onclick={() => (editing = { product: null })}>新しい商品を足す</button>
    </div>
    {#if error}<p class="msg-error">{error}</p>{/if}
    <div class="stack list">
      {#each shown as p (p.code)}
        <button class="btn item" onclick={() => (editing = { product: p })}>
          <span class="code">{p.code}</span>
          <span class="name">{p.name}</span>
          <span class="price">{p.price ? `${yen(p.price)}円` : '単価未設定'}{p.unit ? `／${p.unit}` : ''}</span>
        </button>
      {:else}
        <p>商品がありません。「台帳の取り込み」から入れてください。</p>
      {/each}
    </div>
  {/if}
</main>

<style>
  main {
    max-width: 1100px;
    margin: 24px auto;
    padding: 0 32px 48px;
  }
  .top {
    display: flex;
    align-items: flex-end;
    gap: 20px;
  }
  .grow {
    flex: 1;
  }
  .list {
    gap: 12px;
  }
  .item {
    justify-content: flex-start;
    gap: 24px;
    min-height: 72px;
    padding: 8px 28px;
    background: var(--card);
    text-align: left;
  }
  .code {
    min-width: 110px;
  }
  .name {
    flex: 1;
  }
  .price {
    font-size: 24px;
    font-weight: 400;
  }
</style>
