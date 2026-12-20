import { createHash } from 'node:crypto'
import { constants, readFileSync, type BigIntStats } from 'node:fs'
import { open, realpath, type FileHandle } from 'node:fs/promises'
import type { IncomingMessage, ServerResponse } from 'node:http'
import { extname, resolve } from 'node:path'
import { pipeline } from 'node:stream/promises'
import { openingScript, openingStyle } from '../openingShell.ts'
import { heistArtPaths } from '../heist/overdrive.ts'
import { translated } from '../ui/i18n/messages.ts'
import { guideAt, guidePaths, guides, pagePath, parsePath } from '../routes.ts'
import { checkoutMediaPath, mediaEntries, mediaPath, namedPath, objectName, type MediaEntry } from './mediaManifest.ts'
import { publicOrigin } from './network.ts'

const pin = (bytes: string) => "'sha256-" + createHash('sha256').update(bytes).digest('base64') + "'"
const gameSources = `; script-src 'self' ${pin(openingScript)}; style-src 'self' ${pin(openingStyle)}`

const mime: Record<string, string> = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.json': 'application/json',
  '.webmanifest': 'application/manifest+json',
  '.txt': 'text/plain; charset=utf-8',
  '.xml': 'application/xml; charset=utf-8',
  '.jpg': 'image/jpeg',
  '.png': 'image/png',
  '.webp': 'image/webp',
  '.mp3': 'audio/mpeg',
  '.ttf': 'font/ttf',
  '.svg': 'image/svg+xml',
  '.ico': 'image/vnd.microsoft.icon',
}

// The application reads immutable metadata only. In a release container the
// CDN serves the bytes; a named URL can redirect without any network or
// storage authority in the game. Local and test builds still play offline.
const root = resolve(import.meta.dirname, '..')
const mode = process.env.TRACE7_MEDIA_MODE ?? 'local'
if (!['local', 'packed', 'r2'].includes(mode)) throw Error('Unknown media mode')
const media = new Map<string, MediaEntry>()
const objects = new Map<string, MediaEntry>()
const redirects = mode === 'r2'
  ? new (await import('node:sqlite')).DatabaseSync(resolve(root, 'media-redirects.sqlite'), { readOnly: true })
  : undefined
redirects?.exec('PRAGMA cache_size = -256')
const lookup = redirects?.prepare('SELECT lower(hex(digest)) AS hash FROM redirects WHERE path = ?')
if (!redirects) {
  for (const entry of mediaEntries(readFileSync(resolve(root, 'media-manifest.json'), 'utf8'))) {
    media.set(entry.path, entry)
    objects.set(mediaPath(entry), entry)
  }
}
const homeShell = resolve(root, 'public/index.html')
const gameShell = resolve(root, 'public/pages/game.html')
// Only advertise public entry points. Never derive sitemap URLs from visits,
// room invitations, player profiles or shared recordings.
const publicPages = [pagePath({ page: 'home' }), ...Object.values(guidePaths)]
const discovery = new Map([
  ['/robots.txt', (site: string) => `Sitemap: ${site}/sitemap.xml\n`],
  ['/sitemap.xml', (site: string) => [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',
    ...publicPages.map(path => `  <url><loc>${site}${path}</loc></url>`),
    '</urlset>\n',
  ].join('\n')],
])
const assets = new Map(Object.entries({
  '/privacy': 'public/privacy.html',
  '/guides/guide.css': 'public/pages/guide.css',
  '/guides/language.js': 'public/pages/language.js',
  '/manifest.json': 'public/manifest.json', '/rulings.json': 'public/rulings.json',
  '/trace-seven.webmanifest': 'public/site.webmanifest',
  '/join-alerts.js': 'public/join-alerts.js',
  '/game.js': 'public/game.js', '/game.css': 'public/game.css',
}).map(([url, file]) => [url, resolve(root, file)]))
for (const locale of translated)
  assets.set('/languages/' + locale + '.json', resolve(root, 'data/languages/' + locale + '.json'))
for (const guide of guides)
  assets.set(guidePaths[guide], resolve(root, 'public/pages/' + guide + '.html'))
const staticBundle = /^\/static\/([a-f0-9]{64})\.(js|css)$/
// Optional browser modules and data stay at the game origin, including in R2 mode.
// Check the exact body before allowing an immutable cache entry.
const packPath = /^\/packs\/((?:locale|art|historical|rules|rulings)-[a-z]{2}(?:-Han[st])?)\/([a-f0-9]{64})\.json$/
const modulePath = /^\/modules\/(pages|ai|importReplay)\/([a-f0-9]{64})\.js$/
export function isAssetPath(path: string) {
  // Telemetry runs before admission. Classify by shape without querying disk.
  if (lookup && namedPath.test(path)) return true
  return assets.has(path) || discovery.has(path) || media.has(path) || objects.has(path) ||
    staticBundle.test(path) || packPath.test(path) || modulePath.test(path) || !!parsePath(path)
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

export async function serveAsset(req: IncomingMessage, res: ServerResponse, url: string, origin: string, external = mode === 'r2') {
  if (req.method !== 'GET' && req.method !== 'HEAD')
    return void res.writeHead(405, { Allow: 'GET, HEAD' }).end()
  const site = publicOrigin ?? origin
  const document = discovery.get(url)
  if (document) {
    const body = document(site)
    res.writeHead(200, { 'Content-Type': mime[extname(url)], 'Content-Length': Buffer.byteLength(body),
      'Cache-Control': 'public,max-age=3600' })
    return void res.end(req.method === 'HEAD' ? undefined : body)
  }
  // Cloud Connector handles only canonical, query-free asset paths. Keep
  // every other /static/ request a non-cacheable miss at the game origin.
  const module = modulePath.exec(url)
  const pack = module ?? packPath.exec(url)
  const retry = module && req.url?.startsWith(url + '?') && /^\?retry=[1-9]\d{0,5}$/.test(req.url.slice(url.length))
  if ((pack || url.startsWith('/static/')) && req.url !== url && !retry) return void res.writeHead(404).end()
  if (external) {
    if (url.startsWith('/static/')) return void res.writeHead(404).end()
    if (namedPath.test(url)) {
      let sha256
      try {
        sha256 = lookup ? lookup.get(url)?.hash : media.get(url)?.sha256
      } catch {
        return void res.writeHead(503).end()
      }
      if (sha256 === undefined) return void res.writeHead(404).end()
      if (typeof sha256 !== 'string' || !/^[a-f0-9]{64}$/.test(sha256)) return void res.writeHead(503).end()
      return void res.writeHead(307, { Location: mediaPath({ path: url, sha256 }), 'Cache-Control': 'no-store' }).end()
    }
  }
  const canonical = objects.get(url)
  const entry = canonical ?? media.get(url)
  const bundle = staticBundle.exec(url)
  const logical = entry?.path ?? url
  const isFace = entry && (heistArtPaths.has(entry.path) || entry.path.startsWith('/historical/'))
  if (isFace) res.setHeader('Content-Security-Policy', locked + '; img-src data:')
  if (entry && mode === 'local' && logical.startsWith('/historical/')) {
    let svg: Buffer
    try {
      svg = (await import('./archiveFaces.ts')).archivedFace(logical, entry.sha256)
    } catch {
      return void res.writeHead(404).end()
    }
    const etag = 'W/"' + entry.sha256 + '"'
    res.setHeader('Cache-Control', canonical ? 'public,max-age=31536000,immutable' : 'no-cache')
    res.setHeader('ETag', etag)
    if (matchesETag(req, etag)) return void res.writeHead(304).end()
    res.writeHead(200, { 'Content-Type': mime['.svg'], 'Content-Length': Buffer.byteLength(svg) })
    res.end(req.method === 'HEAD' ? undefined : svg)
    return
  }
  const route = !entry && !bundle ? parsePath(url) : undefined
  const path = pack ? resolve(root, 'public/packs', pack[1] + extname(url))
    : entry ? mode === 'packed' ? resolve(root, 'media-objects', objectName(entry))
    : checkoutMediaPath(logical)
    : assets.get(bundle ? '/game.' + bundle[2] : url) ?? (route && (route.page === 'home' ? homeShell : gameShell))
  if (!path) return void res.writeHead(404).end()

  let file: FileHandle | undefined
  try {
    if ((await realpath(path)) !== path) return void res.writeHead(404).end()
    file = await open(path, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK)
    const stat = await file.stat({ bigint: true })
    if (res.destroyed) return
    const size = Number(stat.size)
    if (!stat.isFile() || !size) return void res.writeHead(404).end()

    if (url === '/join-alerts.js') {
      res.setHeader('Content-Security-Policy', locked + "; img-src 'self'")
    } else if (guideAt(url)) {
      res.setHeader('Link', `<${site}${url}>; rel="canonical"`)
      res.setHeader('Content-Security-Policy', locked + "; script-src 'self'; style-src 'self'; img-src 'self'; font-src 'self'; manifest-src 'self'")
    } else if (route) {
      if (route.page === 'home') res.setHeader('Link', `<${site}/>; rel="canonical"`)
      else if ('match' in route || 'room' in route || route.page === 'admin' || route.page === 'archive' ||
          route.page === 'profile' || route.puzzlePage?.section === 'edit' || route.puzzlePage?.section === 'mine')
        res.setHeader('X-Robots-Tag', 'noindex')
      // Safari needs the WebSocket origin explicitly. Only use the validated
      // origin. IPv6 literals are outside the CSP host grammar.
      const ws = origin.includes('[') ? '' : ' ' + origin.replace(/^http/, 'ws')
      const worker = origin.includes('[') ? "'self'" : origin + '/join-alerts.js'
      res.setHeader('Content-Security-Policy', locked +
        gameSources + "; img-src 'self'; font-src 'self'; media-src 'self'; manifest-src 'self'; worker-src " + worker + "; connect-src 'self'" + ws +
        ' https://netrunnerdb.com/api/2.0/public/decklist/ https://netrunnerdb.com/api/2.0/public/deck/' +
        ' https://nrdb.reteki.fun/api/2.0/public/decklist/')
    }

    const voice = logical.startsWith('/voice/')
    const art = logical.startsWith('/art/')
    const hash = await contentHash(path, file, stat)
    const oldBundle = (url === '/game.js' || url === '/game.css') && req.url?.startsWith(url + '?v=')
    if ((oldBundle && req.url !== url + '?v=' + hash) || (bundle && bundle[1] !== hash) || (pack && pack[2] !== hash) ||
        ((art || canonical || isFace) && hash !== entry?.sha256))
      return void res.writeHead(404).end()
    const cache = art || canonical || bundle || pack ? 'public,max-age=31536000,immutable' : 'no-cache'
    const tag = `W/"${hash}"`
    if (matchesETag(req, tag))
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

function matchesETag(req: IncomingMessage, tag: string) {
  return req.headers['if-none-match']?.split(',').some(v => [tag, tag.slice(2), '*'].includes(v.trim()))
}
