import { cards, type Card } from '../../catalog.ts'
import translations from '../../data/translations.json' with { type: 'json' }
import type { Face } from '../../types.ts'
import type { Locale } from './messages.ts'

export type LocalizedCard = Card & { alias?: string }
type Fields = Partial<Pick<LocalizedCard, 'title' | 'text' | 'alias'>>
const printings: Partial<Record<Locale, Record<string, Fields>>> = translations

// Localize the visible printing only. IDs, action strings, deck serialization
// and the underlying catalog used by the rules and replay engine stay intact.
export function cardLanguage(locale: Locale) {
  const fields = printings[locale]
  const cache = new WeakMap<Card, LocalizedCard>()
  function card(c: Card): LocalizedCard {
    const row = fields?.[c.code]
    if (!row) return c
    const cached = cache.get(c)
    if (cached) return cached
    const result = { ...c, ...row }
    cache.set(c, result)
    return result
  }
  function title(f: Pick<Face, 'id' | 'title' | 'face'>) {
    const c = f.id && cards[f.id]
    if (!c) return f.title || 'Facedown'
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
export function actionCaption(value: string, id: string | undefined, t: (s: string) => string, localize: (c: Card) => Card) {
  const c = id && cards[id]
  return value.split(' · ').map(part => {
    if (c && part === c.title) return localize(c).title
    const clicks = /^(\d+)\s+clicks?$/.exec(part)
    if (clicks) return t('Clicks') + ' ' + clicks[1]
    const draw = /^Draw (\d+)(?: cards?)?$/.exec(part)
    if (draw) return t('Draw') + ' ' + draw[1]
    const pick = /^(Select|Shuffle|Discard|Trash) (\d+)$/.exec(part)
    if (pick) return t(pick[1]) + ' ' + pick[2]
    const more = /^Select (\d+) more$/.exec(part)
    if (more) return t('Select {n} more').replace('{n}', more[1])
    const shuffle = /^Shuffle (\d+) from HQ into R&D$/.exec(part)
    if (shuffle) return t('Shuffle {n} from HQ into R&D').replace('{n}', shuffle[1])
    const priced = /^(Play|Rez|Install|Advance|Trash|Break|Score|Steal)(?: (.+?))?( [0-9X]+₡)?$/.exec(part)
    if (priced) {
      const [, verb, target, cost] = priced
      if (target && c && target === c.title) return t(verb) + ' ' + localize(c).title + (cost ?? '')
      if (!target || /^[0-9X]+₡$/.test(target)) return t(verb) + part.slice(verb.length)
    }
    if (/^Run (HQ|R&D|Archives|Server \d+)$/.test(part)) return t('Run') + part.slice(3)
    return t(part)
  }).join(' · ')
}
