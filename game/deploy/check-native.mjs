// Run in each release container's loopback namespace, using Node and the
// expected media manifest from the separate integration client. Pipe the
// synthetic guest session directly from the first probe into the second.
// The transfer pair uses a pending Corp keep so no AI can advance the
// recording between when the reference guest disconnects and cutover.
import assert from 'node:assert/strict'
import { createHash, randomUUID } from 'node:crypto'
import { on, once } from 'node:events'
import { readFileSync } from 'node:fs'
import http from 'node:http'
import { createRequire } from 'node:module'
import { extname } from 'node:path'
import { json, text } from 'node:stream/consumers'
import { setTimeout as wait } from 'node:timers/promises'

const WebSocket = createRequire(new URL('../tests/server/node', import.meta.url))('ws')
const [, , mode, port = '4310'] = process.argv
const opening = mode === 'start' || mode === 'legacy'
const transfer = mode === 'legacy' || mode === 'transferred'
if (!['start', 'resume', 'legacy', 'transferred'].includes(mode) ||
    !/^\d+$/.test(port) || (opening && process.stdout.isTTY))
  throw Error('Pipe start into resume, or legacy into transferred')

const host = 'traceseven.net'
const headers = { host, origin: 'https://' + host, 'x-real-ip': '192.0.2.1', 'x-forwarded-proto': 'https' }
const base = 'http://127.0.0.1:' + port
async function get(path, status = 200, extra = {}) {
  const req = http.get(base + path, {
    headers: { ...headers, ...extra }, agent: false, signal: AbortSignal.timeout(5000),
  })
  const [response] = await once(req, 'response')
  assert.equal(response.statusCode, status, path + ' returned ' + response.statusCode)
  return { headers: response.headers, body: await text(response) }
}

async function ready() {
  for (let i = 0; ; i++) {
    try {
      assert.equal((await get('/healthz')).body, 'ok')
      return
    } catch (error) {
      if (i >= 29 || error.code !== 'ECONNREFUSED') throw error
      await wait(1000)
    }
  }
}

async function assets() {
  const home = await get('/')
  for (const tag of ['script', 'style']) {
    const inline = home.body.match(new RegExp('<' + tag + '>(.*?)</' + tag + '>', 's'))
    assert.ok(inline, 'Missing opening ' + tag)
    const hash = createHash('sha256').update(inline[1]).digest('base64')
    assert.ok(home.headers['content-security-policy'].includes(tag + "-src 'self' 'sha256-" + hash + "'"))
  }
  const { assets } = JSON.parse(readFileSync('media-manifest.json', 'utf8'))
  for (const asset of [
    assets.find(x => x.path.startsWith('/voice/') && x.path.endsWith('.mp3')),
    assets.find(x => x.path.startsWith('/historical/')),
    assets.find(x => x.path === '/trace-192.png'),
  ]) {
    assert.ok(asset, 'Missing redirect fixture')
    const canonical = '/static/' + asset.sha256 + extname(asset.path)
    const alias = await get(asset.path, 307)
    assert.equal(alias.headers.location, canonical)
    assert.equal(alias.headers['cache-control'], 'no-store')
    assert.equal((await get(canonical, 404)).headers['cache-control'], 'no-store')
  }
  assert.equal((await get('/historical/unknown.svg', 404)).headers.location, undefined)
}

async function game(cookie, existing) {
  const socket = new WebSocket('ws://127.0.0.1:' + port + '/', {
    headers: { ...headers, cookie }, handshakeTimeout: 5000,
  })
  const signal = AbortSignal.timeout(20_000)
  const frames = on(socket, 'message', { signal, close: ['close'] })
  async function command(op, args) {
    const id = randomUUID()
    socket.send(JSON.stringify({ op, id, ...args }))
    for (;;) {
      const frame = await frames.next()
      assert.ok(!frame.done, 'Socket closed during ' + op)
      const reply = JSON.parse(frame.value[0])
      if (op === 'hello') {
        assert.ok(reply.hello && reply.connectionId, 'Guest handshake rejected')
        return reply.hello
      }
      if (reply.id !== id) continue
      assert.ok(!reply.error, op + ' rejected')
      return reply.value
    }
  }
  try {
    await once(socket, 'open', { signal })
    const version = await command('hello', { protocol: 1 })
    assert.equal(version, JSON.parse((await get('/manifest.json')).body).version)
    const side = transfer ? 'corp' : 'runner'
    const match = existing?.match ?? await command('solo', {
      side, level: 1, enemy: transfer ? 'starter-runner' : 'starter-corp', opponentSteps: true,
      deck: JSON.parse(readFileSync('data/decks.json', 'utf8'))['starter-' + side],
    })
    const { brief, view, step, readOnly } = await command('watch', { match })
    assert.ok(brief.id === match && brief.side === side && view && !readOnly, 'Guest cannot recover a playable seat')
    if (!transfer) return { match }
    const keep = view.actions.find(a => a.kind === 'keep')
    assert.ok(view.phase === 'mulligan' && keep?.key && Number.isInteger(step), 'Missing opening decision')
    assert.ok(view.runner.hand.every(card => !card.id), 'Hidden opponent hand was disclosed')
    const hand = createHash('sha256').update(JSON.stringify(view.corp.hand.map(card => card.id))).digest('hex')
    if (!existing) return { match, step, hand }
    assert.ok(step === existing.step && hand === existing.hand, 'Migrated guest lost its pending opening')
    await command('move', { match, revision: brief.revision, branch: brief.branch, key: keep.key })
    const next = await command('watch', { match })
    assert.ok(next.step > step && !next.readOnly, 'Migrated guest cannot advance the game')
  } finally {
    socket.terminate()
  }
}

await ready()
await get('/api/account', 403, { origin: 'https://other.example' })
await assets()
const previous = opening ? null : await json(process.stdin)
if (!opening) assert.ok(previous?.cookie && previous?.match, 'Missing prior guest session')
const account = await get('/api/account', 200, previous ? { cookie: previous.cookie } : {})
const guest = account.headers['set-cookie']?.find(value => value.startsWith('__Host-trace7-guest='))
assert.ok(guest && ['Secure', 'HttpOnly', 'SameSite=Strict', 'Path=/'].every(attr => guest.split('; ').includes(attr)))
const cookie = guest.split(';')[0]
assert.ok(!previous || cookie === previous.cookie, 'Second replica rejected the guest')
const result = await game(cookie, previous)
if (opening) process.stdout.write(JSON.stringify({ cookie, ...result }))
else if (transfer) console.log('Native server resumed the pending TypeScript deal and accepted the same guest’s first move.')
else console.log('Native replicas served the browser and media redirects and recovered a guest game.')
