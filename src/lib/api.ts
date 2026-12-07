// Rust 側のコマンド呼び出しをまとめる
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export type AppInfo = { version: string; db_version: number; data_dir: string }
export type AdminStatus = { password_set: boolean; unlocked: boolean }
export type UpdateInfo = { version: string; current_version: string; notes: string | null }
export type BackupResult = { path: string; count: number }
export type UpdateProgress = { downloaded: number; total: number | null }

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
}

/** Rust から返るエラーは文字列 */
export function errorText(e: unknown): string {
  return typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
}
