// The two servers share only a deterministic opening. Every subsequent
// action, notification, checkpoint and restore goes through that server.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { channel } from 'node:diagnostics_channel'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { WebSocket } from 'ws'
import { decks } from '../../catalog.ts'
import { sides } from '../../protocol.ts'
import { digest, secret } from '../../server/accounts/credentials.ts'
import { saveTiming } from '../../server/accounts/timing.ts'
import { matchStore } from '../../server/matchStore.ts'
import { publicOrigin } from '../../tests/server/publicServer.ts'
import { localServer, peerSeat, session } from '../../tests/server/testServer.ts'
import { decodeLiveFrame } from '../../ui/liveMessages.ts'
import { openings } from '../../rust/seeded.mjs'
import { disposable } from './database.mjs'

const root = fileURLToPath(new URL('../../', import.meta.url))
const release = resolve(process.env.CARGO_TARGET_DIR || resolve(root, 'rust/target'), 'release')
const timeout = 30_000

// localServer owns process cleanup. Observe only the child it spawns and
// sample its counters outside timed requests, never all system processes.
async function launching(boot) {
  const children = channel('child_process')
  let proc
  const identify = event => { proc = event.process }
  children.subscribe(identify)
  try {
    const value = await boot()
    return { value, pid: proc?.pid }
  } finally {
    children.unsubscribe(identify)
  }
}

function usage(pid) {
  if (!pid) return null
  try {
    const [rss, cpu] = execFileSync('/bin/ps', ['-o', 'rss=,time=', '-p', String(pid)], {
      encoding: 'utf8', env: { LC_ALL: 'C' }, stdio: ['ignore', 'pipe', 'ignore'],
    }).trim().split(/\s+/)
    const cpuMs = Math.round(1000 * cpu.split(':').reduce((t, part) => t * 60 + Number(part), 0))
    return Number.isFinite(cpuMs) ? { cpuMs, rssKiB: Number(rss) } : null
  } catch {
    return null
  }
}

// Single decoder per client. Correlate the solicited reply and unsolicited
// owner snapshots independently, even when they arrive in opposite order.
async function connect(server, game, side, ip) {
  const cookie = game.cookies[side]
  const ws = new WebSocket(server.url().replace(/^http/, 'ws'), {
    origin: publicOrigin, handshakeTimeout: timeout,
    headers: { host: new URL(publicOrigin).host, 'x-forwarded-proto': 'https', 'x-real-ip': ip, cookie },
  })
  const waits = new Map()
  function wait(key) {
    if (ws.readyState > WebSocket.OPEN) return Promise.reject(Error('Closed socket'))
    assert(!waits.has(key))
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => waits.get(key)?.(Error('Socket timeout')), timeout)
      waits.set(key, (error, value) => {
        clearTimeout(timer)
        waits.delete(key)
        if (error) reject(error)
        else resolve(value)
      })
    })
  }
  function fail(error) {
    for (const finish of waits.values()) finish(error)
  }
  ws.on('error', fail)
  ws.on('close', code => fail(Error('Socket closed ' + code)))
  ws.on('message', data => {
    try {
      const frame = decodeLiveFrame(JSON.parse(data.toString()))
      if (frame.hello) waits.get('hello')?.()
      if (frame.id) waits.get(frame.id)?.(frame.error ? Error(frame.error) : undefined, frame.value)
      if (frame.snapshot?.brief.id === game.id) waits.get(frame.snapshot.brief.revision)?.(null, frame.snapshot)
    } catch (error) {
      fail(error)
    }
  })
  const hello = wait('hello')
  const token = game.keys[side]
  ws.on('open', () => ws.send(JSON.stringify({ op: 'hello', protocol: 1, user: token })))
  await hello
  return {
    ws, token, cookie, next: wait,
    send(op, fields = {}, id = randomUUID()) {
      const result = wait(id)
      ws.send(JSON.stringify({ op, ...fields, id }))
      return result
    },
  }
}

// Limit simultaneous unauthenticated handshakes. Once all sessions are
// established every match can have an independent move in flight.
export async function joinAll(games, join) {
  const queue = games.values()
  await Promise.all(Array.from({ length: Math.min(games.length, 6) }, async () => {
    for (const game of queue) await join(game)
  }))
}

export async function fixture(t, { lane, count, timing = 'smart', spectators = false, solo, debug = false,
  peerIndex = i => i, metricsPort,
  seeds = Array.from({ length: count }, (_, i) => 'socket-bench-' + i) }) {
  assert.equal(process.versions.bun, undefined)
  assert(['ts', 'rust'].includes(lane))
  assert(['smart', 'manual'].includes(timing))
  assert(Number.isInteger(count) && count > 0 && count <= 128 && seeds.length === count)
  const native = lane === 'rust'
  const binary = resolve(release, debug ? '../debug/trace7-server' : 'trace7-server')
  const select = () => {
    if (native) process.env.TRACE7_SERVER = binary
    else delete process.env.TRACE7_SERVER
  }
  select()
  const database = await disposable(t, native ? resolve(release, 'trace7-init') : undefined)
  const { db, url, owner } = database
  const env = {
    ...Object.fromEntries(Object.keys(process.env).map(key => [key, undefined])),
    ...database.env, PATH: process.env.PATH, PUBLIC_ORIGIN: publicOrigin,
    PORT: '0', HOST: '127.0.0.1', AI_DELAY: '20', DATABASE_URL: url,
  }
  const bootstrap = await localServer(t, env, database)
  const deals = []
  const games = []
  for (const [i, seed] of seeds.entries()) {
    const room = 'load' + i
    const keys = { corp: 'North' + i, runner: 'South' + i }
    const seats = {}, cookies = {}
    for (const side of sides) {
      // Separate tabs may play several rooms under one registered account.
      const index = peerIndex(i, side)
      assert(Number.isInteger(index) && index >= 0 && index <= i)
      if (index < i) keys[side] = games[index].keys[side]
      const seat = peerSeat(keys[side])
      seats[side] = { ...seat, deck: decks['starter-' + side] }
      if (index < i) {
        cookies[side] = games[index].cookies[side]
        continue
      }
      const token = secret()
      cookies[side] = '__Host-netrunner=' + token
      await db.query("INSERT INTO accounts (owner, username, recovery, profile) VALUES ($1,$2,$3,'{}')",
        [seat.owner, seat.name, digest(secret())])
      await db.query("INSERT INTO sessions VALUES ($1,$2,now() + interval '1 hour')",
        [digest(publicOrigin + '\0' + token), seat.owner])
      if (timing === 'manual') await saveTiming(db, seat.owner, side, { manualWindows: true })
    }
    const viewing = spectators ? { spectators: true, publicSpectators: true } : {}
    deals.push({ seats, title: room, options: { room, seed, ...viewing } })
    games.push({ room, keys, cookies })
  }
  if (solo) {
    const peer = await bootstrap.peer(solo.key)
    peer.ws.terminate()
    deals.push(solo.deal)
  }
  await bootstrap.stop()
  let ids
  if (native) {
    ids = await openings(database, deals)
  } else {
    const store = matchStore(db)
    ids = []
    for (const { seats, title, options } of deals) {
      const { id } = await store.create(seats, title, options)
      ids.push(id)
      if (options.room) await store.saveRoom({ id: options.room, format: 'starter', seats,
        private: true, title, match: id, spectators: options.spectators, publicSpectators: options.publicSpectators })
    }
  }
  for (const [i, game] of games.entries()) Object.assign(game, { id: ids[i], ...session(ids[i]) })
  if (metricsPort !== undefined) {
    assert(native && Number.isInteger(metricsPort) && metricsPort > 0 && metricsPort <= 65535)
    env.OTEL_EXPORTER_OTLP_METRICS_ENDPOINT = 'http://127.0.0.1:' + metricsPort + '/v1/metrics'
  }
  select()
  let { value: server, pid } = await launching(() => localServer(t, env, database))
  const sockets = new Set()
  let address = 0
  async function alias(game, side) {
    const index = address++
    const peer = await connect(server, game, side, '198.18.' + Math.floor(index / 250) + '.' + (index % 250 + 1))
    sockets.add(peer.ws)
    peer.ws.once('close', () => sockets.delete(peer.ws))
    return peer
  }
  async function rejoin(game) {
    const revision = game.boards?.corp.brief.revision
    const start = performance.now()
    const elapsed = {}
    game.players = {}
    game.boards = {}
    await Promise.all(sides.map(async side => {
      const peer = game.players[side] = await alias(game, side)
      const snapshot = game.boards[side] = await game.watch(peer)
      elapsed[side] = performance.now() - start
      assert.equal(snapshot.view.side, side)
      if (revision === undefined) assert.equal(snapshot.step, 0)
      else assert.equal(snapshot.brief.revision, revision)
      assert.equal(!!snapshot.view.manualWindows, timing === 'manual')
    }))
    game.rejoinMs = { ...elapsed, both: Math.max(elapsed.corp, elapsed.runner) }
    return game
  }
  await joinAll(games, rejoin)
  function disconnect() {
    for (const ws of sockets) ws.terminate()
  }
  return {
    server, db, url: owner, seeds, games, alias, rejoin, soloId: solo ? ids.at(-1) : undefined,
    resources: () => usage(pid),
    async restart() {
      disconnect()
      select()
      pid = (await launching(() => server.restart())).pid
    },
    async close() { disconnect(); await database.close() },
  }
}
