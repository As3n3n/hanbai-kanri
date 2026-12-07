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

  // 管理者
  importPickFile: () => invoke<string | null>('import_pick_file'),
  importLedger: (kind: 'products' | 'customers', path: string) =>
    invoke<ImportReport>('import_ledger', { kind, path }),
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
}

/** Rust から返るエラーは文字列 */
export function errorText(e: unknown): string {
  return typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
}
