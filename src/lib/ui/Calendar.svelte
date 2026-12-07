<script lang="ts">
  // 大きいカレンダー。日付のボタンを 1 回押して選ぶ
  import { untrack } from 'svelte'
  import { parseDate, toIsoDate, today } from '../format'

  let { value, onPick }: { value: string; onPick: (date: string) => void } = $props()

  const initial = untrack(() => parseDate(value)) ?? new Date()
  let year = $state(initial.getFullYear())
  let month = $state(initial.getMonth()) // 0 始まり

  const WEEK = ['日', '月', '火', '水', '木', '金', '土']

  let cells = $derived.by(() => {
    const first = new Date(year, month, 1).getDay()
    const days = new Date(year, month + 1, 0).getDate()
    const list: (string | null)[] = Array(first).fill(null)
    for (let d = 1; d <= days; d++) list.push(toIsoDate(new Date(year, month, d)))
    return list
  })

  function move(delta: number) {
    const d = new Date(year, month + delta, 1)
    year = d.getFullYear()
    month = d.getMonth()
  }

  function goToday() {
    const d = new Date()
    year = d.getFullYear()
    month = d.getMonth()
  }

  const todayIso = today()
</script>

<div class="calendar">
  <div class="head">
    <button class="btn" onclick={() => move(-1)}>← 前の月</button>
    <div class="title">{year}年 {month + 1}月</div>
    <button class="btn" onclick={() => move(1)}>次の月 →</button>
  </div>
  <div class="grid">
    {#each WEEK as w, i (w)}
      <div class="week" class:sun={i === 0} class:sat={i === 6}>{w}</div>
    {/each}
    {#each cells as c, i (i)}
      {#if c}
        <button
          class="day"
          class:selected={c === value}
          class:today={c === todayIso}
          onclick={() => onPick(c)}
        >
          {Number(c.slice(8))}
          {#if c === todayIso}<span class="tag">今日</span>{/if}
        </button>
      {:else}
        <div></div>
      {/if}
    {/each}
  </div>
  <button class="btn" onclick={goToday}>今月を出す</button>
</div>

<style>
  .calendar {
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 900px;
  }
  .head {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 16px;
  }
  .title {
    font-size: 40px;
    font-weight: 700;
    text-align: center;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 10px;
  }
  .week {
    text-align: center;
    font-weight: 700;
  }
  /* 色だけに頼らず、曜日の文字も出している */
  .sun {
    color: var(--danger);
  }
  .sat {
    color: var(--primary);
  }
  .day {
    min-height: 80px;
    font-size: 34px;
    font-weight: 700;
    border-radius: var(--radius);
    background: var(--card);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    line-height: 1.1;
  }
  .day.today {
    background: var(--card-strong);
  }
  .day.selected {
    background: var(--primary);
    color: var(--on-primary);
  }
  .tag {
    font-size: 22px;
    font-weight: 400;
  }
</style>
