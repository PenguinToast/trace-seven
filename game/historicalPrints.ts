import { cards, historicalIds } from './catalog.ts'
import { translated, type Locale } from './ui/i18n/messages.ts'

// Logical media paths. The exporter and local server use the same template.
const codes = new Set([...historicalIds].flatMap(id => cards[id] ? [cards[id].code] : []))
export function historicalPrint(locale: Locale, code: string) {
  return locale !== 'en' && codes.has(code) ? '/historical/' + locale + '/' + code + '.svg' : undefined
}
export function* historicalPrintPaths() {
  for (const code of codes) for (const locale of translated) yield historicalPrint(locale, code)!
}
