<script lang="ts">
  // 画面の拡大率（100〜200%）と、印刷に使うプリンタ
  import { onMount } from 'svelte'
  import { api, errorText, type PrinterInfo } from '../../lib/api'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'

  let { onBack }: { onBack: () => void } = $props()

  const ZOOMS = [100, 110, 125, 150, 175, 200]
  let zoom = $state(100)
  let printers = $state<PrinterInfo | null>(null)
  let loadingPrinters = $state(true)
  let message = $state<{ ok: boolean; text: string } | null>(null)

  onMount(async () => {
    zoom = await api.uiZoomGet()
    try {
      printers = await api.printersList()
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
    loadingPrinters = false
  })

  async function setZoom(z: number) {
    try {
      await api.uiZoomSet(z)
      zoom = z
      message = { ok: true, text: `画面の大きさを ${z}% にしました。` }
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
  }

  async function setPrinter(name: string | null) {
    try {
      await api.printerSet(name)
      if (printers) printers = { ...printers, selected: name }
      message = { ok: true, text: name ? `「${name}」で印刷します。` : 'Windows の既定のプリンタで印刷します。' }
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
  }
</script>

<ScreenHeader title="画面の大きさ・プリンタ" {onBack} />
<main class="stack">
  {#if message}<p class={message.ok ? 'msg-ok' : 'msg-error'}>{message.text}</p>{/if}

  <h2>画面の大きさ（いま {zoom}%）</h2>
  <p>押すとすぐに変わります。字が大きすぎて画面に入りきらないときは、小さい数にもどしてください。</p>
  <div class="zooms">
    {#each ZOOMS as z (z)}
      <button class="btn" class:primary={zoom === z} aria-pressed={zoom === z} onclick={() => setZoom(z)}>
        {zoom === z ? '✔ ' : ''}{z}%
      </button>
    {/each}
  </div>

  <h2>印刷に使うプリンタ</h2>
  {#if loadingPrinters}
    <p>プリンタを調べています…</p>
  {:else if printers}
    <button
      class="btn printer"
      class:primary={!printers.selected}
      aria-pressed={!printers.selected}
      onclick={() => setPrinter(null)}
    >
      {!printers.selected ? '✔ ' : ''}Windows の既定のプリンタを使う
    </button>
    {#each printers.printers as p (p)}
      <button
        class="btn printer"
        class:primary={printers.selected === p}
        aria-pressed={printers.selected === p}
        onclick={() => setPrinter(p)}
      >
        {printers.selected === p ? '✔ ' : ''}{p}
      </button>
    {/each}
    {#if printers.selected && !printers.printers.includes(printers.selected)}
      <p class="msg-error">選んであるプリンタ「{printers.selected}」が見つかりません。選びなおしてください。</p>
    {/if}
    <p>選んだら、管理者メニューの「テスト印刷」で確かめてください。</p>
  {/if}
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
    font-size: 30px;
    margin: 16px 0 0;
  }
  .zooms {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 16px;
  }
  .printer {
    justify-content: flex-start;
    padding-left: 32px;
    overflow-wrap: anywhere;
  }
</style>
