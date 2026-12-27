<script lang="ts">
  // ホーム画面。大きなボタンを縦に並べる（要件 1章）。右に未入金の一覧と合計
  import { onMount } from 'svelte'
  import { api, type Hints, type UnpaidSummary } from '../lib/api'
  import { yen } from '../lib/format'

  let { go }: { go: (screen: string) => void } = $props()

  const base = [
    { key: 'estimate', label: '見積書をつくる' },
    { key: 'delivery', label: '納品書をつくる' },
    { key: 'invoice', label: '合計請求書をつくる（20日締め）' },
    { key: 'payment', label: '入金を記録する' },
    { key: 'sales', label: '売上明細を見る' },
    { key: 'search', label: '前の伝票をさがす・印刷しなおす' },
  ]

  let unpaid = $state<UnpaidSummary | null>(null)
  /** 売れ筋・お得意様の傾向（管理者メニューで ON のときだけ出す） */
  let insights = $state(false)
  let hints = $state<Hints | null>(null)
  let items = $derived(insights ? [...base, { key: 'insights', label: '売れ筋・お得意様の傾向' }] : base)

  onMount(async () => {
    try {
      unpaid = await api.unpaidSummary()
      insights = await api.insightsEnabled()
      if (insights) hints = await api.insightsHints()
    } catch (e) {
      console.warn(e)
    }
  })
</script>

<main class="fill">
  <h1>販売管理</h1>
  <div class="columns">
    <nav class="stack">
      {#each items as item (item.key)}
        <button class="btn big" onclick={() => go(item.key)}>
          <span class="label-text">{item.label}</span>
          {#if item.key === 'payment' && unpaid && unpaid.count > 0}
            <span class="badge">未入金 {unpaid.count}件</span>
          {/if}
          {#if item.key === 'insights' && hints && hints.quiet.length > 0}
            <span class="badge info">注文の間があいている {hints.quiet.length}軒</span>
          {/if}
        </button>
      {/each}
    </nav>

    <div class="right">
    <section class="card unpaid">
      <h2>未入金</h2>
      {#if unpaid === null}
        <p>読みこんでいます…</p>
      {:else if unpaid.count === 0}
        <p>未入金はありません。</p>
      {:else}
        <div class="total">
          <span>{unpaid.count}件</span>
          <span class="money">{yen(unpaid.total)} 円</span>
        </div>
        <ul>
          {#each unpaid.customers as c (c.customer_code)}
            <li>
              <span class="nm">{c.customer_name}</span>
              <span class="ct">{c.count}件</span>
              <span class="am">{yen(c.total)} 円</span>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
    <button class="btn admin" onclick={() => go('admin')}>管理者メニュー</button>
    </div>
  </div>
</main>

<style>
  main {
    --w: 1600px;
  }
  h1 {
    font-size: var(--fs-money);
    line-height: 1.3;
    margin: 0;
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr);
    gap: 36px;
  }
  /* ボタンは画面の高さを等分する。順番と左の位置はどの大きさでも同じ */
  nav {
    min-height: 0;
  }
  nav .btn {
    flex: 1 1 0;
    min-height: 64px;
    max-height: 104px;
    padding-block: 0;
    line-height: 1.1;
    text-align: left;
    justify-content: space-between;
    padding-left: 48px;
    gap: 20px;
  }
  .badge {
    flex-shrink: 0;
    padding: 6px 18px;
    border-radius: 999px;
    background: var(--danger);
    color: #fff;
    font-size: 26px;
  }
  .badge.info {
    background: #fff;
    color: var(--text);
  }
  .right {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
    min-height: 0;
  }
  .unpaid {
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  h2 {
    margin: 0;
    font-size: 32px;
  }
  .unpaid p {
    margin: 0;
  }
  .total {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    font-size: 28px;
    font-weight: 700;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    min-height: 0;
    overflow-y: auto;
  }
  li {
    display: grid;
    grid-template-columns: 1fr auto auto;
    gap: 16px;
    padding: 10px 4px;
    font-size: 24px;
  }
  li + li {
    border-top: 3px solid var(--bg);
  }
  .nm {
    overflow-wrap: anywhere;
  }
  .am {
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  /* 右下に控えめに置く（高さ 64px 以上・文字ラベルは守る） */
  .admin {
    flex-shrink: 0;
    margin-top: auto;
    align-self: flex-end;
    min-height: 64px;
    font-size: 24px;
    font-weight: 400;
    background: var(--card);
  }
</style>
