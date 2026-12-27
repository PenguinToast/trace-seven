import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFile, writeFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { resolve } from 'node:path'
import { test, type TestContext } from 'node:test'
import { pathToFileURL } from 'node:url'
import { cards } from '../../catalog.ts'
import { pagePath, parsePath, type PagePath } from '../../routes.ts'
import { securityHeaders, serveAsset } from '../../server/files.ts'
import { mediaEntries, mediaPath, objectName, type MediaEntry } from '../../server/mediaManifest.ts'
import { script } from '../../story/recordedLines.ts'
import { fullArt } from '../../ui/cards/cardArt.ts'

const media = mediaEntries(await readFile(new URL('../../media-manifest.json', import.meta.url), 'utf8'))

function mediaHash(path: string, body: Buffer) {
  const entry = media.find(x => x.path === path)
  assert.ok(entry, path)
  const digest = createHash('sha256').update(body).digest('hex')
  assert.equal(body.length, entry.size, path)
  assert.equal(digest, entry.sha256, path)
  return digest
}

// In BuildKit the full source tree is read-only and media-objects is temporary.
// Stage each requested body before issuing HTTP so the packed server runs unchanged.
async function packedSource(source: string) {
  assert.equal(process.env.TRACE7_MEDIA_MODE, 'packed')
  const { readMedia } = await import(pathToFileURL(resolve(source, 'deploy/stage-media.mjs')).href)
  const routes = new Map<string, MediaEntry>()
  for (const entry of media) {
    routes.set(entry.path, entry)
    routes.set(mediaPath(entry), entry)
  }
  const staged = new Map<string, Promise<void>>()
  async function stage(entry: MediaEntry) {
    const { bytes, sha256 } = readMedia(entry.path)
    assert.equal(sha256, mediaHash(entry.path, bytes), entry.path)
    await writeFile(new URL('../../media-objects/' + objectName(entry), import.meta.url), bytes)
  }
  return (path: string) => {
    const entry = routes.get(path.split('?')[0])
    if (!entry) return
    const key = objectName(entry)
    if (!staged.has(key)) staged.set(key, stage(entry))
    return staged.get(key)
  }
}

const stageRequest = process.env.TRACE7_PACKED_SOURCE && await packedSource(process.env.TRACE7_PACKED_SOURCE)

async function host(t: TestContext, externalMedia?: boolean) {
  const server = createServer((req, res) => {
    securityHeaders(res, true)
    void serveAsset(req, res, req.url!.split('?')[0], 'https://table.example', externalMedia)
  })
  await new Promise<void>(done => server.listen(0, '127.0.0.1', done))
  t.after(() => server.close())
  const port = (server.address() as AddressInfo).port
  return async (path: string, init?: RequestInit) => {
    if (stageRequest && !externalMedia) await stageRequest(path)
    return fetch('http://127.0.0.1:' + port + path, init)
  }
}

test('Only allowlisted assets are exposed and the privacy page cannot run scripts', async t => {
  const get = await host(t)
  for (const path of ['/rules', '/voice-auditions.html', '/voice/preview.mp3', '/game.js.map', '/pages/game.html', '/guides/unknown']) {
    const r = await get(path)
    assert.equal(r.status, 404)
    assert.equal(r.headers.get('cache-control'), 'no-store')
    assert.equal(r.headers.get('x-content-type-options'), 'nosniff')
    assert.match(r.headers.get('content-security-policy')!, /default-src 'none'/)
  }
  assert.equal((await get('/', { method: 'POST' })).status, 405)
  for (const path of ['/', '/index.html', '/privacy']) {
    const r = await get(path, { method: 'HEAD' })
    assert.equal(r.status, 200)
    const csp = r.headers.get('content-security-policy')!
    assert.match(csp, /frame-ancestors 'none'/)
    assert.equal(r.headers.get('cross-origin-resource-policy'), 'same-origin')
    if (path === '/privacy') {
      assert.match(csp, /default-src 'none'/)
      assert.doesNotMatch(csp, /script-src/)
    } else {
      assert.match(csp, /script-src 'self'/)
      assert.equal(csp.split('connect-src ')[1].split(';')[0],
        "'self' wss://table.example https://netrunnerdb.com/api/2.0/public/decklist/ https://netrunnerdb.com/api/2.0/public/deck/" +
        " https://nrdb.reteki.fun/api/2.0/public/decklist/")
      assert.doesNotMatch(csp, /unsafe-inline|unsafe-eval/)
    }
  }
})

test('Only the public home and guides advertise entry points, even before the app connects', async t => {
  const get = await host(t, true)
  const base = process.env.PUBLIC_ORIGIN || 'https://table.example'
  const robots = await get('/robots.txt')
  assert.ok((await robots.text()).split('\n').includes('Sitemap: ' + base + '/sitemap.xml'))
  const map = await get('/sitemap.xml')
  assert.match(map.headers.get('content-type')!, /application\/xml/)
  const urls = [...(await map.text()).matchAll(/<loc>([^<]+)<\/loc>/g)].map(m => m[1])
  const targets = new Map([
    ['/guides/learn', '/#learn'], ['/guides/skirmish', '/skirmish'], ['/guides/multiplayer', '/multiplayer'],
  ])
  assert.deepEqual(urls.sort(), ['/', ...targets.keys()].map(path => base + path).sort())
  const titles = new Set<string>()
  for (const path of ['/', '/index.html', ...targets.keys()]) {
    const response = await get(path + '?ref=example')
    assert.equal(response.status, 200)
    assert.equal(response.headers.get('link'), `<${base}${path === '/index.html' ? '/' : path}>; rel="canonical"`)
    const html = await response.text()
    assert.match(html, /<h1>[^<]*Netrunner/)
    const title = html.match(/<title>([^<]+)<\/title>/)?.[1]
    if (targets.has(path)) {
      assert.equal(title, html.match(/<h1>([^<]+)<\/h1>/)![1] + ' · Trace Seven')
      titles.add(title)
      assert.match(html, /<meta name="description" content="[^"]+"/)
      assert.match(html, /href="\/guides\/guide\.css\?v=/)
      assert.doesNotMatch(response.headers.get('content-security-policy')!, /connect-src/)
      assert.doesNotMatch(html, /<script[^>]+src="\/static\//)
    } else assert.equal(title, 'Trace Seven')
    const links = [...html.matchAll(/<a href="([^"]+)"/g)].map(m => m[1])
    assert.deepEqual(links, targets.has(path) ? ['/', targets.get(path)] : [...targets.keys()])
  }
  assert.equal(titles.size, targets.size)
  for (const path of ['/match/a1', '/match/a1/replay', '/replay/a1', '/multiplayer/room', '/multiplayer/room/decks',
    '/profile', '/profile/personalize', '/profile/achievements', '/admin', '/history', '/puzzles/edit/a1', '/puzzles/mine']) {
    const response = await get(path)
    assert.equal(response.headers.get('x-robots-tag'), 'noindex')
    assert.equal(response.headers.get('link'), null)
  }
})

test('Game links round-trip through the browser routes and serve only the app shell on reload', async t => {
  const get = await host(t, true)
  const home = await get('/')
  const shell = await (await get('/skirmish')).text()
  assert.match(shell, /<div id="root"><main class="openingGame" role="status">/)
  const csp = home.headers.get('content-security-policy')!
  for (const tag of ['style', 'script']) {
    const bytes = shell.match(new RegExp(`<${tag}>(.*?)</${tag}>`, 's'))![1]
    const digest = createHash('sha256').update(bytes).digest('base64')
    assert.ok(csp.split(tag + '-src ')[1].split(';')[0].includes("'sha256-" + digest + "'"))
  }
  const routes: PagePath[] = [
    { page: 'camp' }, { page: 'practice' }, { page: 'heist' }, { page: 'safehouse' }, { page: 'puzzles' },
    { page: 'lobby' }, { page: 'deck' }, { page: 'archive' },
    { page: 'lobby', room: 'rm_A-b' }, { page: 'deck', room: 'rm_A-b' },
    { page: 'profile', profileTab: 'personalize' },
    { page: 'table', match: 'a1' }, { page: 'table', match: 'a1', replay: true }, { page: 'shared', match: 'a1' },
  ]
  for (const route of routes) {
    const path = pagePath(route)
    assert.deepEqual(parsePath(path), route)
    const r = await get(path + '?move=9')
    assert.equal(r.status, 200, path)
    assert.equal(r.headers.get('content-security-policy'), home.headers.get('content-security-policy'))
    assert.equal(r.headers.get('cache-control'), 'no-cache')
    assert.equal(await r.text(), shell)
  }
  assert.deepEqual(parsePath('/match/a1/replay/'), { page: 'table', match: 'a1', replay: true })
  assert.deepEqual(parsePath('/index.html'), { page: 'home' })
  for (const path of ['/replay/', '/match/a1/decks', '/multiplayer//decks', '/multiplayer/a1/replay',
    '/match/a1/replay/extra', '/replay/a%2Fb', '/replay/' + 'a'.repeat(81), '/decks/nope', '/unknown']) {
    assert.equal(parsePath(path), undefined)
    const r = await get(path)
    assert.equal(r.status, 404, path)
    assert.doesNotMatch(r.headers.get('content-security-policy')!, /script-src/)
  }
})

test('Mutable files revalidate, while catalog image hashes cache across games', async t => {
  const get = await host(t)
  const f = Object.values(cards)[0]
  for (const path of ['/', '/back-orbit.webp', '/back-koi.webp', f.art, fullArt(f.art)]) {
    const first = await get(path)
    assert.equal(first.status, 200, path)
    const bytes = Buffer.from(await first.arrayBuffer())
    const hash = path === '/' ? createHash('sha256').update(bytes).digest('hex') : mediaHash(path, bytes)
    assert.equal(first.headers.get('etag'), `W/"${hash}"`)
    const cached = await get(path, { headers: { 'If-None-Match': first.headers.get('etag')! } })
    assert.equal(cached.status, 304)
    assert.match(cached.headers.get('cache-control')!, path.startsWith('/art/') ? /immutable/ : /no-cache/)
    assert.equal(cached.headers.get('content-security-policy'), first.headers.get('content-security-policy'))
  }
})

test('Current bundles cache under the exact content hash and unknown versions return a cache miss', async t => {
  const get = await host(t)
  const shell = await (await get('/')).text()
  for (const name of ['catalog.js', 'game.js', 'game.css']) {
    const bytes = await readFile(new URL('../../public/' + name, import.meta.url))
    if (name !== 'catalog.js') {
      const raw = await get('/' + name)
      assert.equal(raw.headers.get('cache-control'), 'no-cache')
      assert.deepEqual(Buffer.from(await raw.arrayBuffer()), bytes)
    }
    const digest = createHash('sha256').update(bytes).digest()
    const hash = digest.toString('hex')
    const extension = name.split('.')[1]
    const current = '/static/' + hash + '.' + extension
    const noncanonical = await get(current + '?v=other')
    assert.equal(noncanonical.status, 404)
    assert.equal(noncanonical.headers.get('cache-control'), 'no-store')
    const script = extension === 'js'
    const tags = script ? shell.match(/<script\b[^>]*>/gi) : shell.match(/<link\b[^>]*>/gi)
    const links = (tags ?? []).map(tag => Object.fromEntries(
      [...tag.matchAll(/\s([\w-]+)="([^"]*)"/g)].map(([, key, value]) => [key, value]),
    )).filter(attrs => script ? attrs.src : attrs.rel?.split(/\s+/).includes('stylesheet'))
    assert.equal(links.length, script ? 2 : 1)
    const attrs = links[name === 'game.js' ? 1 : 0]
    assert.equal(script ? attrs.src : attrs.href, current)
    assert.equal(attrs.integrity, 'sha256-' + digest.toString('base64'))
    if (script) {
      assert.equal(attrs.type, 'module')
      assert(!Object.hasOwn(attrs, 'async'))
    }
    const fresh = await get(current, { headers: { 'If-None-Match': '"old-build"' } })
    assert.equal(fresh.status, 200)
    assert.deepEqual(Buffer.from(await fresh.arrayBuffer()), bytes)
    assert.equal(fresh.headers.get('cache-control'), 'public,max-age=31536000,immutable')
    const head = await get(current, { method: 'HEAD' })
    assert.equal(head.status, 200)
    assert.equal(head.headers.get('content-length'), String(bytes.length))
    assert.equal(head.headers.get('etag'), `W/"${hash}"`)
    assert.equal(await head.text(), '')
    const cached = await get(current, { headers: { 'If-None-Match': `W/"${hash}"` } })
    assert.equal(cached.status, 304)
    assert.equal(cached.headers.get('cache-control'), fresh.headers.get('cache-control'))
    const stale = await get('/static/' + '0'.repeat(64) + '.' + extension, {
      redirect: 'manual', headers: { 'If-None-Match': '*' },
    })
    assert.equal(stale.status, 404)
    assert.equal(stale.headers.get('location'), null)
    assert.equal(stale.headers.get('cache-control'), 'no-store')
  }
})

test('Lazy packs stay available at the game origin and cannot mix releases or languages', async t => {
  const get = await host(t, true)
  const shell = await (await get('/')).text()
  for (const key of ['locale-zh-Hant', 'art-zh-Hant', 'historical-en', 'rules-en', 'rulings-zh-Hant']) {
    const bytes = await readFile(new URL('../../public/packs/' + key + '.json', import.meta.url))
    const hash = createHash('sha256').update(bytes).digest('hex')
    const path = '/packs/' + key + '/' + hash + '.json'
    assert.ok(shell.includes('name="pack-' + key + '" content="' + hash + '"'))
    const current = await get(path)
    assert.equal(current.status, 200)
    assert.equal(current.headers.get('content-type'), 'application/json')
    assert.match(current.headers.get('cache-control')!, /immutable/)
    assert.deepEqual(Buffer.from(await current.arrayBuffer()), bytes)
    for (const stale of [path.replace(hash, '0'.repeat(64)), path.replace(/zh-Hant|en/, 'fr'), path + '?v=old']) {
      const miss = await get(stale, { headers: { 'If-None-Match': '*' } })
      assert.equal(miss.status, 404)
      assert.equal(miss.headers.get('cache-control'), 'no-store')
    }
  }
})

test('Release translations follow the live manifest without invalidating either shell', async t => {
  const get = await host(t)
  const { notes } = await (await get('/manifest.json')).json()
  assert.equal(Object.keys(notes).length, 12)
  const shells = await Promise.all(['/', '/skirmish'].map(async path => (await get(path)).text()))
  for (const [locale, hash] of Object.entries(notes)) {
    const files = await readFile(new URL('../../public/packs/notes-' + locale + '.json', import.meta.url))
    assert.equal(createHash('sha256').update(files).digest('hex'), hash)
    const path = '/static/' + hash + '.json'
    const response = await get(path)
    assert.match(response.headers.get('cache-control')!, /immutable/)
    assert.deepEqual(Buffer.from(await response.arrayBuffer()), files)
    assert(shells.every(html => !html.includes(String(hash))))
    assert.equal((await get(path + '?other')).status, 404)
  }
})

test('Optional scripts match the shell, reuse the pinned game and only retry the same verified bytes', async t => {
  const get = await host(t, true)
  const shell = await (await get('/match/example')).text()
  const game = [...shell.matchAll(/src="(\/static\/[a-f0-9]{64}\.js)"/g)][1][1]
  const refs = [...shell.matchAll(/name="module-(\w+)" content="([a-f0-9]{64})"/g)]
  assert.deepEqual(refs.map(m => m[1]).sort(), ['ai', 'importReplay', 'pages'])
  for (const [, name, hash] of refs) {
    const path = '/modules/' + name + '/' + hash + '.js'
    const current = await get(path)
    assert.equal(current.headers.get('content-type'), 'text/javascript')
    assert.match(current.headers.get('cache-control')!, /immutable/)
    const bytes = Buffer.from(await current.arrayBuffer())
    assert.equal(createHash('sha256').update(bytes).digest('hex'), hash)
    assert.ok(bytes.includes(game))
    const retry = await get(path + '?retry=1')
    assert.deepEqual(Buffer.from(await retry.arrayBuffer()), bytes)
    for (const stale of [path.replace(hash, '0'.repeat(64)) + '?retry=1', path + '?v=old']) {
      const miss = await get(stale, { headers: { 'If-None-Match': '*' } })
      assert.equal(miss.status, 404)
      assert.equal(miss.headers.get('cache-control'), 'no-store')
    }
  }
})

test('Campaign audio supports byte probes, suffix ranges and full playback', async t => {
  const get = await host(t)
  const clip = '/voice/' + script.keys().next().value + '.mp3'
  const whole = await get(clip)
  assert.equal(whole.status, 200)
  assert.equal(whole.headers.get('cache-control'), 'no-cache')
  assert.equal(whole.headers.get('content-type'), 'audio/mpeg')
  const bytes = Buffer.from(await whole.arrayBuffer())
  const sha = mediaHash(clip, bytes)
  const immutable = await get('/static/' + sha + '.mp3', { headers: { Range: 'bytes=0-1' } })
  assert.equal(immutable.status, 206)
  assert.match(immutable.headers.get('cache-control')!, /immutable/)
  assert.equal(immutable.headers.get('etag'), `W/"${sha}"`)
  assert.deepEqual(Buffer.from(await immutable.arrayBuffer()), bytes.subarray(0, 2))
  for (const [range, offset] of [['0-1', 0], ['-2', bytes.length - 2]] as const) {
    const part = await get(clip, { headers: { Range: 'bytes=' + range } })
    assert.equal(part.status, 206)
    assert.equal(part.headers.get('content-range'), `bytes ${offset}-${offset + 1}/${bytes.length}`)
    assert.deepEqual(Buffer.from(await part.arrayBuffer()), bytes.subarray(offset, offset + 2))
  }
  const outside = await get(clip, { headers: { Range: `bytes=${bytes.length}-` } })
  assert.equal(outside.status, 416)
  assert.equal(outside.headers.get('cache-control'), 'no-store')
})

test('Only published media names redirect at the production origin, and storage misses do not loop', async t => {
  const local = await host(t)
  const origin = await host(t, true)
  const thumb = media.find(x => x.path.startsWith('/historical/') && !x.path.startsWith('/historical/hd/'))
  assert.ok(thumb, 'Missing historical thumbnail')
  const full = thumb.path.replace('/historical/', '/historical/hd/')
  for (const path of [
    '/back-koi.webp', '/home-art/welcome.webp', '/home-art/campaign-tile.webp',
    '/heist-art/river-dusk-empty.webp', '/heist-art/heist_agenda_workbench.svg', Object.values(cards)[0].art,
    thumb.path, full,
  ]) {
    const response = await local(path)
    assert.equal(response.status, 200)
    const body = Buffer.from(await response.arrayBuffer())
    const hash = mediaHash(path, body)
    const object = '/static/' + hash + path.slice(path.lastIndexOf('.'))
    const canonical = await local(object)
    assert.deepEqual(Buffer.from(await canonical.arrayBuffer()), body)
    assert.match(canonical.headers.get('cache-control')!, /immutable/)
    if (path.endsWith('.svg')) {
      assert.match(canonical.headers.get('content-security-policy')!, /img-src data:/)
      assert.equal(response.headers.get('content-security-policy'), canonical.headers.get('content-security-policy'))
    }
    const alias = await origin(path, { method: 'HEAD', redirect: 'manual' })
    assert.equal(alias.status, 307)
    assert.equal(alias.headers.get('location'), object)
    assert.equal(alias.headers.get('cache-control'), 'no-store')
    const miss = await origin(object, { redirect: 'manual' })
    assert.equal(miss.status, 404)
    assert.equal(miss.headers.get('location'), null)
    assert.equal(miss.headers.get('cache-control'), 'no-store')
  }
  assert.equal((await origin('/heist-art/workbench.webp', { redirect: 'manual' })).status, 404)
  assert.equal((await origin('/back-koi.webp', { method: 'POST', redirect: 'manual' })).status, 405)
})
