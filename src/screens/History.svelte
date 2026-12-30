<script lang="ts">
  import { listen } from '@tauri-apps/api/event'
  import { onMount, untrack } from 'svelte'
  import { SvelteSet } from 'svelte/reactivity'
  import { api, type Phrase } from '../lib/api'
  import AppIcon from '../lib/AppIcon.svelte'
  import { groupByDay } from '../lib/days'
  import { formatTime, plural } from '../lib/format'
  import Icon from '../lib/Icon.svelte'
  import { models } from '../lib/models.svelte'
  import { attempt, toast } from '../lib/toast.svelte'

  let { filter }: { filter?: { app: string | null; exclude: string[] } } = $props()

  const PAGE = 50
  const OTHERS = 'Autres apps'
  const start = untrack(() => filter)

  let search = $state('')
  /** Vide, le nom d'une app, ou `OTHERS`. */
  let app = $state(start?.app ?? (start?.exclude.length ? OTHERS : ''))
  /** Les apps nommées dans la liste. « Autres apps » exclut exactement celles-ci. */
  let named = $state.raw(start?.exclude ?? [])
  let choices = $derived([...new Set(start?.app ? [...named, start.app] : named)])

  let limit = PAGE
  let result = $state.raw<{ phrases: Phrase[]; total: number; filtered: boolean }>()
  let days = $derived(groupByDay(result?.phrases ?? [], new Date()))
  let more = $derived(!!result && result.phrases.length < result.total)
  const opened = new SvelteSet<number>()

  let latest = 0
  let timer: ReturnType<typeof setTimeout> | undefined

  // shortcut: « Voir plus » relit tout depuis le début, pour ne ni doubler ni sauter une phrase quand
  // une dictée arrive entre deux pages. Passer à un curseur si l'historique devient lent.
  async function load() {
    const request = ++latest
    const query = {
      search: search.trim(),
      app: app && app !== OTHERS ? app : null,
      exclude: app === OTHERS ? named : [],
    }
    const found = await attempt(api.phrases({ ...query, limit, offset: 0 }))
    if (found && request === latest) result = { ...found, filtered: !!query.search || !!app }
  }

  function restart() {
    clearTimeout(timer)
    limit = PAGE
    void load()
  }

  function showAll() {
    search = ''
    app = ''
    restart()
  }

  async function loadApps() {
    const stats = await attempt(api.stats())
    const words = new Map<string, number>()
    for (const d of stats?.dictations ?? []) {
      if (d.app) words.set(d.app, (words.get(d.app) ?? 0) + d.words)
    }
    named = [...words]
      .sort((a, b) => b[1] - a[1])
      .slice(0, 5)
      .map(([name]) => name)
  }

  const remove = (phrase: Phrase) =>
    attempt(
      api.deletePhrase(phrase.id).then(() =>
        toast.show('Phrase supprimée', {
          label: 'Annuler',
          run: () => void attempt(api.restorePhrase(phrase)),
        }),
      ),
    )

  onMount(() => {
    void load()
    if (!named.length) void loadApps()
    const listening = listen('phrases', load)
    return () => {
      clearTimeout(timer)
      void listening.then((stop) => stop())
    }
  })
</script>

<!-- La fenêtre a pu rester cachée jusqu'au lendemain. -->
<svelte:window onfocus={load} />

<div class="page">
  <header>
    <h1>Historique</h1>
    <input
      class="field"
      type="search"
      aria-label="Chercher dans l'historique"
      placeholder="Chercher un mot"
      bind:value={search}
      oninput={() => {
        clearTimeout(timer)
        timer = setTimeout(restart, 200)
      }}
    />
    <select
      class="field"
      aria-label="Filtrer par application"
      bind:value={
        () => app,
        (choice) => {
          app = choice
          restart()
        }
      }
    >
      <option value="">Toutes les apps</option>
      {#each choices as name (name)}
        <option value={name}>{name}</option>
      {/each}
      {#if named.length}<option value={OTHERS}>{OTHERS}</option>{/if}
    </select>
  </header>

  {#if result && !result.phrases.length}
    <div class="empty mute">
      {#if result.filtered}
        <p>Aucune phrase ne correspond.</p>
        <button class="btn" onclick={showAll}>Enlever les filtres</button>
      {:else}
        <p>L'historique est vide.</p>
      {/if}
    </div>
  {/if}

  {#each days as { day, name, items }, i (day)}
    <section>
      <div class="day">
        <h2>{name}</h2>
        <!-- Le dernier jour peut être incomplet : son compte serait faux. -->
        {#if !more || i < days.length - 1}
          <span class="mute">{plural(items.length, result?.filtered ? 'résultat' : 'phrase')}</span>
        {/if}
      </div>
      <div class="card">
        {#each items as phrase (phrase.id)}
          <article>
            <AppIcon app={phrase.app} size={38} />
            <div class="body">
              <div class="meta mute">
                <strong>{phrase.app ?? 'Autre app'}</strong>
                <span>{formatTime(phrase.at)}</span>
                <span>
                  {plural(phrase.words, 'mot')} en {Math.max(1, Math.round(phrase.seconds))} s
                </span>
                <span>{models.nameOf(phrase.model)}</span>
              </div>
              <p class="text">{phrase.text}</p>
              {#if phrase.raw}
                {@render loop(phrase, opened.has(phrase.id))}
              {/if}
            </div>
            <button
              class="icon-btn"
              aria-label="Copier la phrase"
              onclick={() =>
                attempt(api.copyText(phrase.text).then(() => toast.show('Texte copié')))}
            >
              <Icon name="copy" size={17} />
            </button>
            <button
              class="icon-btn"
              aria-label="Supprimer la phrase"
              onclick={() => remove(phrase)}
            >
              <Icon name="bin" size={17} />
            </button>
          </article>
        {/each}
      </div>
    </section>
  {/each}

  {#if more}
    <button
      class="btn more"
      onclick={() => {
        limit += PAGE
        void load()
      }}
    >
      Voir plus
    </button>
  {/if}
</div>

{#snippet loop(phrase: Phrase, open: boolean)}
  <div class="loop">
    <div class="cut">
      <span>
        Boucle coupée, {plural(phrase.removed, 'répétition retirée', 'répétitions retirées')}
      </span>
      <button
        class="btn"
        aria-expanded={open}
        onclick={() => (open ? opened.delete(phrase.id) : opened.add(phrase.id))}
      >
        {open ? 'Masquer le brut' : 'Voir le texte brut'}
      </button>
    </div>
    {#if open}<p class="mute">{phrase.raw}</p>{/if}
  </div>
{/snippet}

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 14px;
    max-width: 940px;
    margin: 0 auto;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  h1 {
    flex: 1 1 160px;
  }
  input {
    flex: 0 1 260px;
  }
  .empty {
    padding: 48px 20px;
    text-align: center;
  }
  .empty .btn {
    margin-top: 14px;
    background: var(--card);
    color: var(--text);
  }
  .day {
    display: flex;
    justify-content: space-between;
    padding: 6px 4px 8px;
  }
  article {
    display: flex;
    gap: 14px;
    padding: 16px 14px 16px 18px;
  }
  article + article {
    border-top: 1px solid var(--line);
  }
  .body {
    flex: 1;
    min-width: 0;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 10px;
  }
  .meta strong {
    color: var(--text);
  }
  .text {
    margin-top: 3px;
    font-size: 16px;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }
  .loop {
    margin-top: 10px;
    padding: 8px 8px 8px 14px;
    border-radius: 10px;
    background: var(--soft);
  }
  .cut {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .cut .btn {
    height: 30px;
    background: var(--card);
  }
  .loop p {
    margin: 6px 6px 6px 0;
    overflow-wrap: anywhere;
  }
  .more {
    align-self: center;
    background: var(--card);
  }
</style>
