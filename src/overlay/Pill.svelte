<script lang="ts" module>
  const bars = (count: number) =>
    Array.from({ length: count }, (_, i) => {
      const x = Math.abs(Math.sin(i * 0.31) * 0.6 + Math.sin(i * 0.87 + 1) * 0.4)
      return {
        height: `${Math.round(7 + x * 23)}px`,
        delay: `${(-(i * 0.137) % 1.6).toFixed(2)}s`,
        duration: `${(0.95 + ((i * 7) % 5) * 0.13).toFixed(2)}s`,
        dotDelay: `${((i * 1.1) / count).toFixed(2)}s`,
      }
    })
  const LONG = bars(50)
  const SHORT = bars(9)
</script>

<script lang="ts">
  import { formatClock, plural } from '../lib/format'
  import Icon from '../lib/Icon.svelte'

  interface Props {
    shape: 'panel' | 'notch' | 'island' | 'capsule'
    state: 'listening' | 'transcribing' | 'done' | 'loop' | 'error'
    app?: { name: string; icon: string | null } | null
    elapsed: number
    text?: string
    /** Ce que Vox a compris jusqu'ici, pendant que l'utilisateur parle. */
    heard?: string
    removed?: number
    forbidden?: boolean
    message?: string
    hint?: string
    mac: boolean
    level?: number[]
    oncopyraw?: () => void
    onsettings?: () => void
    onallow?: () => void
    onclose?: () => void
    theme: 'light' | 'dark'
  }
  let {
    shape,
    state,
    app,
    elapsed,
    text = '',
    heard = '',
    removed = 0,
    forbidden = false,
    message = '',
    hint = '',
    mac,
    level,
    oncopyraw,
    onsettings,
    onallow,
    onclose,
    theme,
  }: Props = $props()

  let name = $derived(app?.name ?? 'Vox')
  // Sans app connue, « Collé dans Vox » serait faux.
  let label = $derived(
    {
      listening: '',
      transcribing: 'Transcription…',
      done: forbidden ? 'Copié, collage bloqué' : 'Copié. Glisse-moi dans un champ',
      loop: plural(removed, 'répétition retirée', 'répétitions retirées'),
      error: message,
    }[state],
  )
</script>

{#snippet meter(list: typeof LONG)}
  <span class="meter" aria-hidden="true">
    {#each list as bar, i (i)}
      {#if state === 'transcribing'}
        <span class="dot" style:animation-delay={bar.dotDelay}></span>
      {:else if level}
        <!-- Aligné à droite : le niveau le plus récent est sur la dernière barre. -->
        <span
          class="live"
          style:transform="scaleY({Math.max(4 / 30, level[level.length - list.length + i] ?? 0)})"
        ></span>
      {:else}
        <span
          class="wave"
          style:height={bar.height}
          style:animation-delay={bar.delay}
          style:animation-duration={bar.duration}
        ></span>
      {/if}
    {/each}
  </span>
{/snippet}

{#snippet live()}
  {#if heard}
    <!-- Caché aux lecteurs d'écran : lu à voix haute, il se mêlerait à la dictée. -->
    <div class="heard" aria-hidden="true"><p>{heard}</p></div>
  {/if}
{/snippet}

{#snippet clock()}
  <span class="clock" aria-hidden="true">{formatClock(elapsed)}</span>
{/snippet}

{#snippet appIcon(size: number)}
  {#if app?.icon}
    <img src={app.icon} alt="" width={size} height={size} />
  {:else}
    <span class="letter" aria-hidden="true" style:width="{size}px" style:height="{size}px">
      {name.charAt(0).toUpperCase()}
    </span>
  {/if}
{/snippet}

{#snippet symbol()}
  {#if state === 'done'}
    <span class="symbol"><Icon name="check" size={20} /></span>
  {:else if state === 'loop'}
    <span class="symbol"><Icon name="repeat" size={20} /></span>
  {:else if state === 'error'}
    <span class="symbol error"><Icon name="micOff" size={20} /></span>
  {:else}
    {@render meter(SHORT)}
  {/if}
{/snippet}

{#snippet action()}
  {#if state === 'loop' && oncopyraw}
    <button type="button" onclick={oncopyraw}>Copier le brut</button>
  {:else if state === 'error' && onsettings}
    <button type="button" onclick={onsettings}>Corriger</button>
  {:else if state === 'done' && forbidden && onallow}
    <button type="button" onclick={onallow}>Autoriser…</button>
  {/if}
  {#if onclose}
    <button type="button" class="close" aria-label="Fermer" onclick={onclose}>
      <Icon name="close" size={16} />
    </button>
  {/if}
{/snippet}

<div class="pill" data-theme={theme} role="status">
  {#if state === 'listening'}<span class="announce">Vox t'écoute</span>{/if}

  {#if shape === 'panel'}
    <div class={['panel', { tall: heard }]}>
      <div class="head">
        {@render appIcon(28)}
        <strong class="ellipsis">{name}</strong>
        <span class="info">
          {#if state === 'listening'}
            <span class="recording" aria-hidden="true"></span>{@render clock()}
          {:else}{label}{/if}
        </span>
      </div>
      {@render live()}
      <div class="body">
        {#if state === 'listening' || state === 'transcribing'}
          {@render meter(LONG)}
        {:else}
          {#if state === 'done'}{@render symbol()}{/if}
          <span class="line ellipsis">{state === 'error' ? hint : text}</span>
          {@render action()}
        {/if}
      </div>
    </div>
  {:else if shape !== 'capsule'}
    <div
      class={['notch', { mac, small: state === 'listening' && !heard, island: shape === 'island' }]}
    >
      <div class="top">
        {@render symbol()}
        {#if state === 'listening'}{@render clock()}{:else}{@render appIcon(24)}{/if}
      </div>
      {@render live()}
      {#if heard}
        <!-- Une ligne de plus ferait sauter la fenêtre juste avant le collage : les points suffisent. -->
        {#if state === 'transcribing'}<span class="announce">{label}</span>{/if}
      {:else if state !== 'listening'}
        <div class="bottom">
          <span class="ellipsis">{label}</span>
          {@render action()}
        </div>
      {/if}
    </div>
  {:else}
    <div class={['capsule', { tall: heard }]}>
      {@render live()}
      {@render symbol()}
      {#if state === 'listening'}
        {@render clock()}
      {:else}
        <span>{label}</span>
        {@render action()}
      {/if}
    </div>
  {/if}
</div>

<style>
  .pill {
    /* Presque opaque : la fenêtre est transparente et le navigateur ne peut pas flouter le bureau. */
    --card: linear-gradient(180deg, rgb(255 255 255 / 98%), rgb(240 245 242 / 97%));
    --lit: #ffffff;
    --text: #13211b;
    --mute: #3f4e46;
    --data: #12734f;
    --bad: #c22a48;
    --soft: #e4eae6;
    position: relative;
    display: inline-block;
    vertical-align: top;
    font:
      500 15px/1.3 'Host Grotesk Variable',
      system-ui,
      'Segoe UI',
      sans-serif;
    white-space: nowrap;
  }
  .pill[data-theme='dark'] {
    --card: linear-gradient(180deg, rgb(52 61 57 / 98%), rgb(27 33 30 / 97%));
    --lit: rgb(255 255 255 / 24%);
    --text: #f2f5f3;
    --mute: #c3ccc8;
    --data: #5bd6a2;
    --bad: #ff8fa0;
    --soft: #3a413e;
  }
  .announce {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .panel {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    box-sizing: border-box;
    width: 380px;
    height: 96px;
    padding: 12px 16px 12px 14px;
    border-radius: 22px;
    background: var(--card);
    color: var(--text);
    /* L'ombre tient dans les 26 px laissés sous l'affichage. */
    box-shadow:
      inset 0 1px 0 var(--lit),
      0 0 0 0.5px rgb(6 28 20 / 28%),
      0 2px 5px rgb(6 28 20 / 18%),
      0 12px 22px -8px rgb(4 26 18 / 50%);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 28px;
  }
  strong {
    font-weight: 600;
  }
  .info {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 8px;
    margin-left: auto;
    color: var(--mute);
  }
  .recording {
    width: 8px;
    height: 8px;
    border-radius: 4px;
    background: var(--bad);
    animation: blink 1.4s ease-in-out infinite;
  }
  .body {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
  }
  .body .meter,
  .line {
    flex: 1;
  }

  .panel.tall {
    gap: 8px;
    height: auto;
  }

  /* Trois lignes au plus, collées en bas : les derniers mots restent visibles, les premiers sortent par le haut. */
  .heard {
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    max-height: 60px;
    overflow: hidden;
    line-height: 20px;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .heard p {
    flex: none;
    margin: 0;
  }
  .notch .heard {
    margin: 4px 16px 14px;
  }

  /* L'encoche et la capsule gardent les mêmes couleurs dans les deux thèmes. */
  .notch,
  .capsule {
    --card: #103d2e;
    --text: #ffffff;
    --mute: #c3d6cc;
    --data: #ffc1d8;
    --bad: #ffb4ab;
    background: var(--card);
    color: var(--text);
  }
  .notch {
    --soft: #2e3331;
    display: flow-root;
    position: relative;
    box-sizing: border-box;
    width: 320px;
    border-radius: 0 0 18px 18px;
    box-shadow:
      inset 0 -1px 0 rgb(255 255 255 / 16%),
      0 18px 40px -8px rgb(0 0 0 / 50%);
  }
  .notch.small {
    width: 180px;
  }
  .notch.mac {
    --card: #000000;
    width: 344px;
  }
  .notch::before,
  .notch::after {
    content: '';
    position: absolute;
    top: 0;
    width: 10px;
    height: 10px;
  }
  .notch::before {
    left: -10px;
    background: radial-gradient(circle at 0 100%, transparent 9.5px, var(--card) 10px);
  }
  .notch::after {
    right: -10px;
    background: radial-gradient(circle at 100% 100%, transparent 9.5px, var(--card) 10px);
  }
  /* Une pilule détachée du bord, autour de la Dynamic Island. macOS dessine la sienne par-dessus et
     l'élargit à environ 150 px : le milieu de la première ligne doit rester vide. */
  .notch.island {
    margin-top: 2px;
    border-radius: 17px;
  }
  .island::before,
  .island::after {
    content: none;
  }
  .island .top {
    height: 34px;
  }
  .top,
  .bottom {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .top {
    height: 38px;
    padding: 0 16px;
  }
  .bottom {
    box-sizing: border-box;
    gap: 10px;
    height: 46px;
    padding: 0 12px 6px 16px;
  }
  .capsule {
    --soft: #2a5a48;
    display: inline-flex;
    align-items: center;
    gap: 12px;
    box-sizing: border-box;
    height: 48px;
    padding: 0 20px;
    border-radius: 24px;
    background: linear-gradient(180deg, rgb(24 82 62 / 98%), rgb(9 40 29 / 98%));
    box-shadow:
      inset 0 1px 0 rgb(255 255 255 / 34%),
      0 0 0 0.5px rgb(0 0 0 / 35%),
      0 12px 22px -8px rgb(4 26 18 / 60%);
  }
  .capsule.tall {
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 8px 12px;
    width: 380px;
    height: auto;
    padding: 14px 20px 10px;
  }
  .capsule .heard {
    flex: 0 0 100%;
  }
  .capsule button {
    margin-right: -10px;
  }

  .ellipsis {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .clock {
    font-variant-numeric: tabular-nums;
  }
  img {
    flex: none;
  }
  .letter {
    display: grid;
    flex: none;
    place-items: center;
    border-radius: 7px;
    background: var(--soft);
    color: var(--text);
    font-size: 14px;
    font-weight: 600;
  }
  .symbol {
    display: flex;
    color: var(--data);
  }
  .symbol.error {
    color: var(--bad);
  }
  .symbol :global(svg) {
    stroke-width: 2.2;
  }
  button {
    flex: none;
    height: 32px;
    padding: 0 12px;
    border: 0;
    border-radius: 9px;
    background: var(--soft);
    color: var(--text);
    font: inherit;
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
  }
  .close {
    display: grid;
    place-items: center;
    width: 32px;
    padding: 0;
    background: none;
  }
  button:focus-visible {
    outline: 2px solid #ffc1d8;
    outline-offset: 2px;
  }

  .meter {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 3px;
    height: 30px;
    color: var(--data);
  }
  .meter span {
    width: 4px;
    border-radius: 2px;
    background: currentColor;
  }
  .wave {
    animation: wave 1.2s ease-in-out infinite;
  }
  .live {
    height: 30px;
    transition: transform 0.08s linear;
  }
  .dot {
    height: 4px;
    animation: blink 1.1s ease-in-out infinite;
  }
  @keyframes wave {
    0%,
    100% {
      transform: scaleY(0.16);
    }
    35% {
      transform: scaleY(1);
    }
    60% {
      transform: scaleY(0.45);
    }
    80% {
      transform: scaleY(0.8);
    }
  }
  @keyframes blink {
    0%,
    100% {
      opacity: 0.3;
    }
    40% {
      opacity: 1;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .wave,
    .dot,
    .recording {
      animation: none;
    }
    .live {
      transition: none;
    }
  }
</style>
