<script lang="ts">
  // 数字入力用の画面テンキー（大きいボタン）。キーボードからも入れられる
  import { onMount } from 'svelte'
  let {
    value = $bindable(''),
    label,
    unit = '',
    maxLength = 9,
    enterLabel = '決定',
    onEnter,
  }: {
    value?: string
    label: string
    unit?: string
    maxLength?: number
    enterLabel?: string
    onEnter: () => void
  } = $props()

  let field: HTMLInputElement
  // 開いたらすぐキーボードでも打てるようにする
  onMount(() => field.focus())

  const keys = ['7', '8', '9', '4', '5', '6', '1', '2', '3', '0', '00']

  function push(k: string) {
    const next = (value === '0' ? '' : value) + k
    if (next.replace(/^0+/, '').length > maxLength) return
    value = next.replace(/^0+(?=\d)/, '')
  }

  function onInput(e: Event) {
    const t = e.currentTarget as HTMLInputElement
    // 全角数字も受け付ける
    const half = t.value.replace(/[０-９]/g, (c) => String.fromCharCode(c.charCodeAt(0) - 0xfee0))
    value = half.replace(/\D/g, '').slice(0, maxLength)
    t.value = value
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      e.preventDefault()
      onEnter()
    }
  }
</script>

<div class="keypad">
  <label class="display">
    <span class="label">{label}</span>
    <span class="field">
      <input
        bind:this={field}
        class="input"
        inputmode="numeric"
        autocomplete="off"
        value={value}
        oninput={onInput}
        onkeydown={onKey}
      />
      {#if unit}<span class="unit">{unit}</span>{/if}
    </span>
  </label>
  <div class="grid">
    {#each keys as k (k)}
      <button class="btn key" onclick={() => push(k)}>{k}</button>
    {/each}
    <button class="btn key small" onclick={() => (value = value.slice(0, -1))}>1字けす</button>
  </div>
  <div class="row">
    <button class="btn" onclick={() => (value = '')}>ぜんぶけす</button>
    <button class="btn primary enter" onclick={onEnter}>{enterLabel}</button>
  </div>
</div>

<style>
  .keypad {
    display: flex;
    flex-direction: column;
    gap: var(--gap-s);
    width: 100%;
    max-width: 520px;
  }
  .field {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .field .input {
    font-size: 44px;
    font-weight: 700;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .unit {
    font-size: 32px;
    white-space: nowrap;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: var(--gap-s);
  }
  .key {
    min-height: var(--key-h);
    font-size: 40px;
    padding: 0;
  }
  .key.small {
    font-size: 26px;
  }
  .row {
    display: grid;
    grid-template-columns: 1fr 1.4fr;
    gap: 12px;
  }
  .row .btn {
    padding-inline: 8px;
    white-space: nowrap;
  }
  .enter {
    font-size: 32px;
  }
</style>
