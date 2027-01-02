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
  /** Écrit les mots dans la petite fenêtre pendant que l'utilisateur parle. */
  liveText: boolean
  /** Fait relire chaque dictée par le modèle de relecture. */
  cleanup: boolean
  /** 0 : ne rien garder. Vide : tout garder. */
  keepDays: number | null
  words: string[]
  /** Mots par minute au clavier. */
  typingSpeed: number
  replacements: Replacement[]
}

interface Replacement {
  from: string
  to: string
}

export type Display = 'panel' | 'notch' | 'island' | 'capsule'

/** Miroir de `View` dans `src-tauri/src/overlay.rs`. */
export interface DictationEvent {
  state: 'idle' | 'listening' | 'transcribing' | 'done' | 'loop' | 'error'
  display: Display
  app?: { name: string; icon: string | null } | null
  text?: string
  raw?: string
  removed?: number
  forbidden?: boolean
  message?: string
  hint?: string
  screen?: string
}

export interface Permissions {
  microphone: boolean
  paste: boolean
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

export interface DictationStat {
  at: string
  app: string | null
  words: number
  seconds: number
}

export interface FillerCount {
  day: string
  word: string
  count: number
}

export interface Phrase {
  id: number
  at: string
  app: string | null
  text: string
  /** Texte du modèle, si Vox en a coupé une boucle ou l'a relu. */
  raw: string | null
  removed: number
  words: number
  seconds: number
  model: string
}

export interface FileEntry {
  id: number
  name: string
  at: string
  seconds: number
  model: string
  status: 'running' | 'done' | 'failed'
  error: string | null
  segments: { start: number; end: number; text: string }[]
}

interface PhraseQuery {
  search: string
  app: string | null
  /** Tout sauf ces apps. */
  exclude: string[]
  limit: number
  offset: number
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
  hideOverlay: (seconds: number) => invoke<void>('hide_overlay', { seconds }),
  microphones: () => invoke<Microphone[]>('microphones'),
  pauseShortcut: (paused: boolean) => invoke<void>('pause_shortcut', { paused }),
  permissions: () => invoke<Permissions>('permissions'),
  /** Ouvre la demande de macOS, sans attendre la réponse. */
  askPermission: (permission: keyof Permissions) => invoke<void>('ask_permission', { permission }),
  /** Des plus anciennes aux plus récentes. */
  stats: () => invoke<{ dictations: DictationStat[]; fillers: FillerCount[] }>('stats'),
  /** Des plus récentes aux plus anciennes. */
  phrases: (query: PhraseQuery) =>
    invoke<{ phrases: Phrase[]; total: number }>('phrases', { query }),
  deletePhrase: (id: number) => invoke<void>('delete_phrase', { id }),
  restorePhrase: (phrase: Phrase) => invoke<void>('restore_phrase', { phrase }),
  clearHistory: () => invoke<void>('clear_history'),
  /** Des plus récents aux plus anciens. */
  files: () => invoke<FileEntry[]>('files'),
  pickFiles: () => invoke<void>('pick_files'),
  transcribeFiles: (paths: string[]) => invoke<void>('transcribe_files', { paths }),
  /** Arrête aussi une transcription en cours. */
  deleteFile: (id: number) => invoke<void>('delete_file', { id }),
  /** Répond non si l'utilisateur renonce. */
  exportFile: (id: number, format: 'txt' | 'srt', timestamps: boolean) =>
    invoke<boolean>('export_file', { id, format, timestamps }),
  /** URL `data:` de l'icône. */
  appIcon: (app: string) => invoke<string | null>('app_icon', { app }),
  /** Version qui attend d'être installée. */
  update: () => invoke<string | null>('update'),
  /** Relance Vox : ne répond qu'en cas d'échec. */
  installUpdate: () => invoke<void>('install_update'),
  openScreen: (screen: string) => invoke<void>('open_screen', { screen }),
}
