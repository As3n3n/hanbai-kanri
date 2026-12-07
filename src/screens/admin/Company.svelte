<script lang="ts">
  // 自社情報（帳票に差し込む。リポジトリには入れない）
  import { onMount } from 'svelte'
  import { api, errorText, type Company } from '../../lib/api'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'

  let { onBack }: { onBack: () => void } = $props()

  let c = $state<Company>({ name: '', postal: '', address: '', tel: '', fax: '' })
  let message = $state<{ ok: boolean; text: string } | null>(null)

  onMount(async () => {
    c = await api.companyGet()
  })

  async function save() {
    try {
      await api.companySave(c)
      message = { ok: true, text: '保存しました。' }
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
  }
</script>

<ScreenHeader title="自社情報" {onBack} />
<main class="stack">
  <label><span class="label">会社名</span><input class="input" bind:value={c.name} /></label>
  <label><span class="label">郵便番号</span><input class="input" bind:value={c.postal} /></label>
  <label><span class="label">住所</span><input class="input" bind:value={c.address} /></label>
  <div class="row">
    <label><span class="label">TEL</span><input class="input" bind:value={c.tel} /></label>
    <label><span class="label">FAX</span><input class="input" bind:value={c.fax} /></label>
  </div>
  {#if message}<p class={message.ok ? 'msg-ok' : 'msg-error'}>{message.text}</p>{/if}
  <button class="btn big primary" onclick={save}>保存する</button>
</main>

<style>
  main {
    max-width: 1000px;
    margin: 24px auto;
    padding: 0 32px 48px;
  }
  .row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
</style>
