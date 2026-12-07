import { translator, type Locale } from './messages.ts'
import { actionCaption, cardLanguage } from './cards.ts'
import { proseTranslator, type Catalog } from './prose.ts'
import { common } from './common.ts'
import { shell } from './shell.ts'
import { workshop } from './workshop.ts'
import { lobby } from './lobby.ts'
import { table } from './table.ts'

const rows = { ...common, ...shell, ...workshop, ...lobby, ...table, Identity: common.identity }

export function language(locale: Locale, catalog?: Catalog) {
  const base = translator(locale, rows)
  const t = catalog ? proseTranslator(catalog, base) : base
  const { title, card } = cardLanguage(locale, t)
  const caption = (value: string, id?: string) => locale === 'en' ? value : actionCaption(value, id, t, card)
  const and = new Intl.ListFormat(locale)
  const or = new Intl.ListFormat(locale, { type: 'disjunction' })
  const list = (items: string[], type: 'conjunction' | 'disjunction' = 'conjunction') =>
    (type === 'disjunction' ? or : and).format(items)
  return { locale, t, card, title, caption, list }
}
export type Language = ReturnType<typeof language>

// The socket, saves and replays stay in English. Fetch and compile only
// the chosen language, sharing pending requests and evicting failures.
const packs = new Map<Locale, Promise<Language>>()
export function loadLanguage(locale: Exclude<Locale, 'en'>) {
  const pending = packs.get(locale)
  if (pending) return pending
  const request = fetch('/languages/' + locale + '.json').then(async response => {
    if (!response.ok) throw Error('Language download failed')
    const data: unknown = await response.json()
    if (!data || typeof data !== 'object' || Array.isArray(data) || Object.values(data).some(v => typeof v !== 'string'))
      throw Error('Invalid language data')
    return language(locale, data as Catalog)
  }).catch(error => {
    packs.delete(locale)
    throw error
  })
  packs.set(locale, request)
  return request
}
