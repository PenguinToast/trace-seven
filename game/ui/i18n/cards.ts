import { cards, type Card } from '../../catalog.ts'
import { heistCards } from '../../heist/physical.ts'
import translations from '../../data/translations.json' with { type: 'json' }
import gameTitles from '../../data/gameTitles.json' with { type: 'json' }
import printedTitles from '../../data/printedTitles.json' with { type: 'json' }
import { identityName, nameKey } from '../cards/names.ts'
import type { Face } from '../../types.ts'
import { namedCard } from '../table/logText.ts'
import { formatMessage, type Locale, type Translate } from './messages.ts'

export type LocalizedCard = Card & { alias?: string; gameTranslation?: boolean }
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
  // Some Heist systems share their name with a constructed card. In that
  // case the public ID, not the spelling, selects the system printing.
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
const printedNames = new RegExp('(?<![\\p{Script=Latin}\\p{N}])(?:' + [...mentions.keys(), ...nicknames]
  .sort((a, b) => b.length - a.length)
  .map(name => name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&').replace(/'/g, "['’ʼ]").replace(/"/g, '["“”]'))
  .join('|') + ')(?![\\p{Script=Latin}\\p{N}])', 'gu')

// These printings predate the explicit installed-card conditions on
// Cerebral Overwriter and Colossus and the two-click threshold on False Lead.
const earlierRules = new Set(['cerebral_overwriter', 'colossus', 'false_lead'])

// Localize the visible printing only. IDs, action strings, deck serialization
// and the underlying catalog used by the rules and replay engine stay intact.
export function cardLanguage(locale: Locale, t: Translate = formatMessage) {
  const fields = printings[locale]
  const sheet = sheets[locale]
  const extra = supplied[locale]
  const cache = new WeakMap<Card, LocalizedCard>()
  function printed(c: Card, face?: number) {
    if (c.set === 'heist') return t(c.title)
    const key = face ? c.code + '/' + face : c.code
    return sheet?.[key] ?? fields?.[key]?.title ?? extra?.[key] ?? (face ? c.faces[face - 1]?.title : c.title)
  }
  function name(english: string) {
    if (nicknames.has(english)) return t(english)
    const match = mentions.get(titleKey(english))
    if (!match) return
    const label = printed(match.card, match.face)
    if (label && match.subtitle) return identityName(label, match.card.title)
    return label && match.short ? shortTitle(label) : label
  }
  // Apply to trusted prose after translation, never to a player name, chat
  // message or deck name. Replace once so a translation cannot become a key.
  function names(text: string) {
    return locale === 'en' ? text : text.replace(printedNames, value => name(value) ?? value)
  }
  function rules(text: string) {
    const translated = t(text)
    return text === translated ? text : names(translated)
  }
  function card(c: Card): LocalizedCard {
    if (locale === 'en') return c
    const cached = cache.get(c)
    if (cached) return cached
    const row = fields?.[c.code]
    const current = row?.text && !earlierRules.has(c.id) ? row.text : rules(c.text)
    const text = current === c.text ? row?.text ?? current : current
    const title = printed(c) ?? c.title
    const faces = c.faces.map((face, i) => ({
      ...face, title: printed(c, i + 1) ?? face.title, text: rules(face.text),
    }))
    if (!row && title === c.title && text === c.text &&
      faces.every((f, i) => f.title === c.faces[i].title && f.text === c.faces[i].text)) return c
    const result = { ...c, ...row, title, text, faces, gameTranslation: !!extra?.[c.code] || (text !== row?.text && text !== c.text) }
    cache.set(c, result)
    return result
  }
  function title(f: Pick<Face, 'id' | 'title' | 'face'>) {
    const c = f.id && cards[f.id]
    if (!c) return f.title || t('Facedown')
    // A flipped identity has its own title. A front translation must never
    // replace it, nor a name supplied by the projection for a different face.
    if (f.face) return printed(c, f.face) ?? f.title ?? c.title
    return f.title && f.title !== c.title ? f.title : card(c).title
  }
  return { card, title, name, names }
}

// Format recognized UI captions only after the canonical command has been
// selected. A name is replaceable only in a known slot for that visible card.
// Unrecognized effects, including their costs and warnings, remain verbatim.
export function actionCaption(value: string, id: string | undefined, t: Translate, localize: (c: Card) => Card,
  names: (text: string) => string, known: (text: string) => boolean): string {
  const c = id && cards[id]
  if (c && value === c.title) return localize(c).title
  // The board can add the source in front of a compound printed ability.
  // Resolve its title separately and keep the entire ability together.
  if (c && value.startsWith(c.title + ' · '))
    return localize(c).title + ' · ' + actionCaption(value.slice(c.title.length + 3), id, t, localize, names, known)
  if (known(value)) return names(t(value))
  if (value.includes(' · ') && !(c && value.includes(c.title))) {
    const whole = t(value)
    if (whole !== value) return names(whole)
  }
  return value.split(' · ').map(part => {
    if (c && part === c.title) return localize(c).title
    if (known(part)) return names(t(part))
    const clicks = /^(\d+)\s+clicks?$/.exec(part)
    if (clicks) return t('Clicks') + ' ' + clicks[1]
    const draw = /^Draw (\d+)(?: cards?)?$/.exec(part)
    if (draw) return t('Draw') + ' ' + draw[1]
    const pick = /^(Select|Shuffle|Discard|Trash) (\d+)$/.exec(part)
    if (pick) return t(pick[1]) + ' ' + pick[2]
    const more = /^Select (\d+) more$/.exec(part)
    if (more) return t('Select {n} more', { n: more[1] })
    const shuffle = /^Shuffle (\d+) from HQ into R&D$/.exec(part)
    if (shuffle) return t('Shuffle {n} from HQ into R&D', { n: shuffle[1] })
    const priced = /^(Play|Rez|Install|Advance|Trash|Break|Score|Steal)(?: (.+?))?( [0-9X]+₡)?$/.exec(part)
    if (priced) {
      const [, verb, target, cost] = priced
      if (target && c && target === c.title) return t(verb) + ' ' + localize(c).title + (cost ?? '')
      if (!target || /^[0-9X]+₡$/.test(target)) return t(verb) + part.slice(verb.length)
      if (cost && namedCard(target)) return part
    }
    if (/^Run (HQ|R&D|Archives|Server \d+)$/.test(part)) return t('Run') + ' ' + t(part.slice(4))
    if (!c || !part.includes(c.title)) return names(t(part))
    // Keep the whole printed name in one slot. Otherwise a title such as
    // “End of the Line” can match the progress caption “Access {0} of {1}”.
    const values: Record<string, string> = {}
    let index = 0
    const template = part.replace(c.title, '{card}').replace(/\{card\}|\b\d+\b/g, value => {
      values[index] = value === '{card}' ? localize(c).title : value
      return '{' + index++ + '}'
    })
    const translated = t(template)
    if (translated !== template) return formatMessage(translated, values)
    // A complete question can mention the same card twice, or refer to
    // several cards. Never infer a target or price for an unknown command.
    return /[.?!]$/.test(part) ? names(t(part)) : part
  }).join(' · ')
}
