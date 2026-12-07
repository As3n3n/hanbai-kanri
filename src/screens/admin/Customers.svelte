<script lang="ts">
  // 得意先台帳の編集
  import { onMount } from 'svelte'
  import { api, errorText, type Customer } from '../../lib/api'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import CustomerForm from './CustomerForm.svelte'

  let { onBack }: { onBack: () => void } = $props()

  let all = $state<Customer[]>([])
  let query = $state('')
  let editing = $state<{ customer: Customer | null } | null>(null)
  let error = $state('')

  async function load() {
    try {
      all = await api.customersList(query)
    } catch (e) {
      error = errorText(e)
    }
  }
  onMount(load)
</script>

<ScreenHeader
  title={editing ? (editing.customer ? '得意先を直す' : '得意先を足す') : '得意先台帳'}
  onBack={editing ? () => (editing = null) : onBack}
/>
<main class="stack">
  {#if editing}
    <CustomerForm
      original={editing.customer}
      onDone={async () => {
        editing = null
        await load()
      }}
      onCancel={() => (editing = null)}
    />
  {:else}
    <div class="top">
      <label class="grow">
        <span class="label">名前・カナ・コードでさがす</span>
        <input class="input" bind:value={query} oninput={load} />
      </label>
      <button class="btn primary" onclick={() => (editing = { customer: null })}>新しい得意先を足す</button>
    </div>
    {#if error}<p class="msg-error">{error}</p>{/if}
    <div class="stack list">
      {#each all as c (c.code)}
        <button class="btn item" onclick={() => (editing = { customer: c })}>
          <span class="code">{c.code}</span>
          <span class="name">{c.name} {c.honorific}</span>
          {#if c.favorite_order}<span class="fav">お得意様 {c.favorite_order}</span>{/if}
        </button>
      {:else}
        <p>得意先がありません。「台帳の取り込み」から入れてください。</p>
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
  .fav {
    font-size: 24px;
    font-weight: 400;
  }
</style>
