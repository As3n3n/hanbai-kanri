<script lang="ts">
  // 販売らくだの過去の伝票の取り込み。ファイルを選ぶ → 件数と合計を確かめる → 取り込む
  import { api, errorText, type PastGroup, type PastReport } from '../../lib/api'
  import { jpDate, yen } from '../../lib/format'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'

  let { onBack }: { onBack: () => void } = $props()

  let paths = $state<string[]>([])
  let report = $state<PastReport | null>(null)
  let done = $state(false)
  let busy = $state(false)
  let error = $state('')

  let groups = $derived(
    report
      ? ([
          ['納品書', report.deliveries],
          ['合計請求書', report.invoices],
          ['入金', report.payments],
        ].filter(([, g]) => g) as [string, PastGroup][])
      : [],
  )

  async function run(commit: boolean) {
    busy = true
    error = ''
    try {
      report = await api.pastImport(paths, commit)
      done = commit
    } catch (e) {
      error = errorText(e)
    }
    busy = false
  }

  async function pick() {
    error = ''
    try {
      const picked = await api.pastPickFiles()
      if (picked.length === 0) return
      paths = picked
      report = null
      done = false
      await run(false)
    } catch (e) {
      error = errorText(e)
    }
  }
</script>

<ScreenHeader title="過去の伝票の取り込み" {onBack} />
<main class="fill">
  <div class="stack body">
  {#if !report}
    <div class="card">
      <p>販売らくだの「〇〇一覧」→「ホーム」→「エクスポート」の<strong>「明細有」</strong>で書き出したファイルを使います。</p>
      <p>納品書・合計請求書・入金のファイルを<strong>まとめて</strong>選んでください（Ctrl キーを押しながら選びます）。</p>
      <p>選んだあとに件数と合計を出します。まだ取り込みません。</p>
    </div>
  {:else}
    <div class="card">
      <p class={done ? 'msg-ok' : 'lead'}>
        {done ? '取り込みました。「前の伝票をさがす」と「売上明細」で見られます。' : '販売らくだの一覧の「表示枚数」「表示合計金額」と同じか、確かめてください。'}
      </p>
      <table>
        <thead><tr><th>伝票</th><th>枚数</th><th>合計金額</th><th>取り込む枚数</th></tr></thead>
        <tbody>
          {#each groups as [name, g] (name)}
            <tr>
              <td>{name}</td>
              <td class="n">{yen(g.found)} 枚</td>
              <td class="n">{yen(g.found_total)} 円</td>
              <td class="n">{yen(g.imported)} 枚{#if g.empty}<span class="sub">（空の伝票 {g.empty} 枚）</span>{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if report.open_notes.length > 0}
      <div class="card">
        <p>
          最後の締め日（{jpDate(report.last_closing ?? '', false)}）より後の納品書 {report.open_notes.length} 枚は、<strong>「まだ請求していない」</strong>として入れます。次の合計請求書に入ります。
        </p>
        <ul>
          {#each report.open_notes as n (n.number)}
            <li>{jpDate(n.date, false)}　{n.number}　{n.customer_name}　{yen(n.total)} 円</li>
          {/each}
        </ul>
      </div>
    {/if}
    <div class="card">
      <ul>
        <li>ほかの納品書は締め済みとして入れます。未入金には出ません。</li>
        {#if report.next_number}<li>次につくる納品書の番号は {report.next_number} になります。</li>{/if}
        {#if report.renumbered.length}<li>番号が重なっていたので枝番を付けるもの：{report.renumbered.join('、')}</li>{/if}
        {#if report.conflicts.length}<li><strong>このアプリにもうある番号なので取り込まないもの：{report.conflicts.join('、')}</strong></li>{/if}
        {#if report.unknown_customers.length}<li>得意先台帳にない得意先：{report.unknown_customers.join('、')}</li>{/if}
        {#if report.adjusted_lines}<li>数量×単価が金額と合わない {report.adjusted_lines} 行は、金額のほうに合わせます（元の数は備考に残します）。</li>{/if}
        {#each report.ignored as i (i)}<li>使わないファイル：{i}</li>{/each}
      </ul>
    </div>
  {/if}
  </div>
  {#if busy}<p>調べています…</p>{/if}
  {#if error}<div class="card"><p class="msg-error">{error}</p></div>{/if}
  <div class="row">
    {#if report && !done}
      <button class="btn big primary" disabled={busy} onclick={() => run(true)}>取り込む</button>
    {/if}
    {#if !done}
      <button class="btn big" disabled={busy} onclick={pick}>{report ? 'ファイルを選びなおす' : 'ファイルを選ぶ'}</button>
    {/if}
  </div>
</main>

<style>
  main {
    --w: 1300px;
  }
  .body {
    flex: 0 1 auto;
    min-height: 0;
    overflow-y: auto;
  }
  p {
    margin: 0 0 8px;
  }
  .lead {
    font-weight: bold;
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th,
  td {
    padding: 8px 12px;
    text-align: left;
    border-bottom: 1px solid currentColor;
  }
  .row {
    display: flex;
    gap: 20px;
  }
  .n {
    text-align: right;
  }
  .sub {
    font-size: 22px;
  }
  ul {
    margin: 0;
    padding-left: 1.4em;
  }
</style>
