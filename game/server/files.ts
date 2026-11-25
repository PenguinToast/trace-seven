import { createReadStream, existsSync, statSync } from 'node:fs'
import type { IncomingMessage, ServerResponse } from 'node:http'
import { extname } from 'node:path'

const mime: Record<string, string> = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.jpg': 'image/jpeg',
  '.png': 'image/png',
  '.webp': 'image/webp',
  '.mp3': 'audio/mpeg',
  '.ttf': 'font/ttf',
  '.svg': 'image/svg+xml',
}

export function serveAsset(req: IncomingMessage, res: ServerResponse, url: string) {
  let path = ''
  if (url === '/') path = 'public/index.html'
  else if (url === '/rules') path = '../library/rules/offline.html'
  else if (/^\/art\/objects\/[0-9a-f]{2}\/[0-9a-f]{64}\.(jpg|png|webp)$/.test(url)) path = '../library' + url
  else if (/^\/voice\/[a-z0-9-]+\.mp3$/.test(url)) path = 'public' + url
  else if (/^\/[a-zA-Z0-9_-]+\.\w+$/.test(url)) path = 'public' + url
  if (!path || !existsSync(path)) {
    res.writeHead(404).end()
    return
  }
  res.setHeader('Content-Type', mime[extname(path)] || 'text/plain')
  res.setHeader('Cache-Control', url.startsWith('/art/') ? 'public,max-age=31536000,immutable' : 'no-cache')
  res.setHeader('Referrer-Policy', 'no-referrer')
  res.setHeader('X-Frame-Options', 'DENY')
  res.setHeader('X-Content-Type-Options', 'nosniff')
  if (path === 'public/index.html')
    res.setHeader(
      'Content-Security-Policy',
      "script-src 'self'; base-uri 'none'; object-src 'none'; frame-ancestors 'none'; form-action 'self'",
    )
  // Safari probes media with a two-byte range before requesting the clip.
  let range: { start: number; end: number } | undefined
  if (url.startsWith('/voice/')) {
    const size = statSync(path, { throwIfNoEntry: false })?.size
    if (!size) return void res.writeHead(404).end()
    res.setHeader('Accept-Ranges', 'bytes')
    const bytes = /^bytes=(\d*)-(\d*)$/.exec(req.headers.range ?? '')
    if (bytes && (bytes[1] || bytes[2])) {
      const start = bytes[1] ? +bytes[1] : Math.max(0, size - +bytes[2])
      const end = bytes[1] && bytes[2] ? Math.min(size - 1, +bytes[2]) : size - 1
      if (start > end) return void res.writeHead(416, { 'Content-Range': 'bytes */' + size }).end()
      range = { start, end }
      res.statusCode = 206
      res.setHeader('Content-Range', `bytes ${start}-${end}/${size}`)
    }
    res.setHeader('Content-Length', range ? range.end - range.start + 1 : size)
    res.setHeader('Cache-Control', 'public,max-age=86400')
  }
  createReadStream(path, range)
    .on('error', () => res.destroy())
    .pipe(res)
}
