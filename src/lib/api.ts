// Rust 側のコマンド呼び出しをまとめる
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export type AppInfo = { version: string; db_version: number; data_dir: string }
export type AdminStatus = { password_set: boolean; unlocked: boolean }
export type UpdateInfo = { version: string; current_version: string; notes: string | null }
export type BackupResult = { path: string; count: number }
export type UpdateProgress = { downloaded: number; total: number | null }

export type Product = {
  code: string
  name: string
  unit: string
  /** null は「単価未設定」 */
  price: number | null
  shipping_basis: boolean
  memo: string
}
export type Category = { id: number; name: string; code_from: number; code_to: number | null }

export type Customer = {
  code: string
  name: string
  kana: string
  dept: string
  person: string
  honorific: string
  postal: string
  address1: string
  address2: string
  tel: string
  fax: string
  email: string
  closing_day: number
  memo: string
  favorite_order: number | null
}

export type MemoTemplate = { id: number; text: string }

export type LineKind = 'product' | 'manual' | 'memo' | 'shipping'
export type Line = {
  kind: LineKind
  product_code: string
  name: string
  unit: string
  quantity: number
  price: number
  note: string
}
export type Draft = { customer_code: string; date: string; due_date: string | null; lines: Line[] }
export type Totals = { tax_rate: number; subtotal: number; tax: number; total: number }
export type ShippingSuggestion = { basis: number; table_from: string; line: Line }
export type Saved = { id: number; number: string }

export type ImportReport = {
  imported: number
  aliases: number
  memo_templates: number
  skipped: number
  unpriced: number
  needs_review: number
}
export type PastGroup = { found: number; found_total: number; imported: number; empty: number }
export type PastReport = {
  deliveries: PastGroup | null
  invoices: PastGroup | null
  payments: PastGroup | null
  last_closing: string | null
  open_notes: { number: string; date: string; customer_name: string; total: number }[]
  renumbered: string[]
  conflicts: string[]
  unknown_customers: string[]
  adjusted_lines: number
  ignored: string[]
  next_number: string | null
}
export type PastInvoice = {
  prev_billed: number
  received: number
  fee: number
  carryover: number
  subtotal: number
  tax: number
  total: number
  billed: number
  notes: { date: string; number: string; subtotal: number; tax: number; total: number }[]
}
export type ReviewItem = {
  id: number
  kind: 'product' | 'customer'
  ref_code: string
  message: string
  ref_name: string
}
export type Company = { name: string; postal: string; address: string; tel: string; fax: string }
export type Counter = { kind: string; prefix: string; next: number; width: number }
export type ShippingTier = { min_amount: number; fee: number; product_code: string }
export type ShippingTable = { id: number; effective_from: string; tiers: ShippingTier[] }

export type Period = { closing_date: string; from: string; to: string; is_latest: boolean }
export type Candidate = {
  customer_code: string
  customer_name: string
  honorific: string
  count: number
  subtotal: number
  tax: number
  total: number
  /** 対象期間より前の納品書（前回出さなかった分）が入っている */
  has_earlier: boolean
}
export type CreatedInvoice = { id: number; number: string; customer_name: string; count: number; total: number }
export type Invoice = {
  id: number
  /** opening は開始残高 */
  kind: 'invoice' | 'opening'
  number: string | null
  customer_code: string
  customer_name: string
  honorific: string
  closing_date: string
  period_from: string | null
  period_to: string | null
  subtotal: number
  tax: number
  total: number
  paid_on: string | null
  note_count: number
}
export type UnpaidCustomer = {
  customer_code: string
  customer_name: string
  honorific: string
  count: number
  total: number
}
export type UnpaidSummary = { count: number; total: number; customers: UnpaidCustomer[] }
export type Recorded = { id: number; number: string }
export type Payment = { id: number; number: string; date: string; amount: number; fee: number; invoice: Invoice }
export type Opening = {
  customer_code: string
  customer_name: string
  invoice_id: number | null
  amount: number
  date: string | null
  paid_on: string | null
}

export type Note = {
  id: number
  number: string
  customer_code: string
  customer_name: string
  honorific: string
  date: string
  due_date: string | null
  tax_rate: number
  subtotal: number
  tax: number
  total: number
  invoice_id: number | null
  settled: boolean
  lines: Line[]
}
export type EstimateDraft = {
  customer_code: string
  customer_name: string
  honorific: string
  date: string
  due_date: string | null
  valid_until: string | null
  note: string
  lines: Line[]
}
export type Estimate = EstimateDraft & {
  id: number
  number: string
  tax_rate: number
  subtotal: number
  tax: number
  total: number
}
export type SlipKind = 'delivery' | 'estimate' | 'invoice' | 'payment'
export type Slip = {
  /** past_ は販売らくだから取り込んだ分 */
  kind: SlipKind | 'past_invoice' | 'past_payment'
  id: number
  number: string
  date: string
  customer_code: string
  customer_name: string
  total: number
  status: string
  editable: boolean
}
export type Range = { from: string; to: string }
export type SalesNote = {
  id: number
  number: string
  date: string
  customer_name: string
  subtotal: number
  tax: number
  total: number
  status: string
  lines: Line[]
}
export type SalesReport = {
  from: string
  to: string
  customer_name: string
  notes: SalesNote[]
  count: number
  subtotal: number
  tax: number
  total: number
}
export type ProductRow = {
  note_id: number
  date: string
  number: string
  customer_name: string
  quantity: number
  unit: string
  price: number
  amount: number
  note: string
}
export type NoteRow = { date: string; number: string; subtotal: number; tax: number; total: number }
export type InvoiceDetail = { invoice: Invoice; notes: NoteRow[] }

export type PrinterInfo = { selected: string | null; printers: string[] }

/** 見積書で書いた、台帳にない名前 */
export type NewName = { name: string; honorific: string; last_date: string }

export type BestSeller = {
  code: string
  name: string
  unit: string
  quantity: number
  amount: number
  times: number
  customers: number
  prev_quantity: number
  prev_amount: number
}
export type MonthTotal = { month: string; total: number }
export type Habit = {
  code: string
  name: string
  unit: string
  times: number
  quantity: number
  last_date: string
  avg_days: number | null
  days_since: number
}
export type CustomerTrend = {
  code: string
  name: string
  year_total: number
  last_year_total: number
  months: MonthTotal[]
  order_count: number
  last_date: string | null
  days_since_last: number | null
  avg_interval: number | null
  habits: Habit[]
  due: Habit[]
}
export type QuietCustomer = { code: string; name: string; last_date: string; days_since: number; avg_interval: number }
export type YearChange = { code: string; name: string; this_year: number; last_year: number }
export type Hints = {
  quiet: QuietCustomer[]
  up: YearChange[]
  down: YearChange[]
  hot: BestSeller[]
  hot_from: string
  hot_to: string
}
export type BackupEntry = { path: string; when: string; reason: string; size_kb: number }

export const api = {
  appInfo: () => invoke<AppInfo>('app_info'),

  adminStatus: () => invoke<AdminStatus>('admin_status'),
  adminSetPassword: (password: string) => invoke<void>('admin_set_password', { password }),
  adminLogin: (password: string) => invoke<boolean>('admin_login', { password }),
  adminLogout: () => invoke<void>('admin_logout'),

  backupNow: () => invoke<BackupResult>('backup_now'),
  printTest: (toPdf: boolean) => invoke<string>('print_test', { toPdf }),

  checkUpdate: () => invoke<UpdateInfo | null>('check_update'),
  installUpdate: () => invoke<void>('install_update'),
  onUpdateProgress: (cb: (p: UpdateProgress) => void): Promise<UnlistenFn> =>
    listen<UpdateProgress>('update-progress', (e) => cb(e.payload)),

  // 商品・得意先
  productsSearch: (query: string) => invoke<Product[]>('products_search', { query }),
  productFind: (code: string) => invoke<Product | null>('product_find', { code }),
  productCategories: () => invoke<Category[]>('product_categories'),
  productsInCategory: (categoryId: number | null) =>
    invoke<Product[]>('products_in_category', { categoryId }),
  productsFrequent: (customerCode: string) =>
    invoke<Product[]>('products_frequent', { customerCode }),
  customersFavorites: () => invoke<Customer[]>('customers_favorites'),
  customersList: (query: string) => invoke<Customer[]>('customers_list', { query }),
  customerGet: (code: string) => invoke<Customer | null>('customer_get', { code }),
  memoTemplates: () => invoke<MemoTemplate[]>('memo_templates'),

  // 納品書
  deliveryTotals: (date: string, lines: Line[]) => invoke<Totals>('delivery_totals', { date, lines }),
  deliveryShipping: (date: string, lines: Line[]) =>
    invoke<ShippingSuggestion | null>('delivery_shipping', { date, lines }),
  deliverySave: (draft: Draft) => invoke<Saved>('delivery_save', { draft }),
  deliveryPrint: (id: number, toPdf: boolean) => invoke<string>('delivery_print', { id, toPdf }),

  // 合計請求書（20日締め）
  closingPeriod: (date: string | null, shift: number) => invoke<Period>('closing_period', { date, shift }),
  closingCandidates: (closingDate: string) => invoke<Candidate[]>('closing_candidates', { closingDate }),
  closingCreate: (closingDate: string, customerCodes: string[]) =>
    invoke<CreatedInvoice[]>('closing_create', { closingDate, customerCodes }),
  invoiceCancel: (id: number) => invoke<void>('invoice_cancel', { id }),
  invoicePrint: (ids: number[], toPdf: boolean) => invoke<string>('invoice_print', { ids, toPdf }),

  // 入金
  unpaidSummary: () => invoke<UnpaidSummary>('unpaid_summary'),
  unpaidInvoices: (customerCode: string) => invoke<Invoice[]>('unpaid_invoices', { customerCode }),
  paymentRecord: (invoiceId: number, date: string, amount: number, fee: number) =>
    invoke<Recorded>('payment_record', { invoiceId, date, amount, fee }),
  paymentCancel: (id: number) => invoke<void>('payment_cancel', { id }),

  // 納品書を直す・消す
  deliveryLoad: (id: number) => invoke<Note>('delivery_load', { id }),
  deliveryUpdate: (id: number, draft: Draft) => invoke<Saved>('delivery_update', { id, draft }),
  deliveryDelete: (id: number) => invoke<void>('delivery_delete', { id }),

  // 見積書
  estimateSave: (draft: EstimateDraft) => invoke<Saved>('estimate_save', { draft }),
  estimateUpdate: (id: number, draft: EstimateDraft) => invoke<Saved>('estimate_update', { id, draft }),
  estimateLoad: (id: number) => invoke<Estimate>('estimate_load', { id }),
  estimateDelete: (id: number) => invoke<void>('estimate_delete', { id }),
  estimatePrint: (id: number, toPdf: boolean) => invoke<string>('estimate_print', { id, toPdf }),

  // 前の伝票・売上明細
  invoiceLoad: (id: number) => invoke<InvoiceDetail>('invoice_load', { id }),
  periodPreset: (which: 'this' | 'last' | 'year' | 'last_year') => invoke<Range>('period_preset', { which }),
  slipsSearch: (kind: SlipKind, customerCode: string | null, from: string, to: string) =>
    invoke<Slip[]>('slips_search', { kind, customerCode, from, to }),
  salesReport: (customerCode: string | null, from: string, to: string) =>
    invoke<SalesReport>('sales_report', { customerCode, from, to }),
  salesPrint: (customerCode: string | null, from: string, to: string, toPdf: boolean) =>
    invoke<string>('sales_print', { customerCode, from, to, toPdf }),
  productHistory: (productCode: string, from: string, to: string) =>
    invoke<ProductRow[]>('product_history', { productCode, from, to }),

  // 管理者
  importPickFile: () => invoke<string | null>('import_pick_file'),
  importLedger: (kind: 'products' | 'customers', path: string) =>
    invoke<ImportReport>('import_ledger', { kind, path }),
  pastPickFiles: () => invoke<string[]>('past_pick_files'),
  pastImport: (paths: string[], commit: boolean) => invoke<PastReport>('past_import', { paths, commit }),
  pastInvoiceLoad: (id: number) => invoke<PastInvoice>('past_invoice_load', { id }),
  reviewsList: () => invoke<ReviewItem[]>('reviews_list'),
  reviewResolve: (id: number) => invoke<void>('review_resolve', { id }),
  productsAll: () => invoke<Product[]>('products_all'),
  productSave: (product: Product, originalCode: string | null) =>
    invoke<void>('product_save', { product, originalCode }),
  productDelete: (code: string) => invoke<void>('product_delete', { code }),
  customerSave: (customer: Customer, originalCode: string | null) =>
    invoke<void>('customer_save', { customer, originalCode }),
  customerDelete: (code: string) => invoke<void>('customer_delete', { code }),
  favoritesSet: (codes: string[]) => invoke<void>('favorites_set', { codes }),
  categoryRename: (id: number, name: string) => invoke<void>('category_rename', { id, name }),
  memoTemplateAdd: (text: string) => invoke<void>('memo_template_add', { text }),
  memoTemplateDelete: (id: number) => invoke<void>('memo_template_delete', { id }),
  companyGet: () => invoke<Company>('company_get'),
  companySave: (company: Company) => invoke<void>('company_save', { company }),
  countersList: () => invoke<Counter[]>('counters_list'),
  counterSet: (kind: string, next: number) => invoke<void>('counter_set', { kind, next }),
  shippingTables: () => invoke<ShippingTable[]>('shipping_tables'),
  shippingTableSave: (effectiveFrom: string, tiers: ShippingTier[]) =>
    invoke<void>('shipping_table_save', { effectiveFrom, tiers }),
  shippingTableDelete: (id: number) => invoke<void>('shipping_table_delete', { id }),
  invoicesRecent: () => invoke<Invoice[]>('invoices_recent'),
  customersUnregistered: () => invoke<NewName[]>('customers_unregistered'),
  customerAddQuick: (name: string, honorific: string) =>
    invoke<Customer>('customer_add_quick', { name, honorific }),
  insightsEnabled: () => invoke<boolean>('insights_enabled'),
  insightsSetEnabled: (on: boolean) => invoke<void>('insights_set_enabled', { on }),
  insightsBestSellers: (from: string, to: string) => invoke<BestSeller[]>('insights_best_sellers', { from, to }),
  insightsCustomer: (code: string) => invoke<CustomerTrend>('insights_customer', { code }),
  insightsHints: () => invoke<Hints>('insights_hints'),
  uiZoomGet: () => invoke<number>('ui_zoom_get'),
  uiZoomSet: (percent: number) => invoke<void>('ui_zoom_set', { percent }),
  printersList: () => invoke<PrinterInfo>('printers_list'),
  printerSet: (name: string | null) => invoke<void>('printer_set', { name }),
  backupsList: () => invoke<BackupEntry[]>('backups_list'),
  backupPickFile: () => invoke<string | null>('backup_pick_file'),
  backupRestore: (path: string) => invoke<string>('backup_restore', { path }),
  extraBackupDirGet: () => invoke<string | null>('extra_backup_dir_get'),
  extraBackupDirPick: () => invoke<string | null>('extra_backup_dir_pick'),
  extraBackupDirClear: () => invoke<void>('extra_backup_dir_clear'),
  paymentsRecent: () => invoke<Payment[]>('payments_recent'),
  openingsList: () => invoke<Opening[]>('openings_list'),
  openingSet: (customerCode: string, amount: number, date: string) =>
    invoke<void>('opening_set', { customerCode, amount, date }),
}

/** Rust から返るエラーは文字列 */
export function errorText(e: unknown): string {
  return typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
}
