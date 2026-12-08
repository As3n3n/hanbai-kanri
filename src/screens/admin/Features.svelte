<script lang="ts">
  // 便利機能の ON・OFF。使いこなせないときは OFF にすると、ホームからボタンが消える
  import { onMount } from 'svelte'
  import { api, errorText } from '../../lib/api'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'

  let { onBack }: { onBack: () => void } = $props()

  let insights = $state<boolean | null>(null)
  let message = $state<{ ok: boolean; text: string } | null>(null)

  onMount(async () => {
    insights = await api.insightsEnabled()
  })

  async function setInsights(on: boolean) {
    try {
      await api.insightsSetEnabled(on)
      insights = on
      message = {
        ok: true,
        text: on
          ? 'ON にしました。ホームに「売れ筋・お得意様の傾向」のボタンが出ます。'
          : 'OFF にしました。ホームからボタンを消しました（データは消えません）。',
      }
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
  }
</script>

<ScreenHeader title="便利機能の ON・OFF" {onBack} />
<main class="stack">
  {#if message}<p class={message.ok ? 'msg-ok' : 'msg-error'}>{message.text}</p>{/if}
  <div class="card feature">
    <h2>売れ筋・お得意様の傾向</h2>
    <p>これまでの納品書から、よく売れている商品、お得意様ごとのよく買う商品・注文の間隔、しばらく注文のないお得意様などを表示します。</p>
    {#if insights !== null}
      <div class="row2">
        <button class="btn big" class:primary={insights} aria-pressed={insights} onclick={() => setInsights(true)}>
          {insights ? '✔ ' : ''}ON（使う）
        </button>
        <button class="btn big" class:primary={!insights} aria-pressed={!insights} onclick={() => setInsights(false)}>
          {!insights ? '✔ ' : ''}OFF（使わない）
        </button>
      </div>
    {/if}
  </div>
</main>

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
    font-size: 32px;
    margin: 0;
  }
  .feature {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .row2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
  .row2 .btn:not(.primary) {
    background: #fff;
  }
</style>
