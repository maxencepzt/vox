type Theme = 'light' | 'dark'

export const savedTheme = (): Theme => {
  const saved = localStorage.getItem('theme')
  if (saved === 'light' || saved === 'dark') return saved
  return matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

let current = $state(savedTheme())

export const theme = {
  get current() {
    return current
  },
  apply() {
    document.documentElement.dataset.theme = current
  },
  toggle() {
    current = current === 'light' ? 'dark' : 'light'
    localStorage.setItem('theme', current)
    theme.apply()
  },
}
