<script lang="ts">
  // 保存したあと：そのまま印刷（または PDF を開く）。結果を大きく出す
  import { onMount } from 'svelte'
  import { api, errorText, type Saved } from '../../lib/api'

  let {
    saved,
    onAgain,
    onHome,
    homeLabel = 'ホームにもどる',
    what = '納品書',
    print: printFn = (id, toPdf) => api.deliveryPrint(id, toPdf),
  }: {
    saved: Saved & { toPdf: boolean }
    onAgain: () => void
    onHome: () => void
    homeLabel?: string
    /** 納品書・見積書 */
    what?: string
    print?: (id: number, toPdf: boolean) => Promise<string>
  } = $props()

  let status = $state<{ busy: boolean; ok: boolean; text: string }>({ busy: true, ok: false, text: '' })

  async function print(toPdf: boolean) {
    status = { busy: true, ok: false, text: toPdf ? 'PDF をつくっています…' : '印刷しています…' }
    try {
      await printFn(saved.id, toPdf)
      status = { busy: false, ok: true, text: toPdf ? 'PDF を開きました' : '印刷しました' }
    } catch (e) {
      status = { busy: false, ok: false, text: errorText(e) }
    }
  }

  onMount(() => print(saved.toPdf))
</script>

<main class="stack">
  <div class="card saved">
    <div>{what} <strong>{saved.number}</strong> を保存しました。</div>
  </div>
  <div class="card status" class:ok={status.ok} class:ng={!status.busy && !status.ok}>
    {#if !status.busy && !status.ok}<div class="mark">印刷できませんでした</div>{/if}
    <div>{status.text}</div>
  </div>
  <div class="row">
    <button class="btn big" disabled={status.busy} onclick={() => print(false)}>もう一度印刷する</button>
    <button class="btn big" disabled={status.busy} onclick={() => print(true)}>画面で見る（PDF）</button>
  </div>
  <div class="row">
    <button class="btn big primary" onclick={onAgain}>続けて次の{what}をつくる</button>
    <button class="btn big" onclick={onHome}>{homeLabel}</button>
  </div>
</main>

<style>
  main {
    max-width: 1100px;
    margin: 0 auto;
    padding: 32px;
  }
  .saved {
    font-size: 36px;
  }
  .status {
    font-size: 32px;
    font-weight: 700;
    white-space: pre-line;
  }
  .status.ok {
    color: var(--ok);
  }
  .status.ng {
    color: var(--danger);
  }
  .mark {
    font-size: 36px;
  }
  .row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
</style>
