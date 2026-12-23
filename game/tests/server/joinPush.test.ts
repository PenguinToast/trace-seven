import assert from 'node:assert/strict'
import { createECDH, randomBytes, randomUUID } from 'node:crypto'
import test from 'node:test'
import { storageId } from '../../server/accounts/credentials.ts'
import { deliverJoinPush, mobileSeats } from '../../server/joinPush.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, nextPush, peerSeat } from './testServer.ts'

function device() {
  return {
    endpoint: 'https://fcm.googleapis.com/fcm/send/' + randomUUID(),
    keys: { p256dh: createECDH('prime256v1').generateKeys().toString('base64url'), auth: randomBytes(16).toString('base64url') },
  }
}
const accountId = (key: string) => storageId(peerSeat(key).owner)
const setup = { side: 'runner', format: 'starter' }

test('shared device opt-in requires its login and keys, survives reconnect and stops at logout', async t => {
  const { a, left, right, db } = await accountNodes(t)
  const host = await left.peer('Alice'), other = await right.peer('Betty')
  const alice = { accountId: accountId('Alice'), subscription: device() }
  const betty = { ...alice, accountId: accountId('Betty') }
  const enable = { ...alice, enabled: true }
  const first = await host.send('setJoinPush', enable, 'enable')
  assert.equal(first.enabled, true)
  const tab = await right.signed('Alice', host.cookie)
  assert.deepEqual(await tab.send('joinPushStatus', alice), first)
  const lost = await tab.send('joinPushStatus', { accountId: alice.accountId })
  assert.deepEqual(lost, { ...first, enabled: false, stale: true })
  const changed = { ...alice, subscription: { ...alice.subscription, keys: device().keys } }
  assert.deepEqual(await tab.send('joinPushStatus', changed), lost)
  await assert.rejects(other.send('joinPushStatus', { ...alice, owner: peerSeat('Alice').owner }), /Your session changed/)
  await assert.rejects(tab.send('joinPushStatus', { ...alice, subscription: null }), /Invalid request/)
  assert.equal((await other.send('joinPushStatus', betty)).stale, false)
  await assert.rejects(other.send('setJoinPush', enable))
  await assert.rejects(other.send('setJoinPush', { ...betty, enabled: 'true' }))
  await assert.rejects(other.send('setJoinPush', { ...betty, enabled: true, subscription: { ...betty.subscription, expirationTime: 1 } }))
  await other.send('setJoinPush', { ...betty, subscription: { ...betty.subscription, keys: device().keys }, enabled: true })
  assert.deepEqual(await host.send('joinPushStatus', alice), first)
  await other.send('setJoinPush', { ...betty, enabled: true })
  // The original receipt cannot rebind the device or report that it's on.
  assert.equal((await tab.send('setJoinPush', enable, 'enable')).enabled, false)
  await host.send('setJoinPush', { ...alice, enabled: false })
  assert.deepEqual(await other.send('joinPushStatus', betty), first)
  assert.equal((await a('logout', { user: 'Betty' }, other.cookie)).status, 200)
  assert.equal((await db.query('SELECT FROM join_push_devices')).rowCount, 0)
})

test('a join rings the disconnected seat once and returns its opaque room token', { timeout: 30_000 }, async t => {
  const { left, right, db } = await accountNodes(t)
  // Keep committed jobs out of reach of the real transport on both pods.
  // Only the injected test transport will ever see a job that's due.
  await db.query("ALTER TABLE join_push_deliveries ALTER due SET DEFAULT 'infinity'")
  const host = await left.peer('host'), other = await right.peer('other')
  const room = await host.send('room', { ...setup, private: false })
  const privateRoom = await host.send('room', setup)
  const subscription = device()
  await host.send('setJoinPush', { accountId: accountId('host'), subscription, enabled: true, locale: 'fr' })
  const { joinKey, seats } = await host.send('inspect', { room })
  assert.match(joinKey, /^[a-f0-9]{64}$/)
  assert.equal(seats.runner.mobile, undefined)
  assert.notEqual(joinKey, (await host.send('inspect', { room: privateRoom })).joinKey)
  const offline = nextPush(other.ws, e => e.rooms?.some(r => r.seats.runner?.online === false) ? e.rooms : undefined)
  host.ws.close()
  const directory = await offline
  assert.equal(directory.find(r => r.id === room)?.seats.runner?.mobile, true)
  assert.deepEqual(directory.find(r => r.private)?.seats, {})
  assert.ok(directory.every(r => !r.joinKey))
  assert.equal((await other.send('inspect', { room })).seats.runner.mobile, true)

  const join = { room, side: 'corp' }
  await assert.rejects(other.send('join', { room, side: 'runner' }))
  assert.equal((await db.query('SELECT FROM join_push_deliveries')).rowCount, 0)
  await other.send('join', join, 'take-seat')
  const joined = await other.send('inspect', { room })
  assert.notEqual(joined.joinKey, joinKey)
  assert.equal(joined.seats.runner.mobile, true)

  const sent: string[] = []
  await db.query('BEGIN; UPDATE join_push_deliveries SET due=now()')
  try {
    await deliverJoinPush(db, async (to, payload) => {
      assert.deepEqual(to, subscription)
      assert.match(payload.body, /adversaire/)
      assert.deepEqual(Object.keys(payload).sort(), ['body','token'])
      assert.ok(!JSON.stringify(payload).includes(room))
      sent.push(payload.token)
      return 201
    })
    assert.deepEqual(sent, [joinKey])
    await db.query('COMMIT')
  } catch (error) { await db.query('ROLLBACK'); throw error }
  const tab = await left.signed('other', other.cookie)
  await tab.send('join', join, 'take-seat')
  await tab.send('leave', { room })
  await other.send('join', join)
  assert.deepEqual((await db.query('SELECT due, attempts FROM join_push_deliveries')).rows, [{ due: null, attempts: 1 }])
  const back = await right.signed('host', host.cookie)
  for (const p of [back, other]) await p.send('ready', { room, ready: true, spectators: true })
  const playing = await back.send('inspect', { room })
  assert.ok(playing.match)
  assert.equal(playing.joinKey, joinKey)
})

test('queued alerts stop on seat changes, device expiry, opt-out and provider revocation', async t => {
  const { peer, db } = await localServer(t)
  await db.query("ALTER TABLE join_push_deliveries ALTER due SET DEFAULT 'infinity'")
  const host = await peer('host'), rival = await peer('rival')
  const enable = { accountId: accountId('host'), subscription: device(), enabled: true }
  await host.send('setJoinPush', enable)
  async function joined() {
    const room = await host.send('room', setup)
    await rival.send('join', { room, side: 'corp' })
    return room
  }
  async function deliver(status?: number) {
    let sent = 0
    await db.query("BEGIN; UPDATE join_push_deliveries SET due=now() WHERE due='infinity'")
    try {
      await deliverJoinPush(db, async () => { sent++; return status ?? 201 })
      // An expired device can be pruned later. Don't leave its alert due for the real worker.
      await db.query("UPDATE join_push_deliveries SET due='infinity' WHERE due IS NOT NULL; COMMIT")
    } catch (e) { await db.query('ROLLBACK'); throw e }
    return sent
  }
  await rival.send('leave', { room: await joined() })
  assert.equal(await deliver(), 0)
  await joined()
  await db.query("UPDATE join_push_devices SET expires=now()")
  assert.equal((await mobileSeats(db, [peerSeat(host.token).owner])).size, 0)
  assert.equal(await deliver(), 0)
  await host.send('setJoinPush', { accountId: enable.accountId, enabled: false })
  assert.equal((await db.query('SELECT FROM join_push_deliveries')).rowCount, 0)
  await host.send('setJoinPush', enable)
  await joined()
  assert.equal(await deliver(410), 1)
  assert.equal((await db.query('SELECT FROM join_push_devices')).rowCount, 0)
})
