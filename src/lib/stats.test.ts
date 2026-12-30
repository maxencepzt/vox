import { afterAll, beforeAll, expect, test, vi } from 'vitest'
import type { DictationStat } from './api'
import { computeStats } from './stats'

beforeAll(() => void vi.stubEnv('TZ', 'Europe/Paris'))
afterAll(() => void vi.unstubAllEnvs())

const now = () => new Date('2026-12-30T20:00:00')
const said = (
  at: string,
  words = 100,
  app: string | null = 'iTerm',
  seconds = 60,
): DictationStat => ({ at: at.includes('T') ? at : `${at}T14:00:00`, app, words, seconds })

test('le temps gagné compare le clavier à la voix, sans jamais être négatif', () => {
  const fast = computeStats([said('2026-12-30', 400, null, 180)], [], 7, 40, now())
  expect(fast).toMatchObject({ voice: 3, keyboard: 10, saved: 7, voiceShare: 0.3 })
  const slow = computeStats([said('2026-12-30', 40, null, 600)], [], 7, 40, now())
  expect(slow).toMatchObject({ saved: 0, voiceShare: 1 })
})

test('la période s’arrête à son premier jour et se compare à la précédente', () => {
  const list = [
    said('2026-12-16', 4000), // hors des deux périodes
    said('2026-12-17', 200),
    said('2026-12-23', 200),
    said('2026-12-24', 400),
  ]
  const week = computeStats(list, [], 7, 40, now())
  expect(week).toMatchObject({ words: 400, saved: 9, progress: 1 })
  expect(computeStats(list, [], 0, 40, now())).toMatchObject({ words: 4800, progress: 0 })
})

test('la moyenne ne compte pas les jours d’avant la première dictée', () => {
  const list = [said('2026-12-29', 100), said('2026-12-30', 200)]
  expect(computeStats(list, [], 30, 40, now()).average).toBe(150)
})

test('la série tient jusqu’à hier tant que la journée est vide', () => {
  const list = ['2026-12-20', '2026-12-21', '2026-12-22', '2026-12-28', '2026-12-29'].map((d) =>
    said(d),
  )
  expect(computeStats(list, [], 7, 40, now())).toMatchObject({ streak: 2, record: 3 })
  const today = [...list, said('2026-12-30')]
  expect(computeStats(today, [], 7, 40, now())).toMatchObject({ streak: 3, record: 3 })
  const late = computeStats(list, [], 7, 40, new Date('2026-12-31T08:00:00'))
  expect(late).toMatchObject({ streak: 0, record: 3 })
})

test('les changements d’heure ne sautent ni ne doublent aucun jour', () => {
  expect(new Date('2026-07-01T00:00:00').getTimezoneOffset()).toBe(-120)
  for (const [days, at] of [
    [['2026-10-24', '2026-10-25', '2026-10-26'], '2026-10-26T23:30:00'],
    [['2026-03-28', '2026-03-29', '2026-03-30'], '2026-03-30T00:30:00'],
  ] as const) {
    const stats = computeStats(
      days.map((d) => said(d)),
      [],
      7,
      40,
      new Date(at),
    )
    expect(stats.streak).toBe(3)
    expect(stats.bars.map((bar) => bar.share)).toEqual([0, 0, 0, 0, 1, 1, 1])
  }
})

test('la carte couvre 26 semaines, lundi en premier, sans les jours à venir', () => {
  const list = [
    said('2026-07-06', 149),
    said('2026-12-28', 150),
    said('2026-12-29', 300),
    said('2026-12-30', 480),
  ]
  const { weeks } = computeStats(list, [], 7, 40, now())
  expect(weeks).toHaveLength(26)
  expect(weeks[0]).toMatchObject({
    month: 'juil.',
    days: [{ title: '6 juil. : 149 mots', level: 1 }, {}, {}, {}, {}, {}, {}],
  })
  expect(weeks[25].days.map((day) => day.level)).toEqual([2, 3, 4, null, null, null, null])
})

test('les barres vont par jour, ou par semaine pour tout l’historique', () => {
  const list = [said('2025-01-01', 9000), said('2026-12-28', 100), said('2026-12-30', 1)]
  expect(computeStats(list, [], 30, 40, now()).bars).toHaveLength(30)
  expect(computeStats(list, [], 7, 40, now()).bars.at(-1)).toMatchObject({
    label: 'mer.',
    description: 'Mercredi 30 déc. : 1 mot',
  })
  const all = computeStats(list, [], 0, 40, now())
  expect(all.bars).toHaveLength(26)
  expect(all).toMatchObject({
    words: 9101,
    best: 'Semaine du 28 déc. : 101 mots',
    since: '1 janv. 2025',
  })
})

test('les apps après la cinquième et les dictées sans app vont dans les autres', () => {
  const top = ['A', 'B', 'C', 'D', 'E']
  const list = top.map((app, i) => said('2026-12-30', 100 - i, app))
  const stats = (extra: DictationStat[]) => computeStats([...list, ...extra], [], 7, 40, now())
  const last = (extra: DictationStat[]) => stats(extra).apps.slice(5)

  expect(last([])).toEqual([])
  expect(last([said('2026-12-30', 5, null)])).toMatchObject([{ name: 'Autres apps', words: 5 }])
  const mail = said('2026-12-30', 10, 'Mail')
  expect(last([mail, said('2026-12-30', 5, null)])).toMatchObject([
    { app: null, name: '1 autre app', words: 15 },
  ])
  expect(stats([mail, said('2026-12-30', 5, null)])).toMatchObject({
    otherApps: [
      { app: 'Mail', words: 10 },
      { app: null, name: 'App inconnue', words: 5 },
    ],
    known: [...top, 'Mail'],
  })
  expect(last([mail, said('2026-12-30', 10, 'Notion')])).toMatchObject([{ name: '2 autres apps' }])
})

test('les heures partent de 7 h, ou de la première dictée si elle est plus tôt', () => {
  const day = computeStats([said('2026-12-30T10:05:00')], [], 7, 40, now())
  expect(day.hours.map((h) => h.hour)).toEqual(Array.from({ length: 17 }, (_, i) => i + 7))
  expect(day.peak).toBe(10)
  const night = [said('2026-12-30T00:10:00'), said('2026-12-30T00:20:00'), said('2026-12-30')]
  const { hours, peak } = computeStats(night, [], 7, 40, now())
  expect(hours).toHaveLength(24)
  expect(peak).toBe(0)
  expect(hours[14].share).toBe(0.5)
})

test('les tics s’additionnent sur la période', () => {
  const fillers = [
    { day: '2026-12-01', word: 'genre', count: 50 },
    { day: '2026-12-29', word: 'du coup', count: 2 },
    { day: '2026-12-29', word: 'genre', count: 3 },
    { day: '2026-12-30', word: 'du coup', count: 4 },
  ]
  expect(computeStats([], fillers, 7, 40, now()).fillers).toEqual([
    ['du coup', 6],
    ['genre', 3],
  ])
})

test('le débit, les pages et les frappes viennent des mots dictés', () => {
  const stats = computeStats([said('2026-12-30', 550, null, 220)], [], 7, 40, now())
  expect(stats).toMatchObject({ wordsPerMinute: 150, pages: 2, keystrokes: 3200 })
})

test('une période vide et une vitesse absurde ne divisent pas par zéro', () => {
  const stats = computeStats([said('2026-06-01')], [], 7, 0, now())
  expect(stats).toMatchObject({
    typingSpeed: 40,
    words: 0,
    average: 0,
    voiceShare: 0,
    wordsPerMinute: 0,
    best: null,
    peak: null,
    apps: [],
  })
  expect(JSON.stringify(stats.bars)).not.toContain('null')
})
