<script lang="ts">
  import ScreenHeader from '../lib/ui/ScreenHeader.svelte'
  let { title, onBack }: { title: string; onBack: () => void } = $props()
</script>

<ScreenHeader {title} {onBack} />
<main>
  <div class="card">
    <p>この機能は、これから作ります。</p>
  </div>
  <button class="btn big primary" onclick={onBack}>ホームにもどる</button>
</main>

<style>
  main {
    max-width: 960px;
    margin: 40px auto;
    padding: 0 32px;
    display: flex;
    flex-direction: column;
    gap: 32px;
  }
  p {
    margin: 0;
    font-size: 30px;
  }
</style>
