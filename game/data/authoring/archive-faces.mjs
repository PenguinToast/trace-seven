// Explicit authoring only. Derive the board face from the finished inspector
// SVG. Its vector layers, metadata and viewBox are identical at both sizes.
import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, readdirSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { brotliCompressSync, constants } from 'node:zlib'
import sharp from 'sharp'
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
// raster data (calibrated scans, thumbnails and plates) belongs in the archive.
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

// Languages and Reboot variants reuse art. Resize once per source, leaving
// small paper plates and emblems untouched. No HD bitmap goes to the board.
const thumbnails = new Map()
async function thumbnail(hash, payload) {
  if (!thumbnails.has(hash)) {
    const image = sharp(Buffer.from(payload, 'base64'))
    const { width, height, format } = await image.metadata()
    if (format !== 'webp') throw Error('Unexpected inspector image ' + hash)
    let small = payload
    if (width > 300 || height > 420) {
      const bytes = await image.resize(300, 420, { fit: 'inside' })
        .webp({ quality: 90, smartSubsample: true }).toBuffer()
      small = bytes.toString('base64')
    }
    thumbnails.set(hash, { payload: small, hash: small === payload ? hash : store(small) })
  }
  return thumbnails.get(hash)
}

const printings = new Map()
for (const { code, thumb, full } of historicalPrintPairs()) {
  if (!printings.has(code)) printings.set(code, [])
  printings.get(code).push({ thumb, full })
}

await prepareGrades()
mkdirSync(resolve(root, 'images'), { recursive: true })
mkdirSync(resolve(root, 'prints'), { recursive: true })
const prints = new Map()
const chunks = new Map()
let count = 0
for (const [code, pairs] of printings) {
  const records = {}, seen = new Map()
  for (const { thumb, full } of pairs) {
    const svg = historicalArt(full)
    if (!svg) throw Error('Missing face ' + full)
    const parts = svg.split(/(?<=;base64,)([A-Za-z0-9+/]+=*)(?=")/g)
    const compact = parts.slice()
    compact[0] = parts[0].replace(/^(<svg [^>]*?)width="750" height="1050"/, '$1width="300" height="420"')
    if (compact[0] === parts[0]) throw Error('Unexpected inspector viewport: ' + full)
    const digest = createHash('sha256').update(compact[0])
    for (let i = 1; i < parts.length; i += 2) {
      if (!seen.has(parts[i])) seen.set(parts[i], store(parts[i]))
      const small = await thumbnail(seen.get(parts[i]), parts[i])
      digest.update(small.payload).update(compact[i + 1])
      compact[i] = small.hash
      parts[i] = seen.get(parts[i])
    }
    records[thumb] = [digest.digest('hex'), compact]
    records[full] = [sha(svg), parts]
    count += 2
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
