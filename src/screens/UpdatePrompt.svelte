<script lang="ts">
  // 「新しい版があります。更新しますか？」の大きい画面（要件 5章 遠隔アップデート）
  import { onDestroy } from 'svelte'
  import { api, errorText, type UpdateInfo } from '../lib/api'

  let { info, onLater }: { info: UpdateInfo; onLater: () => void } = $props()

  let stage = $state<'ask' | 'installing' | 'error'>('ask')
  let percent = $state<number | null>(null)
  let error = $state('')
  let unlisten: (() => void) | undefined

  async function install() {
    stage = 'installing'
    unlisten = await api.onUpdateProgress((p) => {
      percent = p.total ? Math.min(100, Math.floor((p.downloaded / p.total) * 100)) : null
    })
    try {
      await api.installUpdate()
    } catch (e) {
      error = errorText(e)
      stage = 'error'
    }
  }

  onDestroy(() => unlisten?.())
</script>

<main>
  {#if stage === 'ask'}
    <h1>新しい版があります。<br />更新しますか？</h1>
    <div class="card versions">
      <div>いまの版：<strong>{info.current_version}</strong></div>
      <div>新しい版：<strong>{info.version}</strong></div>
    </div>
    <p>更新の前に、データを自動で保存（バックアップ）します。</p>
    <div class="buttons">
      <button class="btn big primary" onclick={install}>はい（更新する）</button>
      <button class="btn big" onclick={onLater}>あとで</button>
    </div>
  {:else if stage === 'installing'}
    <h1>更新しています</h1>
    <div class="card">
      <p class="progress">
        {percent === null ? 'ダウンロード中…' : `${percent} %`}
      </p>
      <div class="bar"><div class="fill" style:width="{percent ?? 0}%"></div></div>
    </div>
    <p>終わると、自動でもう一度ひらきます。<br />パソコンの電源を切らずに、このままお待ちください。</p>
  {:else}
    <h1>更新できませんでした</h1>
    <div class="card"><p class="msg-error">{error}</p></div>
    <p>いままでの版をそのまま使えます。データはそのままです。</p>
    <div class="buttons">
      <button class="btn big primary" onclick={onLater}>もどる</button>
    </div>
  {/if}
</main>

<style>
  main {
    max-width: 1000px;
    margin: 0 auto;
    padding: 48px 32px;
    display: flex;
    flex-direction: column;
    gap: 32px;
  }
  h1 {
    font-size: 48px;
    line-height: 1.4;
    margin: 0;
  }
  p {
    margin: 0;
    font-size: 28px;
  }
  .versions {
    font-size: 32px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .buttons {
    display: grid;
    grid-template-columns: 2fr 1fr;
    gap: 28px;
  }
  .progress {
    font-size: 48px;
    font-weight: 700;
    margin-bottom: 16px;
  }
  /* 進み具合は太い帯で表す */
  .bar {
    height: 48px;
    background: #fff;
    border-radius: var(--radius);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--primary);
    transition: width 0.3s;
  }
</style>
