<script lang="ts">
  // お得意様ボタン（納品書の最初の画面に出す得意先）と並び順
  import { onMount } from 'svelte'
  import { api, errorText, type Customer } from '../../lib/api'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'

  let { onBack }: { onBack: () => void } = $props()

  let favs = $state<Customer[]>([])
  let all = $state<Customer[]>([])
  let query = $state('')
  let message = $state<{ ok: boolean; text: string } | null>(null)

  onMount(async () => {
    favs = await api.customersFavorites()
    all = await api.customersList('')
  })

  let candidates = $derived(
    all.filter(
      (c) => !favs.some((f) => f.code === c.code) && (!query.trim() || c.name.includes(query.trim())),
    ),
  )

  function move(i: number, d: number) {
    const j = i + d
    if (j < 0 || j >= favs.length) return
    const next = [...favs]
    ;[next[i], next[j]] = [next[j], next[i]]
    favs = next
  }

  async function save() {
    try {
      await api.favoritesSet(favs.map((c) => c.code))
      message = { ok: true, text: '保存しました。' }
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
  }
</script>

<ScreenHeader title="お得意様ボタン" {onBack} />
<main class="stack">
  <p>上から順に、納品書の最初の画面にボタンで出ます（6 軒くらいが見やすいです）。</p>
  {#each favs as c, i (c.code)}
    <div class="card row">
      <span class="no">{i + 1}</span>
      <span class="name">{c.name}</span>
      <button class="btn small" disabled={i === 0} onclick={() => move(i, -1)}>上へ</button>
      <button class="btn small" disabled={i === favs.length - 1} onclick={() => move(i, 1)}>下へ</button>
      <button class="btn small" onclick={() => (favs = favs.filter((_, k) => k !== i))}>外す</button>
    </div>
  {/each}
  {#if message}<p class={message.ok ? 'msg-ok' : 'msg-error'}>{message.text}</p>{/if}
  <button class="btn big primary" onclick={save}>この並びで保存する</button>

  <h2>お得意様に足す</h2>
  <input class="input" bind:value={query} placeholder="名前でさがす" />
  <div class="stack">
    {#each candidates.slice(0, 30) as c (c.code)}
      <button class="btn add" onclick={() => (favs = [...favs, c])}>＋ {c.name}</button>
    {/each}
  </div>
</main>

<style>
  main {
    --w: 1000px;
  }
  p {
    margin: 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 20px;
  }
  /* 下の一覧が長くても「保存する」はいつも見えている */
  main > .primary {
    position: sticky;
    bottom: 0;
    z-index: 1;
  }
  .no {
    font-size: 32px;
    font-weight: 700;
    min-width: 48px;
  }
  .name {
    flex: 1;
    font-size: 28px;
    font-weight: 700;
  }
  .small {
    min-height: 64px;
    font-size: 24px;
    padding: 8px 20px;
    background: #fff;
  }
  h2 {
    font-size: 30px;
    margin: 24px 0 0;
  }
  .add {
    justify-content: flex-start;
    background: var(--card);
  }
</style>
