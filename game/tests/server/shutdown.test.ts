import assert from 'node:assert/strict'
import { once } from 'node:events'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { accountNodes } from './publicServer.ts'

test('a retiring replica drains its accepted request while the replacement serves and accepts its retry', {
  timeout: 30000,
  skip: process.platform === 'win32' && 'Requires POSIX signal delivery',
}, async t => {
  const { left, right, a, b, db } = await accountNodes(t)
  const player = await left.peer('pilot')
  const { cookie } = player
  const returning = await right.signed('pilot', cookie)
  // Opening a socket can precede the startup receipt sweep. Drain both
  // gameplay queues before taking the lock so it pauses only our request.
  await Promise.all([player.send('roomDefaults'), returning.send('roomDefaults')])
  const table = { side: 'runner', format: 'starter' }
  const closed = once(player.ws, 'close')
  let created: Promise<string>
  let replayed: Promise<string>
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
    restarted = left.restart()
    // Probe both replicas without renewing the session. Renewal would
    // wait on the owner lock held by the room request we paused above.
    while (await a('account?passive', undefined, cookie).then(r => r.status === 200, () => false)) {
      assert.ok(Date.now() < until, 'Game still accepting requests during shutdown')
      await delay(10)
    }
    assert.equal((await b('account?passive', undefined, cookie)).value.user, 'pilot')
    // Both replicas must exclude maintenance until the accepted request drains.
    const leases = await db.query(`SELECT pid FROM pg_locks
      WHERE locktype='advisory' AND mode='ShareLock' AND granted AND objsubid=2
        AND database=(SELECT oid FROM pg_database WHERE datname=current_database())
        AND classid=hashtext('netrunner')::oid AND objid=hashtext(current_schema())::oid`)
    assert.equal(leases.rowCount, 2)
    replayed = returning.send('room', table, 'shutdown-room')
    while (!(await db.query(`SELECT 1 FROM pg_locks WHERE locktype='advisory' AND NOT granted
      AND objsubid=1 AND ((classid::bigint << 32) | objid::bigint) =
        (SELECT hashtextextended(current_schema() || ':receipts:' || owner, 0) FROM accounts WHERE username='pilot')`)).rowCount) {
      assert.ok(Date.now() < until, 'Replacement did not accept the retry')
      await delay(10)
    }
  } finally {
    await db.query('ROLLBACK')
  }
  const room = await Promise.race([created, closed.then(() => { throw Error('Lost the room reply during shutdown') })])
  assert.equal((await closed)[0], 1012)
  await restarted
  assert.equal(await replayed, room)
  assert.equal((await db.query('SELECT * FROM rooms')).rowCount, 1)
})
