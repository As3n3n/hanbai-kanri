<script lang="ts">
  // 取り込み後の「確認が必要な行」。直すか「確認した」を押す
  import { onMount } from 'svelte'
  import { api, errorText, type Customer, type Product, type ReviewItem } from '../../lib/api'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import ProductForm from './ProductForm.svelte'
  import CustomerForm from './CustomerForm.svelte'

  let { onBack }: { onBack: () => void } = $props()

  let items = $state<ReviewItem[]>([])
  let error = $state('')
  let editing = $state<
    { item: ReviewItem; product: Product | null; customer: Customer | null } | null
  >(null)

  async function load() {
    try {
      items = await api.reviewsList()
    } catch (e) {
      error = errorText(e)
    }
  }
  onMount(load)

  async function resolve(id: number) {
    await api.reviewResolve(id)
    await load()
  }

  async function edit(item: ReviewItem) {
    error = ''
    if (item.kind === 'product') {
      const product = await api.productFind(item.ref_code)
      if (!product) error = `商品 ${item.ref_code} は台帳にありません`
      else editing = { item, product, customer: null }
    } else {
      const customer = await api.customerGet(item.ref_code)
      if (!customer) error = `得意先 ${item.ref_code} は台帳にありません`
      else editing = { item, product: null, customer }
    }
  }

  async function afterEdit() {
    if (editing) await api.reviewResolve(editing.item.id)
    editing = null
    await load()
  }
</script>

<ScreenHeader
  title={editing ? '直す' : `確認が必要な行（${items.length} 件）`}
  onBack={editing ? () => (editing = null) : onBack}
/>
<main class="stack">
  {#if editing}
    <div class="card"><p>{editing.item.message}</p></div>
    {#if editing.product}
      <ProductForm original={editing.product} onDone={afterEdit} onCancel={() => (editing = null)} />
    {:else if editing.customer}
      <CustomerForm original={editing.customer} onDone={afterEdit} onCancel={() => (editing = null)} />
    {/if}
  {:else}
    {#if error}<p class="msg-error">{error}</p>{/if}
    {#each items as item (item.id)}
      <div class="card item">
        <div class="text">
          <div class="what">
            {item.kind === 'product' ? '商品' : '得意先'}　{item.ref_code}　{item.ref_name}
          </div>
          <p>{item.message}</p>
        </div>
        <div class="buttons">
          <button class="btn" onclick={() => edit(item)}>直す</button>
          <button class="btn" onclick={() => resolve(item.id)}>確認した</button>
        </div>
      </div>
    {:else}
      <div class="card"><p class="msg-ok">確認が必要な行はありません。</p></div>
    {/each}
  {/if}
</main>

<style>
  main {
    max-width: 1100px;
    margin: 24px auto;
    padding: 0 32px 48px;
  }
  .item {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 20px;
    align-items: center;
  }
  .what {
    font-weight: 700;
    font-size: 28px;
  }
  p {
    margin: 4px 0 0;
  }
  .buttons {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .buttons .btn {
    min-height: 64px;
    font-size: 24px;
    background: #fff;
  }
</style>
