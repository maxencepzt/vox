import { listen } from '@tauri-apps/api/event'
import type { DictationEvent } from './api'

let listening = $state(false)

void listen<DictationEvent>('dictation', ({ payload }) => {
  listening = payload.state === 'listening'
})

export const dictation = {
  get listening() {
    return listening
  },
}
