<script lang="ts">
  // 得意先の編集（新しく足すときは original が null）
  import { untrack } from 'svelte'
  import { api, errorText, type Customer } from '../../lib/api'
  import Confirm from '../../lib/ui/Confirm.svelte'

  let {
    original,
    onDone,
    onCancel,
  }: { original: Customer | null; onDone: () => void; onCancel: () => void } = $props()

  const init = untrack(() => $state.snapshot(original))
  let c = $state<Customer>(
    init ?? {
      code: '',
      name: '',
      kana: '',
      dept: '',
      person: '',
      honorific: '様',
      postal: '',
      address1: '',
      address2: '',
      tel: '',
      fax: '',
      email: '',
      closing_day: 20,
      memo: '',
      favorite_order: null,
    },
  )
  let error = $state('')
  let askDelete = $state(false)

  const fields: [keyof Customer, string, boolean?][] = [
    ['code', '得意先コード'],
    ['honorific', '敬称（様・御中など）'],
    ['name', '会社名', true],
    ['kana', '会社名カナ（並べる順に使う）', true],
    ['dept', '部署名'],
    ['person', '個人名'],
    ['postal', '郵便番号'],
    ['tel', 'TEL'],
    ['address1', '住所1', true],
    ['address2', '住所2', true],
    ['fax', 'FAX'],
    ['email', 'メールアドレス'],
    ['memo', 'メモ', true],
  ]

  async function save() {
    error = ''
    try {
      await api.customerSave(c, init?.code ?? null)
      onDone()
    } catch (e) {
      error = errorText(e)
    }
  }

  async function remove() {
    try {
      await api.customerDelete(init!.code)
      onDone()
    } catch (e) {
      error = errorText(e)
      askDelete = false
    }
  }
</script>

<div class="stack">
  <div class="grid">
    {#each fields as [key, label, wide] (key)}
      <label class:wide>
        <span class="label">{label}</span>
        <input
          class="input"
          value={c[key] ?? ''}
          oninput={(e) => ((c as Record<string, unknown>)[key] = e.currentTarget.value)}
        />
      </label>
    {/each}
    <label>
      <span class="label">締め日</span>
      <input class="input" type="number" min="1" max="31" bind:value={c.closing_day} />
    </label>
  </div>
  {#if error}<p class="msg-error">{error}</p>{/if}
  <div class="buttons">
    <button class="btn" onclick={onCancel}>やめる</button>
    {#if init}<button class="btn danger" onclick={() => (askDelete = true)}>この得意先を消す</button>{/if}
    <button class="btn primary" onclick={save}>保存する</button>
  </div>
</div>

{#if askDelete && init}
  <Confirm question="この得意先を台帳から消しますか？" yesLabel="消す" onYes={remove} onNo={() => (askDelete = false)}>
    {init.code}　{init.name}
  </Confirm>
{/if}

<style>
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
  .wide {
    grid-column: 1 / -1;
  }
  .buttons {
    display: flex;
    gap: 20px;
    justify-content: flex-end;
  }
</style>
