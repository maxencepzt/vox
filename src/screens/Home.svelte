<script lang="ts">
  import { listen } from '@tauri-apps/api/event'
  import { onMount } from 'svelte'
  import { api, type DictationStat, type FillerCount, type Phrase } from '../lib/api'
  import AppIcon from '../lib/AppIcon.svelte'
  import { formatDuration, formatMoment, plural } from '../lib/format'
  import Icon from '../lib/Icon.svelte'
  import { settings } from '../lib/settings.svelte'
  import { computeStats, type Period } from '../lib/stats'
  import { attempt, toast } from '../lib/toast.svelte'

  let {
    onopenhistory,
  }: { onopenhistory: (filter: { app: string | null; exclude: string[] }) => void } = $props()

  const PERIODS: { value: Period; label: string; barWidth: number }[] = [
    { value: 7, label: '7 jours', barWidth: 24 },
    { value: 30, label: '30 jours', barWidth: 12 },
    { value: 0, label: 'Tout', barWidth: 14 },
  ]
  const FILLER_SIZES = [34, 28, 23, 19]
  type AppRow = ReturnType<typeof computeStats>['apps'][number]
  const number = (n: number) => n.toLocaleString('fr-FR')

  let data = $state.raw<{
    dictations: DictationStat[]
    fillers: FillerCount[]
    recent: Phrase[]
    now: Date
  }>()
  let period = $state<Period>(30)
  let hovered = $state<number | null>(null)
  /** La liste des autres apps est dépliée. */
  let unfolded = $state(false)

  let stats = $derived(
    data?.dictations.length
      ? computeStats(data.dictations, data.fillers, period, settings.current.typingSpeed, data.now)
      : null,
  )
  let others = $derived(stats?.apps.find((row) => row.app === null))
  let barWidth = $derived(PERIODS.find((p) => p.value === period)!.barWidth)
  let average = $derived(stats ? `${number(stats.average)} par jour en moyenne` : '')
  let factor = $derived(
    stats
      ? (stats.wordsPerMinute / stats.typingSpeed).toLocaleString('fr-FR', {
          minimumFractionDigits: 1,
          maximumFractionDigits: 1,
        })
      : '',
  )

  /** Point de la jauge à la hauteur de la vitesse au clavier, sur une échelle de 0 à 200. */
  function gaugePoint(typingSpeed: number, radius: number) {
    const angle = Math.PI * (1 - typingSpeed / 200)
    return { x: 95 + radius * Math.cos(angle), y: 98 - radius * Math.sin(angle) }
  }
  let mark = $derived.by(() => {
    const speed = stats?.typingSpeed ?? 40
    const [from, to, label] = [72, 92, 97].map((radius) => gaugePoint(speed, radius))
    return { from, to, label, anchor: speed < 100 ? ('end' as const) : ('start' as const) }
  })

  async function load() {
    const found = await attempt(
      Promise.all([
        api.stats(),
        api.phrases({ search: '', app: null, exclude: [], limit: 4, offset: 0 }),
      ]),
    )
    if (found) data = { ...found[0], recent: found[1].phrases, now: new Date() }
  }

  const copy = (text: string) => attempt(api.copyText(text).then(() => toast.show('Texte copié')))

  onMount(() => {
    void load()
    const listening = listen('phrases', load)
    return () => void listening.then((stop) => stop())
  })
</script>

{#snippet usage(row: AppRow)}
  <AppIcon app={row.app} size={30} />
  <span class="usage">
    <span class="line">
      <span class="name">
        {row.name}
        {#if row === others}<Icon name="chevron" size={14} />{/if}
      </span>
      <span class="count">{number(row.words)} ({row.percent} %)</span>
    </span>
    <span class={['share', { others: row.app === null }]} style:width="{row.share * 100}%"></span>
  </span>
{/snippet}

<!-- Une dictée sans app se retrouve dans l'historique en excluant toutes les apps connues. -->
{#snippet appRow(row: AppRow, known: string[])}
  <button
    class="app"
    aria-label="{row.name}, {plural(row.words, 'mot')}. Voir l'historique"
    onclick={() => onopenhistory({ app: row.app, exclude: row.app === null ? known : [] })}
  >
    {@render usage(row)}
  </button>
{/snippet}

<!-- La fenêtre a pu rester cachée jusqu'au lendemain. -->
<svelte:window onfocus={load} />

<div class="page">
  <header>
    <h1>Accueil</h1>
    {#if stats}
      <div class="segments" role="group" aria-label="Période">
        {#each PERIODS as { value, label } (value)}
          <button
            aria-pressed={period === value}
            onclick={() => {
              period = value
              hovered = null
            }}
          >
            {label}
          </button>
        {/each}
      </div>
    {/if}
  </header>

  {#if data && stats}
    <div class="grid">
      <section class="saved glow">
        <div class="head">
          <h2>Temps gagné</h2>
          <span>
            {#if period}
              {stats.progress < 0 ? '−' : '+'}{formatDuration(Math.abs(stats.progress))} par rapport aux
              {period} jours d'avant
            {:else}
              depuis le {stats.since}
            {/if}
          </span>
        </div>
        <div class="total">{formatDuration(stats.saved)}</div>
        <div class="versus">
          <span>Voix</span>
          <div><div class="voice" style:width="{stats.voiceShare * 100}%"></div></div>
          <span class="value">{formatDuration(stats.voice)}</span>
          <span>Clavier</span>
          <div class="keyboard"></div>
          <span class="value">{formatDuration(stats.keyboard)}</span>
        </div>
      </section>

      <section class="card wide">
        <div class="head">
          <h2>Série en cours</h2>
          <span class="mute">Record : {plural(stats.record, 'jour')}</span>
        </div>
        <div class="streak">{plural(stats.streak, 'jour')}</div>
        <div
          class="weeks"
          role="img"
          aria-label="Activité des 26 dernières semaines. Série en cours de {plural(
            stats.streak,
            'jour',
          )}, record de {plural(stats.record, 'jour')}."
        >
          {#each stats.weeks as { month, days }, i (i)}
            <div class="week">
              <span class="month">{month}</span>
              {#each days as { title, level }, j (j)}
                <span
                  class={['day', { warm: (level ?? 0) > 1, hot: level === 4 }]}
                  {title}
                  style:background={level === null ? 'transparent' : `var(--r${level})`}
                ></span>
              {/each}
            </div>
          {/each}
        </div>
      </section>

      <section class="card wide words">
        <div class="head">
          <h2>{plural(stats.words, 'mot dicté', 'mots dictés')}</h2>
          <span class="mute">
            {hovered === null ? average : stats.bars[hovered].description}
          </span>
        </div>
        <div
          class="bars"
          role="img"
          aria-label="{average}.{stats.best ? ` Maximum, ${stats.best}` : ''}"
          onmouseleave={() => (hovered = null)}
        >
          {#each stats.bars as { label, share }, i (i)}
            <div class="column" role="presentation" onmouseenter={() => (hovered = i)}>
              <div class="track">
                <div class="bar" style:width="{barWidth}px" style:height="{share * 100}%"></div>
              </div>
              <span class="label">{label}</span>
            </div>
          {/each}
        </div>
      </section>

      <section class="card apps">
        <h2>Tes apps</h2>
        {#each stats.apps as row (row.app)}
          {#if row.app === null}
            <button
              class="app"
              aria-expanded={unfolded}
              aria-label="{row.name}, {plural(row.words, 'mot')}"
              onclick={() => (unfolded = !unfolded)}
            >
              {@render usage(row)}
            </button>
            {#if unfolded}
              <div class="more">
                {#each stats.otherApps as other (other.app)}
                  {@render appRow(other, stats.known)}
                {/each}
              </div>
            {/if}
          {:else}
            {@render appRow(row, [])}
          {/if}
        {:else}
          <p class="mute none">Rien sur cette période.</p>
        {/each}
      </section>

      <section class="card small">
        <h2>Débit de parole</h2>
        <div class="gauge">
          <svg
            role="img"
            aria-label="{stats.wordsPerMinute} mots par minute sur une échelle de 0 à 200. Repère du clavier à {stats.typingSpeed}."
            width="190"
            height="108"
            viewBox="0 0 190 108"
            fill="none"
          >
            <path d="M13 98a82 82 0 0 1 164 0" stroke="var(--r0)" stroke-width="16" />
            <path
              d="M13 98a82 82 0 0 1 164 0"
              pathLength="100"
              stroke="var(--data)"
              stroke-width="16"
              stroke-dasharray="{Math.min(100, stats.wordsPerMinute / 2)} 100"
            />
            <path
              d="M{mark.from.x} {mark.from.y}L{mark.to.x} {mark.to.y}"
              stroke="var(--text)"
              stroke-width="2.5"
            />
            <text
              x={mark.label.x}
              y={mark.label.y}
              text-anchor={mark.anchor}
              font-size="12"
              fill="var(--mute)"
            >
              clavier
            </text>
          </svg>
          <div class="speed">{stats.wordsPerMinute || '…'}</div>
        </div>
        <p class="mute factor">
          {stats.wordsPerMinute
            ? `mots/min, ${factor} fois ton clavier`
            : 'Rien sur cette période.'}
        </p>
      </section>

      <section class="card small">
        <h2>{stats.peak === null ? 'Tes heures' : `Tu parles surtout vers ${stats.peak} h`}</h2>
        <div
          class="hours"
          role="img"
          aria-label="Répartition des dictées entre {stats.hours[0].hour} h et 23 h{stats.peak ===
          null
            ? ', aucune sur cette période'
            : `, avec un pic à ${stats.peak} h`}."
        >
          {#each stats.hours as { hour, share } (hour)}
            <span class={{ peak: share === 1 }} title="{hour} h" style:height="{share * 100}%"
            ></span>
          {/each}
        </div>
        <div class="axis">
          <span>{stats.hours[0].hour} h</span>
          <span>{Math.round((stats.hours[0].hour + 23) / 2)} h</span>
          <span>23 h</span>
        </div>
      </section>

      <section class="card small fillers">
        <h2>Tes tics de langage</h2>
        {#each stats.fillers as [word, count], i (word)}
          <div class="filler" style:font-size="{FILLER_SIZES[i]}px">
            <span>{word}</span><span class="times">{number(count)} fois</span>
          </div>
        {:else}
          <p class="mute">Aucun sur cette période.</p>
        {/each}
      </section>

      <section class="small like">
        <h2>C'est comme</h2>
        <div class="figure first">{plural(stats.pages, 'page')}</div>
        <p>d'un roman de poche</p>
        <div class="figure">{number(stats.keystrokes)}</div>
        <p>touches jamais tapées</p>
      </section>

      <section class="card recent">
        <div class="head">
          <h2>Récents</h2>
          <button class="link" onclick={() => onopenhistory({ app: null, exclude: [] })}>
            Tout l'historique
          </button>
        </div>
        {#each data.recent as phrase (phrase.id)}
          <div class="phrase">
            <AppIcon app={phrase.app} />
            <span class="text">{phrase.text}</span>
            <span class="when">{formatMoment(phrase.at, data.now)}</span>
            <button class="copy" aria-label="Copier la phrase" onclick={() => copy(phrase.text)}>
              <Icon name="copy" size={17} />
            </button>
          </div>
        {:else}
          <p class="mute none">
            Rien pour l'instant. Appuie sur {settings.current.shortcutLabel} et parle.
          </p>
        {/each}
      </section>
    </div>
  {:else if data}
    <section class="card empty">
      <h2>Vox n'a encore rien entendu</h2>
      <p class="mute">
        Choisis un modèle dans l'écran Modèles, puis appuie sur {settings.current.shortcutLabel} et parle.
      </p>
    </section>
  {/if}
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
  .grid {
    display: grid;
    grid-template-columns: repeat(12, minmax(0, 1fr));
    gap: 14px;
  }
  section {
    padding: 20px 22px;
    border-radius: 18px;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 4px 16px;
  }

  .saved {
    grid-column: span 5;
    display: flex;
    flex-direction: column;
  }
  .saved .head {
    flex-wrap: nowrap;
    gap: 12px;
    font-weight: 600;
  }
  .total {
    margin: 4px 0 auto;
    font-size: 88px;
    line-height: 1;
    font-weight: 600;
    letter-spacing: -0.065em;
    white-space: nowrap;
  }
  .versus {
    display: grid;
    grid-template-columns: 62px 1fr 62px;
    align-items: center;
    gap: 8px 10px;
    margin-top: 16px;
    font-weight: 500;
  }
  .voice,
  .keyboard {
    height: 14px;
    border-radius: 4px;
  }
  .voice {
    background: currentColor;
  }
  .keyboard {
    border: 1.5px solid currentColor;
  }
  .value {
    text-align: right;
    white-space: nowrap;
  }

  .wide {
    grid-column: span 7;
  }
  .streak {
    font-size: 40px;
    line-height: 1.15;
    font-weight: 600;
    letter-spacing: -0.045em;
  }
  .weeks {
    display: grid;
    grid-template-columns: repeat(26, minmax(0, 1fr));
    gap: 4px;
    margin-top: 8px;
  }
  .week {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .month {
    height: 18px;
    font-size: 12px;
    color: var(--mute);
    white-space: nowrap;
  }
  .day {
    aspect-ratio: 1;
    border-radius: 4px;
  }
  /* Plus la journée est chargée, plus sa case ressort. */
  .warm {
    box-shadow:
      inset 0 1px 0 rgb(255 255 255 / 24%),
      0 1px 2px rgb(var(--shade) / 24%);
  }
  .hot {
    transform: translateY(-1.5px);
    box-shadow:
      inset 0 1px 0 rgb(255 255 255 / 30%),
      0 1px 1px rgb(var(--shade) / 30%),
      0 4px 5px -1px rgb(var(--shade) / 42%);
  }

  .words {
    display: flex;
    flex-direction: column;
    padding-bottom: 14px;
  }
  .bars {
    display: flex;
    flex: 1;
    min-height: 214px;
    margin-top: 14px;
  }
  .column {
    flex: 1 1 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .track {
    flex: 1;
    width: 100%;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    border-bottom: 1px solid var(--grey);
  }
  .bar {
    border-radius: 4px 4px 0 0;
    background: var(--fade), var(--data);
    transition: opacity 0.16s;
  }
  .bars:hover .bar {
    opacity: 0.35;
  }
  .bars .column:hover .bar {
    opacity: 1;
  }
  .label {
    height: 22px;
    padding-top: 4px;
    font-size: 12px;
    color: var(--mute);
    white-space: nowrap;
  }

  .apps {
    grid-column: span 5;
    padding: 20px 12px 12px;
  }
  .apps h2 {
    margin: 0 10px 8px;
  }
  .apps .none {
    margin: 0 10px;
  }
  .app {
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr);
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 38px;
    padding: 0 10px;
    border-radius: 9px;
    text-align: left;
  }
  .app:hover,
  .copy:hover {
    background: var(--soft);
  }
  .app :global(.name svg) {
    vertical-align: -2px;
    color: var(--mute);
    transition: transform 0.16s;
  }
  .app[aria-expanded='true'] :global(.name svg) {
    transform: rotate(180deg);
  }
  /* Pas de retrait : ces barres doivent garder la même échelle que celles du dessus. */
  .more {
    max-height: 228px;
    overflow-y: auto;
    border-radius: 9px;
    background: var(--sel);
  }
  .usage {
    display: block;
  }
  .line {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    line-height: 18px;
    white-space: nowrap;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: 500;
  }
  .count {
    color: var(--mute);
    font-variant-numeric: tabular-nums;
  }
  .share {
    display: block;
    height: 6px;
    margin-top: 3px;
    border-radius: 3px;
    background: var(--data);
  }
  .others {
    background: var(--grey);
  }

  .small {
    grid-column: span 3;
    display: flex;
    flex-direction: column;
    padding: 18px 20px;
  }
  .gauge {
    position: relative;
    width: 190px;
    margin: auto auto 0;
  }
  .gauge svg {
    overflow: visible;
  }
  .speed {
    position: absolute;
    inset: auto 0 0;
    font-size: 38px;
    line-height: 1;
    font-weight: 600;
    letter-spacing: -0.045em;
    text-align: center;
  }
  .factor {
    margin-top: 8px;
    text-align: center;
  }
  .hours {
    display: flex;
    align-items: flex-end;
    gap: 3px;
    height: 118px;
    margin-top: auto;
    border-bottom: 1px solid var(--grey);
  }
  .hours span {
    flex: 1;
    border-radius: 3px 3px 0 0;
    background: var(--fade), var(--r1);
  }
  .hours .peak {
    background: var(--fade), var(--data);
  }
  .axis {
    display: flex;
    justify-content: space-between;
    margin-top: 6px;
    font-size: 12px;
    color: var(--mute);
  }
  .fillers h2 {
    margin-bottom: 8px;
  }
  .filler {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    line-height: 1.32;
    font-weight: 600;
    letter-spacing: -0.035em;
  }
  .times {
    font-size: 14px;
    font-weight: 400;
    letter-spacing: 0;
    color: var(--mute);
  }
  .like {
    background: linear-gradient(180deg, var(--nav-top), var(--nav));
    box-shadow:
      inset 0 1px 0 rgb(255 255 255 / 14%),
      var(--shadow);
    color: #fff;
  }
  .like p {
    color: var(--nav-text);
  }
  .figure {
    margin-top: 12px;
    font-size: 38px;
    line-height: 1.1;
    font-weight: 600;
    letter-spacing: -0.025em;
    color: #ffc1d8;
  }
  .figure.first {
    margin-top: auto;
  }

  .recent {
    grid-column: span 12;
    padding: 16px 22px 8px;
  }
  .recent .head {
    align-items: center;
  }
  .recent .none {
    margin: 14px 0;
  }
  .phrase {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 48px;
    border-top: 1px solid var(--line);
  }
  .text {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .when {
    color: var(--mute);
    white-space: nowrap;
  }
  .copy {
    display: grid;
    place-items: center;
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: 8px;
    color: var(--mute);
  }
  .empty h2 {
    margin-bottom: 4px;
  }

  @media (max-width: 980px) {
    .grid > * {
      grid-column: span 12;
    }
  }
</style>
