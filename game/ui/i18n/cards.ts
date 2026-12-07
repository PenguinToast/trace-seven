import { cards, type Card } from '../../catalog.ts'
import translations from '../../data/translations.json' with { type: 'json' }
import type { Face } from '../../types.ts'
import { namedCard } from '../table/logText.ts'
import { formatMessage, type Locale, type Translate } from './messages.ts'

export type LocalizedCard = Card & { alias?: string; gameTranslation?: boolean }
type Fields = Partial<Pick<LocalizedCard, 'title' | 'text' | 'alias'>>
const printings: Partial<Record<Locale, Record<string, Fields>>> = translations

// These printings predate the explicit installed-card conditions on
// Cerebral Overwriter and Colossus and the two-click threshold on False Lead.
const earlierRules = new Set(['cerebral_overwriter', 'colossus', 'false_lead'])

// Localize the visible printing only. IDs, action strings, deck serialization
// and the underlying catalog used by the rules and replay engine stay intact.
export function cardLanguage(locale: Locale, t: Translate = formatMessage) {
  const fields = printings[locale]
  const cache = new WeakMap<Card, LocalizedCard>()
  function card(c: Card): LocalizedCard {
    const row = fields?.[c.code]
    if (locale === 'en') return c
    const cached = cache.get(c)
    if (cached) return cached
    const current = row?.text && !earlierRules.has(c.id) ? row.text : t(c.text)
    const text = current === c.text ? row?.text ?? current : current
    const title = row?.title ?? (c.set === 'heist' ? t(c.title) : c.title)
    if (!row && title === c.title && text === c.text) return c
    const result = { ...c, ...row, title, text, gameTranslation: text !== row?.text && text !== c.text }
    cache.set(c, result)
    return result
  }
  function title(f: Pick<Face, 'id' | 'title' | 'face'>) {
    const c = f.id && cards[f.id]
    if (!c) return f.title || t('Facedown')
    // A flipped identity has its own title. A front translation must never
    // replace it, nor a name supplied by the projection for a different face.
    if (f.face) return c.faces[f.face - 1]?.title ?? f.title ?? c.title
    return f.title && f.title !== c.title ? f.title : card(c).title
  }
  return { card, title }
}

// Format recognized UI captions only after the canonical command has been
// selected. A name is replaceable only in a known slot for that visible card.
// Unrecognized effects, including their costs and warnings, remain verbatim.
export function actionCaption(value: string, id: string | undefined, t: Translate, localize: (c: Card) => Card) {
  const c = id && cards[id]
  if (c && value === c.title) return localize(c).title
  // Some prompts are translated as a whole, including both clauses.
  if (value.includes(' · ') && !(c && value.includes(c.title))) {
    const whole = t(value)
    if (whole !== value) return whole
  }
  return value.split(' · ').map(part => {
    if (c && part === c.title) return localize(c).title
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
    if (!c || !part.includes(c.title)) return t(part)
    // Keep the whole printed name in one slot. Otherwise a title such as
    // “End of the Line” can match the progress caption “Access {0} of {1}”.
    const values: Record<string, string> = {}
    let index = 0
    const template = part.replace(c.title, '{card}').replace(/\{card\}|\b\d+\b/g, value => {
      values[index] = value === '{card}' ? localize(c).title : value
      return '{' + index++ + '}'
    })
    const translated = t(template)
    return translated === template ? part : formatMessage(translated, values)
  }).join(' · ')
}
