<script lang="ts">
  import { api, type Permissions } from './lib/api'
  import Icon from './lib/Icon.svelte'
  import { attempt, toast } from './lib/toast.svelte'

  const ROWS = [
    { id: 'microphone', name: 'Micro', why: "Pour t'entendre. Le son ne quitte pas ton Mac." },
    { id: 'paste', name: 'Collage', why: 'Pour écrire le texte dans le champ où tu es.' },
  ] as const

  let dialog: HTMLDialogElement
  let granted = $state<Permissions>()
  /** Demande de macOS ouverte en ce moment. */
  let asked = $state<keyof Permissions>()
  let later = false

  async function refresh() {
    granted = await attempt(api.permissions())
    const missing = ROWS.find(({ id }) => granted?.[id] === false)
    if (missing) {
      if (!later && !dialog.open) dialog.showModal()
      // Le micro vient d'être accordé : on enchaîne avec la suite.
      if (asked && missing.id !== asked) ask(missing.id)
    } else if (granted && dialog.open) {
      dialog.close()
      toast.show('Tout est autorisé, tu peux dicter')
    }
  }

  function ask(id: keyof Permissions) {
    asked = id
    void attempt(api.askPermission(id))
  }

  $effect(() => {
    void refresh()
    // macOS ne prévient pas quand un accès est donné.
    const timer = setInterval(() => dialog.open && refresh(), 1000)
    return () => clearInterval(timer)
  })
</script>

<svelte:window onfocus={refresh} />

<dialog
  bind:this={dialog}
  aria-labelledby="permissions"
  onclose={() => {
    later = true
    asked = undefined
  }}
>
  <h2 id="permissions">Deux accès et c'est prêt</h2>
  <p>macOS te demande chacun une fois, Vox enchaîne.</p>
  <ul>
    {#each ROWS as { id, name, why } (id)}
      <li>
        <span>
          <strong>{name}</strong>
          <span class="why">{why}</span>
        </span>
        <span class={['status', { ok: granted?.[id] }]}>
          {#if granted?.[id]}<Icon name="check" />Autorisé{:else}{asked === id
              ? 'En attente…'
              : 'À autoriser'}{/if}
        </span>
      </li>
    {/each}
  </ul>
  <p class="next" role="status">
    {#if asked === 'paste'}
      Active Vox dans la page que macOS vient d'ouvrir. « Ignorer les protections système » colle
      partout, « Choisir des apps » seulement où tu veux.
    {/if}
  </p>
  <div class="actions">
    <button class="btn" onclick={() => dialog.close()}>Plus tard</button>
    <button class="btn main" onclick={() => ask(granted?.microphone ? 'paste' : 'microphone')}>
      {asked ? 'Redemander' : 'Tout autoriser'}
    </button>
  </div>
</dialog>

<style>
  dialog {
    width: 460px;
    padding: 26px 28px 22px;
    border: 0;
    border-radius: 18px;
    background: var(--card);
    box-shadow:
      inset 0 1px 0 var(--lit),
      var(--shadow);
    color: var(--text);
  }
  dialog::backdrop {
    background: rgb(6 28 20 / 45%);
  }
  h2 {
    margin: 0 0 6px;
    font-size: 21px;
  }
  p {
    margin: 0;
    color: var(--mute);
  }
  ul {
    margin: 16px 0 12px;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 12px 0;
    border-top: 1px solid var(--line);
  }
  .why {
    display: block;
    color: var(--mute);
  }
  .status {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 6px;
    color: var(--mute);
  }
  .ok {
    color: var(--acc);
    font-weight: 600;
  }
  .next {
    min-height: 63px;
    color: var(--text);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 12px;
  }
  .main,
  .main:hover {
    background: #ffc1d8;
    color: #103d2e;
    font-weight: 600;
  }
</style>
