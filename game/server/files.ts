import { createHash } from 'node:crypto'
import { constants, type BigIntStats } from 'node:fs'
import { open, realpath, type FileHandle } from 'node:fs/promises'
import type { IncomingMessage, ServerResponse } from 'node:http'
import { basename, extname, resolve } from 'node:path'
import { pipeline } from 'node:stream/promises'
import { cards } from '../catalog.ts'
import { landmarks, prepJobs } from '../heist/model.ts'
import { systemArt } from './systemArt.ts'
import { script } from '../story/recordedLines.ts'
import { fullArt } from '../ui/cards/cardArt.ts'
import type { FindBundle } from './bundles.ts'

const mime: Record<string, string> = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.json': 'application/json',
  '.webmanifest': 'application/manifest+json',
  '.txt': 'text/plain; charset=utf-8',
  '.jpg': 'image/jpeg',
  '.png': 'image/png',
  '.webp': 'image/webp',
  '.mp3': 'audio/mpeg',
  '.ttf': 'font/ttf',
  '.svg': 'image/svg+xml',
  '.ico': 'image/vnd.microsoft.icon',
}

// Resolve only shipped resources, never filesystem paths supplied by a request.
// Other files in public/ may be drafts, old voice recordings or audition pages.
const assets = new Map<string, string>()
export function isAssetPath(path: string) {
  return assets.has(path) || systemArt.has(path)
}

function add(url: string, file: string) {
  assets.set(url, resolve(import.meta.dirname, '..', file))
}
add('/', 'public/index.html')
add('/privacy', 'public/privacy.html')
add('/rules', '../library/rules/offline.html')
for (const file of [
  'index.html', 'game.js', 'game.css', 'manifest.json', 'rulings.json', 'rain.svg',
  'favicon.svg', 'favicon.ico', 'apple-touch-icon.png',
  'trace-seven.webmanifest', 'trace-192.png', 'trace-512.png', 'trace-maskable.png',
  'back-orbit.webp', 'back-koi.webp',
  'heist-art/safehouse-dawn.webp', 'heist-art/safehouse-dusk.webp',
  'heist-art/underway.webp', 'heist-art/beanstalk.webp', 'heist-art/floodplain.webp',
  'heist-art/river-dawn.webp', 'heist-art/river-dusk.webp',
  ...[...prepJobs, ...landmarks, 'headquarters', 'homecoming'].map(job => 'heist-art/site-' + job + '.webp'),
  'credit.ttf', 'barlow-Barlow-Medium.ttf', 'barlowcondensed-BarlowCondensed-SemiBold.ttf',
  'barlowcondensed-BarlowCondensed-BoldItalic.ttf', 'barlow-OFL.txt', 'barlowcondensed-OFL.txt',
  ...['ambulance', 'beads', 'beto', 'blink', 'bus', 'celia', 'clinic', 'cover',
    'dispatch', 'handover', 'iara', 'ice', 'link', 'live', 'luz-body', 'luz',
    'poster', 'relay', 'street', 'workbench'].map((shot) => 'cel-' + shot + '.webp'),
]) add('/' + file, 'public/' + file)
for (const key of script.keys()) add('/voice/' + key + '.mp3', 'public/voice/' + key + '.mp3')
for (const card of Object.values(cards)) {
  for (const face of [card, ...card.faces]) {
    for (const art of [face.art, fullArt(face.art)]) {
      if (!/^\/art\/objects\/([0-9a-f]{2})\/\1[0-9a-f]{62}\.(jpg|png|webp)$/.test(art))
        throw Error('Invalid card art path')
      add(art, '../library' + art)
    }
  }
}

const locked = "default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"

// Hash mutable files on first use. Metadata only decides when this process
// must reread a file; browser validators are stable across image rebuilds.
const hashes = new Map<string, { revision: string; hash: string }>()
async function contentHash(path: string, file: FileHandle, stat: BigIntStats) {
  const revision = [stat.dev, stat.ino, stat.size, stat.mtimeNs, stat.ctimeNs].join(':')
  const cached = hashes.get(path)
  if (cached?.revision === revision) return cached.hash
  const digest = createHash('sha256')
  for await (const chunk of file.createReadStream({ start: 0, autoClose: false })) digest.update(chunk)
  const hash = digest.digest('hex')
  hashes.set(path, { revision, hash })
  return hash
}

// Applied before routing so that errors and account responses have safe defaults.
export function securityHeaders(res: ServerResponse, https: boolean) {
  res.setHeader('Cache-Control', 'no-store')
  res.setHeader('Content-Security-Policy', locked)
  res.setHeader('Cross-Origin-Opener-Policy', 'same-origin')
  res.setHeader('Cross-Origin-Resource-Policy', 'same-origin')
  res.setHeader('Referrer-Policy', 'no-referrer')
  res.setHeader('X-Frame-Options', 'DENY')
  res.setHeader('X-Content-Type-Options', 'nosniff')
  res.setHeader('Permissions-Policy', 'camera=(), microphone=(), geolocation=(), payment=(), usb=()')
  if (https) res.setHeader('Strict-Transport-Security', 'max-age=31536000')
}

export async function serveAsset(req: IncomingMessage, res: ServerResponse, url: string, origin: string, findBundle?: FindBundle) {
  if (req.method !== 'GET' && req.method !== 'HEAD')
    return void res.writeHead(405, { Allow: 'GET, HEAD' }).end()
  const svg = systemArt.get(url)
  if (svg) {
    // Scenario faces embed a single approved illustration. No external
    // images, scripts or other document resources are allowed.
    const etag = 'W/"' + createHash('sha256').update(svg).digest('hex') + '"'
    res.setHeader('Content-Security-Policy', locked + '; img-src data:')
    res.setHeader('Cache-Control', 'no-cache')
    res.setHeader('ETag', etag)
    if (req.headers['if-none-match'] === etag) return void res.writeHead(304).end()
    res.writeHead(200, { 'Content-Type': mime['.svg'], 'Content-Length': Buffer.byteLength(svg) })
    res.end(req.method === 'HEAD' ? undefined : svg)
    return
  }
  const path = assets.get(url)
  if (!path) return void res.writeHead(404).end()

  let file: FileHandle | undefined
  try {
    if ((await realpath(path)) !== path) return void res.writeHead(404).end()
    file = await open(path, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK)
    const stat = await file.stat({ bigint: true })
    if (res.destroyed) return
    let size = Number(stat.size)
    if (!stat.isFile() || !size) return void res.writeHead(404).end()

    if (url === '/' || url === '/index.html') {
      // Safari needs the WebSocket origin explicitly. Only use the validated
      // origin. IPv6 literals are outside the CSP host grammar.
      const ws = origin.includes('[') ? '' : ' ' + origin.replace(/^http/, 'ws')
      res.setHeader('Content-Security-Policy', locked +
        "; script-src 'self'; style-src 'self'; img-src 'self'; font-src 'self'; media-src 'self'; manifest-src 'self'; worker-src 'none'; connect-src 'self'" + ws)
    } else if (url === '/rules') {
      res.setHeader('Content-Security-Policy', locked + "; style-src 'unsafe-inline'; img-src data:")
    }

    const voice = url.startsWith('/voice/')
    const art = url.startsWith('/art/')
    let hash = art ? basename(path, extname(path)) : await contentHash(path, file, stat)
    let archived: Buffer | undefined
    const versioned = (url === '/game.js' || url === '/game.css') && req.url?.startsWith(url + '?v=')
    if (versioned && req.url !== url + '?v=' + hash) {
      const requested = req.url!.slice(url.length + 3)
      if (!/^[0-9a-f]{64}$/.test(requested)) return void res.writeHead(404).end()
      try {
        archived = await findBundle?.(url, requested)
      } catch {
        return void res.writeHead(503, { 'Retry-After': '1' }).end()
      }
      if (!archived) return void res.writeHead(404).end()
      hash = requested
      size = archived.length
    }
    const cache = art || versioned ? 'public,max-age=31536000,immutable' : 'no-cache'
    const tag = `W/"${hash}"`
    const validators = req.headers['if-none-match']?.split(',').map(s => s.trim())
    if (validators?.some(s => s === tag || s === tag.slice(2) || s === '*'))
      return void res.writeHead(304, { ETag: tag, 'Cache-Control': cache }).end()

    // Safari probes media with a two-byte range before requesting the clip.
    // A weak ETag cannot authorize If-Range, so send the complete clip instead.
    let start = 0, end = size - 1
    if (voice) {
      res.setHeader('Accept-Ranges', 'bytes')
      const bytes = req.method === 'GET' && !req.headers['if-range'] &&
        /^bytes=(\d*)-(\d*)$/.exec(req.headers.range ?? '')
      if (bytes && (bytes[1] || bytes[2])) {
        start = bytes[1] ? +bytes[1] : Math.max(0, size - +bytes[2])
        if (bytes[1] && bytes[2]) end = Math.min(end, +bytes[2])
        if (start > end) return void res.writeHead(416, { 'Content-Range': 'bytes */' + size }).end()
        res.statusCode = 206
        res.setHeader('Content-Range', `bytes ${start}-${end}/${size}`)
      }
    }
    res.setHeader('Content-Type', mime[extname(path)])
    res.setHeader('Content-Length', end - start + 1)
    res.setHeader('ETag', tag)
    res.setHeader('Cache-Control', cache)
    if (req.method === 'HEAD') return void res.end()
    if (archived) return void res.end(archived)
    await pipeline(file.createReadStream({ start, end }), res)
  } catch {
    if (res.destroyed) return
    if (!file) res.writeHead(404).end()
    else res.destroy()
  } finally {
    await file?.close().catch(() => res.destroy())
  }
}
