import { formatSpec, workshopCards, type Card } from '../../catalog.ts'
import { cardPrintings } from '../../poolPrintings.ts'
import { historicalImages } from '../../historicalPrints.ts'
import translatedArt from '../../data/translatedArt.json' with { type: 'json' }
import type { Locale } from '../i18n/messages.ts'
import { rememberPrintSizes } from './cardArt.ts'

export { cardPrintings, type CardPrinting } from '../../poolPrintings.ts'

const gateway = ['system_gateway']
const core = [...gateway, 'elevation']

// The format is the exact edition on the deck or match. List-only changes
// cannot affect art. Keep the catalog print when in pool, otherwise use the
// newest eligible print. Unscoped views and out-of-pool cards use stock.
export function defaultCardPrint(card: Card, format?: string): string {
  const prints = cardPrintings[card.id]
  if (!format || !prints) return card.code
  const sets = formatSpec(format)?.pool.sets ?? (format === 'core' ? core :
    ['starter', 'boosted', 'system_gateway'].includes(format) ? gateway : undefined)
  if (!sets || sets.includes(card.set)) return card.code
  return prints.find(print => sets.includes(print.set))?.code ?? card.code
}

// Credit and image must agree, even if an old profile contains a code
// this client doesn't recognize.
export function selectedPrint(card: Card, format?: string, pin?: string) {
  const prints = cardPrintings[card.id]
  if (!prints) return card
  const chosen = pin && prints.find(p => p.code === pin)
  if (chosen) return chosen
  const code = defaultCardPrint(card, format)
  return prints.find(p => p.code === code) ?? card
}

const localized: Partial<Record<Locale, Record<string, string>>> = translatedArt
export function translatedPrinting(locale: Locale, code: string) {
  const pair = historicalImages(locale, code)
  if (pair) {
    rememberPrintSizes(pair[0], pair[1])
    return pair[0]
  }
  if (locale === 'en') return
  const printing = localized[locale]?.[code]
  if (!printing) throw Error('Missing card printing: ' + locale + ' ' + code)
  return printing
}

const originals = new Map(Object.values(workshopCards).map(card => [card.code, card.art]))
const scan = new Map(Object.values(cardPrintings).flatMap(prints =>
  prints!.map(print => [print.code, print.imageCode] as const)))

export function printArt(code: string, locale: Locale): string {
  const image = scan.get(code) ?? code
  const art = translatedPrinting(locale, image) ?? originals.get(image)
  if (!art) throw Error('Missing card printing: ' + image)
  return art
}
