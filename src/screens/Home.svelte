<script lang="ts">
  // ホーム画面。大きなボタンを縦に並べる（要件 1章）
  let { go }: { go: (screen: string) => void } = $props()

  const items = [
    { key: 'delivery', label: '納品書をつくる', primary: true },
    { key: 'invoice', label: '合計請求書をつくる（20日締め）' },
    { key: 'payment', label: '入金を記録する' },
    { key: 'estimate', label: '見積書をつくる' },
    { key: 'sales', label: '売上明細を見る' },
    { key: 'search', label: '前の伝票をさがす・印刷しなおす' },
  ]
</script>

<main>
  <h1>販売管理</h1>
  <nav class="stack">
    {#each items as item (item.key)}
      <button class="btn big" class:primary={item.primary} onclick={() => go(item.key)}>
        {item.label}
      </button>
    {/each}
  </nav>
  <div class="admin">
    <button class="btn" onclick={() => go('admin')}>管理者メニュー</button>
  </div>
</main>

<style>
  main {
    max-width: 960px;
    margin: 0 auto;
    padding: 32px 32px 120px;
  }
  h1 {
    font-size: 40px;
    margin: 0 0 28px;
  }
  nav .btn {
    justify-content: flex-start;
    padding-left: 48px;
  }
  /* 右下に控えめに置く（高さ 64px 以上・文字ラベルは守る） */
  .admin {
    position: fixed;
    right: 24px;
    bottom: 24px;
  }
  .admin .btn {
    min-height: 64px;
    font-size: 24px;
    font-weight: 400;
    background: var(--card);
  }
</style>
