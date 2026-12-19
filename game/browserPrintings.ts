import { readFile } from 'node:fs/promises'
import type { Plugin } from 'esbuild-wasm'
import { mediaPath, type MediaEntry } from './server/mediaManifest.ts'
import { historicalPrintPairs } from './historicalPrints.ts'
import translatedArt from './data/translatedArt.json' with { type: 'json' }
import type { PrintImages } from './ui/cards/printings.ts'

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
  const paths = new Map(media.map(entry => [entry.path, mediaPath(entry)]))
  function published(path: string) {
    const url = paths.get(path)
    if (!url) throw Error('Unpublished printing: ' + path)
    return url
  }
  const packs: Record<string, PrintImages> = {}
  for (const [locale, prints] of Object.entries(translatedArt)) {
    const stock: PrintImages = packs[split ? 'art-' + locale : locale] = {}
    for (const [code, path] of Object.entries(prints)) stock[code] = published(path)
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
  const paths = new Map(media.map(entry => [entry.path, mediaPath(entry)]))
  return {
    name: 'browser-printed-art',
    setup(build) {
      // Standalone walkthroughs have no pack server.
      build.onLoad({ filter: /[\\/]data[\\/]translatedArt\.json$/ }, () => ({
        contents: split ? '{}' : JSON.stringify(printingData(media, false)), loader: 'json',
      }))
      build.onLoad({ filter: /[\\/]data[\\/](?:cards|historicalCards)\.json$/ }, async ({ path }) => {
        const cards = JSON.parse(await readFile(path, 'utf8'))
        for (const card of cards) for (const face of [card, ...card.faces]) {
          const url = paths.get(face.art)
          if (!url) throw Error('Unpublished printed card art: ' + face.art)
          face.art = url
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
