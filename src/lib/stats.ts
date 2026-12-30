import type { DictationStat, FillerCount } from './api'
import { plural } from './format'

/** Nombre de jours affichés, 0 pour tout l'historique. */
export type Period = 7 | 30 | 0

const WEEKS = 26
const TOP_APPS = 5

const pad = (n: number) => String(n).padStart(2, '0')
const dayKey = (date: Date) =>
  `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`
/** Passe par le calendrier : un jour de changement d'heure ne dure pas 24 h. */
const addDays = (date: Date, days: number) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate() + days)
const format = (date: Date, options: Intl.DateTimeFormatOptions) =>
  date.toLocaleDateString('fr-FR', options)
const shortDay = (date: Date) => format(date, { day: 'numeric', month: 'short' })

const ratio = (part: number, whole: number) => (whole ? part / whole : 0)
const sum = (values: number[]) => values.reduce((total, value) => total + value, 0)

/** Additionne les valeurs par clé, de la plus grande à la plus petite. */
function rank(entries: [string, number][]) {
  const totals = new Map<string, number>()
  for (const [key, value] of entries) totals.set(key, (totals.get(key) ?? 0) + value)
  return [...totals].sort((a, b) => b[1] - a[1])
}

/** Durées en minutes, arrondies avant la soustraction pour que les chiffres affichés se recoupent. */
function timing(dictations: DictationStat[], typingSpeed: number) {
  const words = sum(dictations.map((d) => d.words))
  const spoken = sum(dictations.map((d) => d.seconds)) / 60
  const voice = Math.round(spoken)
  const keyboard = Math.round(words / typingSpeed)
  return { words, spoken, voice, keyboard, saved: Math.max(0, keyboard - voice) }
}

const level = (words: number) =>
  !words ? 0 : words < 150 ? 1 : words < 300 ? 2 : words < 480 ? 3 : 4

/** `dictations` est trié par date croissante. */
export function computeStats(
  dictations: DictationStat[],
  fillers: FillerCount[],
  period: Period,
  typingSpeed: number,
  now: Date,
) {
  const speed = typingSpeed >= 10 && typingSpeed <= 150 ? typingSpeed : 40
  const today = dayKey(now)
  const first = dictations[0] ? new Date(dictations[0].at) : now
  const start = period ? dayKey(addDays(now, 1 - period)) : ''
  const previousStart = dayKey(addDays(now, 1 - 2 * period))

  const wordsByDay = new Map(rank(dictations.map((d) => [d.at.slice(0, 10), d.words])))
  const wordsOn = (date: Date) => wordsByDay.get(dayKey(date)) ?? 0
  const inPeriod = (day: string) => day >= start && day <= today
  const selected = dictations.filter((d) => inPeriod(d.at.slice(0, 10)))
  const previous = dictations.filter((d) => {
    const day = d.at.slice(0, 10)
    return day >= previousStart && day < start
  })

  const { words, spoken, voice, keyboard, saved } = timing(selected, speed)

  let age = 0
  let streak = 0
  let record = 0
  for (let date = first; dayKey(date) <= today; date = addDays(date, 1)) {
    age++
    // Un jour en cours encore vide ne casse pas la série.
    if (wordsOn(date)) streak++
    else if (dayKey(date) !== today) streak = 0
    record = Math.max(record, streak)
  }

  const monday = addDays(now, -((now.getDay() + 6) % 7))
  const weekDates = Array.from({ length: WEEKS }, (_, week) =>
    Array.from({ length: 7 }, (_, day) => addDays(monday, (week - WEEKS + 1) * 7 + day)),
  )
  const monthStarts = weekDates.map((dates) => dates.find((date) => date.getDate() === 1))
  const weeks = weekDates.map((dates, i) => {
    // Un nom de mois déborde de sa colonne : pas deux de suite, ni dans la dernière.
    const month =
      i === 0 ? (monthStarts[0] ?? (monthStarts[1] ? undefined : dates[0])) : monthStarts[i]
    return {
      month: month && i < WEEKS - 1 ? format(month, { month: 'short' }) : '',
      days: dates.map((date) =>
        dayKey(date) > today
          ? { title: undefined, level: null }
          : {
              title: `${shortDay(date)} : ${plural(wordsOn(date), 'mot')}`,
              level: level(wordsOn(date)),
            },
      ),
    }
  })

  const groups = period
    ? Array.from({ length: period }, (_, i) => {
        const date = addDays(now, i - period + 1)
        const weekday = format(date, { weekday: 'short' })
        return {
          words: wordsOn(date),
          name: format(date, { weekday: 'long', day: 'numeric', month: 'short' }),
          label: period === 7 ? weekday : i % 7 === 1 ? shortDay(date) : '',
        }
      })
    : weekDates.map((dates, i) => ({
        words: sum(dates.map(wordsOn)),
        name: `semaine du ${shortDay(dates[0])}`,
        label: i % 5 === 1 ? shortDay(dates[0]) : '',
      }))
  const tallest = Math.max(...groups.map((group) => group.words))
  const bars = groups.map((group) => ({
    label: group.label,
    share: ratio(group.words, tallest),
    description: `${group.name[0].toUpperCase()}${group.name.slice(1)} : ${plural(group.words, 'mot')}`,
  }))

  const ranked = rank(selected.flatMap((d) => (d.app === null ? [] : [[d.app, d.words]])))
  const top = ranked.slice(0, TOP_APPS)
  const others = ranked.length - top.length
  const named = (list: [string, number][]) =>
    list.map(([app, count]) => ({ app: app as string | null, name: app, words: count }))
  const rows = named(top)
  const unnamed = words - sum(ranked.map(([, count]) => count))
  const otherRows = named(ranked.slice(TOP_APPS))
  if (selected.some((d) => d.app === null)) {
    otherRows.push({ app: null, name: 'App inconnue', words: unnamed })
  }
  if (otherRows.length) {
    rows.push({
      app: null,
      name: others ? plural(others, 'autre app', 'autres apps') : 'Autres apps',
      words: sum(otherRows.map((row) => row.words)),
    })
  }
  const biggest = Math.max(...rows.map((row) => row.words))
  const measure = (list: typeof rows) =>
    list.map((row) => ({
      ...row,
      percent: Math.round(ratio(row.words, words) * 100),
      share: ratio(row.words, biggest),
    }))

  const byHour = Array<number>(24).fill(0)
  for (const { at } of selected) byHour[Number(at.slice(11, 13))]++
  const busiest = Math.max(...byHour)
  const firstHour = busiest ? Math.min(7, byHour.findIndex(Boolean)) : 7

  return {
    since: format(first, {
      day: 'numeric',
      month: 'short',
      year: first.getFullYear() === now.getFullYear() ? undefined : 'numeric',
    }),
    typingSpeed: speed,
    words,
    average: Math.round(ratio(words, period ? Math.min(period, age) : age)),
    voice,
    keyboard,
    saved,
    /** Écart de temps gagné avec la période précédente. */
    progress: period ? saved - timing(previous, speed).saved : 0,
    voiceShare: Math.min(1, ratio(spoken, words / speed)),
    streak,
    record,
    weeks,
    bars,
    best: tallest ? bars.find((bar) => bar.share === 1)!.description : null,
    apps: measure(rows),
    /** Ce que regroupe la dernière ligne de `apps`. */
    otherApps: measure(otherRows),
    /** Toutes les apps connues : les exclure ne laisse que les dictées sans app. */
    known: ranked.map(([app]) => app),
    wordsPerMinute: Math.round(ratio(words, spoken)),
    hours: byHour.map((count, hour) => ({ hour, share: ratio(count, busiest) })).slice(firstHour),
    peak: busiest ? byHour.indexOf(busiest) : null,
    fillers: rank(fillers.filter((f) => inPeriod(f.day)).map((f) => [f.word, f.count])).slice(0, 4),
    /** 275 mots par page de poche, 5,9 touches par mot, espace comprise. */
    pages: Math.round(words / 275),
    keystrokes: Math.round((words * 5.9) / 100) * 100,
  }
}
