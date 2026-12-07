<script lang="ts">
  // 管理者メニューの入口。初回はパスワードを決め、2回目からは入力して入る
  import { onMount } from 'svelte'
  import { api, errorText } from '../../lib/api'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'

  let { onBack, onUnlocked }: { onBack: () => void; onUnlocked: () => void } = $props()

  let passwordSet = $state<boolean | null>(null)
  let password = $state('')
  let password2 = $state('')
  let error = $state('')
  let input: HTMLInputElement | undefined = $state()

  onMount(async () => {
    const s = await api.adminStatus()
    if (s.unlocked) return onUnlocked()
    passwordSet = s.password_set
    queueMicrotask(() => input?.focus())
  })

  async function submit(e: SubmitEvent) {
    e.preventDefault()
    error = ''
    try {
      if (passwordSet) {
        if (await api.adminLogin(password)) onUnlocked()
        else {
          error = 'パスワードがちがいます'
          password = ''
          input?.focus()
        }
      } else {
        if (password !== password2) {
          error = '2つのパスワードが同じではありません'
          return
        }
        await api.adminSetPassword(password)
        onUnlocked()
      }
    } catch (err) {
      error = errorText(err)
    }
  }
</script>

<ScreenHeader title="管理者メニュー" {onBack} />
<main>
  {#if passwordSet !== null}
    <form class="stack" onsubmit={submit}>
      {#if !passwordSet}
        <div class="card">
          <p>はじめて使うときは、管理者のパスワードを決めてください（4文字以上）。</p>
        </div>
      {/if}
      <label>
        <span class="label">パスワード</span>
        <input class="input" type="password" bind:this={input} bind:value={password} autocomplete="off" />
      </label>
      {#if !passwordSet}
        <label>
          <span class="label">もう一度（確認）</span>
          <input class="input" type="password" bind:value={password2} autocomplete="off" />
        </label>
      {/if}
      {#if error}<p class="msg-error">{error}</p>{/if}
      <button class="btn big primary" type="submit">{passwordSet ? '入る' : 'このパスワードにする'}</button>
    </form>
  {/if}
</main>

<style>
  main {
    max-width: 800px;
    margin: 40px auto;
    padding: 0 32px;
  }
  p {
    margin: 0;
  }
</style>
