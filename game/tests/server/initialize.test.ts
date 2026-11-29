import { recordRelease } from '../../server/releases.ts'
import assert from 'node:assert/strict'
import { test } from 'node:test'
import pg from 'pg'
import { createHash } from 'node:crypto'
import { initializeDatabase, verifyRuntimeSchema } from '../../server/initialize.ts'
import { accountSchema, emailSchema, gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

const lock = "hashtext('netrunner'), hashtext(current_schema())"

test('Production initialization refuses to run the game as the migration owner', async t => {
  const { db } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await assert.rejects(initializeDatabase(db, role, { dedicatedRole: true }), /dedicated runtime login/)
  assert.equal((await db.query("SELECT to_regclass('netrunner_migrations') AS ledger")).rows[0].ledger, null)
})

test('ledger adoption preserves the original browser namespace through a rename', async t => {
  const { db } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await db.query(accountSchema)
  await db.query("INSERT INTO accounts(owner, username, recovery, profile) VALUES ('old','before','key','{}')")
  await db.query(emailSchema)
  await db.query("UPDATE accounts SET username='after' WHERE owner='old'")
  await db.query("INSERT INTO accounts(owner, username, recovery, profile) VALUES ('new','before','key','{}')")
  await initializeDatabase(db, role)
  const result = await db.query('SELECT owner,legacy_storage_name FROM accounts ORDER BY owner')
  assert.deepEqual(result.rows, [{ owner: 'new', legacy_storage_name: null }, { owner: 'old', legacy_storage_name: 'before' }])
})

test('legacy data is stamped once and unchanged releases preflight while the writer keeps playing', async t => {
  const { db, url } = await testDB(t)
  const next = new pg.Client({ connectionString: url })
  await next.connect()
  try {
    const role = (await db.query('SELECT current_user AS role')).rows[0].role
    await db.query('CREATE TABLE rooms(id text PRIMARY KEY, data text NOT NULL)')
    await db.query("INSERT INTO rooms VALUES ('live', 'saved room')")
    await db.query(`SELECT pg_advisory_lock(${lock})`)
    await assert.rejects(initializeDatabase(next, role), /Stop the active Netrunner writer/)
    assert.equal((await db.query("SELECT to_regclass('netrunner_migrations') AS ledger")).rows[0].ledger, null)
    await db.query(`SELECT pg_advisory_unlock(${lock})`)
    await Promise.all([initializeDatabase(next, role), initializeDatabase(db, role)])
    assert.equal((await db.query('SELECT count(*) FROM netrunner_migrations')).rows[0].count, '5')
    assert.equal((await db.query("SELECT data FROM rooms WHERE id='live'")).rows[0].data, 'saved room')

    await db.query(`SELECT pg_advisory_lock(${lock})`)
    await db.query('BEGIN')
    try {
      // A running match may be writing. The successor's warm check must
      // complete without trying to ALTER the accounts or game tables.
      await db.query('LOCK TABLE accounts, rooms IN ROW EXCLUSIVE MODE')
      await initializeDatabase(next, role)
      await verifyRuntimeSchema(next)
      assert.equal((await next.query(`SELECT pg_try_advisory_xact_lock(${lock}) AS got`)).rows[0].got, false)
    } finally {
      await db.query('ROLLBACK')
    }
  } finally {
    await next.end()
  }
})

test('a failed legacy upgrade keeps existing accounts and rolls back the revision and game DDL', async t => {
  const { db } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await db.query(accountSchema)
  await db.query('DROP INDEX accounts_verified_email')
  await db.query(`INSERT INTO accounts(owner, username, email, recovery, profile) VALUES
    ('one','one','held@example.org','recovery','{}'), ('two','two','held@example.org','recovery','{}')`)
  await assert.rejects(initializeDatabase(db, role), { code: '23505' })
  const result = await db.query(`SELECT count(*)::int AS accounts, to_regclass('rooms') AS rooms,
    to_regclass('netrunner_migrations') AS revisions FROM accounts`)
  assert.deepEqual(result.rows, [{ accounts: 2, rooms: null, revisions: null }])
})

test('replica schema can be installed while the version 1 writer holds its exclusive lease', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema + accountSchema)
  await db.query('CREATE TABLE netrunner_migrations(version int PRIMARY KEY, minimum_runtime int, checksum text)')
  await db.query('INSERT INTO netrunner_migrations VALUES (1, 1, $1)',
    [createHash('sha256').update(gameSchema + accountSchema).digest('hex')])
  await db.query(`SELECT pg_advisory_lock(${lock})`)
  const init = new pg.Client({ connectionString: url })
  await init.connect()
  try {
    const role = (await init.query('SELECT current_user AS role')).rows[0].role
    await initializeDatabase(init, role)
    await verifyRuntimeSchema(init)
    assert.equal((await init.query(`SELECT pg_try_advisory_lock_shared(${lock}) AS ok`)).rows[0].ok, false)
    assert.equal((await init.query('SELECT minimum_runtime FROM netrunner_migrations WHERE version=2')).rows[0].minimum_runtime, 1)
  } finally {
    await init.end()
  }
})

test('rollback accepts a newer compatible schema, and rejects incompatible or edited migration history', async t => {
  const { db } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  await db.query("INSERT INTO netrunner_migrations VALUES (6, 1, 'next-release')")
  await initializeDatabase(db, role)
  await verifyRuntimeSchema(db)
  await db.query('UPDATE netrunner_migrations SET minimum_runtime=6 WHERE version=6')
  await assert.rejects(initializeDatabase(db, role), /newer game release/)
  await assert.rejects(verifyRuntimeSchema(db), /newer game release/)
  await db.query("UPDATE netrunner_migrations SET checksum='different' WHERE version=1")
  await assert.rejects(initializeDatabase(db, role), /differs from this release/)
})

test('only serving builds enter the changelog and pod restarts preserve their first live time', async t => {
  const { db, url } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  assert.equal((await db.query('SELECT * FROM game_releases')).rowCount, 0)

  const replica = new pg.Client({ connectionString: url })
  await replica.connect()
  try {
    const first = { number: 10, commit: 'a'.repeat(40), notes: { title: 'Controls', changes: ['New controls'] } }
    const [a, b] = await Promise.all([recordRelease(db, first), recordRelease(replica, first)])
    assert.deepEqual(a, b)
    assert.ok(Number.isSafeInteger(a[0].firstLive))
    assert.deepEqual(await recordRelease(db, { ...first, notes: { title: 'Other notes', changes: [] } }), a)
    await assert.rejects(recordRelease(db, { ...first, commit: 'c'.repeat(40) }), /different commit/)
    const next = { ...first, number: 12, commit: 'b'.repeat(40) }
    const newer = await recordRelease(replica, next)
    assert.deepEqual(newer.map(r => r.number), [12, 10])
    assert.deepEqual(newer[0].notes, { title: '', changes: [] })
    assert.deepEqual(newer[1], a[0])
    // A restarting old pod cannot advertise the newer build as its own.
    assert.deepEqual(await recordRelease(db, first), a)
  } finally {
    await replica.end()
  }
})

test('each visible build shows only its own additions, even at the history boundary', async t => {
  const { db } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  const commit = 'a'.repeat(40)
  const old = { title: 'Decks', changes: ['Saved decks'] }
  await recordRelease(db, { number: 1, commit, notes: old })
  const notes = { title: 'Matches', changes: ['Resume', 'Saved decks', 'Replay'] }
  for (let number = 3; number < 10; number++) {
    await recordRelease(db, { number, commit, notes })
  }
  const latest = { title: 'Cards', changes: ['Saved decks', 'New cards', 'Replay', 'Resume'] }
  const builds = await recordRelease(db, { number: 11, commit, notes: latest })
  assert.deepEqual(builds.map(b => b.number), [11, 9, 8, 7, 6, 5, 4, 3])
  assert.deepEqual(builds[0].notes, { title: 'Cards', changes: ['New cards'] })
  assert.ok(builds.slice(1, -1).every(b => b.notes.changes.length === 0))
  assert.deepEqual(builds.at(-1)!.notes, { title: 'Matches', changes: ['Resume', 'Replay'] })
  assert.deepEqual((await db.query('SELECT notes FROM game_releases WHERE number=11')).rows[0].notes, latest)
})
