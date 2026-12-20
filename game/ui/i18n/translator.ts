import type { Message } from '../../engine/messages.ts'
import { display, type DisplayText } from './slots.ts'
import { catalogKey, formatMessage, translated, type CardSlot, type Locale, type Translate } from './messages.ts'
import { cardLanguage, type cardTranslations } from './cards.ts'
import { messageParts, placeSlots } from './log.ts'
import { text as expandSymbols } from '../symbols.ts'
import { quantities } from './quantities.ts'
import { rows } from './rows.ts'
import { browserDataEnabled, loadPack } from '../../browserData.ts'
import { loadTranslatedArt } from '../cards/printings.ts'

export { rows }

export type Catalog = Record<string, string>
export type LocalePack = { catalog: Catalog; cards: ReturnType<typeof cardTranslations> }
export type Rulings = Record<
  string,
  { row: number; verified: boolean; value: string; source?: string; edited?: boolean; tested: boolean }[]
>
export type RulingTranslations = Record<number, [value: string, full?: string]>
export const placeholders = (text: string) => text.match(/\{\w+\}/g)?.sort().join()

export function language(locale: Locale, catalog?: Catalog, cards?: LocalePack['cards']) {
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
  return translator(locale, key => entries.get(key), cards)
}

function translator(locale: Locale, template: (key: string) => string | undefined, cards?: LocalePack['cards']) {
  // Older views use different casing. Catalog audits and rendering must
  // agree on which spelling supplies the translation.
  function alias(key: string) {
    return key === 'runner' ? 'Runner' : key === 'corp' ? 'Corp'
      : key === 'Runner decision' || key === 'Corp decision' ? key.toLowerCase() : undefined
  }
  function hasKey(key: string) {
    if (locale === 'en') return Object.hasOwn(rows, key)
    const alternate = alias(key)
    return template(key) !== undefined || (alternate !== undefined && template(alternate) !== undefined)
  }
  function exact(key: string, args?: Record<string, unknown>): string {
    if (locale === 'en') return key
    const target = quantityTemplate(key, args) ?? template(key)
    if (target !== undefined) return target
    const alternate = alias(key)
    if (alternate) return template(alternate) ?? key
    // Encounter menus omit the icon on the otherwise identical printed rule.
    return template('[subroutine] ' + key)?.replace(/^\[subroutine\]\s*/, '') ?? key
  }
  const t = (key: string, values?: Parameters<Translate>[1]) => display(formatMessage(exact(key, values), values))
  // Rich UI slots (icons, emphasis, links) follow the same word order.
  function inline<T>(key: string, values: Record<string, T> & CardSlot) {
    const result: (string | T)[] = []
    placeSlots(exact(key, values), text => result.push(text), slot =>
      result.push(Object.hasOwn(values, slot) ? values[slot] : '{' + slot + '}'))
    return result
  }
  const phrase = (english: string, meaning?: string) =>
    meaning ? template(meaning) ?? english : t(catalogKey(english))
  const { quantity, symbol, quantityTemplate } = quantities(locale, t, phrase)
  const text = (display: string) => expandSymbols(display, symbol)
  // Card rules share individual lines across printings. A whole translation
  // takes precedence, and only this source uses line-by-line lookup.
  const rules = (key: string) => locale !== 'en' && key.includes('\n') && !hasKey(key)
    ? key.split('\n').map(line => t(catalogKey(line))).join('\n') : t(catalogKey(key))
  const and = new Intl.ListFormat(locale)
  const or = new Intl.ListFormat(locale, { type: 'disjunction' })
  const list = (items: string[], type: 'conjunction' | 'disjunction' = 'conjunction') =>
    (type === 'disjunction' ? or : and).format(items)
  function wording(reboot: boolean) {
    const { title, hiddenTitle, card, cardAlias, printedTitle, name, names, rulingNames } = cardLanguage(locale, rules, cards, reboot)
    const parts = (message: Message, systems?: ReadonlyMap<string, string>) =>
      messageParts(message, exact, title, name, systems)
    const translate = (message: Message) => display(parts(message).map(part => part.text).join(''))
    const diagnostic = (error: string | Message) => typeof error === 'string' ? t(catalogKey(error)) : translate(error)
    const label = (item: { label: string; labelMessage?: Message }) =>
      item.labelMessage ? translate(item.labelMessage) : item.label
    return { locale, t, inline, hasKey, phrase, text, rules, card, cardAlias, printedTitle, title, hiddenTitle, name, names, rulingNames, parts, translate, diagnostic, label, list,
      quantity: quantity as (...args: Parameters<typeof quantity>) => DisplayText, symbol, reboot }
  }
  // Share the downloaded pack and template lookups. Only card labels and
  // the messages that contain them depend on which editions can be played.
  type Scoped = ReturnType<typeof wording> & { withRebootNames: () => Scoped }
  let scoped: Scoped | undefined
  function withRebootNames(): Scoped {
    return scoped ??= { ...wording(true), withRebootNames }
  }
  return { ...wording(false), withRebootNames }
}
export type Language = ReturnType<typeof language>

// loadPack shares requests and evicts failures. Compile a new translator
// when adding historical text so cached card descriptions refresh too.
export async function loadLanguage(locale: Locale, historical = false) {
  if (locale === 'en') return language('en')
  if (browserDataEnabled) {
    const [pack, rules] = await Promise.all([
      loadPack<LocalePack>('locale-' + locale),
      historical ? loadPack<Catalog>('rules-' + locale) : undefined,
      loadTranslatedArt(locale),
    ])
    // localeData checks every template before hashing. loadPack verifies
    // those bytes, so a switch can use both dictionaries in place.
    return translator(locale, key => Object.hasOwn(pack.catalog, key) ? pack.catalog[key]
      : rules && Object.hasOwn(rules, key) ? rules[key] : undefined, pack.cards)
  }
  const response = await fetch('/languages/' + locale + '.json')
  if (!response.ok) throw Error('Language download failed')
  const data: unknown = await response.json()
  if (!data || typeof data !== 'object' || Array.isArray(data) || Object.values(data).some(v => typeof v !== 'string'))
    throw Error('Invalid language data')
  return language(locale, data as Catalog)
}
