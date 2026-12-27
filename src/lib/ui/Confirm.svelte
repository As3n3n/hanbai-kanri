<script lang="ts">
  // 取り消し・削除の確認画面。「何が消えるか」を大きく出す
  import type { Snippet } from 'svelte'

  let {
    question,
    children,
    yesLabel,
    noLabel = 'やめる（消さない）',
    danger = true,
    onYes,
    onNo,
  }: {
    question: string
    children: Snippet
    yesLabel: string
    noLabel?: string
    danger?: boolean
    onYes: () => void
    onNo: () => void
  } = $props()
</script>

<div class="overlay" role="dialog" aria-modal="true">
  <div class="box stack">
    <h2>{question}</h2>
    <div class="card what">{@render children()}</div>
    <div class="buttons">
      <button class="btn big" onclick={onNo}>{noLabel}</button>
      <button class="btn big" class:danger class:primary={!danger} onclick={onYes}>{yesLabel}</button>
    </div>
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(17, 17, 17, 0.55);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
    padding: var(--pad-y) var(--pad-x);
  }
  .box {
    background: var(--bg);
    border-radius: var(--radius);
    padding: var(--box-pad);
    max-height: 100%;
    width: min(920px, 100%);
  }
  h2 {
    font-size: var(--fs-title);
    margin: 0;
  }
  .what {
    min-height: 0;
    overflow-y: auto;
    font-size: 32px;
    font-weight: 700;
    background: var(--card-strong);
  }
  .buttons {
    flex-shrink: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
</style>
