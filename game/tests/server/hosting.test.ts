import assert from 'node:assert/strict'
import { once } from 'node:events'
import { request } from 'node:http'
import test from 'node:test'
import { WebSocket } from 'ws'
import { localServer, session, verifiedSignup } from './testServer.ts'

const origin = 'https://table.example.org'
const proxy = {
  host: 'table.example.org',
  'x-forwarded-proto': 'https',
  'x-real-ip': '192.0.2.1',
}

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
  await assert.rejects(start(), /2,000 unexpired/)
  // Rewinding reuses a recording slot. Expiry frees one before the next sweep.
  await player.send('rewind', { ...game.stamp(result), to: 0 })
  assert.ok(player.lobby().games.some((g: { id: string }) => g.id === 'old-2000'))
  await db.query("UPDATE matches SET data=jsonb_set(data::jsonb,'{replayExpiresAt}',$1)::text WHERE id='old-1'", [Date.now()])
  await start()

  // Two live games so far. Even a stale deadline never exempts an unfinished game.
  await db.query(`UPDATE matches SET data=(data::jsonb - 'winner' || '{"replayExpiresAt":1}')::text
    WHERE id IN (SELECT 'old-' || n FROM generate_series(2,15) n)`)
  await assert.rejects(start(), /16 open matches/)
})
