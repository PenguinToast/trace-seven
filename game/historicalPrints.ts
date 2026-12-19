import { cards, historicalIds } from './catalog.ts'
import { translated, type Locale } from './ui/i18n/messages.ts'

// Logical media paths. The exporter and local server use the same template.
const codes = new Set([...historicalIds].flatMap(id => cards[id]
  ? [cards[id].code, ...cards[id].faces.map((_, i) => cards[id].code + '/' + (i + 1))] : []))
const locales = ['en', ...translated] as const
export function historicalPrint(locale: Locale, code: string, large = false) {
  return codes.has(code) ? '/historical/' + (large ? 'hd/' : '') + locale + '/' + code + '.svg' : undefined
}
function* sizes(code: string) {
  for (const large of [false, true])
    for (const locale of locales) yield historicalPrint(locale, code, large)!
}
export function* historicalPrintPaths() {
  for (const code of codes) yield* sizes(code)
}

// The browser needs two sizes for each language. Pack only their digests,
// in the same order as the exporter, without thousands of repeated paths.
export function historicalDigests(hashes: Map<string, string>) {
  return Object.fromEntries(Array.from(codes, code => [code, Array.from(sizes(code), path => {
    const hash = hashes.get(path)
    if (!hash) throw Error('Missing historical printing: ' + path)
    return hash
  }).join('')]))
}

declare const HISTORICAL_DIGESTS: Readonly<Record<string, string>>
export function historicalImages(locale: Locale, code: string) {
  if (!codes.has(code)) return
  if (typeof HISTORICAL_DIGESTS === 'undefined')
    return [historicalPrint(locale, code)!, historicalPrint(locale, code, true)!]
  const index = locales.indexOf(locale)
  const hashes = HISTORICAL_DIGESTS[code]
  const url = (i: number) => '/static/' + hashes.slice(i * 64, (i + 1) * 64) + '.svg'
  return [url(index), url(index + locales.length)]
}
