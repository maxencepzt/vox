<script lang="ts">
  import { listen } from '@tauri-apps/api/event'
  import { api } from './lib/api'
  import Icon from './lib/Icon.svelte'
  import { attempt } from './lib/toast.svelte'

  let version = $state<string | null>(null)
  /** Avancement du téléchargement, vide tant qu'on n'a rien demandé. */
  let percent = $state<number>()

  async function install() {
    percent = 0
    // Vox redémarre tout seul : on ne revient ici qu'après un échec.
    await attempt(api.installUpdate())
    percent = undefined
  }

  void attempt(api.update()).then((found) => (version = found ?? null))
  void listen<string | null>('update', ({ payload }) => (version = payload))
  void listen<number>('update-progress', ({ payload }) => (percent = payload))
</script>

{#if version}
  <button disabled={percent !== undefined} onclick={install}>
    <Icon name="download" />
    <span role="status">
      <strong>Vox {version} est prêt</strong>
      {#if percent === undefined}
        Mettre à jour
      {:else if percent < 100}
        Téléchargement, {percent} %
      {:else}
        Vox va redémarrer…
      {/if}
    </span>
  </button>
{/if}

<style>
  button {
    display: flex;
    align-items: center;
    gap: 11px;
    margin-top: auto;
    padding: 10px 12px;
    border-radius: 12px;
    background: rgb(255 255 255 / 13%);
    box-shadow:
      inset 0 1px 0 rgb(255 255 255 / 14%),
      0 2px 5px -1px rgb(0 0 0 / 28%);
    color: #ffc1d8;
    font-size: 13px;
    text-align: left;
  }
  button:hover:enabled {
    background: rgb(255 255 255 / 18%);
  }
  button:disabled {
    cursor: default;
  }
  strong {
    display: block;
    color: #fff;
  }
</style>
