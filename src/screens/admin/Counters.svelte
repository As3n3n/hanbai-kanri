<script lang="ts">
  // 番号の続き（納品書 N00852〜、見積書 M00046〜 など）
  import { onMount } from 'svelte'
  import { api, errorText, type Counter } from '../../lib/api'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'

  let { onBack }: { onBack: () => void } = $props()

  const NAMES: Record<string, string> = {
    delivery: '納品書',
    estimate: '見積書',
    invoice: '合計請求書',
    payment: '入金',
  }

  let counters = $state<Counter[]>([])
  let inputs = $state<Record<string, string>>({})
  let message = $state<{ ok: boolean; text: string } | null>(null)

  async function load() {
    counters = await api.countersList()
    inputs = Object.fromEntries(counters.map((c) => [c.kind, String(c.next)]))
  }
  onMount(load)

  const fmt = (c: Counter, n: number) => c.prefix + String(n).padStart(c.width, '0')

  async function save(c: Counter) {
    const n = Number(inputs[c.kind])
    if (!Number.isInteger(n) || n < 1) {
      message = { ok: false, text: '番号は 1 以上の数字で入れてください' }
      return
    }
    try {
      await api.counterSet(c.kind, n)
      message = { ok: true, text: `${NAMES[c.kind]}の次の番号を ${fmt(c, n)} にしました。` }
      await load()
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
  }
</script>

<ScreenHeader title="番号の続き" {onBack} />
<main class="stack">
  <p>次に保存する伝票の番号です。同じ番号は二度と使いません。</p>
  {#if message}<p class={message.ok ? 'msg-ok' : 'msg-error'}>{message.text}</p>{/if}
  {#each counters as c (c.kind)}
    <div class="card row">
      <div class="name">{NAMES[c.kind] ?? c.kind}</div>
      <div class="now">次は <strong>{fmt(c, c.next)}</strong></div>
      <input class="input num" inputmode="numeric" bind:value={inputs[c.kind]} aria-label="{NAMES[c.kind]}の次の番号" />
      <button class="btn" onclick={() => save(c)}>変える</button>
    </div>
  {/each}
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
  .row {
    display: grid;
    grid-template-columns: 200px 1fr 200px auto;
    align-items: center;
    gap: 20px;
  }
  .name {
    font-size: 28px;
    font-weight: 700;
  }
  .now strong {
    font-size: 34px;
  }
  .num {
    background: #fff;
  }
</style>
