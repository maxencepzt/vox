<script lang="ts">
  import Icon, { type IconName } from './lib/Icon.svelte'
  import { theme } from './lib/theme.svelte'
  import Home from './screens/Home.svelte'

  const mac = navigator.userAgent.includes('Mac')

  const SCREENS = {
    home: { label: 'Accueil', icon: 'home', component: Home },
  } satisfies Record<string, { label: string; icon: IconName; component: unknown }>
  type ScreenId = keyof typeof SCREENS

  let screen = $state<ScreenId>('home')
  let Screen = $derived(SCREENS[screen].component)
</script>

<div class={['shell', { mac }]}>
  <aside>
    <div class="brand" data-tauri-drag-region>vox</div>
    <nav aria-label="Navigation principale">
      {#each Object.entries(SCREENS) as [id, { label, icon }] (id)}
        <button
          class="item"
          aria-current={screen === id ? 'page' : undefined}
          onclick={() => (screen = id as ScreenId)}
        >
          <Icon name={icon} />{label}
        </button>
      {/each}
    </nav>
    <div class="foot">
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
    <main><Screen /></main>
  {/key}
</div>

<style>
  .shell {
    display: flex;
    height: 100vh;
  }
  aside {
    width: 216px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 16px 12px 14px;
    background: var(--nav);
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
    background: rgb(255 255 255 / 14%);
    color: #fff;
    font-weight: 600;
  }
  .square {
    width: 38px;
    flex: none;
    padding: 0 10px;
  }
  .foot {
    margin-top: auto;
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 2px;
  }
  main {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 20px 24px 28px;
  }
</style>
