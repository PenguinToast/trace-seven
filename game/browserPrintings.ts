import { readFile } from 'node:fs/promises'
import type { Plugin } from 'esbuild-wasm'
import { mediaPath, type MediaEntry } from './server/mediaManifest.ts'

export function namedMediaUrls(media: MediaEntry[]) {
  return Object.fromEntries(media
    .filter(entry => !entry.path.startsWith('/art/objects/') &&
      !entry.path.startsWith('/historical/') && !entry.path.startsWith('/translations/'))
    .map(entry => [entry.path, mediaPath(entry)]))
}

// Only the browser copy uses CDN URLs. The server's logical card catalog
// is part of the replay fingerprint and must remain identical across builds.
export function browserPrintings(media: MediaEntry[]): Plugin {
  const paths = new Map(media.map(entry => [entry.path, mediaPath(entry)]))
  return {
    name: 'browser-printed-art',
    setup(build) {
      build.onLoad({ filter: /[\\/]data[\\/]translatedArt\.json$/ }, async ({ path }) => {
        const stock: Record<string, Record<string, string>> = JSON.parse(await readFile(path, 'utf8'))
        for (const prints of Object.values(stock)) for (const [code, file] of Object.entries(prints)) {
          const url = paths.get(file)
          if (!url) throw Error('Unpublished translated card art: ' + file)
          prints[code] = url
        }
        return { contents: JSON.stringify(stock), loader: 'json' }
      })
      build.onLoad({ filter: /[\\/]data[\\/](?:cards|historicalCards)\.json$/ }, async ({ path }) => {
        const cards = JSON.parse(await readFile(path, 'utf8'))
        for (const card of cards) for (const face of [card, ...card.faces]) {
          const url = paths.get(face.art)
          if (!url) throw Error('Unpublished printed card art: ' + face.art)
          face.art = url
        }
        return { contents: JSON.stringify(cards), loader: 'json' }
      })
    },
  }
}
