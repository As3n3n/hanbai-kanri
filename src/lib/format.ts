// 表示用の書式（金額・日付）

/** 1234567 → "1,234,567" */
export function yen(n: number): string {
  return n.toLocaleString('ja-JP')
}

const WEEK = ['日', '月', '火', '水', '木', '金', '土']

/** "2026-12-07" → "2026年12月7日（月）" */
export function jpDate(s: string, withWeekday = true): string {
  const d = parseDate(s)
  if (!d) return s
  const base = `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日`
  return withWeekday ? `${base}（${WEEK[d.getDay()]}）` : base
}

export function parseDate(s: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s)
  return m ? new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3])) : null
}

export function toIsoDate(d: Date): string {
  const p = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`
}

export function today(): string {
  return toIsoDate(new Date())
}

/** 行の金額（Rust 側と同じ。メモ行は 0） */
export function lineAmount(l: { kind: string; quantity: number; price: number }): number {
  return l.kind === 'memo' ? 0 : l.quantity * l.price
}
