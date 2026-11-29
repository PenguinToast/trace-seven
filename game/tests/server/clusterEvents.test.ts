import assert from 'node:assert/strict'
import test from 'node:test'
import pg from 'pg'
import { clusterEvents } from '../../server/clusterEvents.ts'
import { testDB } from './testServer.ts'

test('pods share public socket slots and PostgreSQL releases departed pod presence', async t => {
  const { db, url } = await testDB(t)
  const db2 = new pg.Client({ connectionString: url })
  await db2.connect()
  const a = await clusterEvents(db, () => {}, url)
  const b = await clusterEvents(db2, () => {}, url)
  let firstClosed = false
  try {
    const sockets: object[] = []
    for (let i = 0; i < 4; i++) {
      const socket = {}
      sockets.push(socket)
      assert.deepEqual(await Promise.all([
        a.join({}, 'pilot', true), b.join(socket, 'pilot', true),
      ]), [true, true])
    }
    assert.equal(await b.join({}, 'pilot', true), false)
    assert.ok((await b.present(['pilot'], true)).has('pilot'))

    // Lose all of A's sockets without running their individual leave handlers.
    await a.close()
    firstClosed = true
    for (let i = 0; i < 4; i++) {
      const socket = {}
      assert.ok(await b.join(socket, 'pilot', true))
      sockets.push(socket)
    }
    assert.equal(await b.join({}, 'pilot', true), false)
    for (const socket of sockets) await b.leave(socket)
    assert.equal((await b.present(['pilot'], true)).has('pilot'), false)

    // Private games still allow multiple guest tabs to share one identity.
    const guests = Array.from({ length: 10 }, () => ({}))
    for (const socket of guests) assert.ok(await b.join(socket, 'guest', false))
    for (const socket of guests.slice(1)) await b.leave(socket)
    assert.ok((await b.present(['guest'], false)).has('guest'))
    await b.leave(guests[0])
    assert.equal((await b.present(['guest'], false)).has('guest'), false)
  } finally {
    if (!firstClosed) await a.close()
    await b.close()
    await db2.end()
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
