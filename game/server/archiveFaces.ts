// Decode immutable media bytes. One Brotli record holds both sizes and
// all locales of a printing. Every other part references a shared base64
// payload by digest. No fonts, language packs or drawing code are needed.
import { createHash } from 'node:crypto'
import { readFileSync, realpathSync } from 'node:fs'
import { resolve } from 'node:path'
import { brotliDecompressSync } from 'node:zlib'
import { checkoutMediaPath, printedPath } from './mediaManifest.ts'

const root = resolve(import.meta.dirname, '../data/faceArchive')
const index: { version: number; prints: Record<string, string>; sources: Record<string, string | null> } =
  JSON.parse(readFileSync(resolve(root, 'index.json'), 'utf8'))
if (index.version !== 1) throw Error('Unknown card face archive format')
const sha = (bytes: Buffer) => createHash('sha256').update(bytes).digest('hex')
function read(file: string, digest: string) {
  if (realpathSync(file) !== file) throw Error('Invalid archived card path: ' + file)
  const bytes = readFileSync(file)
  if (sha(bytes) !== digest) throw Error('Changed archived card media: ' + file)
  return bytes
}

export function verifiedImage(hash: string) {
  const path = index.sources[hash]
  if (!/^[a-f0-9]{64}$/.test(hash) || path !== null &&
      !printedPath.test(path) && !/^\/historical-hd\/\d{5}(?:-\d+)?(?:-small)?\.webp$/.test(path))
    throw Error('Missing or invalid archived image: ' + hash)
  const file = path === null ? resolve(root, 'images', hash + '.webp') : checkoutMediaPath(path)
  return read(file, hash)
}

const images = new Map<string, Buffer>()
function payload(hash: string) {
  const cached = images.get(hash)
  if (cached) return cached
  const bytes = Buffer.from(verifiedImage(hash).toString('base64'))
  if (images.size >= 16) images.delete(images.keys().next().value!)
  images.set(hash, bytes)
  return bytes
}

type Faces = Record<string, [string, string[]]>
let last: { code: string; faces: Faces } | undefined
export function archivedFace(path: string, expected?: string): Buffer {
  return verifiedFace(path, expected).bytes
}

// The record pins the SVG and each embedded image. Check the compressed
// bytes before using any of those pins, even for a cached CI export.
export function faceRecord(path: string) {
  const code = /^\/historical\/(?:hd\/)?[\w-]+\/(\d{5}(?:\/\d+)?)\.svg$/.exec(path)?.[1]
  if (!code || !index.prints[code]) throw Error('Missing archived printing: ' + path)
  if (last?.code !== code) {
    const file = resolve(root, 'prints', code.replace('/', '-') + '.br')
    const bytes = read(file, index.prints[code])
    last = { code, faces: JSON.parse(brotliDecompressSync(bytes).toString('utf8')) }
  }
  const face = last.faces[path]
  if (!face) throw Error('Missing archived card face: ' + path)
  return { printing: index.prints[code], digest: face[0], parts: face[1] }
}

export function verifiedFace(path: string, expected?: string) {
  const { digest, parts } = faceRecord(path)
  if (expected && digest !== expected) throw Error('Unpublished archived card face: ' + path)
  const svg = Buffer.concat(parts.map((part, i) => i % 2 ? payload(part) : Buffer.from(part)))
  if (sha(svg) !== digest) throw Error('Incorrect archived card face: ' + path)
  return { bytes: svg, sha256: digest }
}
