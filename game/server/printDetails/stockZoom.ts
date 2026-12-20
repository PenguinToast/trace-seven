import { createHash } from 'node:crypto'
import cards from '../../data/cards.json' with { type: 'json' }
import digests from '../../data/stockDigests.json' with { type: 'json' }
import { fullArt } from '../../ui/cards/cardArt.ts'
import { printedPath, type MediaEntry } from '../mediaManifest.ts'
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

// Only the browser remaps English catalog URLs. Engine and replay versions
// keep the original content hashes. Corrected editions use the SVG archive.
export function* stockPairs() {
  const sources = new Set<string>()
  for (const card of cards) {
    for (const [i, face] of [card, ...card.faces].entries()) {
      const code = card.code + (i ? '/' + i : '')
      if (historicalPrint('en', code)) continue
      const source = face.art, full = fullArt(source)
      if (!printedPath.test(source) || !printedPath.test(full) || full === source || sources.has(source))
        throw Error('Review the English stock printing for ' + code)
      sources.add(source)
      yield { thumb: '/translations/en/' + code.replace('/', '-') + '.webp', full, source }
    }
  }
  for (const [locale, faces] of Object.entries(translations)) {
    for (const [code, source] of Object.entries(faces)) {
      const full = localizedZoom(locale, code)
      if (full) yield { thumb: source, full, source }
    }
  }
}

// Recorded by the offline encoder after producing each thumbnail. Export
// and staged browser builds can reject stale pairs without decoding a pixel.
export function stockDigest(full: string, thumb: string) {
  return createHash('sha256').update(full + ':' + thumb).digest('base64')
}

export function verifyStockPairs(media: MediaEntry[]) {
  const hashes = new Map(media.map(entry => [entry.path, entry.sha256]))
  const expected = new Map(Object.entries(digests))
  for (const { thumb, full } of stockPairs()) {
    const small = hashes.get(thumb), large = hashes.get(full)
    if (!small || !large || expected.get(thumb) !== stockDigest(large, small))
      throw Error('Refresh the compact face offline: ' + thumb)
    expected.delete(thumb)
  }
  if (expected.size) throw Error('Obsolete stock printing: ' + expected.keys().next().value)
}
