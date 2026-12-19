// Author the board-facing stock templates using the supplied print library.
// Run in game/ with node --experimental-strip-types data/compactPrints.mjs.
// Requires the libwebp cwebp CLI only at authoring time.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname } from 'node:path'
import { checkoutMediaPath, printedPath } from '../server/mediaManifest.ts'
import cards from './cards.json' with { type: 'json' }
import full from './cardArt.json' with { type: 'json' }
import prints from './reprintSources.json' with { type: 'json' }

const compact = {}
const byCode = new Map(cards.map(card => [card.code, card]))
function source(path, digest = printedPath.exec(path)?.[2]) {
  const file = checkoutMediaPath(path)
  if (!digest || createHash('sha256').update(readFileSync(file)).digest('hex') !== digest)
    throw Error('Review the changed card face before rebuilding ' + path)
  return file
}

function template(path, file, layout) {
  const output = checkoutMediaPath(path)
  mkdirSync(dirname(output), { recursive: true })
  execFileSync('cwebp', ['-quiet', ...layout, file, '-o', output])
  return path
}

// The original Booster miniatures predate the remaster. Each inspector
// already uses the exact Uprising scan whose miniature we want.
for (let n = 27001; n <= 27007; n++) {
  const code = String(n), card = byCode.get(code)
  const match = Object.values(prints).filter(p => p.id === card.id &&
    p.large?.endsWith('/' + full[code][0] + '.webp'))
  if (match.length !== 1) throw Error('Review Uprising printing ' + code)
  source(match[0].art)
  compact[card.art] = match[0].art
}

// The Vantage Point Shaper JPEGs render the small green emblem in a
// different shade. Sample the actual inspector face at board resolution.
for (let n = 36018; n <= 36024; n++) {
  const code = String(n), card = byCode.get(code)
  const hash = full[code][0]
  const file = source('/art/objects/' + hash.slice(0, 2) + '/' + hash + '.webp')
  compact[card.art] = template('/translations/en/' + code + '.webp', file,
    ['-resize', '300', '420', '-lossless', '-near_lossless', '60'])
}

// In the Catalan Uprising sheet, page 2 row 2 column 1 includes printer's
// bleed and a white margin. Register its trim against the other sheets.
// Keep the original stock file and every pixel of the actual face.
const charm = '/translations/ca/26068.webp'
compact[charm] = template('/translations/ca/26068-fit.webp',
  source(charm, 'bb81e1a68b63bb46294b1051c5d85f8f97ee3be6a6db20d534327eeb3a1bc617'),
  ['-lossless', '-crop', '18', '18', '414', '579'])

writeFileSync(new URL('./compactPrints.json', import.meta.url), JSON.stringify(compact, null, 2) + '\n')
