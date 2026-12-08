import { verifiedSignup } from './testServer.ts'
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
  const { cookie } = await a('register', { ...await verifiedSignup(db, 'pilot'), password: 'Station nineteen' })
  const player = await left.signed('pilot', cookie)
  const returning = await right.signed('pilot', cookie)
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
    while (await a('account', undefined, cookie).then(r => r.status === 200, () => false)) {
      assert.ok(Date.now() < until, 'Game still accepting requests during shutdown')
      await delay(10)
    }
    assert.equal((await b('account', undefined, cookie)).value.user, 'pilot')
    // Release 183 falls back to the old writer if even one schema lease
    // lacks the v3 marker, including a replica still draining a request.
    const { rows } = await db.query(`SELECT pid,
        bool_or(classid=hashtext('netrunner-recording-v3')::oid) AS compatible
      FROM pg_locks WHERE locktype='advisory' AND granted AND objsubid=2
        AND database=(SELECT oid FROM pg_database WHERE datname=current_database())
        AND objid=hashtext(current_schema())::oid
      GROUP BY pid HAVING bool_or(classid=hashtext('netrunner')::oid)`)
    assert.deepEqual(rows.map(row => row.compatible), [true, true])
    replayed = returning.send('room', table, 'shutdown-room')
    while (!(await db.query(`SELECT 1 FROM pg_locks WHERE locktype='advisory' AND NOT granted
      AND classid=hashtext(current_schema() || ':receipt:' || (SELECT owner FROM accounts WHERE username='pilot'))::oid
      AND objid=hashtext('shutdown-room')::oid AND objsubid=2`)).rowCount) {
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
