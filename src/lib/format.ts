export const formatSize = (bytes: number) => {
  const mb = bytes / 1e6
  return mb >= 1000
    ? `${(mb / 1000).toLocaleString('fr-FR', { maximumFractionDigits: 2 })} Go`
    : `${Math.max(1, Math.round(mb))} Mo`
}

/** « 14:32 ». */
export const formatTime = (at: string) =>
  new Date(at).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })

/** « aujourd'hui, 14:32 » ou « 14 déc., 18:02 ». `at` est une heure locale ISO sans fuseau. */
export const formatMoment = (at: string, now = new Date()) => {
  const date = new Date(at)
  const day =
    date.toDateString() === now.toDateString()
      ? "aujourd'hui"
      : date.toLocaleDateString('fr-FR', {
          day: 'numeric',
          month: 'short',
          year: date.getFullYear() === now.getFullYear() ? undefined : 'numeric',
        })
  return `${day}, ${formatTime(at)}`
}

/** « 01:05 », ou « 1:02:05 » à partir d'une heure. */
export const formatPosition = (seconds: number) => {
  const total = Math.floor(seconds)
  const hours = Math.floor(total / 3600)
  const clock = [Math.floor(total / 60) % 60, total % 60]
    .map((n) => String(n).padStart(2, '0'))
    .join(':')
  return hours ? `${hours}:${clock}` : clock
}

/** « 42 min » ou « 6 h 05 ». */
export const formatDuration = (minutes: number) =>
  minutes < 60
    ? `${minutes} min`
    : `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, '0')}`

export const plural = (count: number, one: string, many = `${one}s`) =>
  `${count.toLocaleString('fr-FR')} ${count > 1 ? many : one}`

/** « 0:07 », « 1:05 ». */
export const formatClock = (seconds: number) =>
  `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, '0')}`
