<script lang="ts">
  import { api } from '../lib/api'
  import { dictation } from '../lib/dictation.svelte'
  import { formatSize, plural } from '../lib/format'
  import Icon from '../lib/Icon.svelte'
  import { models } from '../lib/models.svelte'
  import { settings } from '../lib/settings.svelte'

  let rows = $derived(
    models.all.map((model) => {
      const ready = models.installed.some((m) => m.id === model.id)
      return {
        model,
        ready,
        active: ready && settings.current.model === model.id,
        percent: models.downloads[model.id],
      }
    }),
  )
</script>

{#snippet progress(id: string, percent: number)}
  <progress max="100" value={percent} aria-label="Téléchargement"></progress>
  <span class="percent">{percent} %</span>
  <button class="link" onclick={() => api.cancelDownload(id)}>Annuler</button>
{/snippet}

{#snippet rating(value: number | undefined)}
  <td>
    <div class="rating">
      <div class="signal" aria-hidden="true">
        {#each [6, 9, 12, 15, 18] as height, i (height)}
          <span class={{ on: (value ?? 0) >= i + 0.5 }} style:height="{height}px"></span>
        {/each}
      </div>
      <strong>{value?.toLocaleString('fr-FR', { minimumFractionDigits: 1 }) ?? '…'}</strong>
    </div>
  </td>
{/snippet}

<div class="page">
  <header>
    <h1>Modèles</h1>
    <span class="mute">
      {plural(models.installed.length, 'modèle installé', 'modèles installés')}{models.disk
        ? `, ${formatSize(models.disk)}`
        : ''}
    </span>
    <button class="btn" onclick={models.import}>Importer un modèle…</button>
  </header>

  <div class="card table">
    <table>
      <thead>
        <tr class="mute">
          <th scope="col">Modèle</th>
          <th scope="col">Précision</th>
          <th scope="col">Vitesse</th>
          <th scope="col">Infos</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as { model, ready, active, percent } (model.id)}
          <tr class={{ active }}>
            <th scope="row">
              <div class="model">
                <input
                  type="radio"
                  name="model"
                  aria-label="Utiliser {model.name}"
                  checked={active}
                  disabled={!ready}
                  onchange={() => settings.change({ model: model.id })}
                />
                <span class="logo">
                  {#if model.logo}
                    <img src={model.logo} alt={model.maker} width="28" height="28" />
                  {:else}?{/if}
                </span>
                <div class="text">
                  <div class="name">
                    <strong>{model.name}</strong>
                    {#if model.badge}<span class="badge">{model.badge}</span>{/if}
                  </div>
                  <div class="mute">{model.note}</div>
                  <div class="actions">
                    {#if percent !== undefined}
                      {@render progress(model.id, percent)}
                    {:else if !ready}
                      <button
                        class="link"
                        aria-label="Télécharger {model.name}"
                        onclick={() => models.download(model.id)}
                      >
                        <Icon name="download" size={16} />Télécharger
                      </button>
                    {:else}
                      <button
                        class="link"
                        aria-label="{dictation.listening ? 'Arrêter' : 'Tester'} {model.name}"
                        onclick={() => api.toggleDictation(model.id)}
                      >
                        <Icon name="mic" size={16} />{dictation.listening ? 'Arrêter' : 'Tester'}
                      </button>
                    {/if}
                    {#if ready && !active}
                      <button
                        class="link danger"
                        aria-label="Supprimer {model.name}"
                        onclick={() => models.remove(model.id)}
                      >
                        <Icon name="trash" size={16} />Supprimer
                      </button>
                    {/if}
                  </div>
                </div>
              </div>
            </th>
            {@render rating(model.accuracy)}
            {@render rating(model.speed)}
            <td>
              <strong>{formatSize(model.size)}</strong><br />
              <span class="mute">{model.languages ?? 'Langues inconnues'}</span>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  <p class="mute foot">
    Notes sur 5, estimées pour comparer les modèles entre eux. Import possible au format whisper.cpp
    (.bin).
  </p>

  <h2>Relecture</h2>
  <section class="card review">
    <div class="text">
      <div class="name">
        <strong>{models.cleanup.name}</strong><span class="mute">par Spokenly</span>
      </div>
      <p class="mute">
        Relit chaque dictée sur ton ordinateur : enlève les « euh » et les reprises, écrit les
        nombres en chiffres, continue la phrase déjà commencée. Français, anglais, allemand,
        espagnol et russe, meilleur en anglais. Les autres langues sont collées sans relecture.
      </p>
      <div class="actions">
        {#if models.cleanup.percent !== undefined}
          {@render progress(models.cleanup.id, models.cleanup.percent)}
        {:else if models.cleanup.ready}
          <button
            class="link danger"
            aria-label="Supprimer {models.cleanup.name}"
            onclick={() => models.remove(models.cleanup.id)}
          >
            <Icon name="trash" size={16} />Supprimer
          </button>
        {:else}
          <button
            class="link"
            aria-label="Télécharger {models.cleanup.name}"
            onclick={() => models.download(models.cleanup.id)}
          >
            <Icon name="download" size={16} />Télécharger
          </button>
        {/if}
        <span class="mute">
          {formatSize(models.cleanup.size)}, et 2 Go de mémoire le temps de la dictée
        </span>
      </div>
    </div>
    {#if models.cleanup.ready}
      <button
        class="switch"
        role="switch"
        aria-label="Relire chaque dictée"
        aria-checked={settings.current.cleanup}
        onclick={() => settings.change({ cleanup: !settings.current.cleanup })}
      ></button>
    {/if}
  </section>
</div>

<style>
  .page {
    max-width: 1180px;
    margin: 0 auto;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    margin-bottom: 14px;
  }
  h1 {
    margin-right: auto;
  }
  .table {
    overflow-x: auto;
  }
  table {
    width: 100%;
    min-width: 820px;
    border-collapse: separate;
    border-spacing: 0;
  }
  th,
  td {
    padding: 18px 12px;
    border-bottom: 1px solid var(--line);
    text-align: left;
    vertical-align: middle;
    font-weight: 400;
  }
  tbody tr:last-child > * {
    border-bottom: 0;
  }
  thead th {
    width: 12%;
    padding-block: 12px;
    font-weight: 500;
  }
  thead th:first-child {
    width: 58%;
    padding-left: 122px;
  }
  thead th:last-child {
    width: 18%;
  }
  tbody th {
    padding-left: 22px;
  }
  .active {
    background: var(--sel);
  }
  .model {
    display: flex;
    align-items: center;
    gap: 18px;
  }
  input {
    flex: none;
    width: 20px;
    height: 20px;
    margin: 0;
    accent-color: var(--data);
  }
  .logo {
    display: grid;
    place-items: center;
    flex: none;
    width: 44px;
    height: 44px;
    border-radius: 11px;
    background: #fff;
    color: #13211b;
    font-weight: 700;
    box-shadow: inset 0 0 0 1px rgb(19 33 27 / 14%);
  }
  .text {
    min-width: 0;
  }
  .name {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 10px;
  }
  .name strong {
    font-size: 16px;
    letter-spacing: -0.01em;
    overflow-wrap: anywhere;
  }
  .badge {
    padding: 1px 9px;
    border-radius: 6px;
    background: var(--pink);
    color: var(--on-pink);
    font-size: 13px;
    font-weight: 600;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 18px;
    min-height: 28px;
    margin-top: 4px;
  }
  progress {
    appearance: none;
    width: 180px;
    height: 6px;
    border: 0;
    border-radius: 3px;
    overflow: hidden;
    background: var(--r0);
  }
  progress::-webkit-progress-bar {
    background: var(--r0);
  }
  progress::-webkit-progress-value {
    border-radius: 3px;
    background: var(--data);
  }
  .percent {
    width: 36px;
    font-variant-numeric: tabular-nums;
  }
  .rating {
    display: flex;
    align-items: flex-end;
    gap: 8px;
    font-variant-numeric: tabular-nums;
  }
  .signal {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    padding-bottom: 3px;
  }
  .signal span {
    width: 4px;
    border-radius: 1px;
    background: var(--line);
  }
  .signal .on {
    background: var(--text);
  }
  .foot {
    margin: 12px 4px 0;
  }
  h2 {
    margin: 26px 4px 10px;
  }
  .review {
    display: flex;
    align-items: center;
    gap: 24px;
    padding: 18px 22px;
  }
  .review .text {
    flex: 1;
  }
  .review p {
    max-width: 70ch;
    margin: 4px 0 0;
  }
</style>
