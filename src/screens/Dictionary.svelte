<script lang="ts">
  import Icon from '../lib/Icon.svelte'
  import { settings } from '../lib/settings.svelte'

  let words = $derived(settings.current.words)
  let replacements = $derived(settings.current.replacements)

  let word = $state('')
  let wordError = $state('')
  let from = $state('')
  let to = $state('')
  let replacementError = $state('')

  const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase()

  function addWord(event: SubmitEvent) {
    event.preventDefault()
    const added = word.trim()
    if (!added) wordError = 'Écris un mot à ajouter.'
    else if (words.some((w) => same(w, added))) wordError = 'Ce mot est déjà dans la liste.'
    else {
      void settings.change({ words: [...words, added] })
      word = ''
    }
  }

  function addReplacement(event: SubmitEvent) {
    event.preventDefault()
    const added = { from: from.trim(), to: to.trim() }
    if (!added.from || !added.to) replacementError = 'Remplis les deux champs.'
    else if (replacements.some((r) => same(r.from, added.from)))
      replacementError = `« ${added.from} » a déjà un remplacement.`
    else {
      void settings.change({ replacements: [added, ...replacements] })
      from = to = ''
    }
  }
</script>

<div class="page">
  <h1>Dictionnaire</h1>
  <div class="columns">
    <section class="card">
      <h2>Mots à bien écrire</h2>
      <p class="mute">Noms propres et termes techniques que le modèle doit reconnaître.</p>
      <form onsubmit={addWord}>
        <input
          class="field"
          aria-label="Nouveau mot"
          placeholder="Nouveau mot"
          bind:value={word}
          oninput={() => (wordError = '')}
        />
        <button class="btn" type="submit">Ajouter</button>
      </form>
      <p class="error danger" role="status">{wordError}</p>
      <ul>
        {#each words as w (w)}
          <li>
            {w}
            <button
              class="icon-btn"
              aria-label="Retirer {w}"
              onclick={() => settings.change({ words: words.filter((x) => x !== w) })}
            >
              <Icon name="close" size={14} weight={2.2} />
            </button>
          </li>
        {/each}
      </ul>
    </section>

    <section class="card replacements">
      <h2>Remplacements</h2>
      <p class="mute">Quand Vox entend le premier, il écrit le second.</p>
      <form onsubmit={addReplacement}>
        <input
          class="field"
          aria-label="Vox entend"
          placeholder="Vox entend"
          bind:value={from}
          oninput={() => (replacementError = '')}
        />
        <input
          class="field"
          aria-label="Vox écrit"
          placeholder="Vox écrit"
          bind:value={to}
          oninput={() => (replacementError = '')}
        />
        <button class="btn" type="submit">Ajouter</button>
      </form>
      <p class="error danger" role="status">{replacementError}</p>
      {#each replacements as r (r.from)}
        <div class="replacement">
          <span class="mute">{r.from}</span>
          <Icon name="arrow" size={16} />
          <strong>{r.to}</strong>
          <button
            class="icon-btn"
            aria-label="Retirer le remplacement {r.from}"
            onclick={() =>
              settings.change({ replacements: replacements.filter((x) => x.from !== r.from) })}
          >
            <Icon name="close" size={14} weight={2.2} />
          </button>
        </div>
      {/each}
    </section>
  </div>
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 1180px;
    margin: 0 auto;
  }
  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(390px, 100%), 1fr));
    gap: 12px;
    align-items: start;
  }
  section {
    padding: 20px 22px 22px;
  }
  .replacements {
    padding-bottom: 12px;
  }
  h2 + p {
    margin: 2px 0 14px;
  }
  form {
    display: flex;
    gap: 8px;
  }
  .field {
    flex: 1;
  }
  .replacements form {
    flex-wrap: wrap;
  }
  .replacements .field {
    flex: 1 1 120px;
  }
  .error {
    min-height: 19px;
    margin: 6px 0 8px;
  }
  .replacements .error {
    margin-bottom: 2px;
  }
  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    min-height: 34px;
    padding-left: 12px;
    border-radius: 9px;
    background: var(--soft);
    font-weight: 500;
    overflow-wrap: anywhere;
  }
  .replacement {
    display: grid;
    grid-template-columns: 1fr 24px 1fr 32px;
    align-items: center;
    min-height: 44px;
    border-top: 1px solid var(--line);
    overflow-wrap: anywhere;
  }
</style>
