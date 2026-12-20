// Explicit authoring only. Snapshot exact SVG bytes, splitting at base64
// payloads so languages, sizes and Reboot variants share the same images.
import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, readdirSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { brotliCompressSync, constants } from 'node:zlib'
import hd from '../historicalHD.json' with { type: 'json' }
import { historicalPrintPairs } from '../../historicalPrints.ts'
import { historicalArt } from '../../server/historicalArt.ts'
import { checkoutMediaPath } from '../../server/mediaManifest.ts'
import { prepareGrades } from './grade-frames.mjs'

const root = resolve(import.meta.dirname, '../faceArchive')
const sha = bytes => createHash('sha256').update(bytes).digest('hex')
const originals = new Map()
for (const [code, { hd: full, small }] of Object.entries(hd)) {
  originals.set(full, '/historical-hd/' + code + '.webp')
  if (small) originals.set(small, '/historical-hd/' + code + '-small.webp')
}

// Keep unmodified stock and HD scans at their existing paths. Only new
// raster data (calibrated scans and plates) belongs in the archive.
const sources = new Map()
function save(file, bytes) {
  if (!existsSync(file) || !readFileSync(file).equals(bytes))
    writeFileSync(file, bytes)
}
function store(payload) {
  const bytes = Buffer.from(payload, 'base64')
  if (bytes.toString('base64') !== payload) throw Error('Noncanonical image payload')
  const hash = sha(bytes)
  if (sources.has(hash)) return hash
  const stock = '/art/objects/' + hash.slice(0, 2) + '/' + hash
  const path = [stock + '.jpg', stock + '.webp', originals.get(hash)]
    .find(name => name && existsSync(checkoutMediaPath(name)))
  if (path) {
    if (sha(readFileSync(checkoutMediaPath(path))) !== hash) throw Error('Invalid original ' + path)
  } else {
    if (bytes.toString('ascii', 8, 12) !== 'WEBP') throw Error('Unexpected image ' + hash)
    save(resolve(root, 'images', hash + '.webp'), bytes)
  }
  sources.set(hash, path ?? null)
  return hash
}

const printings = new Map()
for (const { code, thumb, full } of historicalPrintPairs()) {
  if (!printings.has(code)) printings.set(code, { thumb: [], full: [] })
  printings.get(code).thumb.push(thumb)
  printings.get(code).full.push(full)
}

await prepareGrades()
mkdirSync(resolve(root, 'images'), { recursive: true })
mkdirSync(resolve(root, 'prints'), { recursive: true })
const prints = new Map()
const chunks = new Map()
let count = 0
for (const [code, { thumb, full }] of printings) {
  const records = {}, seen = new Map()
  for (const path of [...thumb, ...full]) {
    const svg = historicalArt(path)
    if (!svg) throw Error('Missing face ' + path)
    const parts = svg.split(/(?<=;base64,)([A-Za-z0-9+/]+=*)(?=")/g)
    for (let i = 1; i < parts.length; i += 2) {
      if (!seen.has(parts[i])) seen.set(parts[i], store(parts[i]))
      parts[i] = seen.get(parts[i])
    }
    records[path] = [sha(svg), parts]
    count++
  }
  const bytes = brotliCompressSync(JSON.stringify(records),
    { params: { [constants.BROTLI_PARAM_QUALITY]: 6 } })
  if (bytes.length > 50_000_000) throw Error('Oversized printing archive: ' + code)
  prints.set(code, sha(bytes))
  chunks.set(code.replace('/', '-') + '.br', bytes)
}

// Never replace a published record until every source has rendered.
for (const [name, bytes] of chunks) save(resolve(root, 'prints', name), bytes)
const sorted = map => Object.fromEntries([...map].sort(([a], [b]) => a < b ? -1 : 1))
const index = { version: 1, prints: sorted(prints), sources: sorted(sources) }
save(resolve(root, 'index.json'), Buffer.from(JSON.stringify(index, null, 2) + '\n'))
for (const name of readdirSync(resolve(root, 'prints'))) {
  if (/^\d{5}(?:-\d+)?\.br$/.test(name) && !chunks.has(name))
    unlinkSync(resolve(root, 'prints', name))
}
for (const name of readdirSync(resolve(root, 'images'))) {
  const hash = /^([a-f0-9]{64})\.webp$/.exec(name)?.[1]
  if (hash && sources.get(hash) !== null) unlinkSync(resolve(root, 'images', name))
}
console.log('Archived', count, 'SVG faces from', prints.size, 'printings')
