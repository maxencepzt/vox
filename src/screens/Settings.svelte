<script lang="ts">
  import { onDestroy } from 'svelte'
  import { api, type Connection, type Display, type Microphone } from '../lib/api'
  import { formatMoment, plural } from '../lib/format'
  import { models } from '../lib/models.svelte'
  import { isMac } from '../lib/platform'
  import { settings } from '../lib/settings.svelte'
  import { readModifiers, readShortcut } from '../lib/shortcut'
  import { theme } from '../lib/theme.svelte'
  import { attempt, toast } from '../lib/toast.svelte'
  import Pill from '../overlay/Pill.svelte'

  const DISPLAYS: { id: Display; name: string; hint: string }[] = [
    {
      id: 'panel',
      name: 'Panneau',
      hint: "Montre l'app qui va recevoir le texte et l'onde de ta voix.",
    },
    {
      id: 'notch',
      name: isMac ? 'Encoche' : 'Bandeau',
      hint: isMac
        ? 'Se loge autour de la caméra. Sur un écran sans encoche, le bandeau reste en haut.'
        : "Reste collé en haut de l'écran.",
    },
    ...(isMac
      ? [
          {
            id: 'island' as const,
            name: 'Dynamic Island',
            hint: "Une pilule noire autour de l'île des MacBook Pro récents. Marche aussi sur les autres Mac.",
          },
        ]
      : []),
    { id: 'capsule', name: 'Capsule', hint: 'Le plus discret : une petite onde et le temps.' },
  ]

  let microphones = $state<Microphone[]>([])
  let canPaste = $state(true)
  let recording = $state(false)
  /** Le plus de touches ⌃ ⌥ ⇧ ⌘ tenues ensemble, gardé si aucune autre ne suit. */
  let modifiers: ReturnType<typeof readModifiers>
  let erasing = $state(false)
  /** Durée plus courte, à confirmer : elle efface tout de suite les phrases trop vieilles. */
  let shorter = $state<number | null>(null)

  const refresh = async () => (canPaste = (await attempt(api.permissions()))?.paste ?? true)
  void refresh()
  void attempt(api.microphones()).then((found) => (microphones = found ?? []))

  function keep(days: number | null) {
    if (days !== null && days < (settings.current.keepDays ?? Infinity)) shorter = days
    else {
      shorter = null
      void settings.change({ keepDays: days })
    }
  }

  async function erase() {
    erasing = false
    await attempt(api.clearHistory().then(() => toast.show('Historique effacé')))
  }

  function record(on: boolean) {
    recording = on
    modifiers = undefined
    void attempt(api.pauseShortcut(on))
  }
  onDestroy(() => recording && record(false))

  async function onkeydown(event: KeyboardEvent) {
    if (!recording) return
    event.preventDefault()
    if (event.key === 'Escape') return record(false)
    const read = readShortcut(event, isMac)
    if (read) return save(read)
    // shortcut: macOS seulement, à ouvrir ailleurs quand la partie Rust saura lire ces touches.
    if (isMac) modifiers = readModifiers(event) ?? modifiers
  }

  async function save(read: NonNullable<typeof modifiers>) {
    recording = false
    modifiers = undefined
    await settings.change(read)
    // Même raccourci qu'avant, ou refusé : celui des réglages doit remarcher.
    await attempt(api.pauseShortcut(false))
  }

  let connections = $state<Connection[]>([])
  let running = $derived(Object.keys(models.downloads).length)

  $effect(() => {
    // Relit le journal quand un téléchargement commence ou finit.
    void running
    void attempt(api.connections()).then((found) => (connections = found ?? []))
  })
</script>

<svelte:window onfocus={refresh} />

<div class="page">
  <h1>Réglages</h1>

  <h2>Dictée</h2>
  <section class="card">
    {#if !canPaste}
      <div class="row">
        <span>
          Coller à ta place
          <span class="hint">
            macOS doit l'autoriser. En attendant, le texte est seulement copié.
          </span>
        </span>
        <button class="btn" onclick={() => attempt(api.askPermission('paste'))}>Autoriser…</button>
      </div>
    {/if}
    <div class="row">
      <span>
        Raccourci
        {#if recording}<span class="hint">Appuie sur les touches, Échap pour annuler.</span>{/if}
      </span>
      <button
        class="btn"
        aria-label={recording
          ? undefined
          : `Changer le raccourci, actuellement ${settings.current.shortcutLabel}`}
        {onkeydown}
        onkeyup={() => modifiers && save(modifiers)}
        onclick={(e) => {
          // WebKit ne donne pas le focus à un bouton cliqué, et sans lui les touches n'arrivent pas.
          e.currentTarget.focus()
          record(true)
        }}
        onblur={() => recording && record(false)}
      >
        {recording ? 'À toi…' : settings.current.shortcutLabel}
      </button>
    </div>
    <div class="row">
      <span>
        Déclenchement
        <span class="hint">
          {settings.current.hold
            ? 'Appuie une fois et parle, un autre appui colle. Ou garde enfoncé et relâche pour coller.'
            : 'Un appui pour démarrer, un autre pour coller, même si tu gardes enfoncé.'}
        </span>
      </span>
      <div class="segments" role="group" aria-label="Déclenchement">
        <button
          aria-pressed={settings.current.hold}
          onclick={() => settings.change({ hold: true })}
        >
          Automatique
        </button>
        <button
          aria-pressed={!settings.current.hold}
          onclick={() => settings.change({ hold: false })}
        >
          Basculer
        </button>
      </div>
    </div>
    <fieldset class="row">
      <legend>
        Affichage pendant la dictée
        <span class="hint">{DISPLAYS.find((d) => d.id === settings.current.display)?.hint}</span>
      </legend>
      <div class="displays">
        {#each DISPLAYS as { id, name } (id)}
          <label>
            <input
              type="radio"
              name="display"
              checked={settings.current.display === id}
              onchange={() => settings.change({ display: id })}
            />
            <span class={['preview', id]} aria-hidden="true">
              <span class="pill">
                <Pill
                  shape={id}
                  state="listening"
                  app={{ name: 'Notes', icon: null }}
                  elapsed={7}
                  mac={isMac}
                  theme={theme.current}
                />
              </span>
            </span>
            <span class="name">{name}</span>
          </label>
        {/each}
      </div>
    </fieldset>
    <div class="row">
      <span>
        Texte en direct
        <span class="hint">
          Tes mots s'écrivent dans la petite fenêtre pendant que tu parles. Avec Parakeet seulement.
        </span>
      </span>
      <button
        class="switch"
        role="switch"
        aria-label="Texte en direct"
        aria-checked={settings.current.liveText}
        onclick={() => settings.change({ liveText: !settings.current.liveText })}
      ></button>
    </div>
    <div class="row">
      <label for="microphone">Micro</label>
      <select
        id="microphone"
        class="field"
        value={settings.current.microphone ?? ''}
        onchange={(e) => settings.change({ microphone: e.currentTarget.value || null })}
      >
        <option value="">Celui du système</option>
        {#each microphones as { id, name } (id)}<option value={id}>{name}</option>{/each}
      </select>
    </div>
    <div class="row">
      <label for="language">
        Langue parlée
        <span class="hint">Parakeet la devine tout seul.</span>
      </label>
      <select
        id="language"
        class="field"
        value={settings.current.language ?? ''}
        onchange={(e) => settings.change({ language: e.currentTarget.value || null })}
      >
        <option value="fr">Français</option>
        <option value="en">Anglais</option>
        <option value="">Détection automatique</option>
      </select>
    </div>
    <div class="row">
      <span>
        Couper les répétitions
        <span class="hint">
          Si le modèle boucle sur une phrase, Vox n'en colle qu'une. Le texte brut reste dans
          l'historique.
        </span>
      </span>
      <button
        class="switch"
        role="switch"
        aria-label="Couper les répétitions"
        aria-checked={settings.current.collapseLoops}
        onclick={() => settings.change({ collapseLoops: !settings.current.collapseLoops })}
      ></button>
    </div>
    <div class="row">
      <label for="typing">
        Ta vitesse au clavier
        <span class="hint">En mots par minute, pour calculer le temps gagné.</span>
      </label>
      <input
        id="typing"
        class="field speed"
        type="number"
        min="10"
        max="150"
        required
        value={settings.current.typingSpeed}
        onchange={({ currentTarget: input }) => {
          if (input.reportValidity())
            void settings.change({ typingSpeed: Math.round(input.valueAsNumber) })
        }}
      />
    </div>
  </section>

  <h2>Confidentialité</h2>
  <section class="card">
    <div class="row">
      <span>
        Mode hors ligne
        <span class="hint">
          Bloque toute connexion : ni modèles à télécharger, ni mises à jour.
        </span>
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
        <span class="hint">
          Vox ne se connecte que pour télécharger un modèle, à ta demande, et chercher ses mises à
          jour.
        </span>
      </span>
      <strong>{plural(running, 'connexion')} en cours</strong>
      {#each connections as { at, host, what }, i (i)}
        <div class="connection">
          <span>{what === 'update' ? 'Mise à jour de Vox' : models.nameOf(what)}</span><span>
            {host}, {formatMoment(at)}
          </span>
        </div>
      {/each}
    </div>
    <div class="row">
      <label for="keep">
        Garder les phrases
        <span class="hint">
          {#if shorter === null}
            Le son, lui, n'est jamais enregistré.
          {:else if shorter === 0}
            Toutes les phrases déjà gardées seront supprimées.
          {:else}
            Les phrases de plus de {shorter} jours seront supprimées.
          {/if}
        </span>
      </label>
      {#if shorter !== null}
        <button class="btn" onclick={() => (shorter = null)}>Annuler</button>
        <button
          class="btn danger"
          onclick={() => {
            void settings.change({ keepDays: shorter })
            shorter = null
          }}
        >
          Confirmer
        </button>
      {/if}
      <select
        id="keep"
        class="field"
        bind:value={
          () => String(shorter ?? settings.current.keepDays), (days) => keep(JSON.parse(days))
        }
      >
        <option value="7">7 jours</option>
        <option value="30">30 jours</option>
        <option value="365">1 an</option>
        <option value="null">Toujours</option>
        <option value="0">Ne rien garder</option>
      </select>
    </div>
    <div class="row">
      <span>
        Effacer l'historique
        <span class="hint">
          Supprime toutes les phrases. Les statistiques restent, sans aucune phrase.
        </span>
      </span>
      {#if erasing}
        <button class="btn" onclick={() => (erasing = false)}>Annuler</button>
        <button class="btn danger" onclick={erase}>Oui, tout effacer</button>
      {:else}
        <button class="btn danger" onclick={() => (erasing = true)}>Tout effacer…</button>
      {/if}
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
  .speed {
    width: 84px;
  }
  fieldset {
    margin: 0;
    padding: 14px 0 18px;
    border: 0;
    min-width: 0;
  }
  legend {
    float: left;
    width: 100%;
    padding: 0;
    margin-bottom: 6px;
  }
  .displays {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 18px;
    width: 100%;
    padding: 0 6px;
  }
  /* Quatre formes : deux lignes de deux, plutôt que la dernière toute seule. */
  .displays:has(.island) {
    grid-template-columns: repeat(2, 1fr);
  }
  .displays label {
    position: relative;
    text-align: center;
  }
  .displays input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }
  .preview {
    position: relative;
    display: block;
    height: 132px;
    border-radius: 14px;
    overflow: hidden;
    background: linear-gradient(180deg, #cfe3d8, #b4d3c3);
    box-shadow: inset 0 1px 3px rgb(var(--shade) / 20%);
    cursor: pointer;
  }
  .displays input:checked + .preview {
    box-shadow:
      0 0 0 3px var(--card),
      0 0 0 6px var(--data);
  }
  .displays input:focus-visible + .preview {
    outline: 2px solid var(--text);
    outline-offset: 8px;
  }
  .preview :global(*) {
    animation-play-state: paused !important;
  }
  .displays label:hover .preview :global(*),
  .displays input:checked + .preview :global(*) {
    animation-play-state: running !important;
  }
  .pill {
    position: absolute;
    top: 50%;
    left: 50%;
    width: max-content;
    transform: translate(-50%, -50%) scale(0.5);
  }
  .capsule .pill {
    transform: translate(-50%, -50%) scale(0.7);
  }
  .notch .pill,
  .island .pill {
    top: 0;
    transform: translateX(-50%) scale(0.5);
    transform-origin: 50% 0;
  }
  .island .pill {
    top: 7px;
  }
  .name {
    display: block;
    margin-top: 12px;
  }
  .displays input:checked ~ .name {
    font-weight: 600;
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
