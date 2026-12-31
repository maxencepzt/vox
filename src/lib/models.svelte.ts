import { listen } from '@tauri-apps/api/event'
import cohere from '../assets/cohere.svg'
import nvidia from '../assets/nvidia.svg'
import openai from '../assets/openai.svg'
import { api, type InstalledModel } from './api'
import { settings } from './settings.svelte'
import { attempt, toast } from './toast.svelte'

interface CatalogModel {
  id: string
  name: string
  logo: string
  maker: string
  badge?: string
  note: string
  size: number
  languages: string
  /** Notes sur 5, estimées : elles servent à comparer les modèles entre eux. */
  accuracy: number
  speed: number
}

const whisper = { logo: openai, maker: 'OpenAI', languages: '99 langues' }

/** Les identifiants, les noms et les tailles viennent de `src-tauri/src/models.rs`. */
const CATALOG: CatalogModel[] = [
  {
    id: 'parakeet-v3',
    name: 'Parakeet V3',
    logo: nvidia,
    maker: 'NVIDIA',
    badge: 'Le plus rapide',
    note: 'Le bon choix pour dicter tous les jours en français.',
    size: 660_162_990,
    languages: '25 langues',
    accuracy: 4.5,
    speed: 5,
  },
  {
    id: 'cohere',
    name: 'Cohere Transcribe',
    logo: cohere,
    maker: 'Cohere',
    badge: 'Le plus précis',
    note: 'Pour les textes longs et les fichiers, quand chaque mot compte.',
    size: 1_994_857_346,
    languages: '14 langues, dont français',
    accuracy: 5,
    speed: 2,
  },
  {
    ...whisper,
    id: 'whisper-turbo',
    name: 'Whisper Large v3 Turbo',
    note: 'Reconnaît presque toutes les langues, supporte bien les accents.',
    size: 1_624_555_275,
    accuracy: 4,
    speed: 3,
  },
  {
    ...whisper,
    id: 'whisper-turbo-q5',
    name: 'Whisper Large v3 Turbo, allégé',
    note: 'Le même modèle compressé, trois fois plus petit.',
    size: 574_041_195,
    accuracy: 3.5,
    speed: 3.5,
  },
  {
    ...whisper,
    id: 'whisper-small',
    name: 'Whisper Small',
    note: 'Pour un ordinateur ancien ou sans carte graphique.',
    size: 487_601_967,
    accuracy: 3,
    speed: 4,
  },
  {
    ...whisper,
    id: 'whisper-tiny',
    name: 'Whisper Tiny',
    note: 'Minuscule. Utile pour essayer, trop approximatif au quotidien.',
    size: 77_691_713,
    accuracy: 1.5,
    speed: 5,
  },
]

/** Le seul modèle qui ne sert pas à dicter : il relit. */
const CLEANUP = { id: 'spokenly-cleanup-1', name: 'Spokenly Cleanup 1', size: 639_454_696 }

let found = $state<InstalledModel[]>([])
let installed = $derived(found.filter((m) => m.id !== CLEANUP.id))
let downloads = $state<Record<string, number>>({})

void listen<{ id: string; percent: number }>('download', ({ payload }) => {
  if (payload.id in downloads) downloads[payload.id] = payload.percent
})

const nameOf = (id: string) =>
  [...CATALOG, CLEANUP].find((m) => m.id === id)?.name ??
  installed.find((m) => m.id === id)?.imported ??
  'Modèle supprimé'

export const models = {
  get installed() {
    return installed
  },
  /** Le modèle de relecture. */
  get cleanup() {
    const ready = found.some((m) => m.id === CLEANUP.id)
    return { ...CLEANUP, ready, percent: downloads[CLEANUP.id] }
  },
  /** Place prise sur le disque, relecture comprise. */
  get disk() {
    return found.reduce((sum, m) => sum + m.size, 0)
  },
  get downloads() {
    return downloads
  },
  /** Le catalogue, suivi des modèles importés. */
  get all(): (Partial<CatalogModel> & Pick<CatalogModel, 'id' | 'name' | 'note' | 'size'>)[] {
    const imports = installed.filter((m) => m.imported)
    return [
      ...CATALOG,
      ...imports.map((m) => ({
        id: m.id,
        name: m.imported!,
        note: 'Importé par toi.',
        size: m.size,
      })),
    ]
  },
  nameOf,
  async load() {
    found = (await attempt(api.models())) ?? found
  },
  async download(id: string) {
    downloads[id] = 0
    const done = await attempt(api.downloadModel(id))
    delete downloads[id]
    if (!done) return
    await models.load()
    if (id === CLEANUP.id) await settings.change({ cleanup: true })
    else if (!settings.current.model) await settings.change({ model: id })
    toast.show(`${nameOf(id)} est prêt`)
  },
  async remove(id: string) {
    const name = nameOf(id)
    if (id === CLEANUP.id) await settings.change({ cleanup: false })
    await attempt(api.deleteModel(id).then(() => toast.show(`${name} supprimé`)))
    await models.load()
  },
  async import() {
    const id = await attempt(api.importModel())
    if (!id) return
    await models.load()
    if (!settings.current.model) await settings.change({ model: id })
    toast.show('Modèle importé')
  },
}
