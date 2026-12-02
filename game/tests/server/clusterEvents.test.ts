import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test from 'node:test'
import pg from 'pg'
import { clusterChannel, clusterEvents } from '../../server/clusterEvents.ts'
import { testDB } from './testServer.ts'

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

test('a rolling upgrade keeps old exclusive and new shared presence visible to each other', async t => {
  const { db, url } = await testDB(t)
  const { rows: [runtime] } = await db.query('SELECT current_schema() AS schema')
  const prefix = clusterChannel(runtime.schema, 'game') + '\0presence\0guest:pilot\0'
  const oldKeys = Array.from({ length: 8 }, (_, i) =>
    createHash('sha256').update(prefix + i).digest().readBigInt64BE().toString())
  const takeExclusive = async (i: number) =>
    (await db.query('SELECT pg_try_advisory_lock($1::bigint) AS ok', [oldKeys[i]])).rows[0].ok
  const releaseExclusive = (i: number) => db.query('SELECT pg_advisory_unlock($1::bigint)', [oldKeys[i]])
  const next = await clusterEvents(db, () => {}, url)
  try {
    for (let i = 0; i < 8; i++) assert.equal(await takeExclusive(i), true)
    assert.ok((await next.present(['guest:pilot'])).has('guest:pilot'))
    const socket = {}
    assert.equal(await next.join(socket, 'guest:pilot'), false) // all legacy keys are still held exclusively
    await releaseExclusive(3)
    assert.ok(await next.join(socket, 'guest:pilot'))
    const tabs = Array.from({ length: 12 }, () => ({}))
    for (const tab of tabs) assert.ok(await next.join(tab, 'guest:pilot'))
    for (let i = 0; i < 8; i++) if (i !== 3) await releaseExclusive(i)
    // Slot 3 remains locked by the new pod after the old sockets disappear.
    assert.equal(await takeExclusive(3), false)
    await next.leave(socket)
    for (const tab of tabs) await next.leave(tab)
    assert.deepEqual(await next.present(['guest:pilot']), new Set(['AI']))
    assert.equal(await takeExclusive(3), true)
    await releaseExclusive(3)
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
