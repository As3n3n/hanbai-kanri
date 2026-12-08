<script lang="ts">
  // 売れ筋・お得意様の傾向（管理者メニューで ON のときだけホームに出る）
  //  気づき：しばらく注文のないお得意様・今月よく出ている商品・去年より増えた／減ったお得意様
  //  売れ筋：期間を選ぶ → 金額の多い順（去年の同じ時期とくらべる）
  //  お得意様ごと：得意先を選ぶ → 月ごとの売上・よく買う商品・そろそろ注文がありそうな商品
  import { api, errorText, type BestSeller, type CustomerTrend, type Hints, type Range } from '../../lib/api'
  import { jpDate, yen } from '../../lib/format'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import PeriodPicker from '../../lib/ui/PeriodPicker.svelte'
  import StepCustomer from '../delivery/StepCustomer.svelte'

  let { onHome }: { onHome: () => void } = $props()

  type Mode = 'menu' | 'hints' | 'sellers' | 'customer'
  let mode = $state<Mode>('menu')
  let step = $state(1)
  let error = $state('')

  let hints = $state<Hints | null>(null)
  let sellers = $state<BestSeller[] | null>(null)
  let rangeLabel = $state('')
  let trend = $state<CustomerTrend | null>(null)

  const TOTALS: Record<Mode, number> = { menu: 1, hints: 2, sellers: 3, customer: 3 }
  const TITLES: Record<Mode, string[]> = {
    menu: ['何を見ますか'],
    hints: ['', '気づき（いまの様子）'],
    sellers: ['', '期間を選ぶ', '売れ筋（よく売れている商品）'],
    customer: ['', '得意先を選ぶ', 'お得意様の傾向'],
  }

  function start(m: Mode) {
    mode = m
    step = 2
    error = ''
    if (m === 'hints') loadHints()
  }

  async function loadHints() {
    hints = null
    try {
      hints = await api.insightsHints()
    } catch (e) {
      error = errorText(e)
    }
  }

  async function showSellers(r: Range, label: string) {
    rangeLabel = label
    sellers = null
    error = ''
    step = 3
    try {
      sellers = await api.insightsBestSellers(r.from, r.to)
    } catch (e) {
      error = errorText(e)
    }
  }

  async function showCustomer(code: string) {
    mode = 'customer'
    trend = null
    error = ''
    step = 3
    try {
      trend = await api.insightsCustomer(code)
    } catch (e) {
      error = errorText(e)
    }
  }

  function back() {
    if (mode === 'menu') onHome()
    else if (step <= 2) {
      mode = 'menu'
      step = 1
    } else step -= 1
  }

  /** 去年とくらべた増え方（去年が 0 なら出さない） */
  function change(now: number, before: number): string {
    if (before <= 0) return now > 0 ? '去年の同じ時期は なし' : ''
    const pct = Math.round(((now - before) / before) * 100)
    if (pct === 0) return '去年の同じ時期と 同じくらい'
    return pct > 0 ? `去年の同じ時期より ${pct}% 多い` : `去年の同じ時期より ${-pct}% 少ない`
  }

  /** 棒グラフの金額は「万円」でみじかく */
  function man(n: number): string {
    if (n === 0) return '0'
    if (n < 10_000) return `${yen(n)}円`
    return `${(n / 10_000).toFixed(n < 100_000 ? 1 : 0)}万`
  }

  let maxMonth = $derived(Math.max(1, ...(trend?.months ?? []).map((m) => m.total)))
</script>

<ScreenHeader
  title={mode === 'menu' ? '売れ筋・お得意様の傾向' : TITLES[mode][step - 1]}
  onBack={back}
  backLabel={mode === 'menu' ? 'ホームにもどる' : 'もどる'}
  step={mode === 'menu' ? undefined : { current: step, total: TOTALS[mode] }}
/>
{#if mode === 'sellers' && step === 3}
  <div class="who">期間：<strong>{rangeLabel}</strong></div>
{/if}

{#if mode === 'menu'}
  <main class="menu stack">
    <p class="lead">何を見ますか？</p>
    <button class="btn big" onclick={() => start('hints')}>気づき（いまの様子をまとめて見る）</button>
    <button class="btn big" onclick={() => start('sellers')}>売れ筋（よく売れている商品）</button>
    <button class="btn big" onclick={() => start('customer')}>お得意様ごとの傾向</button>
    <p class="hint">これまでの納品書から計算しています。納品書がふえるほど、くわしくなります。</p>
  </main>
{:else if mode === 'sellers' && step === 2}
  <PeriodPicker onPick={showSellers} />
{:else if mode === 'customer' && step === 2}
  <StepCustomer lead="どのお得意様の傾向を見ますか？" onPick={(c) => showCustomer(c.code)} />
{:else}
  <main>
    {#if error}<p class="msg-error">{error}</p>{/if}

    {#if mode === 'hints'}
      {#if !hints}
        {#if !error}<p>まとめています…</p>{/if}
      {:else}
        <div class="columns">
          <section class="stack">
            <h2>いつもより注文の間があいているお得意様</h2>
            {#each hints.quiet as q (q.code)}
              <button class="card pick" onclick={() => showCustomer(q.code)}>
                <span class="nm">{q.name}</span>
                <span>最後の注文：{jpDate(q.last_date, false)}（<strong>{q.days_since}日前</strong>）</span>
                <span>いつもは 約{q.avg_interval}日ごと</span>
              </button>
            {:else}
              <div class="card">いまは、ありません。</div>
            {/each}

            <h2>去年の同じ時期より</h2>
            {#each hints.up as c (c.code)}
              <button class="card pick" onclick={() => showCustomer(c.code)}>
                <span class="nm">{c.name}<span class="tag up">ふえた</span></span>
                <span>今年 {yen(c.this_year)}円 ／ 去年 {yen(c.last_year)}円</span>
              </button>
            {/each}
            {#each hints.down as c (c.code)}
              <button class="card pick" onclick={() => showCustomer(c.code)}>
                <span class="nm">{c.name}<span class="tag down">へった</span></span>
                <span>今年 {yen(c.this_year)}円 ／ 去年 {yen(c.last_year)}円</span>
              </button>
            {/each}
            {#if hints.up.length + hints.down.length === 0}
              <div class="card">くらべられるデータがまだありません。</div>
            {/if}
          </section>
          <section class="stack">
            <h2>今月（{jpDate(hints.hot_from, false)}〜）よく出ている商品</h2>
            {#each hints.hot as s, i (s.code + s.name)}
              <div class="card seller">
                <span class="rank">{i + 1}</span>
                <span class="nm">{s.name}</span>
                <span class="q">{yen(s.quantity)}{s.unit}</span>
                <span class="a">{yen(s.amount)}円</span>
              </div>
            {:else}
              <div class="card">今月はまだ納品書がありません。</div>
            {/each}
          </section>
        </div>
      {/if}
    {:else if mode === 'sellers'}
      {#if !sellers}
        {#if !error}<p>まとめています…</p>{/if}
      {:else}
        <p class="hint">金額（税抜）の多い順。送料・加工代は入れていません。</p>
        <div class="list stack">
          {#each sellers as s, i (s.code + s.name)}
            <div class="card seller">
              <span class="rank">{i + 1}</span>
              <span class="body">
                <span class="nm">{s.name}</span>
                <span class="meta">{s.customers}軒に {s.times}回　{change(s.amount, s.prev_amount)}</span>
              </span>
              <span class="q">{yen(s.quantity)}{s.unit}</span>
              <span class="a">{yen(s.amount)}円</span>
            </div>
          {:else}
            <div class="card">この期間の納品書はありません。</div>
          {/each}
        </div>
      {/if}
    {:else if mode === 'customer'}
      {#if !trend}
        {#if !error}<p>まとめています…</p>{/if}
      {:else}
        <div class="columns">
          <section class="stack">
            <div class="card big-total">
              <div class="nm">{trend.name}</div>
              <div class="label">今年の売上（税込）</div>
              <div class="grand">{yen(trend.year_total)} 円</div>
              <div>{change(trend.year_total, trend.last_year_total)}{#if trend.last_year_total > 0}（去年 {yen(trend.last_year_total)} 円）{/if}</div>
            </div>
            <div class="card facts">
              <div>注文：<strong>{trend.order_count}回</strong></div>
              {#if trend.last_date}
                <div>最後の注文：<strong>{jpDate(trend.last_date, false)}</strong>（{trend.days_since_last}日前）</div>
              {/if}
              {#if trend.avg_interval}<div>いつもは 約<strong>{trend.avg_interval}日ごと</strong>に注文</div>{/if}
            </div>
            <h2>月ごとの売上（この12か月）</h2>
            <div class="card chart">
              {#each trend.months as m (m.month)}
                <div class="bar-col">
                  <span class="bar-val">{m.total > 0 ? man(m.total) : ''}</span>
                  <span class="bar" style:height={`${Math.round((m.total / maxMonth) * 180)}px`}></span>
                  <span class="bar-m">{Number(m.month.slice(5))}月</span>
                </div>
              {/each}
            </div>
          </section>
          <section class="stack">
            {#if trend.due.length > 0}
              <h2>そろそろ注文がありそうな商品</h2>
              {#each trend.due as h (h.code + h.name)}
                <div class="card habit due">
                  <span class="nm">{h.name}</span>
                  <span>いつもは 約{h.avg_days}日ごと。最後は <strong>{h.days_since}日前</strong>（{jpDate(h.last_date, false)}）</span>
                </div>
              {/each}
            {/if}
            <h2>よく買う商品</h2>
            {#each trend.habits as h (h.code + h.name)}
              <div class="card habit">
                <span class="nm">{h.name}</span>
                <span>{h.times}回　合わせて {yen(h.quantity)}{h.unit}　最後は {jpDate(h.last_date, false)}</span>
              </div>
            {:else}
              <div class="card">まだ納品書がありません。</div>
            {/each}
          </section>
        </div>
      {/if}
    {/if}
  </main>
{/if}

<style>
  main {
    padding: 20px 32px 40px;
  }
  .menu {
    max-width: 1000px;
    margin: 0 auto;
    padding: 24px 32px 48px;
  }
  .lead {
    font-size: 30px;
    margin: 0;
  }
  .hint {
    margin: 0 0 12px;
  }
  .who {
    padding: 12px 32px;
    font-size: 26px;
  }
  h2 {
    font-size: 30px;
    margin: 12px 0 0;
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 32px;
    align-items: start;
  }
  .pick {
    display: flex;
    flex-direction: column;
    gap: 4px;
    border: none;
    font: inherit;
    color: var(--text);
    text-align: left;
    cursor: pointer;
  }
  .nm {
    font-size: 30px;
    font-weight: 700;
  }
  .tag {
    margin-left: 16px;
    padding: 2px 14px;
    border-radius: 999px;
    background: #fff;
    font-size: 22px;
  }
  .tag.down {
    color: var(--danger);
  }
  .list {
    gap: 12px;
    max-height: calc(100vh - 300px);
    overflow-y: auto;
    padding-right: 8px;
  }
  .seller {
    display: grid;
    grid-template-columns: 56px minmax(0, 1fr) auto auto;
    gap: 20px;
    align-items: center;
    padding: 14px 22px;
  }
  .rank {
    font-size: 32px;
    font-weight: 700;
    text-align: center;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .meta {
    font-size: 22px;
  }
  .q,
  .a {
    font-size: 32px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    text-align: right;
    white-space: nowrap;
  }
  .q {
    min-width: 140px;
  }
  .a {
    min-width: 220px;
  }
  .big-total {
    background: var(--card-strong);
  }
  .grand {
    font-size: 56px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .facts {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  /* 棒グラフ：太い棒と、上に金額・下に月を文字で出す（色だけに頼らない） */
  .chart {
    display: grid;
    grid-template-columns: repeat(12, minmax(0, 1fr));
    align-items: end;
    gap: 6px;
    height: 300px;
  }
  .bar-col {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
    height: 100%;
  }
  .bar-val {
    font-size: 22px;
    font-weight: 700;
    white-space: nowrap;
  }
  .bar {
    width: 70%;
    min-height: 6px;
    border-radius: 6px 6px 0 0;
    background: var(--primary);
  }
  .bar-m {
    font-size: 22px;
  }
  .habit {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 14px 22px;
  }
  .habit.due {
    background: #fff4d6;
  }
</style>
