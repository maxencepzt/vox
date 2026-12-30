import { expect, test } from 'vitest'
import { formatMoment, formatSize, plural } from './format'

test('les tailles passent en Go à partir de 1000 Mo', () => {
  expect(formatSize(77_691_713)).toBe('78 Mo')
  expect(formatSize(1_624_555_275)).toBe('1,62 Go')
})

test('un moment du jour ne répète pas la date', () => {
  const now = new Date('2026-12-30T20:00:00')
  expect(formatMoment('2026-12-30T14:32:00', now)).toBe("aujourd'hui, 14:32")
  expect(formatMoment('2026-12-14T18:02:00', now)).toBe('14 déc., 18:02')
})

test('zéro et un restent au singulier', () => {
  expect(plural(0, 'connexion')).toBe('0 connexion')
  expect(plural(1, 'connexion')).toBe('1 connexion')
  expect(plural(2, 'connexion')).toBe('2 connexions')
})
