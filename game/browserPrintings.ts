import { readFile } from 'node:fs/promises'
import type { Plugin } from 'esbuild-wasm'
import rebootCards from './data/rebootCards.json' with { type: 'json' }
import historicalCards from './data/historicalCards.json' with { type: 'json' }
import { mediaPath, type MediaEntry } from './server/mediaManifest.ts'
import { historicalPrint, historicalPrintPairs } from './historicalPrints.ts'
import { portraitCards } from './appearance.ts'
import { localizedZoom, stockPairs, verifyStockPairs } from './server/printDetails/stockZoom.ts'
import translatedArt from './data/translatedArt.json' with { type: 'json' }
import type { PrintImages } from './ui/cards/printings.ts'
import type { HistoricalText } from './ui/cards/historicalRules.ts'

export function englishHistoricalRules(): HistoricalText {
  return Object.fromEntries([...historicalCards, ...rebootCards].map(c => [c.id, [c.text, ...c.faces.map(f => f.text)]]))
}

// Resolve registered thumbnails before emitting either language packs or
// the browser-only catalog. Replay versions still hash the original paths.
function printUrls(media: MediaEntry[]) {
  const paths = new Map(media.map(entry => [entry.path, mediaPath(entry)]))
  for (const { source, thumb } of stockPairs()) {
    if (thumb === source) continue
    const url = paths.get(thumb)
    if (!url || !paths.has(source)) throw Error('Unpublished stock printing: ' + thumb)
    paths.set(source, url)
  }
  return paths
}

export function namedMediaUrls(media: MediaEntry[]) {
  return Object.fromEntries(media
    .filter(entry => !entry.path.startsWith('/art/objects/') &&
      !entry.path.startsWith('/historical/') && !entry.path.startsWith('/translations/'))
    .map(entry => [entry.path, mediaPath(entry)]))
}

// Localized current cards travel with the selected language. This includes
// corrected SVG faces that replace a translated scan. Old sets and alternate
// printings belong to a separate index for each language (including English).
export function printingData(media: MediaEntry[], split = true) {
  const paths = printUrls(media)
  function published(path: string) {
    const url = paths.get(path)
    if (!url) throw Error('Unpublished printing: ' + path)
    return url
  }
  const packs: Record<string, PrintImages> = {}
  for (const [locale, prints] of Object.entries(translatedArt)) {
    const stock: PrintImages = packs[split ? 'art-' + locale : locale] = {}
    for (const [code, path] of Object.entries(prints)) {
      const full = localizedZoom(locale, code)
      stock[code] = full ? [published(path), published(full)] : published(path)
    }
  }
  for (const { locale, code, thumb, full } of historicalPrintPairs()) {
    const group = packs['art-' + locale]?.[code] ? 'art-' : 'historical-'
    const key = split ? group + locale : locale
    const pack = packs[key] ??= {}
    pack[code] = [published(thumb), published(full)]
  }
  return packs
}

// Only the browser copy uses CDN URLs. The server's logical card catalog
// is part of the replay fingerprint and must remain identical across builds.
export function browserPrintings(media: MediaEntry[], split = false): Plugin {
  verifyStockPairs(media)
  const paths = printUrls(media)
  const portraits = new Set(portraitCards.map(card => card.id))
  return {
    name: 'browser-printed-art',
    setup(build) {
      // Standalone walkthroughs have no pack server.
      build.onLoad({ filter: /[\\/]data[\\/]translatedArt\.json$/ }, () => ({
        contents: split ? '{}' : JSON.stringify(printingData(media, false)), loader: 'json',
      }))
      build.onLoad({ filter: /[\\/]data[\\/](?:cards|historicalCards|rebootCards)\.json$/ }, async ({ path }) => {
        const cards = JSON.parse(await readFile(path, 'utf8'))
        for (const card of cards) for (const [i, face] of [card, ...card.faces].entries()) {
          const url = paths.get(face.art)
          if (!url) throw Error('Unpublished printed card art: ' + face.art)
          // The art resolver already selects the named face on a cold
          // lookup and its fingerprint from the active language's pack.
          // Use that short name as the catalog key too. Portraits render
          // the original front directly, and some scans have no archive.
          const code = card.code + (i ? '/' + i : '')
          face.art = split && (i > 0 || !portraits.has(card.id))
            ? historicalPrint('en', code) ?? url : url
          // Retain the presence of text so even a cold inspector renders
          // its loading/retry control. The language provider fills it in.
          if (split && path.endsWith('Cards.json') && face.text) face.text = '…'
        }
        // Deck validation, search, replay and hints need synchronous access
        // across pools. Group like fields together for compression, and
        // reconstruct the same objects without repeating every field name.
        const fields = Object.keys(cards[0])
        if (cards.some((card: object) => Object.keys(card).join() !== fields.join()))
          throw Error('Inconsistent card fields in ' + path)
        const columns = fields.map(key => cards.map((card: Record<string, unknown>) => card[key]))
        const row = fields.map((key, i) => JSON.stringify(key) + ':cols[' + i + '][i]').join(',')
        return {
          contents: 'const cols=' + JSON.stringify(columns) + '; export default cols[0].map((_,i)=>({' + row + '}))',
          loader: 'js',
        }
      })
    },
  }
}
