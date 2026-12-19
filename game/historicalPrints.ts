import { cards, historicalIds } from './catalog.ts'
import printings from './data/poolPrintings.json' with { type: 'json' }
import earlierRules from './data/earlierRules.json' with { type: 'json' }
import { translated, type Locale } from './ui/i18n/messages.ts'

// Logical media paths. The exporter and local server use the same template.
const codes = new Set([...historicalIds].flatMap(id => cards[id]
  ? [cards[id].code, ...cards[id].faces.map((_, i) => cards[id].code + '/' + (i + 1))] : []))
// Several products may share the same printing. Keep both sizes for
// each, so changing the card pool never forces HD downloads on the board.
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
  return '/historical/' + (large ? 'hd/' : '') + locale + '/' + code + '.svg'
}
export function* historicalPrintPairs() {
  for (const code of codes) for (const locale of languages(code)) {
    yield { locale, code, thumb: historicalPrint(locale, code)!, full: historicalPrint(locale, code, true)! }
  }
}
export function* historicalPrintPaths() {
  for (const { thumb, full } of historicalPrintPairs()) {
    yield thumb
    yield full
  }
}
