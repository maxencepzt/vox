import { expect, test } from 'vitest'
import { readModifiers, readShortcut } from './shortcut'

const press = (code: string, keyCode: number, held: Partial<KeyboardEvent> = {}) => ({
  code,
  keyCode,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...held,
})

test('le libellé suit le système', () => {
  const keys = press('Space', 32, { ctrlKey: true, shiftKey: true })
  expect(readShortcut(keys, false)).toEqual({
    shortcut: 'Control+Shift+Space',
    shortcutLabel: 'Ctrl Maj Espace',
  })
  expect(readShortcut(keys, true)?.shortcutLabel).toBe('⌃ ⇧ Espace')
})

test('en AZERTY, le libellé montre la lettre de la touche', () => {
  expect(readShortcut(press('KeyQ', 65, { altKey: true }), true)).toEqual({
    shortcut: 'Alt+KeyQ',
    shortcutLabel: '⌥ A',
  })
})

test('hors macOS, le raccourci enregistre la lettre affichée', () => {
  expect(readShortcut(press('KeyQ', 65, { altKey: true }), false)).toEqual({
    shortcut: 'Alt+KeyA',
    shortcutLabel: 'Alt A',
  })
})

test('des touches seules font un raccourci à partir de deux', () => {
  const three = press('MetaLeft', 91, { ctrlKey: true, altKey: true, metaKey: true })
  expect(readModifiers(three)).toEqual({ shortcut: 'Control+Alt+Super', shortcutLabel: '⌃ ⌥ ⌘' })
  expect(readModifiers(press('AltLeft', 18, { altKey: true }))).toBeUndefined()
})

test('une touche qui sert à écrire est refusée, une touche de fonction suffit', () => {
  expect(readShortcut(press('KeyA', 65), true)).toBeUndefined()
  expect(readShortcut(press('KeyA', 65, { shiftKey: true }), true)).toBeUndefined()
  expect(readShortcut(press('AltLeft', 18, { altKey: true }), true)).toBeUndefined()
  expect(readShortcut(press('F5', 116), true)?.shortcut).toBe('F5')
})
