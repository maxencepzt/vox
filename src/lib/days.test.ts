import { expect, test } from 'vitest'
import { groupByDay } from './days'

const at = (...times: string[]) => times.map((at) => ({ at }))

test('les phrases sont regroupées par jour, dans leur ordre', () => {
  const phrases = at(
    '2026-12-30T14:32:00',
    '2026-12-30T00:00:00',
    '2026-12-29T23:59:59',
    '2026-12-28T09:30:00',
  )
  expect(groupByDay(phrases, new Date('2026-12-30T20:00:00'))).toEqual([
    { day: '2026-12-30', name: "Aujourd'hui", items: phrases.slice(0, 2) },
    { day: '2026-12-29', name: 'Hier', items: phrases.slice(2, 3) },
    { day: '2026-12-28', name: 'Lundi 28 décembre', items: phrases.slice(3) },
  ])
})

test("hier se retrouve au changement d'année", () => {
  const [day] = groupByDay(at('2026-12-31T22:00:00'), new Date('2027-01-01T00:05:00'))
  expect(day.name).toBe('Hier')
})

test("un jour d'une autre année montre l'année", () => {
  const [day] = groupByDay(at('2025-12-28T09:30:00'), new Date('2026-12-30T20:00:00'))
  expect(day.name).toBe('Dimanche 28 décembre 2025')
})
