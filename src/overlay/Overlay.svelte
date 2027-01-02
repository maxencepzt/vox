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
  let heard = $state('')

  void listen<DictationEvent>('dictation', ({ payload }) => {
    if (payload.state === 'listening') {
      levels = []
      elapsed = 0
      heard = ''
      // L'autre fenêtre a pu changer de thème depuis la dernière dictée.
      theme = savedTheme()
    }
    view = payload
  })
  void listen<number>('level', ({ payload }) => {
    levels = [...levels.slice(1 - BARS), payload]
  })

  void listen<string>('heard', ({ payload }) => {
    heard = payload
  })

  $effect(() => {
    if (view.state !== 'listening') return
    const start = Date.now()
    const timer = setInterval(() => (elapsed = (Date.now() - start) / 1000), 250)
    return () => clearInterval(timer)
  })

  let movable = $derived(view.state === 'done' || view.state === 'loop')

  function ondragstart(event: DragEvent) {
    event.dataTransfer?.setData('text/plain', view.text!)
    // Laisse le temps de trouver le champ.
    void api.hideOverlay(60)
  }
  const ondragend = (event: DragEvent) =>
    api.hideOverlay(event.dataTransfer?.dropEffect === 'none' ? 10 : 0)
</script>

<div class={['place', { top: view.display === 'notch' || view.display === 'island' }]}>
  {#if view.state !== 'idle'}
    <!-- Au clavier, le même texte se colle : il est aussi dans le presse-papiers. -->
    <div class={['appear', { movable }]} role="group" draggable={movable} {ondragstart} {ondragend}>
      <Pill
        {...view}
        state={view.state}
        shape={view.display}
        mac={isMac}
        {theme}
        {elapsed}
        level={levels}
        heard={view.state === 'listening' || view.state === 'transcribing' ? heard : ''}
        oncopyraw={view.state === 'loop' ? () => api.copyText(view.raw!) : undefined}
        onsettings={view.state === 'error' ? () => api.openScreen(view.screen!) : undefined}
        onallow={() => api.askPermission('paste')}
        onclose={movable || view.state === 'error' ? () => api.hideOverlay(0) : undefined}
      />
    </div>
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
  .appear {
    animation: appear 0.32s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .top .appear {
    animation: none;
  }
  .movable {
    cursor: grab;
  }
  @keyframes appear {
    from {
      opacity: 0;
      transform: translateY(10px) scale(0.96);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .appear {
      animation: none;
    }
  }
  .top {
    align-items: flex-start;
    padding-bottom: 0;
  }
</style>
