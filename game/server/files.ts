import { constants } from 'node:fs'
import { open, realpath, type FileHandle } from 'node:fs/promises'
import type { IncomingMessage, ServerResponse } from 'node:http'
import { extname, resolve } from 'node:path'
import { pipeline } from 'node:stream/promises'
import { cards } from '../catalog.ts'
import { script } from '../story/recordedLines.ts'
import { fullArt } from '../ui/cards/cardArt.ts'

const mime: Record<string, string> = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.json': 'application/json',
  '.txt': 'text/plain; charset=utf-8',
  '.jpg': 'image/jpeg',
  '.png': 'image/png',
  '.webp': 'image/webp',
  '.mp3': 'audio/mpeg',
  '.ttf': 'font/ttf',
  '.svg': 'image/svg+xml',
}

// Resolve only shipped resources, never filesystem paths supplied by a request.
// Other files in public/ may be drafts, old voice recordings or audition pages.
const assets = new Map<string, string>()
function add(url: string, file: string) {
  assets.set(url, resolve(import.meta.dirname, '..', file))
}
add('/', 'public/index.html')
add('/rules', '../library/rules/offline.html')
for (const file of [
  'index.html', 'game.js', 'game.css', 'manifest.json', 'rulings.json', 'rain.svg',
  'barlow-Barlow-Medium.ttf', 'barlowcondensed-BarlowCondensed-SemiBold.ttf',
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

export async function serveAsset(req: IncomingMessage, res: ServerResponse, url: string, origin: string) {
  if (req.method !== 'GET' && req.method !== 'HEAD')
    return void res.writeHead(405, { Allow: 'GET, HEAD' }).end()
  const path = assets.get(url)
  if (!path) return void res.writeHead(404).end()

  let file: FileHandle | undefined
  try {
    if ((await realpath(path)) !== path) return void res.writeHead(404).end()
    file = await open(path, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK)
    const stat = await file.stat()
    if (res.destroyed) return
    const { size } = stat
    if (!stat.isFile() || !size) return void res.writeHead(404).end()

    if (url === '/' || url === '/index.html') {
      // Safari needs the WebSocket origin explicitly. Only use the validated
      // origin. IPv6 literals are outside the CSP host grammar.
      const ws = origin.includes('[') ? '' : ' ' + origin.replace(/^http/, 'ws')
      res.setHeader('Content-Security-Policy', locked +
        "; script-src 'self'; style-src 'self'; img-src 'self'; font-src 'self'; media-src 'self'; worker-src 'none'; connect-src 'self'" + ws)
    } else if (url === '/rules') {
      res.setHeader('Content-Security-Policy', locked + "; style-src 'unsafe-inline'; img-src data:")
    }

    const voice = url.startsWith('/voice/')
    const cache = url.startsWith('/art/') ? 'public,max-age=31536000,immutable'
      : voice ? 'public,max-age=86400' : 'no-cache'
    const tag = `W/"${size}-${stat.mtimeMs}-${stat.ctimeMs}"`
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
    await pipeline(file.createReadStream({ start, end }), res)
  } catch {
    if (res.destroyed) return
    if (!file) res.writeHead(404).end()
    else res.destroy()
  } finally {
    await file?.close().catch(() => res.destroy())
  }
}
