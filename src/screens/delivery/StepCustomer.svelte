<script lang="ts">
  // 1. 得意先を選ぶ：お得意様を大きいボタンで。「ほかの得意先」で全部の一覧（名前で検索）
  //  見積書では「台帳にない名前を書く」、売上明細・伝票さがしでは「全部の得意先」も出せる
  import { onMount } from 'svelte'
  import { api, errorText, type Customer } from '../../lib/api'

  let {
    onPick,
    lead = 'どこの納品書ですか？',
    onFreeName,
    onAll,
  }: {
    onPick: (c: Customer) => void
    lead?: string
    onFreeName?: (name: string) => void
    onAll?: () => void
  } = $props()

  let writing = $state(false)
  let freeName = $state('')

  let favorites = $state<Customer[]>([])
  let showAll = $state(false)
  let query = $state('')
  let all = $state<Customer[]>([])
  let loaded = $state(false)
  let error = $state('')

  onMount(async () => {
    try {
      favorites = await api.customersFavorites()
      all = await api.customersList('')
      if (favorites.length === 0) showAll = true
    } catch (e) {
      error = errorText(e)
    }
    loaded = true
  })

  async function search() {
    try {
      all = await api.customersList(query)
    } catch (e) {
      error = errorText(e)
    }
  }
</script>

<main>
  {#if error}<p class="msg-error">{error}</p>{/if}
  {#if loaded && all.length === 0 && !query}
    <div class="card">
      <p>得意先台帳がまだ入っていません。</p>
      <p>管理者メニューの「台帳の取り込み」から入れてください。</p>
    </div>
  {:else if writing && onFreeName}
    <div class="stack free">
      <label>
        <span class="label">見積先の名前（台帳にない名前）</span>
        <input class="input" bind:value={freeName} placeholder="例：〇〇呉服店" {@attach (el) => el.focus()} />
      </label>
      <div class="row2">
        <button class="btn" onclick={() => (writing = false)}>やめる</button>
        <button class="btn primary" disabled={!freeName.trim()} onclick={() => onFreeName(freeName.trim())}>この名前で次へ</button>
      </div>
    </div>
  {:else if !showAll}
    <p class="lead">{lead}</p>
    {#if onAll}
      <button class="btn big primary all" onclick={onAll}>全部の得意先</button>
    {/if}
    <div class="favorites">
      {#each favorites as c (c.code)}
        <button class="btn big fav" onclick={() => onPick(c)}>
          <span class="name">{c.name}</span>
        </button>
      {/each}
    </div>
    <button class="btn big other" onclick={() => (showAll = true)}>ほかの得意先</button>
    {#if onFreeName}
      <button class="btn big other" onclick={() => (writing = true)}>台帳にない名前を書く</button>
    {/if}
  {:else}
    <div class="search">
      <label class="grow">
        <span class="label">名前でさがす</span>
        <input class="input" bind:value={query} oninput={search} placeholder="例：商店" />
      </label>
      {#if favorites.length > 0}
        <button class="btn" onclick={() => (showAll = false)}>お得意様にもどる</button>
      {/if}
      {#if onAll}<button class="btn primary" onclick={onAll}>全部の得意先</button>{/if}
      {#if onFreeName}<button class="btn" onclick={() => (writing = true)}>台帳にない名前</button>{/if}
    </div>
    <div class="list stack">
      {#each all as c (c.code)}
        <button class="btn row" onclick={() => onPick(c)}>
          <span class="name">{c.name}</span>
          {#if c.address1}<span class="sub">{c.address1}</span>{/if}
        </button>
      {:else}
        <p>見つかりません。</p>
      {/each}
    </div>
  {/if}
</main>

<style>
  main {
    max-width: 1100px;
    margin: 0 auto;
    padding: 24px 32px 48px;
  }
  .lead {
    font-size: 30px;
    margin: 0 0 16px;
  }
  .favorites {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
  .fav {
    min-height: 128px;
    font-size: 36px;
  }
  .other {
    margin-top: 28px;
    width: 100%;
    background: var(--card);
  }
  .all {
    width: 100%;
    margin-bottom: 20px;
  }
  .row2 {
    display: grid;
    grid-template-columns: 1fr 2fr;
    gap: 20px;
  }
  .search {
    display: flex;
    align-items: flex-end;
    gap: 20px;
    margin-bottom: 20px;
  }
  .grow {
    flex: 1;
  }
  .row {
    justify-content: space-between;
    padding: 16px 32px;
  }
  .row .sub {
    font-size: 22px;
    font-weight: 400;
  }
</style>
