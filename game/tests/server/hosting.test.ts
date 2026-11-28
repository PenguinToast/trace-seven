import assert from 'node:assert/strict'
import { once } from 'node:events'
import { request } from 'node:http'
import test from 'node:test'
import { WebSocket } from 'ws'
import { localServer, verifiedSignup } from './testServer.ts'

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

test('public table quotas follow an account and preserve valid receipts and open seats', async (t) => {
  const { url, signed, db } = await localServer(t, { PUBLIC_ORIGIN: origin, PUBLIC_REGISTRATION: '1' })
  const created = await call(
    url() + '/api/register',
    { ...proxy, origin, 'content-type': 'application/json' },
    { ...await verifiedSignup(db, 'tester'), password: 'a table by the fire' },
  )
  assert.equal(created.status, 200)
  const cookie = created.headers['set-cookie'][0].split(';')[0]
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
