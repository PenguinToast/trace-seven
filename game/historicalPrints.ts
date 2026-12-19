import { cards, historicalIds } from './catalog.ts'
import printings from './data/poolPrintings.json' with { type: 'json' }
import earlierRules from './data/earlierRules.json' with { type: 'json' }
import { translated, type Locale } from './ui/i18n/messages.ts'

// Logical media paths. The exporter and local server use the same template.
const codes = new Set([...historicalIds].flatMap(id => cards[id]
  ? [cards[id].code, ...cards[id].faces.map((_, i) => cards[id].code + '/' + (i + 1))] : []))
// Reprints use one scalable image per language backed by the best
// published scan. Several products may share that same printing.
const corrected = new Set(earlierRules.map(id => cards[id].code))
const reprints = new Set(corrected)
for (const [id, choices] of Object.entries(printings)) {
  for (const { imageCode } of choices)
    if (cards[id] && imageCode !== cards[id].code) reprints.add(imageCode)
}
for (const code of reprints) codes.add(code)
const locales = ['en', ...translated] as const
// The remastered English scans already carry these corrections.
const languages = (code: string): readonly Locale[] => corrected.has(code) ? translated : locales
export function historicalPrint(locale: Locale, code: string, large = false) {
  if (!codes.has(code) || !languages(code).includes(locale)) return
  return '/historical/' + (large && !reprints.has(code) ? 'hd/' : '') + locale + '/' + code + '.svg'
}
function* sizes(code: string) {
  for (const large of reprints.has(code) ? [false] : [false, true])
    for (const locale of languages(code)) yield historicalPrint(locale, code, large)!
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
  const index = languages(code).indexOf(locale)
  if (index < 0) return
  if (typeof HISTORICAL_DIGESTS === 'undefined')
    return [historicalPrint(locale, code)!, historicalPrint(locale, code, true)!]
  const hashes = HISTORICAL_DIGESTS[code]
  const url = (i: number) => '/static/' + hashes.slice(i * 64, (i + 1) * 64) + '.svg'
  return [url(index), url(reprints.has(code) ? index : index + locales.length)]
}
