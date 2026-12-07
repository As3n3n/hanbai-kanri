<script lang="ts">
  // 開始残高（得意先ごとの、移行した時点の未入金額）。入れた額は「入金を記録する」で消し込める
  import { onMount } from 'svelte'
  import { api, errorText, type Opening } from '../../lib/api'
  import { jpDate, today, yen } from '../../lib/format'
  import ScreenHeader from '../../lib/ui/ScreenHeader.svelte'
  import Keypad from '../../lib/ui/Keypad.svelte'
  import Calendar from '../../lib/ui/Calendar.svelte'

  let { onBack }: { onBack: () => void } = $props()

  let list = $state<Opening[]>([])
  let query = $state('')
  let editing = $state<Opening | null>(null)
  let amountText = $state('')
  let date = $state(today())
  let pickDate = $state(false)
  let message = $state<{ ok: boolean; text: string } | null>(null)

  let shown = $derived(
    list.filter(
      (o) => !query.trim() || o.customer_name.includes(query.trim()) || o.customer_code.startsWith(query.trim()),
    ),
  )
  let total = $derived(list.reduce((s, o) => s + (o.paid_on ? 0 : o.amount), 0))

  async function load() {
    list = await api.openingsList()
  }
  onMount(load)

  function edit(o: Opening) {
    message = null
    editing = o
    amountText = o.amount ? String(o.amount) : ''
    date = o.date ?? today()
    pickDate = false
  }

  async function save() {
    if (!editing) return
    const amount = Number(amountText || '0')
    try {
      await api.openingSet(editing.customer_code, amount, date)
      message = {
        ok: true,
        text: `${editing.customer_name} の開始残高を ${yen(amount)} 円にしました。`,
      }
      editing = null
      await load()
    } catch (e) {
      message = { ok: false, text: errorText(e) }
    }
  }
</script>

{#if editing}
  <ScreenHeader title="開始残高を入れる" onBack={() => (editing = null)} />
  <main class="edit">
    <section class="stack">
      <div class="card">
        <div class="name">{editing.customer_name}</div>
        <div>得意先コード {editing.customer_code}</div>
      </div>
      {#if editing.paid_on}
        <p class="msg-error">入金済み（{jpDate(editing.paid_on)}）のため直せません。先に「締め・入金の取り消し」で入金を取り消してください。</p>
      {:else}
        <div class="card field">
          <div>
            <div class="label">いつの時点の未入金か</div>
            <div class="value">{jpDate(date)}</div>
          </div>
          <button class="btn" onclick={() => (pickDate = !pickDate)}>日付を変える</button>
        </div>
        <p>0 円にすると、開始残高を消します。</p>
        {#if message && !message.ok}<p class="msg-error">{message.text}</p>{/if}
      {/if}
    </section>
    <section>
      {#if editing.paid_on}
        <span></span>
      {:else if pickDate}
        <Calendar
          value={date}
          onPick={(d) => {
            date = d
            pickDate = false
          }}
        />
      {:else}
        <Keypad bind:value={amountText} label="未入金の額" unit="円" enterLabel="この額にする" onEnter={save} />
      {/if}
    </section>
  </main>
{:else}
  <ScreenHeader title="開始残高" {onBack} />
  <main class="stack">
    <p>販売らくだから移したときに、まだ入金されていなかった額を得意先ごとに入れます。入れた額は「入金を記録する」で入金済みにできます。</p>
    {#if message}<p class={message.ok ? 'msg-ok' : 'msg-error'}>{message.text}</p>{/if}
    <div class="row">
      <input class="input grow" bind:value={query} placeholder="名前かコードでさがす" />
      <div class="sum">未入金の開始残高 <strong>{yen(total)} 円</strong></div>
    </div>
    <div class="stack list">
      {#each shown as o (o.customer_code)}
        <div class="card item">
          <span class="code">{o.customer_code}</span>
          <span class="nm">{o.customer_name}</span>
          <span class="am">
            {#if o.amount > 0}
              {yen(o.amount)} 円
              {#if o.paid_on}<span class="paid">入金済み</span>{/if}
            {:else}
              なし
            {/if}
          </span>
          <button class="btn small" onclick={() => edit(o)}>{o.amount > 0 ? '直す' : '入れる'}</button>
        </div>
      {/each}
    </div>
  </main>
{/if}

<style>
  main {
    max-width: 1200px;
    margin: 24px auto;
    padding: 0 32px 48px;
  }
  .edit {
    max-width: 1400px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 36px;
    align-items: start;
  }
  p {
    margin: 0;
  }
  .name {
    font-size: 32px;
    font-weight: 700;
  }
  .field {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 20px;
  }
  .field .value {
    font-size: 32px;
    font-weight: 700;
  }
  .field .btn {
    background: #fff;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 24px;
  }
  .grow {
    flex: 1;
  }
  .sum strong {
    font-size: 32px;
  }
  .list {
    gap: 10px;
  }
  .item {
    display: grid;
    grid-template-columns: 100px 1fr auto auto;
    align-items: center;
    gap: 20px;
    padding: 10px 20px;
  }
  .am {
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .paid {
    margin-left: 12px;
    color: var(--ok);
  }
  .small {
    min-height: 64px;
    font-size: 24px;
    padding: 8px 24px;
    background: #fff;
  }
</style>
