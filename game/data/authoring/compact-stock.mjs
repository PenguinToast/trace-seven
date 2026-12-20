// Explicit authoring only. Run after reviewing the finished HD faces.
import { createHash } from 'node:crypto'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { dirname } from 'node:path'
import sharp from 'sharp'
import { checkoutMediaPath, printedPath } from '../../server/mediaManifest.ts'
import { stockDigest, stockPairs } from '../../server/printDetails/stockZoom.ts'
import previous from '../stockDigests.json' with { type: 'json' }

const all = process.argv.includes('--all')
const sha = bytes => createHash('sha256').update(bytes).digest('hex')
const pairs = [...stockPairs()]
const index = {}
let next = 0, changed = 0

// These editions had unusually good originals. At desktop board size the
// standard preset introduced more color error than the old thumbnails.
// Preserve the extra detail across languages with the same illustration.
const fineDetail = new Set(['26042', '33046', '35050', '36038', '36043'])
function quality(thumb, alpha) {
  if (thumb.startsWith('/translations/en/36')) return 93
  const code = thumb.split('/').at(-1).slice(0, 5)
  return alpha || fineDetail.has(code) ? 85 : 82
}

async function encode({ thumb, full }) {
  const hd = await readFile(checkoutMediaPath(full))
  const digest = sha(hd)
  if (printedPath.test(full) && printedPath.exec(full)[2] !== digest)
    throw Error('Changed original printing: ' + full)
  const file = checkoutMediaPath(thumb)
  if (!all && previous[thumb]) {
    const small = await readFile(file).catch(err => {
      if (err.code !== 'ENOENT') throw err
    })
    if (small && stockDigest(digest, sha(small)) === previous[thumb]) {
      index[thumb] = previous[thumb]
      return
    }
  }
  const image = sharp(hd)
  const { width, height, hasAlpha } = await image.metadata()
  if (width !== 750 || height !== 1050) throw Error('Unexpected HD dimensions: ' + full)
  const small = await image.resize(450, 630, { kernel: 'lanczos3' })
    .webp({ quality: quality(thumb, hasAlpha), effort: 5, smartSubsample: true }).toBuffer()
  await mkdir(dirname(file), { recursive: true })
  await writeFile(file, small)
  index[thumb] = stockDigest(digest, sha(small))
  changed++
}

await Promise.all(Array.from({ length: 4 }, async () => {
  while (next < pairs.length) await encode(pairs[next++])
}))
const sorted = Object.fromEntries(Object.entries(index).sort(([a], [b]) => a < b ? -1 : 1))
await writeFile(new URL('../stockDigests.json', import.meta.url), JSON.stringify(sorted, null, 2) + '\n')
console.log('Encoded', changed, 'of', pairs.length, 'stock pairs.')
