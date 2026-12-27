<script lang="ts">
  // 2. 日付と納品期日。初期値は今日。変えるときは大きいカレンダーで
  import { jpDate } from '../../lib/format'
  import Calendar from '../../lib/ui/Calendar.svelte'

  //  見積書では有効期限も（validUntil を渡したときだけ出す）
  let {
    date = $bindable(),
    dueDate = $bindable(),
    validUntil = $bindable(),
    withValidUntil = false,
    what = '納品書',
    onNext,
  }: {
    date: string
    dueDate: string | null
    validUntil?: string | null
    withValidUntil?: boolean
    what?: string
    onNext: () => void
  } = $props()

  let picking = $state<'date' | 'due' | 'valid' | null>(null)
</script>

<main class:wide={picking !== null}>
  {#if picking === 'date'}
    <div class="cal-layout">
      <div class="cal-side">
        <p class="lead">{what}の日付を押してください</p>
        <button class="btn" onclick={() => (picking = null)}>変えずにもどる</button>
      </div>
      <Calendar
        value={date}
        onPick={(d) => {
          date = d
          picking = null
        }}
      />
    </div>
  {:else if picking === 'due'}
    <div class="cal-layout">
      <div class="cal-side">
        <p class="lead">納品期日を押してください</p>
        <button class="btn" onclick={() => (picking = null)}>変えずにもどる</button>
      </div>
      <Calendar
        value={dueDate ?? date}
        onPick={(d) => {
          dueDate = d
          picking = null
        }}
      />
    </div>
  {:else if picking === 'valid'}
    <div class="cal-layout">
      <div class="cal-side">
        <p class="lead">有効期限を押してください</p>
        <button class="btn" onclick={() => (picking = null)}>変えずにもどる</button>
      </div>
      <Calendar
        value={validUntil ?? date}
        onPick={(d) => {
          validUntil = d
          picking = null
        }}
      />
    </div>
  {:else}
    <div class="card item">
      <div>
        <div class="label">日付</div>
        <div class="value">{jpDate(date)}</div>
      </div>
      <button class="btn" onclick={() => (picking = 'date')}>日付を変える</button>
    </div>
    <div class="card item">
      <div>
        <div class="label">納品期日</div>
        <div class="value">{dueDate ? jpDate(dueDate) : 'なし'}</div>
      </div>
      <div class="buttons">
        <button class="btn" onclick={() => (picking = 'due')}>{dueDate ? '変える' : '入れる'}</button>
        {#if dueDate}
          <button class="btn" onclick={() => (dueDate = null)}>なしにする</button>
        {/if}
      </div>
    </div>
    {#if withValidUntil}
      <div class="card item">
        <div>
          <div class="label">有効期限</div>
          <div class="value">{validUntil ? jpDate(validUntil) : 'なし'}</div>
        </div>
        <div class="buttons">
          <button class="btn" onclick={() => (picking = 'valid')}>{validUntil ? '変える' : '入れる'}</button>
          {#if validUntil}
            <button class="btn" onclick={() => (validUntil = null)}>なしにする</button>
          {/if}
        </div>
      </div>
    {/if}
    <button class="btn big primary next" onclick={onNext}>次へ（商品を入れる）</button>
  {/if}
</main>

<style>
  main {
    --w: 1000px;
    display: flex;
    flex-direction: column;
    gap: var(--gap);
  }
  .lead {
    font-size: 30px;
    margin: 0;
  }
  .item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 24px;
  }
  .value {
    font-size: var(--fs-money);
    font-weight: 700;
  }
  .buttons {
    display: flex;
    gap: 16px;
  }
  .next {
    flex-shrink: 0;
  }
  .wide {
    --w: 1300px;
  }
</style>
