import { sleeveArt, locationMats, locationThumb, characterPortraits } from '../appearance.ts'
import { styleArtPaths } from '../cardStyles.ts'
import translatedArt from '../data/translatedArt.json' with { type: 'json' }
import { workshopCards as cards, historicalIds } from '../catalog.ts'
import { historicalPrintPaths } from '../historicalPrints.ts'
import { systemArtPaths } from '../heist/physical.ts'
import { printedPath } from '../server/mediaManifest.ts'
import { script } from '../story/recordedLines.ts'
import { scenePaths } from '../ui/art/sources.ts'
import { fullArt } from '../ui/cards/cardArt.ts'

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
    ...Object.values(translatedArt).flatMap(prints => Object.values(prints)),
    '/voice/silence.mp3', ...[...script.keys()].map(key => '/voice/' + key + '.mp3'),
    ...systemArtPaths, ...historicalPrintPaths(),
    ...styleArtPaths,
  ])
  for (const card of Object.values(cards)) {
    for (const face of [card, ...card.faces]) {
      const large = fullArt(face.art)
      if (large === face.art && !historicalIds.has(card.id)) throw Error('Missing full-size art for ' + face.title)
      if (!printedPath.test(face.art) || !printedPath.test(large)) throw Error('Invalid printed art path')
      paths.add(face.art)
      paths.add(large)
    }
  }
  return paths
}
