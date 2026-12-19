import { printArt } from './printArt.ts'
import { formatChecks } from './formatChecks.ts'
import { deckSelection } from './deckSelection.ts'
import { formatFields } from './formatFields.ts'
import type { Message } from '../../engine/messages.ts'
import { display, type DisplayText } from './slots.ts'
import { catalogKey, formatMessage, translated, type Locale, type Translate } from './messages.ts'
import { cardLanguage } from './cards.ts'
import { messageParts, placeSlots } from './log.ts'
import { text as expandSymbols } from '../symbols.ts'
import { quantities } from './quantities.ts'
import { common } from './common.ts'
import { shell } from './shell.ts'
import { workshop } from './workshop.ts'
import { lobby } from './lobby.ts'
import { table } from './table.ts'
import { historyHelp } from './historyHelp.ts'
import { playerHistory } from './playerHistory.ts'
import { historicalPilot } from './historicalPilot.ts'
import { soloChoices } from './soloChoices.ts'
import { puzzleSetup } from './puzzleSetup.ts'
import { puzzleReplies } from './puzzleReplies.ts'
import { editor } from './editor.ts'
import { community } from './community.ts'
import { authorErrors } from './authorErrors.ts'

export const rows = { ...common, ...shell, ...workshop, ...printArt, ...lobby, ...deckSelection, ...formatFields, ...formatChecks, ...table, ...historyHelp, ...puzzleSetup, ...soloChoices, ...historicalPilot, ...playerHistory, ...editor, ...puzzleReplies, ...community, ...authorErrors, Identity: common.identity }

export type Catalog = Record<string, string>
export const placeholders = (text: string) => text.match(/\{\w+\}/g)?.sort().join()

export function language(locale: Locale, catalog?: Catalog) {
  // Reject damaged templates before substituting anything. A missing key
  // stays literal, even if its wording resembles a command or a card.
  const entries = new Map<string, string>()
  if (locale !== 'en') {
    function add(key: string, value: string) {
      if (value && placeholders(key) === placeholders(value)) entries.set(key, value)
    }
    for (const [key, value] of Object.entries(catalog ?? {})) add(key, value)
    const index = translated.indexOf(locale)
    for (const [key, row] of Object.entries(rows)) add(key, row[index])
  }
  // Older views use different casing. Catalog audits and rendering must
  // agree on which spelling supplies the translation.
  function alias(key: string) {
    return key === 'runner' ? 'Runner' : key === 'corp' ? 'Corp'
      : key === 'Runner decision' || key === 'Corp decision' ? key.toLowerCase() : undefined
  }
  const hasKey = (key: string) => locale === 'en' ? Object.hasOwn(rows, key) : entries.has(key) || entries.has(alias(key) ?? key)
  function exact(key: string, args?: Record<string, unknown>): string {
    if (locale === 'en') return key
    const target = quantityTemplate(key, args) ?? entries.get(key)
    if (target !== undefined) return target
    const alternate = alias(key)
    if (alternate) return entries.get(alternate) ?? key
    // Encounter menus omit the icon on the otherwise identical printed rule.
    return entries.get('[subroutine] ' + key)?.replace(/^\[subroutine\]\s*/, '') ?? key
  }
  const t = (key: string, values?: Parameters<Translate>[1]) => display(formatMessage(exact(key, values), values))
  // Rich UI slots (icons, emphasis, links) follow the same word order.
  function inline<T>(key: string, values: Record<string, T>) {
    const result: (string | T)[] = []
    placeSlots(exact(key, values), text => result.push(text), slot =>
      result.push(Object.hasOwn(values, slot) ? values[slot] : '{' + slot + '}'))
    return result
  }
  const phrase = (english: string, meaning?: string) =>
    meaning ? entries.get(meaning) ?? english : t(catalogKey(english))
  const { quantity, symbol, quantityTemplate } = quantities(locale, t, phrase)
  const text = (display: string) => expandSymbols(display, symbol)
  // Card rules share individual lines across printings. A whole translation
  // takes precedence, and only this source uses line-by-line lookup.
  const rules = (key: string) => !hasKey(key) && key.includes('\n')
    ? key.split('\n').map(line => t(catalogKey(line))).join('\n') : t(catalogKey(key))
  const { title, card, name, names, rulingNames } = cardLanguage(locale, rules)
  const parts = (message: Message, systems?: ReadonlyMap<string, string>) =>
    messageParts(message, exact, title, name, systems)
  const translate = (message: Message) => display(parts(message).map(part => part.text).join(''))
  const diagnostic = (error: string | Message) => typeof error === 'string' ? t(catalogKey(error)) : translate(error)
  const label = (item: { label: string; labelMessage?: Message }) =>
    item.labelMessage ? translate(item.labelMessage) : item.label
  const and = new Intl.ListFormat(locale)
  const or = new Intl.ListFormat(locale, { type: 'disjunction' })
  const list = (items: string[], type: 'conjunction' | 'disjunction' = 'conjunction') =>
    (type === 'disjunction' ? or : and).format(items)
  return { locale, t, inline, hasKey, phrase, text, rules, card, title, name, names, rulingNames, parts, translate, diagnostic, label, list,
    quantity: quantity as (...args: Parameters<typeof quantity>) => DisplayText, symbol }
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
