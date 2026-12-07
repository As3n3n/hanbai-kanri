<script lang="ts">
  // 画面の上部。題名・「もどる」ボタン・ウィザードの現在地（いま 2/4）
  let {
    title,
    onBack,
    backLabel = 'もどる',
    step,
  }: {
    title: string
    onBack?: () => void
    backLabel?: string
    step?: { current: number; total: number }
  } = $props()
</script>

<header>
  {#if onBack}
    <button class="btn back" onclick={onBack}>← {backLabel}</button>
  {/if}
  <h1>{title}</h1>
  {#if step}
    <div class="step" aria-label="いま {step.current} / {step.total}">
      いま <strong>{step.current}</strong> / {step.total}
    </div>
  {/if}
</header>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 28px;
    padding: 20px 32px;
    background: var(--card);
  }
  h1 {
    flex: 1;
    margin: 0;
    font-size: var(--fs-title);
  }
  .back {
    min-width: 200px;
  }
  .step {
    font-size: 30px;
    padding: 8px 24px;
    background: #fff;
    border-radius: var(--radius);
  }
  .step strong {
    font-size: 40px;
  }
</style>
