<script lang="ts">
  import { api, type Connection } from '../lib/api'
  import { formatMoment, plural } from '../lib/format'
  import { models } from '../lib/models.svelte'
  import { settings } from '../lib/settings.svelte'
  import { attempt } from '../lib/toast.svelte'

  let connections = $state<Connection[]>([])
  let running = $derived(Object.keys(models.downloads).length)

  $effect(() => {
    // Relit le journal quand un téléchargement commence ou finit.
    void running
    void attempt(api.connections()).then((found) => (connections = found ?? []))
  })
</script>

<div class="page">
  <h1>Réglages</h1>

  <h2>Confidentialité</h2>
  <section class="card">
    <div class="row">
      <span>
        Mode hors ligne
        <span class="hint">Bloque toute connexion, y compris le téléchargement de modèles.</span>
      </span>
      <button
        class="switch"
        role="switch"
        aria-label="Mode hors ligne"
        aria-checked={settings.current.offline}
        onclick={() => settings.change({ offline: !settings.current.offline })}
      ></button>
    </div>
    <div class="row">
      <span>
        Journal réseau
        <span class="hint">Vox ne se connecte que pour télécharger un modèle, à ta demande.</span>
      </span>
      <strong>{plural(running, 'connexion')} en cours</strong>
      {#each connections as { at, host, what }, i (i)}
        <div class="connection">
          <span>{models.nameOf(what)}</span><span>{host}, {formatMoment(at)}</span>
        </div>
      {/each}
    </div>
  </section>
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 12px;
    max-width: 760px;
    margin: 0 auto;
  }
  h2 {
    margin: 4px 4px 0;
    font-size: 14px;
  }
  section {
    padding: 0 20px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    min-height: 58px;
    padding: 10px 0;
  }
  .row + .row {
    border-top: 1px solid var(--line);
  }
  .row > :first-child {
    flex: 1;
  }
  .hint {
    display: block;
    color: var(--mute);
  }
  .connection {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 2px 16px;
    width: 100%;
    color: var(--mute);
  }
</style>
