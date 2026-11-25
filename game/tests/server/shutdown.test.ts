import assert from 'node:assert/strict'
import { once } from 'node:events'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { localServer } from './testServer.ts'

test('shutdown completes an accepted move before handing the writer lock to its successor', {
  timeout: 30000,
  skip: process.platform === 'win32' && 'Requires POSIX signal delivery',
}, async t => {
  const { peer, db, restart, url } = await localServer(t)
  const player = await peer('a')
  const table = { side: 'runner', format: 'starter' }
  const closed = once(player.ws, 'close')
  let created: Promise<string>
  let restarted: Promise<void>
  await db.query('BEGIN')
  try {
    await db.query('LOCK TABLE receipts IN ACCESS EXCLUSIVE MODE')
    created = player.send('room', table, 'shutdown-room')
    // Observe the writer inside the accepted request before delivering SIGTERM.
    const until = Date.now() + 5000
    while (!(await db.query("SELECT 1 FROM pg_locks WHERE relation='receipts'::regclass AND NOT granted")).rowCount) {
      assert.ok(Date.now() < until, 'Game did not start the room request')
      await delay(10)
    }
    restarted = restart()
    while (await fetch(url() + '/healthz').then(r => r.ok, () => false)) {
      assert.ok(Date.now() < until, 'Game still accepting requests during shutdown')
      await delay(10)
    }
    const { rows } = await db.query("SELECT pg_try_advisory_xact_lock(hashtext('netrunner'),hashtext(current_schema())) AS acquired")
    assert.equal(rows[0].acquired, false)
  } finally {
    await db.query('ROLLBACK')
  }
  const room = await Promise.race([created, closed.then(() => { throw Error('Lost the room reply during shutdown') })])
  assert.equal((await closed)[0], 1012)
  await restarted
  const returning = await peer('a')
  assert.equal(await returning.send('room', table, 'shutdown-room'), room)
  assert.equal((await db.query('SELECT * FROM rooms')).rowCount, 1)
})
