import { cards, historicalIds, workshopCards, type Card } from '../../catalog.ts'
import { formerSystemTitles, heistCards } from '../../heist/physical.ts'
import translations from '../../data/translations.json' with { type: 'json' }
import previousRules from '../../data/earlierRules.json' with { type: 'json' }
import gameTitles from '../../data/gameTitles.json' with { type: 'json' }
import printedTitles from '../../data/printedTitles.json' with { type: 'json' }
import { identityName, nameKey, titleOverride } from '../cards/names.ts'
import type { Face } from '../../types.ts'
import { catalogKey, formatMessage, type Locale, type Translate } from './messages.ts'
import { display, type LocalizedTitle } from './slots.ts'

export type LocalizedCard = Card & { alias?: string; gameTranslation?: boolean }
type ResolvedCard = Omit<LocalizedCard, 'title' | 'faces'> & {
  title: LocalizedTitle
  faces: (Card['faces'][number] & { title: LocalizedTitle })[]
}
type Fields = Partial<Pick<LocalizedCard, 'title' | 'text' | 'alias'>>
const printings: Partial<Record<Locale, Record<string, Fields>>> = translations

// Every translated image has a transcription, including unchanged names.
// An alternate identity face uses the same code/face key as its artwork.
const sheets: Partial<Record<Locale, Record<string, string>>> = printedTitles
// Trace Seven translations are only for printings without an NSG title or image.
// Keeping unchanged proper names here records that their spelling was reviewed.
const supplied: Partial<Record<Locale, Record<string, string>>> = gameTitles
const titleKey = (title: string) => nameKey(title).replace(/[“”]/g, '"')
const mentions = new Map<string, { card: Card; face?: number; short?: boolean; subtitle?: boolean }>()
const shortTitle = (title: string) => title.split(/\s*:\s+|\s*：\s*/u, 1)[0]
for (const card of [...Object.values(cards), ...heistCards]) {
  if (historicalIds.has(card.id)) continue
  // Title-only lookup prefers constructed cards. System forms share a
  // name and their public IDs select the individual printings.
  if (card.set !== 'heist' || !mentions.has(titleKey(card.title))) mentions.set(titleKey(card.title), { card })
  if (card.type === 'identity') {
    const prefix = shortTitle(card.title)
    mentions.set(titleKey(prefix), { card, short: true })
    const identity = identityName(card.title)
    if (identity !== prefix) mentions.set(titleKey(identity), { card, subtitle: true })
  }
  card.faces.forEach(({ title }, i) => mentions.set(titleKey(title), { card, face: i + 1 }))
}
// These spellings occur in choices and older recordings.
mentions.set('Détente', { card: cards.detente })
mentions.set('Ezam', { card: cards.ezam })
// These short forms occur independently in effects and instructions. Their
// spelling and word order vary between translations of the full identity.
const nicknames = new Set(['Bankhar', 'Mercia', 'Arissana', 'Esâ', 'Hoshiko', 'Loup', 'Padma', 'Sable', 'Tāo', 'Zahya',
  'Hiram', 'Dewi', 'Sebastião', 'Magdalene', 'Mirrormorph', 'Captain Padma', 'Epiphany', 'Nebula Talent',
  'Ob Logistics', 'Poétrï', 'Pravdivost', 'Phoenix', 'Thunderbolt', 'Vic', 'WAKE Implant'])
const mentionPattern = () => new RegExp('(?<![\\p{Script=Latin}\\p{N}])(?:' + [...mentions.keys(), ...nicknames]
  .sort((a, b) => b.length - a.length)
  .map(name => name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/'/g, "['’ʼ]").replace(/"/g, '["“”]'))
  .join('|') + ')(?![\\p{Script=Latin}\\p{N}])', 'gu')

// The gameplay check uses the same spellings and aliases as lesson prose.
// A gameplay template should give these mentions a public card slot.
export function literalCardNames(template: string): string[] {
  return template.match(printedNames) ?? []
}

const printedNames = mentionPattern()
let rulingPattern: RegExp | undefined

// Legacy names include ordinary gameplay words such as "Breach". Resolve
// explicit card slots without rewriting those words in unrelated prose.
for (const card of Object.values(cards)) {
  if (!historicalIds.has(card.id)) continue
  mentions.set(titleKey(card.title), { card })
  card.faces.forEach((reverse, i) => mentions.set(titleKey(reverse.title), { card, face: i + 1 }))
}

// Old title-only card slots can use the current system name if no
// constructed card claims it. Leave ordinary prose and kit names alone.
for (const [id, title] of formerSystemTitles) {
  if (!mentions.has(titleKey(title))) mentions.set(titleKey(title), { card: cards[id] })
}

// These printings predate the explicit installed-card conditions on
// Cerebral Overwriter and Colossus and the two-click threshold on False Lead.
const earlierRules = new Set(previousRules)

// Localize the visible printing only. IDs, action strings, deck serialization
// and the underlying catalog used by the rules and replay engine stay intact.
export function cardTranslations(locale: Locale) {
  return { fields: printings[locale], sheet: sheets[locale], extra: supplied[locale] }
}
export function cardLanguage(locale: Locale, t: Translate = formatMessage, translations = cardTranslations(locale)) {
  const { fields, sheet, extra } = translations
  const cache = new WeakMap<Card, LocalizedCard>()
  function archived(c: Card, field: string) {
    if (locale === 'en' || !historicalIds.has(c.id)) return
    for (const prefix of ['local/', 'print/']) {
      const key = prefix + c.code + '/' + field
      const value = t(catalogKey(key))
      if (value !== key) return value
    }
  }
  function printed(c: Card, face?: number) {
    if (c.set === 'heist') return t(c.title)
    const key = face ? c.code + '/' + face : c.code
    return archived(c, face ? face + '/title' : 'title') ?? sheet?.[key] ?? fields?.[key]?.title ?? extra?.[key] ?? (face ? c.faces[face - 1]?.title : c.title)
  }
  function name(english: string) {
    if (nicknames.has(english)) return t(catalogKey(english))
    const match = mentions.get(titleKey(english))
    if (!match) return
    const label = printed(match.card, match.face)
    if (label && match.subtitle) return identityName(label, match.card.title)
    return label && match.short ? shortTitle(label) : label
  }
  // Apply to trusted prose after translation, never to a player name, chat
  // message or deck name. Replace once so a translation cannot become a key.
  function names(text: string) {
    return display(locale === 'en' ? text : text.replace(printedNames, value => name(value) ?? value))
  }
  function rules(text: string) {
    const translated = t(catalogKey(text))
    return text === translated ? text : names(translated)
  }
  // Title searches don't need to translate the rules and every reverse face.
  const cardAlias = (c: Card) => fields?.[c.code]?.alias ?? archived(c, 'alias')
  function card(c: Card): LocalizedCard {
    if (locale === 'en') return c
    const cached = cache.get(c)
    if (cached) return cached
    const row = fields?.[c.code]
    const text = archived(c, 'text') ?? (row?.text && !earlierRules.has(c.id) ? row.text : rules(c.text))
    const title = printed(c) ?? c.title
    const faces = c.faces.map((face, i) => ({
      ...face, title: printed(c, i + 1) ?? face.title, text: archived(c, (i + 1) + '/text') ?? rules(face.text),
    }))
    const alias = cardAlias(c)
    if (!row && !alias && title === c.title && text === c.text &&
      faces.every((f, i) => f.title === c.faces[i].title && f.text === c.faces[i].text)) return c
    const result = { ...c, ...row, alias, title, text, faces, gameTranslation: !!extra?.[c.code] || (text !== row?.text && text !== c.text) }
    cache.set(c, result)
    return result
  }
  function title(f: Pick<Face, 'id' | 'title' | 'face'>) {
    const c = f.id && (cards[f.id] ?? workshopCards[f.id])
    if (!c) return f.title || t('Facedown')
    // A flipped identity has its own title. A front translation must never
    // replace it, nor a name supplied by the projection for a different face.
    if (f.face) return printed(c, f.face) ?? f.title ?? c.title
    const label = titleOverride(f)
    return label && label !== c.title ? label : printed(c) ?? c.title
  }
  return {
    cardAlias,
    card: card as (c: Card) => ResolvedCard,
    title: title as (f: Parameters<typeof title>[0]) => LocalizedTitle,
    name: name as (english: string) => LocalizedTitle | undefined,
    names,
    // The reviewed ruling translations deliberately retain English card
    // names. Keep the larger dictionary confined to that trusted text.
    rulingNames: (text: string) => display(locale === 'en' ? text :
      text.replace(rulingPattern ??= mentionPattern(), value => name(value) ?? value)),
  }
}
