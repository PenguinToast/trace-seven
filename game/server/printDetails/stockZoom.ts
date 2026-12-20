import { historicalPrint } from '../../historicalPrints.ts'
import type { Locale } from '../../ui/i18n/messages.ts'
import stock from '../../data/translatedArt.json' with { type: 'json' }

const translations: Record<string, Record<string, string>> = stock

// Corrected printings have a complete pair of their own. The remaining
// translated thumbnails have a matching, separately exported HD WebP.
export function localizedZoom(locale: string, code: string) {
  if (!Object.hasOwn(translations, locale) || !Object.hasOwn(translations[locale], code) ||
      historicalPrint(locale as Locale, code)) return
  return '/translations/hd/' + locale + '/' + code.replace('/', '-') + '.webp'
}
