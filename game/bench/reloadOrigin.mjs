// Playwright request routing disables the HTTP cache. Serve two immutable
// generations on the same loopback port, with a fixture for account and
// socket traffic. The reference engine projects the hand and validates Keep.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { readFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { extname, join } from 'node:path'
import { gzipSync } from 'node:zlib'
import { WebSocketServer } from 'ws'
import { walk } from '../rust/rules/driver.mjs'
import { heistEdition } from '../heist/model.ts'
import { library } from '../lists.ts'
import { readMedia } from '../deploy/stage-media.mjs'
import { mediaEntries, mediaPath } from '../server/mediaManifest.ts'
import notes from '../server/releaseNotes.json' with { type: 'json' }

const sha = bytes => createHash('sha256').update(bytes).digest('hex')
const sri = hex => 'sha256-' + Buffer.from(hex, 'hex').toString('base64')
const id = '0123456789abcdef01234567'
const match = '/match/' + id
const types = {
  '.css': 'text/css', '.js': 'text/javascript', '.json': 'application/json', '.ttf': 'font/ttf',
  '.svg': 'image/svg+xml', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.ico': 'image/x-icon',
  '.png': 'image/png', '.mp3': 'audio/mpeg',
}
const media = new Map(mediaEntries(readFileSync('media-manifest.json', 'utf8')).map(e => [mediaPath(e), e]))

export async function reloadOrigin({ directory = 'public', compress = true } = {}) {
  const read = name => readFileSync(join(directory, name), 'utf8')
  const manifest = JSON.parse(read('manifest.json'))
  const main = read('game.js'), style = read('game.css'), table = read('pages/game.html'), home = read('index.html')
  const entry = sha(main)
  // A copy edit changes the entry digest without touching data or CSS.
  const edited = main.replace('"Refresh game"', '"Refresh game!"')
  const next = sha(edited)
  assert.notEqual(entry, next)
  const browser = sha(manifest.browser + next)
  const update = html => html.replace(entry, next).replace(sri(entry), sri(next)).replace(manifest.browser, browser)
  const files = new Map()
  function asset(path, body) {
    const gzip = compress && /\.(js|css|json)$/.test(path)
    files.set(path, { type: types[extname(path)], body: gzip ? gzipSync(body) : Buffer.from(body), gzip })
  }
  asset('/static/' + entry + '.js', main)
  asset('/static/' + next + '.js', edited)
  asset('/static/' + sha(style) + '.css', style)
  if (manifest.opening) {
    const data = read('catalog.js')
    assert.deepEqual(manifest.opening, { script: entry, catalog: sha(data), style: sha(style) })
    asset('/static/' + sha(data) + '.js', data)
  }
  const extra = new Map()
  for (const [, kind, key, hash] of table.matchAll(/name="(pack|module)-([\w-]+)" content="([a-f0-9]{64})"/g)) {
    const ext = kind === 'pack' ? '.json' : '.js'
    extra.set('/' + kind + 's/' + key + '/' + hash + ext, 'packs/' + key + ext)
  }
  for (const [locale, hash] of Object.entries(manifest.notes ?? {}))
    extra.set('/static/' + hash + '.json', 'packs/notes-' + locale + '.json')

  // Prepare both snapshots before timing any loads. Only the first
  // decision is interactive in this browser benchmark.
  const decks = ['spar-hb', 'spar-anarch'].map(key => {
    const { identity, cards } = library[key]
    return { identity, copies: Object.entries(cards).flatMap(([id, count]) => Array(count).fill(id)) }
  })
  const boards = []
  await walk([{ input: { seed: 'cold', format: 'standard', decks, interactive: true, choices: [] } }],
    (_, [corp], step) => {
      boards.push(corp)
      if (step) return null
      const keep = corp.actions.findIndex(a => a.kind === 'keep')
      assert(keep >= 0)
      return keep
    })
  assert.equal(boards.length, 2)
  let current, release, revision
  function reset() {
    current = false
    revision = 0
    release = {
      browser: manifest.browser, notes: structuredClone(manifest.notes), opening: structuredClone(manifest.opening),
      started: Date.now(), live: { number: 2, commit: 'b'.repeat(40), notes: notes.at(-1) },
      earlier: [{ number: 1, commit: 'a'.repeat(40), notes: notes.at(-2) }],
    }
  }
  reset()
  const brief = () => ({
    id, title: 'Reload', at: release.started, side: 'corp', branch: 0, revision, level: 0,
    shared: false, share: false, rematch: false, deckFormats: { corp: 'standard', runner: 'standard' },
  })
  const snapshot = () => ({ brief: brief(), view: boards[revision], undo: false })
  const server = createServer((req, res) => {
    if (req.headers.host !== host) return res.writeHead(403).end()
    const path = req.url
    res.setHeader('Cache-Control', 'no-store')
    if (path === '/' || path === match) {
      const html = path === '/' ? home : table
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Content-Encoding': 'gzip', 'Cache-Control': 'no-cache' })
      return res.end(gzipSync(current ? update(html) : html))
    }
    if (path === '/api/account' || path === '/api/account?passive')
      return res.writeHead(200, { 'Content-Type': 'application/json' }).end('{"user":null}')
    if (!files.has(path)) {
      let body
      if (extra.has(path)) body = read(extra.get(path))
      else if (media.has(path)) body = readMedia(media.get(path).path).bytes
      else return res.writeHead(404).end()
      assert(path.includes(sha(body)), 'Mismatched test asset ' + path)
      asset(path, body)
    }
    const { body, type, gzip } = files.get(path)
    res.writeHead(200, {
      'Content-Type': type, 'Content-Length': body.length, 'Cache-Control': 'public, max-age=31536000, immutable',
      ...(gzip && { 'Content-Encoding': 'gzip' }),
    }).end(body)
  })
  const ws = new WebSocketServer({ server, verifyClient: ({ origin }) => origin === url })
  ws.on('connection', peer => {
    const send = packet => peer.send(JSON.stringify(packet))
    peer.on('message', raw => {
      const m = JSON.parse(raw)
      if (m.op === 'hello') send({ hello: manifest.version, connectionId: id, release, heistEdition, lobby: { games: [brief()], rooms: [] } })
      else if (m.op === 'watch' && m.match === id) send({ id: m.id, value: snapshot() })
      else if (m.op === 'move') {
        assert.equal(m.match, id)
        assert.equal(m.revision, revision)
        assert.equal(revision, 0)
        assert.equal(m.key, boards[0].actions.find(a => a.kind === 'keep').key)
        revision++
        send({ snapshot: snapshot() })
        send({ id: m.id, value: revision })
      } else if (m.id) send({ id: m.id })
    })
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  const host = '127.0.0.1:' + server.address().port
  const url = 'http://' + host
  function reconnect() {
    for (const peer of ws.clients) peer.close(1012)
  }
  return {
    url, match: url + match, entry, next, reset, reconnect,
    get release() { return release },
    get revision() { return revision },
    upgrade() {
      current = true
      release.browser = browser
      release.live.number++
      if (release.opening) release.opening.script = next
      reconnect()
    },
    async close() {
      for (const peer of ws.clients) peer.terminate()
      ws.close()
      server.close()
      await once(server, 'close')
    },
  }
}
