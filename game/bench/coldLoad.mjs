// Optional measurement over real compressed HTTP. See ../COLD_LOAD.md.
import test from 'node:test'
import assert from 'node:assert/strict'
import { once } from 'node:events'
import { accessSync, constants, lstatSync } from 'node:fs'
import { createServer, request } from 'node:http'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createGzip } from 'node:zlib'
import { library } from '../lists.ts'
import media from '../media-manifest.json' with { type: 'json' }
import { openings, prepareOpenings } from '../rust/seeded.mjs'
import { mediaPath } from '../server/mediaManifest.ts'
import { localServer, peerSeat, session, testDB } from '../tests/server/testServer.ts'

const reference = process.argv[2] === '--reference'
if (process.argv.length !== (reference ? 3 : 2) || process.versions.bun)
  throw Error('Usage: node --experimental-strip-types bench/coldLoad.mjs [--reference]')
const rounds = Number(process.env.ROUNDS ?? 5)
assert(Number.isSafeInteger(rounds) && rounds > 0, 'Expected a positive integer for ROUNDS')
const game = fileURLToPath(new URL('../', import.meta.url))
const socket = game + '.postgres'
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' + Buffer.from(socket).toString('hex').replace(/../g, '%$&')
if (process.env.TEST_DATABASE_URL || process.env.DATABASE_URL !== local || !lstatSync(socket).isDirectory())
  throw Error('Run ./postgres run with DATABASE_URL and TEST_DATABASE_URL unset on this checkout.')
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright')
if (reference) delete process.env.TRACE7_SERVER
else {
  const binary = resolve(process.env.CARGO_TARGET_DIR || game + 'rust/target', 'release/trace7-server')
  accessSync(binary, constants.X_OK)
  process.env.TRACE7_SERVER = binary
  prepareOpenings()
}

// Keep one game in each lobby regardless of the number of samples. Only the
// test harness can choose a Rust deal. Restart the release binary to serve it.
async function opening(t) {
  const database = await testDB(t)
  const { db, url } = database
  const env = {
    ...Object.fromEntries(Object.keys(process.env).map(key => [key, undefined])),
    PATH: process.env.PATH, HOST: '127.0.0.1', PORT: '0', DATABASE_URL: url,
  }
  const boot = () => localServer(t, env, database)
  const bootstrap = await boot()
  const seats = {}
  for (const [side, name, deck] of [['corp', 'Lex', 'spar-hb'], ['runner', 'Kai', 'spar-anarch']]) {
    const player = await bootstrap.peer(name)
    player.ws.close()
    seats[side] = { ...peerSeat(name), deck: library[deck] }
  }
  await bootstrap.stop()
  const title = 'Cold load', room = 'cold', options = { room, seed: 'cold', private: true, format: 'standard' }
  let id
  if (reference) {
    const { matchStore } = await import('../server/matchStore.ts')
    const store = matchStore(db)
    const match = await store.create(seats, title, options)
    id = match.id
    await store.saveRoom({ id: room, format: options.format, private: true, title, seats, match: id })
  } else {
    const ids = await openings(database, [{ seats, title, options }])
    id = ids[0]
  }
  const server = await boot()
  const corp = await server.peer('Lex'), runner = await server.peer('Kai')
  t.after(() => { corp.ws.close(); runner.ws.close() })
  const table = await corp.send('inspect', { room })
  assert.equal(table.match, id)
  assert.equal(table.format, 'standard')
  assert.equal(table.private, true)
  const { brief } = await session(id).watch(corp)
  assert.equal(brief.revision, 0)
  assert.deepEqual(brief.deckFormats, { corp: 'standard', runner: 'standard' })
  return { id, corp, url: await compressedOrigin(t, server.url()) }
}

// A content hash can be shared by more than one printing or language.
const prints = new Map()
for (const entry of media.assets) {
  const language = /^\/(?:translations|historical)\/([^/]+)\//.exec(entry.path)?.[1]
    ?? (entry.path.startsWith('/art/objects/') ? 'en' : undefined)
  if (!language) continue
  for (const path of [entry.path, mediaPath(entry)]) {
    if (!prints.has(path)) prints.set(path, new Set())
    prints.get(path).add(language)
  }
}

// The checkout serves uncompressed assets. Put gzip on the wire so the
// browser throttles encoded bytes, including lazy requests, as at the edge.
async function compressedOrigin(t, origin) {
  const host = new URL(origin).host
  const proxy = createServer((req, res) => {
    if (req.headers.host !== '127.0.0.1:' + proxy.address().port) return res.writeHead(403).end()
    const headers = { ...req.headers, host }
    if (headers.origin === 'http://' + req.headers.host) headers.origin = origin
    const upstream = request(origin, { path: req.url, method: req.method, headers }, reply => {
      const headers = reply.headers
      const gzip = reply.statusCode === 200 && /html|javascript|css|json|svg/.test(headers['content-type'])
      if (gzip) {
        delete headers['content-length']
        headers['content-encoding'] = 'gzip'
      }
      res.writeHead(reply.statusCode, headers)
      if (gzip) reply.pipe(createGzip()).pipe(res)
      else reply.pipe(res)
    })
    upstream.on('error', () => res.destroy())
    req.pipe(upstream)
  })
  proxy.on('upgrade', (req, socket, head) => {
    if (req.headers.origin !== 'http://127.0.0.1:' + proxy.address().port) return socket.destroy()
    const upstream = request(origin, { path: req.url, headers: { ...req.headers, host, origin } })
    upstream.on('upgrade', (res, peer, data) => {
      socket.write('HTTP/1.1 101 Switching Protocols\r\n' +
        Object.entries(res.headers).map(([k, v]) => k + ': ' + v).join('\r\n') + '\r\n\r\n')
      socket.write(data)
      peer.write(head)
      peer.on('error', () => socket.destroy())
      socket.on('error', () => peer.destroy())
      peer.pipe(socket).pipe(peer)
    })
    upstream.on('error', () => socket.destroy())
    upstream.end()
  })
  proxy.listen(0, '127.0.0.1')
  await once(proxy, 'listening')
  t.after(() => proxy.close())
  return 'http://127.0.0.1:' + proxy.address().port
}

// CDP timestamps and NavigationStart share a monotonic clock. Record the
// first board delivery without modifying the client or logging frame contents.
async function timeline(cdp, page) {
  await cdp.send('Performance.enable')
  const stamps = {}
  cdp.on('Network.webSocketWillSendHandshakeRequest', e => { stamps.connect ??= e.timestamp })
  cdp.on('Network.webSocketFrameSent', ({ timestamp, response }) => {
    if (response.opcode !== 1) return
    const { op } = JSON.parse(response.payloadData)
    if (op === 'hello' || op === 'watch') stamps[op] ??= timestamp
  })
  cdp.on('Network.webSocketFrameReceived', ({ timestamp, response }) => {
    if (response.opcode !== 1) return
    const msg = JSON.parse(response.payloadData)
    if (msg.hello) stamps.welcome ??= timestamp
    if (msg.snapshot || msg.value?.view) stamps.snapshot ??= timestamp
  })
  return async () => {
    const { metrics } = await cdp.send('Performance.getMetrics')
    const start = metrics.find(m => m.name === 'NavigationStart').value
    const socket = Object.fromEntries(Object.entries(stamps).map(([k, t]) => [k, Math.round((t - start) * 1000)]))
    const resources = await page.evaluate(() =>
      [...performance.getEntriesByType('navigation'), ...performance.getEntriesByType('resource')]
        .map(e => ({
          path: e.entryType === 'navigation' ? 'html' : new URL(e.name).pathname,
          start: Math.round(e.startTime), firstByte: Math.round(e.responseStart),
          end: Math.round(e.responseEnd), bytes: e.encodedBodySize,
        })))
    return { socket, resources }
  }
}

const backend = reference ? 'typescript' : 'rust'
const locale = process.env.LOCALE ?? 'en'
for (let round = 1; round <= rounds; round++) {
  test(`cold Standard board (${backend}, ${round})`, async t => {
    const { id, corp, url } = await opening(t)
    const [name, value] = corp.cookie.split('=')
    const browser = await chromium.launch({ executablePath: process.env.CHROMIUM })
    try {
      const page = await browser.newPage({
        viewport: { width: 390, height: 844 }, deviceScaleFactor: 3,
        isMobile: true, hasTouch: true, locale,
      })
      await page.context().addCookies([{ url, name, value }])
      await page.addInitScript(() => { localStorage.homeScreenTipDismissed = '1' })
      const errors = []
      const requests = [], otherPrints = []
      const selectedPacks = ['/packs/locale-' + locale + '/', '/packs/art-' + locale + '/']
      page.on('pageerror', e => errors.push(e.message))
      page.on('request', r => {
        const path = new URL(r.url()).pathname
        if (/\.(?:js|css|json)$/.test(path)) requests.push(path)
        if (prints.has(path) && !prints.get(path).has(locale)) otherPrints.push(path)
        if (path.endsWith('.json')) {
          const selected = path === '/languages/' + locale + '.json' || selectedPacks.some(prefix => path.startsWith(prefix))
          if (locale === 'en' || !selected) errors.push('Unexpected data ' + path)
        }
      })
      const cdp = await page.context().newCDPSession(page)
      await cdp.send('Network.enable')
      const times = process.env.TIMELINE === '1' ? await timeline(cdp, page) : undefined
      await cdp.send('Network.setCacheDisabled', { cacheDisabled: true })
      await cdp.send('Network.emulateNetworkConditions', {
        offline: false, latency: 150, downloadThroughput: 200000,
        uploadThroughput: 93750, connectionType: 'cellular4g',
      })
      await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 })
      await page.goto(url + '/match/' + id, { waitUntil: 'commit' })
      const keep = 'html[lang="' + locale + '"] .table [data-kind="keep"]'
      const playableMs = await page.waitForFunction(selector => {
        const button = document.querySelector(selector)
        if (!button || button.disabled) return false
        // Older builds set lang and translate basic labels before the full
        // catalog finishes. Include the selected catalog in both builds.
        if (document.documentElement.lang !== 'en' && !performance.getEntriesByType('resource')
          .some(e => /\/languages\/|\/packs\/locale-/.test(e.name) && e.encodedBodySize)) return false
        const { x, y, width, height } = button.getBoundingClientRect()
        return width && height && button.contains(document.elementFromPoint(x + width / 2, y + height / 2))
          && Math.round(performance.now())
      }, keep, { timeout: 90000 })
      const art = await page.evaluate(async () => {
        const faces = [...document.querySelectorAll('.table img.cardart')]
        await Promise.all(faces.map(img => img.decode()))
        return { artMs: Math.round(performance.now()), paths: faces.map(img => new URL(img.currentSrc).pathname) }
      })
      assert.equal(art.paths.length, 5)
      for (const path of art.paths) assert(prints.get(path)?.has(locale), 'Wrong print ' + path)
      await page.locator(keep).tap()
      await page.locator('.table[data-revision="1"]').waitFor()
      const sample = await page.evaluate(() => ({
        acceptedMs: Math.round(performance.now()),
        firstPaintMs: Math.round(performance.getEntriesByName('first-paint')[0].startTime),
        contentPaintMs: Math.round(performance.getEntriesByName('first-contentful-paint')[0].startTime),
        assets: performance.getEntriesByType('resource').filter(e => /\.(js|css|json)(\?|$)/.test(e.name))
          .map(e => [new URL(e.name).pathname, e.encodedBodySize, e.decodedBodySize]),
      }))
      assert.equal((await session(id).watch(corp)).brief.revision, 1)
      assert.deepEqual(requests.sort(), sample.assets.map(([path]) => path).sort(), 'Incomplete download count')
      assert.equal(requests.filter(p => p.endsWith('.js')).length, 1, 'Unexpected script')
      assert.equal(requests.filter(p => p.endsWith('.css')).length, 1, 'Unexpected stylesheet')
      if (process.env.ALLOW_ENGLISH_ART === '1') assert(otherPrints.every(p => prints.get(p).has('en')))
      else assert.deepEqual(otherPrints, [])
      assert.deepEqual(errors, [])
      console.log(JSON.stringify({ backend, locale, round, chrome: browser.version(), playableMs: await playableMs.jsonValue(),
        artMs: art.artMs, faces: art.paths.length, otherPrints: otherPrints.length, ...sample, timeline: await times?.() }))
    } finally { await browser.close() }
  })
}
