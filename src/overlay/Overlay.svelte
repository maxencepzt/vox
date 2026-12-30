<script lang="ts">
  import { listen } from '@tauri-apps/api/event'
  import { api, type DictationEvent } from '../lib/api'
  import { isMac } from '../lib/platform'
  import { savedTheme } from '../lib/theme.svelte'
  import Pill from './Pill.svelte'

  const BARS = 50

  let view = $state<DictationEvent>({ state: 'idle', display: 'panel' })
  let theme = $state(savedTheme())
  let levels = $state<number[]>([])
  let elapsed = $state(0)

  void listen<DictationEvent>('dictation', ({ payload }) => {
    if (payload.state === 'listening') {
      levels = []
      elapsed = 0
      // L'autre fenêtre a pu changer de thème depuis la dernière dictée.
      theme = savedTheme()
    }
    view = payload
  })
  void listen<number>('level', ({ payload }) => {
    levels = [...levels.slice(1 - BARS), payload]
  })

  $effect(() => {
    if (view.state !== 'listening') return
    const start = Date.now()
    const timer = setInterval(() => (elapsed = (Date.now() - start) / 1000), 250)
    return () => clearInterval(timer)
  })
</script>

<div class={['place', { top: view.display === 'notch' }]}>
  {#if view.state !== 'idle'}
    <Pill
      {...view}
      state={view.state}
      shape={view.display}
      mac={isMac}
      {theme}
      {elapsed}
      level={levels}
      oncopyraw={view.state === 'loop' ? () => api.copyText(view.raw!) : undefined}
      onsettings={view.state === 'error' ? () => api.openScreen(view.screen!) : undefined}
    />
  {/if}
</div>

<style>
  :global(body) {
    margin: 0;
    overflow: hidden;
    background: transparent;
    user-select: none;
    cursor: default;
  }
  .place {
    display: flex;
    justify-content: center;
    align-items: flex-end;
    height: 100vh;
    box-sizing: border-box;
    padding-bottom: 26px;
  }
  .top {
    align-items: flex-start;
    padding-bottom: 0;
  }
</style>
