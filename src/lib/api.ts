import { invoke } from '@tauri-apps/api/core'

/** Miroir de `src-tauri/src/settings.rs`. */
export interface Settings {
  model: string | null
  offline: boolean
  shortcut: string
  shortcutLabel: string
  hold: boolean
  display: Display
  microphone: string | null
  language: string | null
  collapseLoops: boolean
}

export type Display = 'panel' | 'notch' | 'capsule'

/** Miroir de `View` dans `src-tauri/src/overlay.rs`. */
export interface DictationEvent {
  state: 'idle' | 'listening' | 'transcribing' | 'done' | 'loop' | 'error'
  display: Display
  app?: { name: string; icon: string | null } | null
  text?: string
  raw?: string
  words?: number
  removed?: number
  pasted?: boolean
  message?: string
  hint?: string
  screen?: string
}

export interface Microphone {
  id: string
  name: string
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
  /** Démarre une dictée ou arrête celle en cours. `model` : pour essayer un autre modèle que le tien. */
  toggleDictation: (model?: string) => invoke<void>('toggle_dictation', { model }),
  copyText: (text: string) => invoke<void>('copy_text', { text }),
  microphones: () => invoke<Microphone[]>('microphones'),
  pauseShortcut: (paused: boolean) => invoke<void>('pause_shortcut', { paused }),
  canPaste: (ask: boolean) => invoke<boolean>('can_paste', { ask }),
  openScreen: (screen: string) => invoke<void>('open_screen', { screen }),
}
