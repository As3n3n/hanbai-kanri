<script lang="ts">
  // 期間を選ぶ：「今月（締め単位）」「先月」「今年」「去年」「期間を指定」（大きいボタン。指定は大きいカレンダーで）
  import { api, errorText, type Range } from '../api'
  import { jpDate, today } from '../format'
  import Calendar from './Calendar.svelte'

  let { onPick }: { onPick: (r: Range, label: string) => void } = $props()

  let custom = $state<{ from: string | null; picking: 'from' | 'to' } | null>(null)
  let error = $state('')

  const presets = [
    { key: 'this', label: '今月（締め単位）' },
    { key: 'last', label: '先月（締め単位）' },
    { key: 'year', label: '今年' },
    { key: 'last_year', label: '去年' },
  ] as const

  async function pick(key: (typeof presets)[number]['key'], label: string) {
    try {
      const r = await api.periodPreset(key)
      onPick(r, `${label}　${jpDate(r.from, false)}〜${jpDate(r.to, false)}`)
    } catch (e) {
      error = errorText(e)
    }
  }

  function pickDay(d: string) {
    if (!custom) return
    if (custom.picking === 'from') custom = { from: d, picking: 'to' }
    else if (custom.from) {
      const [from, to] = custom.from <= d ? [custom.from, d] : [d, custom.from]
      onPick({ from, to }, `${jpDate(from, false)}〜${jpDate(to, false)}`)
    }
  }
</script>

<main class="stack">
  {#if error}<p class="msg-error">{error}</p>{/if}
  {#if custom}
    <div class="cal-layout">
    <div class="cal-side">
    <p class="lead">
      {#if custom.picking === 'from'}
        いつから？（はじめの日を押してください）
      {:else}
        {jpDate(custom.from ?? today(), false)} から、いつまで？（おわりの日を押してください）
      {/if}
    </p>
      <button class="btn" onclick={() => (custom = null)}>やめる</button>
    </div>
      {#key custom.picking}
        <Calendar value={custom.from ?? today()} onPick={pickDay} />
      {/key}
    </div>
  {:else}
    <p class="lead">いつの分を見ますか？</p>
    {#each presets as p (p.key)}
      <button class="btn big" onclick={() => pick(p.key, p.label)}>{p.label}</button>
    {/each}
    <button class="btn big" onclick={() => (custom = { from: null, picking: 'from' })}>期間を指定する</button>
  {/if}
</main>

<style>
  main {
    --w: 1300px;
  }
  main > .btn,
  main > .lead {
    width: 100%;
    max-width: 936px;
    align-self: center;
  }
  .lead {
    font-size: 30px;
    margin: 0;
  }
</style>
