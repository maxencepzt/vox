import { api, type Settings } from './api'
import { attempt } from './toast.svelte'

let current = $state<Settings>({
  model: null,
  offline: false,
  shortcut: '',
  shortcutLabel: '',
  hold: true,
  display: 'panel',
  microphone: null,
  language: 'fr',
  collapseLoops: true,
  liveText: false,
  cleanup: false,
  keepDays: 30,
  words: [],
  typingSpeed: 40,
  replacements: [],
})

export const settings = {
  get current() {
    return current
  },
  async load() {
    current = (await attempt(api.settings())) ?? current
  },
  async change(patch: Partial<Settings>) {
    const before = current
    current = { ...current, ...patch }
    try {
      await api.saveSettings(current)
    } catch (error) {
      current = before
      await attempt(Promise.reject(error))
    }
  },
}
