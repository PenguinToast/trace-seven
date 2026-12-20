import { writeFile } from 'node:fs/promises'
import { pathToFileURL } from 'node:url'
import { sleeveArt, locationMats, locationThumb, characterPortraits } from '../appearance.ts'
import { styleArtPaths } from '../cardStyles.ts'
import translatedArt from '../data/translatedArt.json' with { type: 'json' }
import { workshopCards as cards, historicalIds, rebootIds } from '../catalog.ts'
import { historicalPrintPaths } from '../historicalPrints.ts'
import { systemArtPaths } from '../heist/physical.ts'
import { printedPath } from '../server/mediaManifest.ts'
import { stockPairs } from '../server/printDetails/stockZoom.ts'
import { script } from '../story/recordedLines.ts'
import { scenePaths } from '../ui/art/sources.ts'
import { fullArt } from '../ui/cards/cardArt.ts'
import { translated } from '../ui/i18n/messages.ts'

// The media export and browser build can run in different containers.
// Both must agree on the public inventory without walking the source tree
// or loading any of the private paintings used to draw Heist card faces.
export function mediaPaths() {
  const paths = new Set([
    '/rain.svg', '/favicon.svg', '/favicon.ico', '/apple-touch-icon.png', '/trace-192.png', '/trace-512.png',
    '/trace-maskable.png', '/credit.ttf', '/barlow-Barlow-Medium.ttf',
    '/barlowcondensed-BarlowCondensed-SemiBold.ttf', '/barlowcondensed-BarlowCondensed-BoldItalic.ttf',
    '/barlow-OFL.txt', '/barlowcondensed-OFL.txt',
    ...Object.values(sleeveArt),
    ...Object.values(characterPortraits),
    ...Object.values(locationMats),
    ...Object.keys(locationMats).map(locationThumb),
    ...scenePaths(),
    '/voice/silence.mp3', ...[...script.keys()].map(key => '/voice/' + key + '.mp3'),
    ...systemArtPaths, ...historicalPrintPaths(),
    ...styleArtPaths,
  ])
  for (const { thumb, full } of stockPairs()) {
    paths.add(thumb)
    paths.add(full)
  }
  // Derive the inventory from the catalog. Walking only the supplied
  // translations would let a missing face silently show an English scan.
  for (const card of Object.values(cards)) {
    if (rebootIds.has(card.id)) {
      // Reboot stock is the generated English face, already in the inventory.
      for (const face of [card, ...card.faces])
        if (!paths.has(face.art)) throw Error('Missing Reboot stock printing: ' + face.art)
      continue
    }
    const historical = historicalIds.has(card.id)
    for (const [i, face] of [card, ...card.faces].entries()) {
      const code = card.code + (i ? '/' + i : '')
      const large = fullArt(face.art)
      if (large === face.art && !historical) throw Error('Missing full-size art for ' + face.title)
      if (!printedPath.test(face.art) || !printedPath.test(large)) throw Error('Invalid printed art path')
      paths.add(face.art)
      paths.add(large)
      // historicalPrintPaths enumerates every registered historical face
      // and locale. Workshop-only designs retain their original scans.
      if (historical) continue
      for (const locale of translated) {
        const path = translatedArt[locale]?.[code]
        const expected = '/translations/' + locale + '/' + code.replace('/', '-') + '.webp'
        if (path !== expected) throw Error('Missing or incorrect card face: ' + expected)
        paths.add(path)
      }
    }
  }
  return paths
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  await writeFile(process.argv[2], JSON.stringify([...mediaPaths()]))
}
