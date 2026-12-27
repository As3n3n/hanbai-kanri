<script lang="ts">
  // 1. 得意先を選ぶ：お得意様を大きいボタンで。「ほかの得意先」で全部の一覧（名前で検索）
  //  見積書では「台帳にない名前を書く」、売上明細・伝票さがしでは「全部の得意先」も出せる
  //  納品書では「台帳にない名前」を台帳に入れてから選べる（見積書で書いた名前が候補に出る）
  import { onMount } from 'svelte'
  import { api, errorText, type Customer, type NewName } from '../../lib/api'
  import { jpDate } from '../../lib/format'
  import Confirm from '../../lib/ui/Confirm.svelte'

  let {
    onPick,
    lead = 'どこの納品書ですか？',
    onFreeName,
    onAll,
    allowNew = false,
  }: {
    onPick: (c: Customer) => void
    lead?: string
    onFreeName?: (name: string) => void
    onAll?: () => void
    /** 台帳にない名前を、台帳に入れてから選べるようにする（納品書） */
    allowNew?: boolean
  } = $props()

  let adding = $state(false)
  let newNames = $state<NewName[]>([])
  let newName = $state('')
  let newHonorific = $state('様')
  let askAdd = $state<{ name: string; honorific: string } | null>(null)

  async function startAdding() {
    adding = true
    newName = ''
    newHonorific = '様'
    try {
      newNames = await api.customersUnregistered()
    } catch (e) {
      error = errorText(e)
    }
  }

  async function addAndPick() {
    if (!askAdd) return
    const { name, honorific } = askAdd
    askAdd = null
    try {
      onPick(await api.customerAddQuick(name, honorific))
    } catch (e) {
      error = errorText(e)
    }
  }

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

<main class:fill={!showAll && !adding && !writing}>
  {#if error}<p class="msg-error">{error}</p>{/if}
  {#if loaded && all.length === 0 && !query}
    <div class="card">
      <p>得意先台帳がまだ入っていません。</p>
      <p>管理者メニューの「台帳の取り込み」から入れてください。</p>
    </div>
  {:else if adding}
    <div class="stack free">
      {#if newNames.length > 0}
        <p class="lead">見積書で書いた名前から選ぶ</p>
        {#each newNames as n (n.name)}
          <button class="btn big row" onclick={() => (askAdd = { name: n.name, honorific: n.honorific })}>
            <span class="name">{n.name} {n.honorific}</span>
            <span class="sub">見積書 {jpDate(n.last_date, false)}</span>
          </button>
        {/each}
        <p class="lead">または、名前を書く</p>
      {/if}
      <label>
        <span class="label">得意先の名前（台帳にない名前）</span>
        <input class="input" bind:value={newName} placeholder="例：〇〇呉服店" {@attach (el) => el.focus()} />
      </label>
      <div class="hon">
        <span class="label">敬称</span>
        {#each ['様', '御中'] as h (h)}
          <button class="btn" class:primary={newHonorific === h} aria-pressed={newHonorific === h} onclick={() => (newHonorific = h)}>
            {newHonorific === h ? '✔ ' : ''}{h}
          </button>
        {/each}
      </div>
      <div class="row2">
        <button class="btn" onclick={() => (adding = false)}>やめる</button>
        <button class="btn primary" disabled={!newName.trim()} onclick={() => (askAdd = { name: newName.trim(), honorific: newHonorific })}>
          この名前で次へ
        </button>
      </div>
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
    <div class="favorites" style:--rows={Math.ceil(favorites.length / 2)}>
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
    {#if allowNew}
      <button class="btn big other" onclick={startAdding}>台帳にない名前（見積書で書いた名前など）</button>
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
      {#if allowNew}<button class="btn" onclick={startAdding}>台帳にない名前</button>{/if}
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

{#if askAdd}
  <Confirm question="この名前を得意先台帳に入れて、納品書をつくりますか？" yesLabel="台帳に入れて次へ" noLabel="やめる" danger={false} onYes={addAndPick} onNo={() => (askAdd = null)}>
    <div>{askAdd.name} {askAdd.honorific}</div>
    <div class="sub-note">住所・電話などは、あとで管理者メニューの「得意先台帳」から入れられます。</div>
  </Confirm>
{/if}

<style>
  .hon {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .hon .btn {
    min-width: 160px;
  }
  .sub-note {
    font-size: 24px;
    font-weight: 400;
    margin-top: 12px;
  }
  main {
    --w: 1100px;
  }
  .lead {
    font-size: 30px;
    margin: 0;
  }
  .favorites {
    display: grid;
    grid-template-columns: 1fr 1fr;
    /* 段の高さは 72〜128px。画面が低いときは、はみ出さずに低くなる */
    grid-auto-rows: minmax(72px, 1fr);
    flex: 1 1 0;
    min-height: min-content;
    max-height: calc(var(--rows) * 128px + (var(--rows) - 1) * var(--gap));
    gap: var(--gap);
  }
  .fav {
    min-height: 72px;
    line-height: 1.25;
    font-size: 36px;
  }
  .other {
    width: 100%;
    background: var(--card);
  }
  .all {
    width: 100%;
  }
  .row2 {
    display: grid;
    grid-template-columns: 1fr 2fr;
    gap: 20px;
  }
  .search {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--gap);
    position: sticky;
    top: calc(-1 * var(--pad-y));
    z-index: 1;
    background: var(--bg);
    padding-bottom: var(--gap);
  }
  .grow {
    flex: 1;
    min-width: 280px;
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
