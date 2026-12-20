import { formatSpec, workshopCards, type Card } from '../../catalog.ts'
import { cardPrintings } from '../../poolPrintings.ts'
import { historicalPrint } from '../../historicalPrints.ts'
import { browserDataEnabled, loadPack } from '../../browserData.ts'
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

export type PrintImages = Record<string, string | [thumb: string, full: string]>
const localized: Partial<Record<Locale, PrintImages>> = translatedArt
export async function loadTranslatedArt(locale: Exclude<Locale, 'en'>) {
  localized[locale] = await loadPack<PrintImages>('art-' + locale)
}

// A pinned or historical print can appear in any format. Resolve its
// logical URL immediately (the game origin redirects to CDN storage),
// and warm just this locale's immutable URLs for subsequent prints.
// Keep the logical route usable even when the index download fails.
const archives = new Map<Locale, PrintImages>()
function archive(locale: Locale) {
  if (!browserDataEnabled) return
  if (!archives.has(locale)) {
    archives.set(locale, {})
    loadPack<PrintImages>('historical-' + locale).then(
      prints => archives.set(locale, prints),
      // Redirects still work. Let a later lookup retry without starting
      // another failed download for every card rendered in the meantime.
      () => { setTimeout(() => archives.delete(locale), 60_000) },
    )
  }
  return archives.get(locale)
}

export function translatedPrinting(locale: Locale, code: string) {
  let printing = localized[locale]?.[code]
  const thumb = historicalPrint(locale, code)
  if (thumb && !Array.isArray(printing)) {
    printing = archive(locale)?.[code] ?? [thumb, historicalPrint(locale, code, true)!]
  }
  if (Array.isArray(printing)) {
    rememberPrintSizes(printing[0], printing[1])
    return printing[0]
  }
  if (locale === 'en') return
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
