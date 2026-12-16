import assert from 'node:assert/strict'
import { once } from 'node:events'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import pg from 'pg'
import { connectPrimary } from '../../server/primary.ts'
import { decks } from '../../catalog.ts'
import { initializeDatabase } from '../../server/initialize.ts'
import { publicOrigin } from './publicServer.ts'
import { localServer, session, testDB } from './testServer.ts'

test('startup discards an unavailable endpoint and a read-only session before accepting a primary', async t => {
  const { url } = await testDB(t)
  const connect: (this: pg.Client) => Promise<pg.Client> = pg.Client.prototype.connect
  const sessions = new Set<pg.Client>()
  t.mock.method(pg.Client.prototype, 'connect', async function (this: pg.Client) {
    assert.ok(!sessions.has(this))
    sessions.add(this)
    if (sessions.size === 1) throw Object.assign(Error('starting up'), { code: '57P03' })
    await connect.call(this)
    if (sessions.size === 2) await this.query('SET default_transaction_read_only = on')
    return this
  })
  const db = await connectPrimary(url, 5000)
  try {
    assert.equal(sessions.size, 3)
    assert.equal((await db.query('SHOW transaction_read_only')).rows[0].transaction_read_only, 'off')
  } finally {
    await db.end()
  }
})

test('startup bounds its standby wait and does not retry invalid credentials', async t => {
  const { url } = await testDB(t)
  const standby = new URL(url)
  standby.searchParams.set('options', '-cdefault_transaction_read_only=on')
  await assert.rejects(connectPrimary(standby.href, 400), /Timed out waiting for writable PostgreSQL/)
  const denied = Object.assign(Error('denied'), { code: '28P01' })
  const attempt = t.mock.method(pg.Client.prototype, 'connect', async () => { throw denied })
  await assert.rejects(connectPrimary(url, 1000), denied)
  assert.equal(attempt.mock.callCount(), 1)
})

test('reconnecting after PostgreSQL rolls back an interrupted move recovers it exactly once', {
  timeout: 30000,
}, async t => {
  const database = await testDB(t)
  const { db } = database
  await initializeDatabase(db, (await db.query('SELECT current_user AS role')).rows[0].role)
  const env = { GAME_MULTI_ACTIVE: '1', PUBLIC_ORIGIN: publicOrigin, AI_DELAY: '60000' }
  const game = await localServer(t, env, database)
  const player = await game.peer('pilot')
  const { connectionId } = JSON.parse(String((await once(player.ws, 'message'))[0]))
  assert.ok(connectionId)
  const start = {
    side: 'corp', level: 1, deck: decks['starter-corp'], enemy: decks['starter-runner'], connectionId,
  }
  const match = await player.send('solo', start, 'deal')
  const { watch, stamp } = session(match)
  const opening = await watch(player)
  const move = { ...stamp(opening), key: opening.view.actions.find(a => a.kind === 'keep')!.key, connectionId }
  const closed = once(player.ws, 'close')
  let answered = false
  player.ws.on('message', data => {
    if (JSON.parse(String(data)).id === 'keep') answered = true
  })

  await db.query('BEGIN')
  try {
    // Allow the receipt lookup, then block the INSERT after the board write.
    await db.query('LOCK TABLE receipts IN SHARE MODE')
    player.ws.send(JSON.stringify({ op: 'move', ...move, id: 'keep' }))
    // The scalar subquery refuses multiple targets. Only the writer of this
    // disposable schema, blocked directly by this test, can be interrupted.
    const until = Date.now() + 4000
    while (!(await db.query(`SELECT pg_terminate_backend((
      SELECT w.pid FROM pg_locks w JOIN pg_locks lease USING (pid, database)
      WHERE current_schema() ~ '^nr_test_[0-9a-f]{32}$'
        AND w.database=(SELECT oid FROM pg_database WHERE datname=current_database())
        AND w.relation='receipts'::regclass AND w.mode='RowExclusiveLock' AND NOT w.granted
        AND pg_backend_pid()=ANY(pg_blocking_pids(w.pid))
        AND lease.locktype='advisory' AND lease.mode='ShareLock' AND lease.granted
        AND lease.objsubid=2 AND lease.classid=hashtext('netrunner')::oid
        AND lease.objid=hashtext(current_schema())::oid
    )) AS terminated`)).rows[0].terminated) {
      assert.ok(Date.now() < until, 'The move never reached its receipt insert')
      await delay(10)
    }
    const [code] = await closed
    assert.ok(code === 1012 || code === 1006, `Expected a retryable close, got ${code}`)
    assert.equal(answered, false, 'A terminal reply would discard the pending request')
  } finally {
    await db.query('ROLLBACK')
  }

  // Start a fresh process on the same schema. The browser resends the exact
  // original bytes, including the previous connection ID, after a new hello.
  const replacement = await localServer(t, env, database)
  const restored = await replacement.signed('pilot', player.cookie)
  assert.equal(await restored.send('solo', start, 'deal'), match)
  assert.deepEqual(stamp(await watch(restored)), stamp(opening))
  assert.equal((await db.query('SELECT 1 FROM matches')).rowCount, 1)
  assert.deepEqual((await db.query('SELECT id FROM receipts')).rows, [{ id: 'deal' }])
  const revision = opening.brief.revision + 1
  assert.equal(await restored.send('move', move, 'keep'), revision)
  assert.equal(await restored.send('move', move, 'keep'), revision)
  await assert.rejects(restored.send('move', { ...move, key: 'concede' }, 'keep'), /Request ID already used/)
  assert.equal((await watch(restored)).brief.revision, revision)
  assert.equal((await db.query("SELECT 1 FROM receipts WHERE id='keep'")).rowCount, 1)
  assert.equal((await db.query('SELECT 1 FROM decisions')).rowCount, 1)
})
