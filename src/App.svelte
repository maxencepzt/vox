<script lang="ts">
  import { listen } from '@tauri-apps/api/event'
  import type { Component, ComponentProps } from 'svelte'
  import { api } from './lib/api'
  import { dictation } from './lib/dictation.svelte'
  import Icon, { type IconName } from './lib/Icon.svelte'
  import { plural } from './lib/format'
  import { models } from './lib/models.svelte'
  import { isMac } from './lib/platform'
  import { settings } from './lib/settings.svelte'
  import { theme } from './lib/theme.svelte'
  import { toast } from './lib/toast.svelte'
  import Permissions from './Permissions.svelte'
  import Dictionary from './screens/Dictionary.svelte'
  import Files from './screens/Files.svelte'
  import History from './screens/History.svelte'
  import Home from './screens/Home.svelte'
  import Models from './screens/Models.svelte'
  import Settings from './screens/Settings.svelte'
  import Update from './Update.svelte'

  const SCREENS = {
    home: { label: 'Accueil', icon: 'home', component: Home },
    history: { label: 'Historique', icon: 'history', component: History },
    files: { label: 'Transcrire un fichier', icon: 'file', component: Files },
    models: { label: 'Modèles', icon: 'models', component: Models },
    dictionary: { label: 'Dictionnaire', icon: 'dictionary', component: Dictionary },
    settings: { label: 'Réglages', icon: 'settings', component: Settings },
  } satisfies Record<string, { label: string; icon: IconName; component: unknown }>
  type ScreenId = keyof typeof SCREENS

  let screen = $state<ScreenId>('home')
  /** Filtre choisi depuis l'accueil, oublié dès qu'on passe par le menu. */
  let filter = $state.raw<ComponentProps<typeof History>['filter']>()
  let Screen = $derived(SCREENS[screen].component as Component)
  let running = $derived(Object.keys(models.downloads).length)

  function runToastAction() {
    const action = toast.action
    toast.hide()
    action?.run()
  }

  /** La lumière des cartes roses se tourne vers la souris. */
  function light({ clientX, clientY }: PointerEvent) {
    const card = document.querySelector<HTMLElement>('.glow')
    if (!card || matchMedia('(prefers-reduced-motion: reduce)').matches) return
    const { left, top, width, height } = card.getBoundingClientRect()
    const percent = (n: number) => `${Math.max(-10, Math.min(110, n * 100))}%`
    card.style.setProperty('--light-x', percent((clientX - left) / width))
    card.style.setProperty('--light-y', percent((clientY - top) / height))
  }

  theme.apply()
  void settings.load()
  void models.load()
  void listen('settings', settings.load)
  void listen<string>('open-screen', ({ payload }) => {
    if (payload in SCREENS) screen = payload as ScreenId
  })
</script>

<svelte:window onpointermove={light} />

<div class={['shell', { mac: isMac, listening: dictation.listening }]}>
  <aside>
    <div class="brand" data-tauri-drag-region>vox</div>
    <button class="dictate" onclick={() => api.toggleDictation()}>
      <span><Icon name="mic" />{dictation.listening ? 'Arrêter' : 'Dicter'}</span>
      <kbd>{settings.current.shortcutLabel}</kbd>
    </button>
    <nav aria-label="Navigation principale">
      {#each Object.entries(SCREENS) as [id, { label, icon }] (id)}
        <button
          class="item"
          aria-current={screen === id ? 'page' : undefined}
          onclick={() => {
            filter = undefined
            screen = id as ScreenId
          }}
        >
          <Icon name={icon} />{label}
        </button>
      {/each}
    </nav>
    <Update />
    <div class="foot">
      <button class="item network" onclick={() => (screen = 'settings')}>
        <strong>
          {running ? 'Téléchargement' : settings.current.offline ? 'Hors ligne' : 'Réseau autorisé'}
        </strong>
        <span>{plural(running, 'connexion')}</span>
      </button>
      <button
        class="item square"
        aria-label={theme.current === 'light' ? 'Passer au thème sombre' : 'Passer au thème clair'}
        onclick={theme.toggle}
      >
        <Icon name={theme.current === 'light' ? 'moon' : 'sun'} />
      </button>
    </div>
  </aside>

  {#key screen}
    <main>
      {#if screen === 'home'}
        <Home
          onopenhistory={(chosen) => {
            filter = chosen
            screen = 'history'
          }}
        />
      {:else if screen === 'history'}
        <History {filter} />
      {:else}
        <Screen />
      {/if}
    </main>
  {/key}

  {#if isMac}<Permissions />{/if}

  <div class="toast" role="status">
    {#if toast.message}
      <div>
        {toast.message}
        {#if toast.action}
          <button onclick={runToastAction}>{toast.action.label}</button>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .shell {
    position: relative;
    display: flex;
    height: 100vh;
    background: radial-gradient(120% 90% at 30% 0, var(--sky), transparent 70%);
  }
  aside {
    position: relative;
    z-index: 2;
    width: 216px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 16px 12px 14px;
    background: linear-gradient(180deg, var(--nav-top), var(--nav) 55%, var(--nav-low));
    box-shadow:
      inset -1px 0 0 rgb(255 255 255 / 7%),
      4px 0 14px -4px rgb(var(--shade) / 22%);
    color: #fff;
  }
  aside :focus-visible {
    outline-color: #ffc1d8;
  }
  .brand {
    padding: 0 10px;
    font-size: 30px;
    line-height: 1;
    font-weight: 700;
    letter-spacing: -0.06em;
    color: #ffc1d8;
    cursor: default;
    user-select: none;
  }
  /* Laisse la place aux boutons de fenêtre, dessinés par macOS dans la barre latérale. */
  .mac .brand {
    margin-top: -16px;
    padding-top: 52px;
  }
  .dictate {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 44px;
    padding: 0 12px;
    border-radius: 12px;
    background: linear-gradient(180deg, #ffd0e1, #ffbad3);
    box-shadow:
      inset 0 1px 0 #ffeff5,
      0 1px 2px rgb(0 0 0 / 28%),
      0 8px 16px -6px rgb(0 0 0 / 42%);
    color: #103d2e;
    font-weight: 600;
    transition: transform 0.14s cubic-bezier(0.2, 0, 0, 1);
  }
  .dictate:active {
    transform: scale(0.97);
  }
  .dictate span {
    display: inline-flex;
    align-items: center;
    gap: 9px;
  }
  .dictate kbd {
    font: inherit;
    font-size: 12px;
    font-weight: 500;
  }
  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    min-height: 38px;
    padding: 0 12px;
    border-radius: 9px;
    color: var(--nav-text);
    text-align: left;
  }
  .item:hover {
    background: rgb(255 255 255 / 7%);
  }
  .item[aria-current] {
    background: rgb(255 255 255 / 13%);
    box-shadow:
      inset 0 1px 0 rgb(255 255 255 / 14%),
      0 2px 5px -1px rgb(0 0 0 / 28%);
    color: #fff;
    font-weight: 600;
  }
  .square {
    width: 38px;
    flex: none;
    padding: 0 10px;
  }
  /* Le premier des deux pousse l'autre en bas : la mise à jour quand il y en a une. */
  nav + .foot {
    margin-top: auto;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .network {
    flex: 1;
    flex-direction: column;
    align-items: flex-start;
    gap: 0;
    padding: 8px 10px;
    font-size: 13px;
  }
  .network strong {
    color: #fff;
  }
  main {
    flex: 1;
    min-width: 0;
    overflow: hidden auto;
    padding: 20px 24px 28px;
  }
  .toast {
    position: absolute;
    z-index: 7;
    inset: auto 0 26px;
    display: flex;
    justify-content: center;
    pointer-events: none;
  }
  .toast button {
    height: 32px;
    margin-block: -6px;
    color: #ffc1d8;
    font-weight: 600;
  }
  .toast :focus-visible {
    outline-color: #ffc1d8;
  }
  .toast div {
    display: flex;
    align-items: center;
    gap: 14px;
    pointer-events: auto;
    max-width: 80%;
    padding: 12px 16px;
    border-radius: 14px;
    background: rgb(12 48 36 / 82%);
    backdrop-filter: blur(22px) saturate(1.7);
    box-shadow:
      inset 0 1px 0 rgb(255 255 255 / 24%),
      0 18px 40px -10px rgb(4 26 18 / 55%);
    color: #fff;
    font-weight: 500;
  }
</style>
