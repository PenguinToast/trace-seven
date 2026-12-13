import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test from 'node:test'
import pg from 'pg'
import { clusterChannel, clusterEvents } from '../../server/clusterEvents.ts'
import { legacyGuestSeats } from './legacyGuest.ts'
import { publicOrigin } from './publicServer.ts'
import { localServer, peerSeat, testDB } from './testServer.ts'

test('only signed-in room owners announce presence, even with an old guest seat', async t => {
  const database = await testDB(t)
  const { db, peer, browserGuest } = await localServer(t, { PUBLIC_ORIGIN: publicOrigin }, database)
  const { cookie, owner } = await legacyGuestSeats(db, publicOrigin)
  const observer = await clusterEvents(db, () => {}, database.url)
  try {
    const guest = await browserGuest(cookie)
    const host = await peer('North')
    // Both hellos must complete before checking the other replica's view.
    for (const player of [guest, host]) await player.send('matchHistory', { query: '', page: 0, status: 0 })
    const signed = peerSeat('North').owner
    assert.deepEqual(await observer.present([signed, owner, 'guest:' + owner]), new Set(['AI', signed]))
  } finally {
    await observer.close()
  }
})

test('many tabs share presence across pods until the last tab or listener leaves', async t => {
  const { db, url } = await testDB(t)
  const db2 = new pg.Client({ connectionString: url })
  await db2.connect()
  const a = await clusterEvents(db, () => {}, url)
  const b = await clusterEvents(db2, () => {}, url)
  let firstClosed = false
  try {
    const left = Array.from({ length: 13 }, () => ({}))
    const right = Array.from({ length: 14 }, () => ({}))
    for (const socket of left) assert.ok(await a.join(socket, 'pilot'))
    for (const socket of right) assert.ok(await b.join(socket, 'pilot'))
    assert.ok(await a.join({}, 'only-on-a'))
    assert.deepEqual(await b.present(['pilot', 'only-on-a']), new Set(['AI', 'pilot', 'only-on-a']))

    // Closing one listener automatically drops all its locks, as on pod loss.
    await a.close()
    firstClosed = true
    for (const socket of right.slice(1)) await b.leave(socket)
    await b.leave(right[1]) // a duplicate close cannot release another tab's lock
    assert.deepEqual(await b.present(['pilot', 'only-on-a']), new Set(['AI', 'pilot']))
    await b.leave(right[0])
    assert.deepEqual(await b.present(['pilot']), new Set(['AI']))
  } finally {
    if (!firstClosed) await a.close()
    await b.close()
    await db2.end()
  }
})

test('presence stays visible across a rollout with an existing shared lease', async t => {
  const { db, url } = await testDB(t)
  const { rows: [runtime] } = await db.query('SELECT current_schema() AS schema')
  const owner = 'guest:pilot'
  const prefix = clusterChannel(runtime.schema, 'game') + '\0presence\0' + owner + '\0'
  const key = createHash('sha256').update(prefix + 0).digest().readBigInt64BE().toString()
  const next = await clusterEvents(db, () => {}, url)
  try {
    await db.query('SELECT pg_advisory_lock_shared($1::bigint)', [key])
    assert.ok((await next.present([owner])).has(owner))
    const socket = {}
    assert.ok(await next.join(socket, owner))
    await db.query('SELECT pg_advisory_unlock_shared($1::bigint)', [key])
    assert.equal((await db.query('SELECT pg_try_advisory_lock($1::bigint) AS ok', [key])).rows[0].ok, false)
    await next.leave(socket)
    assert.deepEqual(await next.present([owner]), new Set(['AI']))
  } finally {
    await next.close()
  }
})

test('remote game updates follow commits and never echo locally', { timeout: 5000 }, async t => {
  const { db, url } = await testDB(t)
  const db2 = new pg.Client({ connectionString: url })
  await db2.connect()
  const localChanges: boolean[] = []
  const remoteChanges: boolean[] = []
  const a = await clusterEvents(db, change => localChanges.push(!!change.rooms), url)
  let received!: () => void
  const committed = new Promise<void>(done => { received = done })
  const b = await clusterEvents(db2, change => {
    remoteChanges.push(!!change.rooms)
    if (change.rooms) received()
  }, url)
  try {
    await db.query('BEGIN')
    await a.changed(db, { rooms: false })
    await db.query('ROLLBACK')
    await a.changed(db, { rooms: true })
    await committed
    assert.deepEqual(remoteChanges, [true])
    assert.deepEqual(localChanges, [])
  } finally {
    await Promise.all([a.close(), b.close(), db2.end()])
  }
})
