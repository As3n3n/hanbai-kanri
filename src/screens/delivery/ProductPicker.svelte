<script lang="ts">
  // 番号を忘れたとき：よく買う商品 → 分類ごとの大きいボタン → 商品。名前でもさがせる
  import { onMount } from 'svelte'
  import { api, errorText, type Category, type Product } from '../../lib/api'
  import ProductButton from './ProductButton.svelte'

  let {
    customerCode,
    onPick,
    onCancel,
  }: { customerCode: string; onPick: (p: Product) => void; onCancel: () => void } = $props()

  let frequent = $state<Product[]>([])
  let categories = $state<Category[]>([])
  /** 選んだ分類。null は「その他」、undefined はまだ選んでいない */
  let category = $state<Category | null | undefined>(undefined)
  let products = $state<Product[]>([])
  let query = $state('')
  let results = $state<Product[]>([])
  let error = $state('')

  onMount(async () => {
    try {
      ;[frequent, categories] = await Promise.all([
        api.productsFrequent(customerCode),
        api.productCategories(),
      ])
    } catch (e) {
      error = errorText(e)
    }
  })

  async function open(c: Category | null) {
    category = c
    products = await api.productsInCategory(c ? c.id : null)
  }

  async function search() {
    results = query.trim() ? await api.productsSearch(query) : []
  }
</script>

<div class="picker stack">
  <div class="top">
    <label class="grow">
      <span class="label">名前でさがす</span>
      <input class="input" bind:value={query} oninput={search} placeholder="例：縮緬" />
    </label>
    <button class="btn" onclick={category === undefined ? onCancel : () => (category = undefined)}>
      {category === undefined ? 'やめる' : '分類にもどる'}
    </button>
  </div>
  {#if error}<p class="msg-error">{error}</p>{/if}

  {#if query.trim()}
    <div class="stack">
      {#each results as p (p.code)}
        <ProductButton product={p} onclick={() => onPick(p)} />
      {:else}
        <p>見つかりません。</p>
      {/each}
    </div>
  {:else if category === undefined}
    {#if frequent.length > 0}
      <h2>この得意先がよく買う商品</h2>
      <div class="grid2">
        {#each frequent as p (p.code)}
          <ProductButton product={p} onclick={() => onPick(p)} />
        {/each}
      </div>
    {/if}
    <h2>分類から選ぶ</h2>
    <div class="grid2">
      {#each categories as c (c.id)}
        <button class="btn big cat" onclick={() => open(c)}>{c.name}</button>
      {/each}
      <button class="btn big cat" onclick={() => open(null)}>その他</button>
    </div>
  {:else}
    <h2>{category ? category.name : 'その他'}</h2>
    <div class="stack">
      {#each products as p (p.code)}
        <ProductButton product={p} onclick={() => onPick(p)} />
      {:else}
        <p>この分類の商品はありません。</p>
      {/each}
    </div>
  {/if}
</div>

<style>
  .top {
    display: flex;
    align-items: flex-end;
    gap: 20px;
    position: sticky;
    top: calc(-1 * var(--pad-y));
    z-index: 1;
    background: var(--bg);
    padding-bottom: var(--gap-s);
  }
  .grow {
    flex: 1;
  }
  h2 {
    font-size: 30px;
    margin: 12px 0 0;
  }
  .grid2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  .cat {
    font-size: 30px;
  }
</style>
