<script lang="ts">
  // メモ行（文字だけの行）。よく使う文言はボタンで選べる
  import { onMount, untrack } from 'svelte'
  import { api, type MemoTemplate } from '../../lib/api'

  let {
    initial = '',
    onDone,
    onCancel,
  }: { initial?: string; onDone: (text: string) => void; onCancel: () => void } = $props()

  let templates = $state<MemoTemplate[]>([])
  let text = $state(untrack(() => initial))
  let error = $state('')

  onMount(async () => {
    templates = await api.memoTemplates()
  })

  function done() {
    if (!text.trim()) {
      error = '文を入れてください'
      return
    }
    onDone(text.trim())
  }
</script>

<div class="stack">
  {#if templates.length > 0}
    <h2>よく使う文から選ぶ</h2>
    <div class="stack">
      {#each templates as t (t.id)}
        <button class="btn tpl" onclick={() => onDone(t.text)}>{t.text}</button>
      {/each}
    </div>
  {/if}
  <h2>自分で書く</h2>
  <input class="input" bind:value={text} placeholder="例：請求書にてご確認下さい" />
  {#if error}<p class="msg-error">{error}</p>{/if}
  <div class="row">
    <button class="btn" onclick={onCancel}>やめる</button>
    <button class="btn primary" onclick={done}>この文を入れる</button>
  </div>
</div>

<style>
  h2 {
    font-size: 30px;
    margin: 8px 0 0;
  }
  .tpl {
    justify-content: flex-start;
    background: var(--card);
    padding-left: 32px;
  }
  .row {
    display: grid;
    grid-template-columns: 1fr 2fr;
    gap: 20px;
  }
</style>
