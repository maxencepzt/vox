import { invoke } from '@tauri-apps/api/core'

/** Miroir de `src-tauri/src/settings.rs`. */
export interface Settings {
  model: string | null
  offline: boolean
}

export interface InstalledModel {
  id: string
  size: number
  /** Nom du fichier d'origine d'un modèle importé. */
  imported: string | null
}

export interface Connection {
  at: string
  host: string
  what: string
}

export const api = {
  settings: () => invoke<Settings>('settings'),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  connections: () => invoke<Connection[]>('connections'),
  models: () => invoke<InstalledModel[]>('models'),
  /** Répond `false` si le téléchargement a été annulé. */
  downloadModel: (id: string) => invoke<boolean>('download_model', { id }),
  cancelDownload: (id: string) => invoke<void>('cancel_download', { id }),
  deleteModel: (id: string) => invoke<void>('delete_model', { id }),
  importModel: () => invoke<string | null>('import_model'),
}
