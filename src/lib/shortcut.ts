type KeyPress = Pick<
  KeyboardEvent,
  'code' | 'keyCode' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'
>

const NAMED: Record<string, string> = {
  Space: 'Espace',
  ArrowUp: '↑',
  ArrowDown: '↓',
  ArrowLeft: '←',
  ArrowRight: '→',
}

const heldKeys = (press: KeyPress, mac: boolean) =>
  [
    { on: press.ctrlKey, name: 'Control', label: mac ? '⌃' : 'Ctrl' },
    { on: press.altKey, name: 'Alt', label: mac ? '⌥' : 'Alt' },
    { on: press.shiftKey, name: 'Shift', label: mac ? '⇧' : 'Maj' },
    { on: press.metaKey, name: 'Super', label: mac ? '⌘' : 'Win' },
  ].filter((modifier) => modifier.on)

/** Raccourci sans lettre, comme ⌃ ⌥ ⌘. Une seule touche se déclencherait en écrivant. */
export function readModifiers(press: KeyPress) {
  const held = heldKeys(press, true)
  if (held.length < 2) return
  return {
    shortcut: held.map((modifier) => modifier.name).join('+'),
    shortcutLabel: held.map((modifier) => modifier.label).join(' '),
  }
}

/** Traduit une frappe en raccourci global, ou rien si elle ne peut pas en être un. */
export function readShortcut(press: KeyPress, mac: boolean) {
  const written = String.fromCharCode(press.keyCode)
  // macOS lie le raccourci à la place de la touche, Windows et X11 à la lettre écrite dessus.
  const code = mac ? press.code : press.code.replace(/^Key.$/, `Key${written}`)
  const isFunction = /^F\d{1,2}$/.test(code)
  // `code` désigne la place de la touche, `keyCode` la lettre écrite dessus (A et Q s'échangent en AZERTY).
  const key = NAMED[code] ?? (isFunction ? code : /^(Key|Digit)/.test(code) ? written : undefined)
  const held = heldKeys(press, mac)
  // Maj + lettre écrit une majuscule : ce raccourci empêcherait d'écrire partout.
  const enough = isFunction || held.some((modifier) => modifier.name !== 'Shift')
  if (!key || !enough) return
  return {
    shortcut: [...held.map((modifier) => modifier.name), code].join('+'),
    shortcutLabel: [...held.map((modifier) => modifier.label), key].join(' '),
  }
}
