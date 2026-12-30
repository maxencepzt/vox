<script lang="ts">
  import { listen } from '@tauri-apps/api/event'
  import { getCurrentWebview } from '@tauri-apps/api/webview'
  import { onMount } from 'svelte'
  import { api, type FileEntry } from '../lib/api'
  import { formatPosition } from '../lib/format'
  import Icon from '../lib/Icon.svelte'
  import { models } from '../lib/models.svelte'
  import { settings } from '../lib/settings.svelte'
  import { attempt, toast } from '../lib/toast.svelte'

  let files = $state.raw<FileEntry[]>()
  let selected = $state<number>()
  let percents = $state<Record<number, number>>({})
  let timestamps = $state(true)
  let hovering = $state(false)

  let file = $derived(files?.find((f) => f.id === selected) ?? files?.[0])

  let latest = 0
  async function load() {
    const request = ++latest
    const found = await attempt(api.files())
    if (!found || request !== latest) return
    // Un fichier qui vient d'arriver s'ouvre tout seul.
    const newest = found[0]?.id
    if (!files?.some((f) => f.id === newest)) selected = newest
    files = found
  }

  const status = ({ id, status }: FileEntry) => {
    if (status === 'done') return 'Transcrit'
    if (status === 'failed') return 'Échec'
    return id in percents
      ? `Transcription, ${Math.round(percents[id])} %`
      : 'Transcription en cours'
  }

  const copy = ({ segments }: FileEntry) =>
    attempt(
      api.copyText(segments.map((s) => s.text).join('\n')).then(() => toast.show('Texte copié')),
    )

  async function exportAs(format: 'txt' | 'srt', id: number) {
    if (await attempt(api.exportFile(id, format, timestamps))) toast.show('Fichier exporté')
  }

  onMount(() => {
    void load()
    const listening = [
      listen('files', load),
      listen<{ id: number; percent: number }>('file-progress', ({ payload }) => {
        percents[payload.id] = payload.percent
      }),
      getCurrentWebview().onDragDropEvent(({ payload }) => {
        hovering = payload.type === 'enter' || payload.type === 'over'
        if (payload.type === 'drop') void attempt(api.transcribeFiles(payload.paths))
      }),
    ]
    return () => listening.forEach((l) => void l.then((stop) => stop()))
  })
</script>

<div class="page">
  <header>
    <h1>Transcrire un fichier</h1>
    <label>
      Modèle
      <select
        class="field"
        value={settings.current.model ?? ''}
        onchange={(event) => settings.change({ model: event.currentTarget.value })}
      >
        {#if !settings.current.model}<option value="" disabled>Aucun modèle</option>{/if}
        {#each models.installed as { id } (id)}
          <option value={id}>{models.nameOf(id)}</option>
        {/each}
      </select>
    </label>
  </header>

  <div class="columns">
    <div class="left">
      <button class={['drop', { hovering }]} onclick={() => attempt(api.pickFiles())}>
        <Icon name="upload" size={40} weight={1.5} />
        <span class="title">Dépose un audio ou une vidéo</span>
        <span>ou clique pour choisir. MP3, M4A, WAV, FLAC, OGG, MP4, MOV, MKV.</span>
      </button>
      {#if files?.length}
        <div class="card list">
          {#each files as f (f.id)}
            <button class="file" aria-pressed={f.id === file?.id} onclick={() => (selected = f.id)}>
              <span class="line">
                <strong>{f.name}</strong>
                {#if f.seconds}<span class="mute">{formatPosition(f.seconds)}</span>{/if}
              </span>
              <span class={f.status === 'failed' ? 'danger' : 'mute'}>{status(f)}</span>
              {#if f.status === 'running'}
                <span class="track"><span style:width="{percents[f.id] ?? 0}%"></span></span>
              {/if}
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <section class="card">
      {#if file}
        <div class="head">
          <h2>{file.name}</h2>
          {#if file.status === 'running'}
            <button class="btn" onclick={() => attempt(api.deleteFile(file.id))}>Annuler</button>
          {:else}
            {#if file.segments.length}
              <button class="btn" onclick={() => copy(file)}>Copier</button>
              <button
                class="btn"
                aria-label="Exporter en .txt"
                onclick={() => exportAs('txt', file.id)}
              >
                .txt
              </button>
              <button
                class="btn"
                aria-label="Exporter en .srt"
                onclick={() => exportAs('srt', file.id)}
              >
                .srt
              </button>
            {/if}
            <button
              class="icon-btn"
              aria-label="Supprimer {file.name}"
              onclick={() => attempt(api.deleteFile(file.id))}
            >
              <Icon name="bin" size={17} />
            </button>
          {/if}
        </div>
        {#if file.status === 'running'}
          <p class="note mute">
            Transcription en cours sur ta machine. Tu peux continuer à dicter pendant ce temps.
          </p>
        {:else if file.status === 'failed'}
          <p class="note danger">{file.error ?? 'La transcription a échoué.'}</p>
        {:else if !file.segments.length}
          <p class="note mute">Aucune parole dans ce fichier.</p>
        {:else}
          <label class="toggle mute">
            <input type="checkbox" bind:checked={timestamps} />
            Afficher les repères de temps
          </label>
          {#each file.segments as segment, i (i)}
            <div class="segment">
              {#if timestamps}
                <span class={['time', { long: file.seconds >= 3600 }]}>
                  {formatPosition(segment.start)}
                </span>
              {/if}
              <span class="text">{segment.text}</span>
            </div>
          {/each}
        {/if}
      {:else if files}
        <p class="empty mute">
          Aucun fichier pour l'instant.<br />Le texte de ta transcription s'affichera ici.
        </p>
      {/if}
    </section>
  </div>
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
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 14px;
  }
  header label {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .columns {
    display: grid;
    grid-template-columns: repeat(12, minmax(0, 1fr));
    gap: 12px;
    align-items: start;
  }
  .left {
    grid-column: span 4;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .drop {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    min-height: 200px;
    padding: 20px 22px;
    border-radius: 16px;
    background: var(--pink);
    color: var(--on-pink);
    text-align: left;
  }
  .hovering {
    box-shadow: inset 0 0 0 3px var(--on-pink);
  }
  .title {
    margin-top: auto;
    margin-bottom: 4px;
    font-size: 22px;
    line-height: 1.2;
    font-weight: 600;
    letter-spacing: -0.03em;
  }
  .list {
    padding: 8px;
  }
  .file {
    display: block;
    width: 100%;
    padding: 12px;
    border-radius: 10px;
    text-align: left;
  }
  .file:hover {
    background: var(--soft);
  }
  .file[aria-pressed='true'] {
    background: var(--sel);
  }
  .line {
    display: flex;
    justify-content: space-between;
    gap: 10px;
  }
  .line strong {
    overflow-wrap: anywhere;
  }
  .track {
    display: block;
    height: 6px;
    margin-top: 8px;
    border-radius: 3px;
    background: var(--r0);
  }
  .track span {
    display: block;
    height: 6px;
    border-radius: 3px;
    background: var(--data);
  }
  section {
    grid-column: span 8;
    min-height: 480px;
    padding: 20px 24px 24px;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  h2 {
    margin-right: auto;
    font-size: 18px;
    letter-spacing: -0.02em;
    overflow-wrap: anywhere;
  }
  .note {
    margin-top: 14px;
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    margin: 10px 0 8px;
  }
  .toggle input {
    width: 18px;
    height: 18px;
    margin: 0;
    accent-color: var(--data);
  }
  .segment {
    display: flex;
    gap: 16px;
    padding: 8px 0;
    font-size: 16px;
    line-height: 1.55;
  }
  .time {
    flex: none;
    width: 46px;
    color: var(--acc);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .long {
    width: 64px;
  }
  .text {
    max-width: 62ch;
  }
  .empty {
    padding: 180px 20px 0;
    text-align: center;
  }
  @media (max-width: 980px) {
    .left,
    section {
      grid-column: span 12;
    }
  }
</style>
