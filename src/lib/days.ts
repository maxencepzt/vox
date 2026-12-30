/** Regroupe par jour, dans l'ordre reçu. `at` est une heure locale ISO sans fuseau. */
export const groupByDay = <T extends { at: string }>(items: T[], now: Date) => {
  const days = new Map<string, T[]>()
  for (const item of items) {
    const day = item.at.slice(0, 10)
    const known = days.get(day)
    if (known) known.push(item)
    else days.set(day, [item])
  }
  return [...days].map(([day, items]) => ({ day, name: nameOf(day, now), items }))
}

const nameOf = (day: string, now: Date) => {
  const date = new Date(`${day}T12:00:00`)
  const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1)
  if (date.toDateString() === now.toDateString()) return "Aujourd'hui"
  if (date.toDateString() === yesterday.toDateString()) return 'Hier'
  const name = date.toLocaleDateString('fr-FR', {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    year: date.getFullYear() === now.getFullYear() ? undefined : 'numeric',
  })
  return name[0].toUpperCase() + name.slice(1)
}
