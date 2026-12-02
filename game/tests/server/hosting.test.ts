import assert from 'node:assert/strict'
import { once } from 'node:events'
import { request } from 'node:http'
import test from 'node:test'
import { WebSocket } from 'ws'
import { localServer, session, verifiedSignup } from './testServer.ts'
import { accountNodes, proxy as accountClient } from './publicServer.ts'

const origin = 'https://table.example.org'
const proxy = {
  host: 'table.example.org',
  'x-forwarded-proto': 'https',
  'x-real-ip': '192.0.2.1',
}

test('Guest starts on one network share a budget across pods, but existing games and receipts still work', async t => {
  const { a, left, right, db } = await accountNodes(t)
  const first = await left.browserGuest((await a('account')).guestCookie, '', '2001:db8::1')
  const second = await right.browserGuest((await a('account')).guestCookie, '', '2001:db8:0:0:1:2:3:4')
  const puzzle = { puzzle: 'third-from-the-top' }
  const match = await first.send('solo', puzzle)
  const counter = await db.query("UPDATE account_attempts SET attempts=59 WHERE expires>now()+interval '55 minutes' RETURNING bucket")
  assert.equal(counter.rowCount, 1)
  const lesson = { side: 'corp', runId: 'lessons', level: 0 }
  const board = await second.send('solo', lesson, 'last-lesson')
  assert.equal(await second.send('solo', lesson, 'last-lesson'), board)
  assert.equal(await first.send('solo', puzzle), match)
  await session(board).move(second, 'concede')
  await assert.rejects(second.send('rematch', { match: board }), /Guest game limit/)
  await assert.rejects(first.send('solo', lesson), /Guest game limit/)
  assert.equal((await db.query('SELECT count(*)::int AS n FROM matches')).rows[0].n, 2)
  await db.query('UPDATE account_attempts SET expires=now() WHERE bucket=$1', [counter.rows[0].bucket])
  assert.notEqual(await second.send('rematch', { match: board }), board)
})

async function call(url: string, headers: Record<string, string>, body?: object) {
  const req = request(url, { method: body ? 'POST' : 'GET', headers })
  const response = once(req, 'response')
  req.end(body && JSON.stringify(body))
  const [res] = await response
  res.resume()
  return { status: res.statusCode, headers: res.headers }
}

test('both transports require the configured public origin and TLS proxy', async (t) => {
  const { url } = await localServer(t, { PUBLIC_ORIGIN: origin })
  const health = url() + '/healthz'
  assert.equal((await call(health, proxy)).status, 200)
  for (const headers of [
    { ...proxy, host: 'other.example.org' },
    { ...proxy, 'x-forwarded-proto': 'http' },
    { ...proxy, 'x-real-ip': '' },
  ])
    assert.equal((await call(health, headers)).status, 403)
  for (const source of [undefined, 'https://other.example.org']) {
    const ws = new WebSocket(url().replace('http:', 'ws:'), { headers: proxy, origin: source })
    await assert.rejects(once(ws, 'open'), /403/)
    ws.terminate()
  }
})

test('established players can share a network and a game pod without filling handshake slots', { timeout: 30000 }, async t => {
  const { url } = await localServer(t, { PUBLIC_ORIGIN: origin })
  const account = accountClient(url, undefined, origin)
  const players: WebSocket[] = []
  try {
    // Six groups of seventeen represent players behind shared addresses.
    // Wait for each real guest hello so these measure established players.
    for (let i = 0; i < 102; i++) {
      const address = '192.0.2.' + (1 + i % 6)
      const { guestCookie } = await account('account', undefined, '', address)
      const ws = new WebSocket(url().replace('http:', 'ws:'), {
        origin, headers: { ...proxy, 'x-real-ip': address, cookie: guestCookie },
      })
      players.push(ws)
      await once(ws, 'open')
      const reply = once(ws, 'message')
      ws.send(JSON.stringify({ op: 'hello', protocol: 1 }))
      assert.ok(JSON.parse(String((await reply)[0])).connectionId)
    }
    assert.ok(players.every(ws => ws.readyState === WebSocket.OPEN))
  } finally {
    for (const ws of players) ws.terminate()
  }
})

test('unfinished handshakes release their slots when a browser leaves', async t => {
  const { url } = await localServer(t, { PUBLIC_ORIGIN: origin })
  const open = () => new WebSocket(url().replace('http:', 'ws:'), { origin, headers: proxy })
  const waiting: WebSocket[] = []
  try {
    for (let i = 0; i < 16; i++) {
      const ws = open()
      waiting.push(ws)
      await once(ws, 'open')
    }
    await assert.rejects(once(open(), 'open'), /429/)
    const left = waiting.pop()!
    const closed = once(left, 'close')
    left.close()
    await closed
    // The browser can observe close before the server processes its side.
    // Allow that event to arrive well before the 10s unauthenticated timeout.
    const deadline = performance.now() + 2000
    for (;;) {
      const next = open()
      try {
        await once(next, 'open')
        waiting.push(next)
        break
      } catch (error) {
        if (!(error instanceof Error) || error.message !== 'Unexpected server response: 429' || performance.now() >= deadline) throw error
        await new Promise(resolve => setTimeout(resolve, 25))
      }
    }
    assert.ok(waiting.every(ws => ws.readyState === WebSocket.OPEN))
  } finally {
    for (const ws of waiting) ws.terminate()
  }
})

test('each public hostname serves its own browser and WebSocket origin', async (t) => {
  const alias = 'https://table.second.example'
  const { url } = await localServer(t, { PUBLIC_ORIGIN: origin, PUBLIC_ORIGIN_ALIASES: alias })
  for (const site of [origin, alias]) {
    const other = site === origin ? alias : origin
    const headers = { ...proxy, host: new URL(site).host }
    const page = await call(url() + '/', { ...headers, origin: site })
    assert.equal(page.status, 200)
    const policy = String(page.headers['content-security-policy'])
    assert.ok(policy.includes(site.replace('https:', 'wss:')))
    assert.ok(!policy.includes(other.replace('https:', 'wss:')))
    assert.equal((await call(url() + '/api/account', { ...headers, origin: other })).status, 403)

    const address = url().replace('http:', 'ws:')
    const own = new WebSocket(address, { headers, origin: site })
    await once(own, 'open')
    own.close()
    await once(own, 'close')
    const cross = new WebSocket(address, { headers, origin: other })
    await assert.rejects(once(cross, 'open'), /403/)
  }
  assert.equal((await call(url() + '/healthz', { ...proxy, host: 'unlisted.example' })).status, 403)
})

test('local play accepts the loopback authority only and refuses proxy headers', async (t) => {
  const { url } = await localServer(t)
  const health = url() + '/healthz'
  assert.equal((await call(health, {})).status, 200)
  assert.equal((await call(health, { host: 'table.example.org' })).status, 403)
  assert.equal((await call(health, { 'x-forwarded-proto': 'https' })).status, 403)
})

async function register(url: string, db: Parameters<typeof verifiedSignup>[0]) {
  const created = await call(
    url + '/api/register',
    { ...proxy, origin, 'content-type': 'application/json' },
    { ...await verifiedSignup(db, 'tester'), password: 'a table by the fire' },
  )
  assert.equal(created.status, 200)
  return created.headers['set-cookie'][0].split(';')[0]
}

test('public table quotas follow an account and preserve valid receipts and open seats', async (t) => {
  const { url, signed, db } = await localServer(t, { PUBLIC_ORIGIN: origin, PUBLIC_REGISTRATION: '1' })
  const cookie = await register(url(), db)
  const a = await signed('tester', cookie)
  const b = await signed('tester', cookie)
  const table = { side: 'runner', format: 'starter' }
  const first = await a.send('room', table, 'first-room')
  for (let i = 0; i < 3; i++) await b.send('room', table)
  await assert.rejects(a.send('room', table), /Leave an open table/)
  assert.equal(await b.send('room', table, 'first-room'), first)
  assert.equal((await a.send('inspect', { room: first })).private, true)
  await b.send('leave', { room: first })
  await a.send('room', table)
  assert.equal((await db.query('SELECT * FROM rooms')).rowCount, 4)
})

test('public players have 2,000 recording slots across both seats and regain slots at expiry', async t => {
  const { url, signed, db } = await localServer(t, { PUBLIC_ORIGIN: origin, PUBLIC_REGISTRATION: '1' })
  const player = await signed('tester', await register(url(), db))
  const start = () => player.send('solo', { side: 'corp', chapter: 4, level: 0 })
  const game = session(await start())
  await game.move(player, 'concede')
  const result = await game.watch(player)

  // Add 1,998 dated recordings, one undated legacy recording and one pruned result.
  await db.query(`
    INSERT INTO matches(id,c,r,data)
    SELECT 'old-' || n, corp, runner, json_strip_nulls(json_build_object(
      'id','old-' || n, 'at',n, 'title','Game', 'winner','corp', 'shares',ARRAY[]::text[], 'votes',ARRAY[]::text[],
      'seats',json_build_object('corp',json_build_object('owner',corp), 'runner',json_build_object('owner',runner)),
      'replayExpired',n=2000, 'replayExpiresAt',CASE WHEN n<=1998 THEN $2::bigint END))::text
    FROM (SELECT n, CASE WHEN n % 2 = 0 THEN c ELSE r END AS corp, CASE WHEN n % 2 = 0 THEN r ELSE c END AS runner
          FROM matches CROSS JOIN generate_series(1,2000) n WHERE id=$1) AS seats`,
    [result.brief.id, result.brief.replayExpiresAt])
  // Expired guest games skipped by signup occupy neither open nor retained slots.
  await db.query(`INSERT INTO matches(id,c,r,data)
    SELECT 'guest-' || n,c,r,((data::jsonb - 'winner') ||
      jsonb_build_object('id','guest-' || n,'guestExpiresAt',1))::text
    FROM matches CROSS JOIN generate_series(1,16) n WHERE id='old-1'`)
  await assert.rejects(start(), /2,000 unexpired/)
  // Rewinding reuses a recording slot. Expiry frees one before the next sweep.
  await player.send('rewind', { ...game.stamp(result), to: 0 })
  assert.ok(player.lobby().games.some((g: { id: string }) => g.id === 'old-2000'))
  await db.query("UPDATE matches SET data=jsonb_set(data::jsonb,'{replayExpiresAt}',$1)::text WHERE id='old-1'", [Date.now()])
  await start()

  // Two live games so far. A stale replay deadline never exempts an unfinished game.
  await db.query(`UPDATE matches SET data=(data::jsonb - 'winner' || '{"replayExpiresAt":1}')::text
    WHERE id IN (SELECT 'old-' || n FROM generate_series(2,15) n)`)
  await assert.rejects(start(), /16 open matches/)
})
