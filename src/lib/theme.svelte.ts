type Theme = 'light' | 'dark'

const saved = localStorage.getItem('theme')
const system: Theme = matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'

let current = $state<Theme>(saved === 'light' || saved === 'dark' ? saved : system)
document.documentElement.dataset.theme = current

export const theme = {
  get current() {
    return current
  },
  toggle() {
    current = current === 'light' ? 'dark' : 'light'
    document.documentElement.dataset.theme = current
    localStorage.setItem('theme', current)
  },
}
