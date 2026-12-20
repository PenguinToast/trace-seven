import { cards, generatedIds, rebootIds, workshopCards, type Card } from '../../catalog.ts'
import { baseDesign } from '../../reboot.ts'
import { formerSystemTitles, heistCards } from '../../heist/physical.ts'
import translations from '../../data/translations.json' with { type: 'json' }
import previousRules from '../../data/earlierRules.json' with { type: 'json' }
import gameTitles from '../../data/gameTitles.json' with { type: 'json' }
import printedTitles from '../../data/printedTitles.json' with { type: 'json' }
import { originalIdentityName, nameKey, titleOverride } from '../cards/names.ts'
import type { Face } from '../../types.ts'
import { catalogKey, formatMessage, type Locale, type Translate } from './messages.ts'
import { display, type LocalizedTitle, type PrintedTitle } from './slots.ts'

type Spelling = { printedTitle?: PrintedTitle }
// Only a seat projection can supply an override. An ID lookup takes
// no text, so it cannot turn arbitrary strings into resolved names.
export type CardReference = Face | Card | { id: string; face?: number; title?: never }
type TranslatedCard = Omit<Card, 'faces'> & Spelling & {
  alias?: string; gameTranslation?: boolean
  faces: (Card['faces'][number] & Spelling)[]
}
export type LocalizedCard = Omit<TranslatedCard, 'title' | 'faces' | 'alias'> & {
  alias?: PrintedTitle
  title: LocalizedTitle
  faces: (TranslatedCard['faces'][number] & { title: LocalizedTitle })[]
}
type Fields = Partial<Pick<TranslatedCard, 'title' | 'text' | 'alias'>>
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
  if (generatedIds.has(card.id)) continue
  // Title-only lookup prefers constructed cards. System forms share a
  // name and their public IDs select the individual printings.
  if (card.set !== 'heist' || !mentions.has(titleKey(card.title))) mentions.set(titleKey(card.title), { card })
  if (card.type === 'identity') {
    const prefix = shortTitle(card.title)
    mentions.set(titleKey(prefix), { card, short: true })
    const identity = originalIdentityName(card.title)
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
for (const card of Object.values(workshopCards)) {
  if (!generatedIds.has(card.id)) continue
  mentions.set(titleKey(card.title), { card })
  if (card.type === 'identity' && baseDesign(card.id) !== card.id) {
    const compact = titleKey(originalIdentityName(card.title))
    if (!mentions.has(compact)) mentions.set(compact, { card, subtitle: true })
  }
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
const replaced = new Set([...rebootIds].filter(id => baseDesign(id) !== id).map(baseDesign))

// Localize the visible printing only. IDs, action strings, deck serialization
// and the underlying catalog used by the rules and replay engine stay intact.
export function cardTranslations(locale: Locale) {
  return { fields: printings[locale], sheet: sheets[locale], extra: supplied[locale] }
}
export function cardLanguage(locale: Locale, t: Translate = formatMessage, translations = cardTranslations(locale), reboot = false) {
  const { fields, sheet, extra } = translations
  const cache = new WeakMap<Card, TranslatedCard>()
  function archived(c: Card, field: string) {
    if (locale === 'en' || !generatedIds.has(c.id)) return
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
  // Compare public printings, never a filtered list, a deck or cards in play.
  // Repeated English names (including repeated faces) need no qualifier.
  let collisions: Set<string> | undefined
  function qualify(label: string, original: string) {
    if (locale === 'en' || label === original) return label
    if (!collisions) {
      collisions = new Set()
      const seen = new Map<string, string>()
      for (const c of Object.values(workshopCards)) {
        for (let i = 0; i <= c.faces.length; i++) {
          const english = i ? c.faces[i - 1].title : c.title
          const key = printed(c, i)!.normalize()
          if (seen.has(key) && seen.get(key) !== english) collisions.add(key)
          seen.set(key, english)
        }
      }
    }
    return collisions.has(label.normalize()) ? label + ' (' + original + ')' : label
  }
  function resolved(c: Card, face?: number, label = printed(c, face)) {
    // In Reboot the patch takes the familiar name, including any qualifier
    // for unrelated translations. Keep canonical spellings for import and
    // search, and explicitly identify the displaced card in an invalid deck.
    const id = reboot ? baseDesign(c.id) : c.id
    const design = workshopCards[id] ?? c
    if (id !== c.id) label = printed(design, face)
    const original = face ? design.faces[face - 1]?.title : design.title
    if (!label || !original || c.set === 'heist') return label
    const title = qualify(label, original)
    return reboot && replaced.has(c.id) ? title + ' (FFG)' : title
  }
  function mention(english: string, resolve: typeof printed) {
    if (nicknames.has(english)) return t(catalogKey(english))
    const match = mentions.get(titleKey(english))
    if (!match) return
    // A nickname refers to the identity as a whole. Don't split an English
    // face qualifier at its own colon when translating that short mention.
    const label = (match.short ? printed : resolve)(match.card, match.face)
    if (label && match.subtitle) return originalIdentityName(label, match.card.title)
    return label && match.short ? shortTitle(label) : label
  }
  const name = (english: string) => mention(english, resolved)
  // Apply to trusted prose after translation, never to a player name, chat
  // message or deck name. Replace once so a translation cannot become a key.
  function names(text: string) {
    return display(locale === 'en' ? text : text.replace(printedNames, value => name(value) ?? value))
  }
  function rules(text: string) {
    const translated = t(catalogKey(text))
    return text === translated ? text : translated.replace(printedNames, value => mention(value, printed) ?? value)
  }
  const printedTitle = (c: Card, face?: number) => (printed(c, face) ?? c.title) as PrintedTitle
  const printedText = (c: Card) => archived(c, 'text')
    ?? (fields?.[c.code]?.text && !earlierRules.has(c.id) ? fields[c.code].text! : rules(c.text))
  function labels(c: Card, face?: number) {
    const raw = printedTitle(c, face)
    const title = resolved(c, face, raw) ?? raw
    return title === raw ? { title } : { title, printedTitle: raw }
  }
  // Title searches don't need to translate the rules and every reverse face.
  const cardAlias = (c: Card) => (fields?.[c.code]?.alias ?? archived(c, 'alias')) as PrintedTitle | undefined
  function card(c: Card): TranslatedCard {
    if (locale === 'en' && !(reboot && replaced.has(baseDesign(c.id)))) return c
    const cached = cache.get(c)
    if (cached) return cached
    const row = fields?.[c.code]
    const text = printedText(c)
    const front = labels(c)
    const faces = c.faces.map((face, i) => ({
      ...face, ...labels(c, i + 1), text: archived(c, (i + 1) + '/text') ?? rules(face.text),
    }))
    const alias = cardAlias(c)
    if (!row && !alias && front.title === c.title && text === c.text &&
      faces.every((f, i) => f.title === c.faces[i].title && f.text === c.faces[i].text)) return c
    const result = { ...c, ...row, alias, ...front, text, faces, gameTranslation: !!extra?.[c.code] || (text !== row?.text && text !== c.text) }
    cache.set(c, result)
    cache.set(result, result)
    return result
  }
  function title(f: Pick<Face, 'id' | 'title' | 'face'>) {
    const c = f.id && (cards[f.id] ?? workshopCards[f.id])
    if (!c) return f.title || t('Facedown')
    // A flipped identity has its own title. A front translation must never
    // replace it, nor a name supplied by the projection for a different face.
    if (f.face) return resolved(c, f.face) ?? f.title ?? c.title
    const label = titleOverride(f)
    return label && label !== c.title ? label : resolved(c) ?? c.title
  }
  return {
    cardAlias, printedTitle, printedText,
    card: card as (c: Card) => LocalizedCard,
    title: title as (f: CardReference) => LocalizedTitle,
    hiddenTitle: (kind: 'Facedown card' | 'Facedown ice') => t(kind) as LocalizedTitle,
    name: name as (english: string) => LocalizedTitle | undefined,
    names,
    // The reviewed ruling translations deliberately retain English card
    // names. Keep the larger dictionary confined to that trusted text.
    rulingNames: (text: string) => display(locale === 'en' ? text :
      text.replace(rulingPattern ??= mentionPattern(), value => name(value) ?? value)),
  }
}
