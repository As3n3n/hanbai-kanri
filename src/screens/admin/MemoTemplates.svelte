<script lang="ts">
  // メモ行の定型文と、商品一覧の分類の名前
  import { onMount } from 'svelte'
  import { api, errorText, type Category, type MemoTemplate } from '../../lib/api'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import Confirm from '../../lib/ui/Confirm.svelte'

  let { onBack }: { onBack: () => void } = $props()

  let templates = $state<MemoTemplate[]>([])
  let categories = $state<Category[]>([])
  let names = $state<Record<number, string>>({})
  let text = $state('')
  let askDelete = $state<MemoTemplate | null>(null)
  let message = $state<{ ok: boolean; text: string } | null>(null)

  async function load() {
    templates = await api.memoTemplates()
    categories = await api.productCategories()
    names = Object.fromEntries(categories.map((c) => [c.id, c.name]))
  }
  onMount(load)

  async function run(fn: () => Promise<void>, ok: string) {
    try {
      await fn()
      message = { ok: true, text: ok }
      await load()
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
  }

  const range = (c: Category) => (c.code_to ? `${c.code_from}〜${c.code_to}` : `${c.code_from}〜`)
</script>

<ScreenHeader title="メモ行の定型文・分類の名前" {onBack} />
<main class="stack">
  {#if message}<p class={message.ok ? 'msg-ok' : 'msg-error'}>{message.text}</p>{/if}
  <h2>メモ行の定型文</h2>
  {#each templates as t (t.id)}
    <div class="card row">
      <span class="grow">{t.text}</span>
      <button class="btn small" onclick={() => (askDelete = t)}>消す</button>
    </div>
  {/each}
  <div class="row">
    <input class="input grow" bind:value={text} placeholder="新しい文" />
    <button class="btn" onclick={() => run(async () => { await api.memoTemplateAdd(text); text = '' }, '足しました。')}>足す</button>
  </div>

  <h2>商品一覧の分類の名前</h2>
  {#each categories as c (c.id)}
    <div class="card row">
      <span class="range">{range(c)}</span>
      <input class="input grow" bind:value={names[c.id]} />
      <button class="btn small" onclick={() => run(() => api.categoryRename(c.id, names[c.id]), '名前を変えました。')}>変える</button>
    </div>
  {/each}
</main>

{#if askDelete}
  {@const t = askDelete}
  <Confirm
    question="この定型文を消しますか？"
    yesLabel="消す"
    onYes={() => {
      // ダイアログを閉じると t は null になるので、先に取り出しておく
      const id = t.id
      askDelete = null
      run(() => api.memoTemplateDelete(id), '消しました。')
    }}
    onNo={() => (askDelete = null)}
  >
    {t.text}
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
    margin: 16px 0 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .card.row {
    padding: 12px 20px;
  }
  .grow {
    flex: 1;
  }
  .range {
    min-width: 160px;
  }
  .card .input {
    background: #fff;
  }
  .small {
    min-height: 64px;
    font-size: 24px;
    padding: 8px 24px;
    background: #fff;
  }
</style>
