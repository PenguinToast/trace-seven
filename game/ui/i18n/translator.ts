import { renderMessage, type Message } from '../../engine/messages.ts'
import { choiceText, type ChoiceMessage } from '../../engine/gameplayMessages.ts'
import { recordedChoice } from './gameplay.ts'
import { translator, type Locale } from './messages.ts'
import { actionCaption, cardLanguage } from './cards.ts'
import { placeholders, proseTranslator, type Catalog } from './prose.ts'
import { text as expandSymbols } from '../symbols.ts'
import { quantities } from './quantities.ts'
import { common } from './common.ts'
import { shell } from './shell.ts'
import { workshop } from './workshop.ts'
import { lobby } from './lobby.ts'
import { table } from './table.ts'

const rows = { ...common, ...shell, ...workshop, ...lobby, ...table, Identity: common.identity }

export function language(locale: Locale, catalog?: Catalog) {
  const base = translator(locale, rows)
  const { title, card, name, names } = cardLanguage(locale, (text, values) => t(text, values))
  const prose = catalog ? proseTranslator(catalog, base, name) : base
  const t: typeof base = (text, values) => {
    const choice = recordedChoice(text)
    return choice && locale !== 'en' ? choiceText(choice, prose, name) : prose(text, values)
  }
  const hasKey = (key: string) => Object.hasOwn(rows, key) || !!catalog && Object.hasOwn(catalog, key)
  const known = (key: string) => hasKey(key) || !!recordedChoice(key)
  // A short phrase can have several meanings. Look up the unambiguous
  // phrase, keeping the original text in English and while a pack loads.
  const phrase = (english: string, meaning?: string) => {
    if (!meaning) return t(english)
    if (locale === 'en' || !known(meaning)) return english
    return t(meaning)
  }
  // Expand only markup in already translated text, without translating
  // player names or captions a second time.
  const { quantity, symbol } = quantities(locale, t, phrase)
  const text = (display: string) => expandSymbols(display, symbol)
  const caption = (value: string, id?: string, message?: ChoiceMessage) => {
    if (locale === 'en') return value
    // A condensed or annotated board label may differ from the original
    // action. Never lose the added price, warning or copy number.
    if (message && value === choiceText(message)) return choiceText(message, prose, name)
    return actionCaption(value, id, t, card, names, known)
  }
  // Current game messages carry their own slots. Look up only the exact
  // key, then insert each value once. Keep the legacy parser out of this path.
  function exact(key: string) {
    if (locale === 'en') return key
    if (key === 'runner' || key === 'corp') key = key === 'runner' ? 'Runner' : 'Corp'
    if (key === 'Runner decision' || key === 'Corp decision') key = key.toLowerCase()
    if (Object.hasOwn(rows, key)) return base(key)
    if (catalog && Object.hasOwn(catalog, key))
      return placeholders(key) === placeholders(catalog[key]) ? catalog[key] : key
    const printed = '[subroutine] ' + key
    if (catalog && Object.hasOwn(catalog, printed) && placeholders(key) === placeholders(catalog[printed]))
      return catalog[printed].replace(/^\[subroutine\]\s*/, '')
    return key
  }
  const translate = (message: Message) => renderMessage(message, exact, title => name(title) ?? title, caption)
  const label = (item: { label: string; labelMessage?: Message }) =>
    item.labelMessage ? translate(item.labelMessage) : caption(item.label)
  const and = new Intl.ListFormat(locale)
  const or = new Intl.ListFormat(locale, { type: 'disjunction' })
  const list = (items: string[], type: 'conjunction' | 'disjunction' = 'conjunction') =>
    (type === 'disjunction' ? or : and).format(items)
  return { locale, t, known, hasKey, phrase, text, card, title, name, names, caption, translate, label, list, quantity, symbol }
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
