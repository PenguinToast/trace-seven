import { recordRelease } from '../../server/releases.ts'
import assert from 'node:assert/strict'
import { test } from 'node:test'
import pg from 'pg'
import { createHash } from 'node:crypto'
import { initializeDatabase, verifyRuntimeSchema } from '../../server/initialize.ts'
import { isAdmin } from '../../server/adminRole.ts'
import { accountSchema, bugReportSchema, emailSchema, originalGameSchema } from '../../server/schema.ts'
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

test('admin membership follows the account through renames and cannot come from a profile or reused name', async t => {
  const { db } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await db.query(accountSchema)
  await db.query(`INSERT INTO accounts(owner, username, recovery, profile)
    VALUES ('original','Admin','key','{"role":"admin"}')`)
  await initializeDatabase(db, role)
  assert.equal(await isAdmin(db, 'original'), false)
  await assert.rejects(db.query("INSERT INTO admin_accounts VALUES ('guest')"), { code: '23503' })
  await db.query("INSERT INTO admin_accounts VALUES ('original')")
  await db.query("UPDATE accounts SET username='renamed', profile='{}' WHERE owner='original'")
  await db.query("INSERT INTO accounts(owner, username, recovery, profile) VALUES ('new','Admin','key','{}')")
  await initializeDatabase(db, role)
  assert.equal(await isAdmin(db, 'original'), true)
  assert.equal(await isAdmin(db, 'new'), false)
  await db.query("DELETE FROM accounts WHERE owner='original'")
  assert.equal(await isAdmin(db, 'original'), false)
})

test('migration pins only retained branches referenced by older bug reports', async t => {
  const { db } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await db.query(originalGameSchema + bugReportSchema)
  await db.query(`INSERT INTO steps (id,rev,parent,frame) VALUES
    ('match',0,-1,'start'), ('match',1,0,'move'), ('match',2,1,'other branch'),
    ('match',3,1,'surviving cursor'), ('match',4,1,'selected'), ('match',6,4,'end'),
    ('match',7,3,''), ('other',0,-1,'start')`)
  await db.query(`INSERT INTO bug_reports (id,reporter,description,context) VALUES
    ('a','owner','replay','{"position":{"match":"match","step":6,"revision":4}}'),
    ('b','owner','table','{"position":{"match":"match","step":4}}'),
    ('c','owner','pruned','{"position":{"match":"match","step":7,"revision":3}}'),
    ('d','owner','menu','{}')`)
  await initializeDatabase(db, role)
  const { rows } = await db.query('SELECT id,rev FROM steps WHERE reported ORDER BY rev')
  assert.deepEqual(rows, [0, 1, 3, 4, 6].map(rev => ({ id: 'match', rev })))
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
    assert.equal((await db.query('SELECT count(*) FROM netrunner_migrations')).rows[0].count, '10')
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
  await db.query(originalGameSchema + accountSchema)
  await db.query("INSERT INTO receipts VALUES ('player','before','hash','{}')")
  await db.query('CREATE TABLE netrunner_migrations(version int PRIMARY KEY, minimum_runtime int, checksum text)')
  await db.query('INSERT INTO netrunner_migrations VALUES (1, 1, $1)',
    [createHash('sha256').update(originalGameSchema + accountSchema).digest('hex')])
  await db.query(`SELECT pg_advisory_lock(${lock})`)
  const init = new pg.Client({ connectionString: url })
  await init.connect()
  try {
    const role = (await init.query('SELECT current_user AS role')).rows[0].role
    await initializeDatabase(init, role)
    await verifyRuntimeSchema(init)
    // A draining writer still uses the four-column insert.
    await db.query("INSERT INTO receipts VALUES ('player','during','hash','{}')")
    assert.equal((await init.query("SELECT 1 FROM receipts WHERE created_at > now()-interval '1 minute'")).rowCount, 2)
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
  await db.query("INSERT INTO netrunner_migrations VALUES (11, 1, 'next-release')")
  await initializeDatabase(db, role)
  await verifyRuntimeSchema(db)
  await db.query('UPDATE netrunner_migrations SET minimum_runtime=11 WHERE version=11')
  await assert.rejects(initializeDatabase(db, role), /newer game release/)
  await assert.rejects(verifyRuntimeSchema(db), /newer game release/)
  await db.query("UPDATE netrunner_migrations SET checksum='different' WHERE version=1")
  await assert.rejects(initializeDatabase(db, role), /differs from this release/)
})

test('serving and schema preflight no longer depend on the retired browser archive', async t => {
  const { db } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  const { rows } = await db.query('SELECT checksum FROM netrunner_migrations WHERE version=2')
  assert.equal(rows[0].checksum, '923a6c6f246da310a5872a76e1173dc5a35728e0f725e1010e5d2ed51491ccbd')
  await db.query('DROP TABLE release_bundles')
  await initializeDatabase(db, role)
  await verifyRuntimeSchema(db)
  assert.equal((await db.query("SELECT to_regclass('release_bundles') AS archive")).rows[0].archive, null)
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
    const [a, b] = await Promise.all([recordRelease(db, first, 'controls'), recordRelease(replica, first, 'controls')])
    assert.deepEqual(a, b)
    assert.ok(Number.isSafeInteger(a[0].firstLive))
    assert.deepEqual(await recordRelease(db, { ...first, notes: { title: 'Other notes', changes: [] } }, 'other'), a)
    await assert.rejects(recordRelease(db, { ...first, commit: 'c'.repeat(40) }, 'controls'), /different commit/)
    const next = { ...first, number: 12, commit: 'b'.repeat(40) }
    const newer = await recordRelease(replica, next, 'controls')
    assert.deepEqual(newer.map(r => r.number), [12, 10])
    assert.deepEqual(newer[0].notes, { title: '', changes: [] })
    assert.deepEqual(newer[1], a[0])
    // A different edition can deliberately reuse wording. Reads return stored notes verbatim.
    const edited = { title: 'More controls', changes: ['New controls', 'New shortcuts'] }
    const [live] = await recordRelease(db, { ...next, number: 13, notes: edited }, 'shortcuts')
    assert.deepEqual(live.notes, edited)
    assert.deepEqual((await db.query('SELECT notes FROM game_releases WHERE number=12')).rows[0].notes, newer[0].notes)
    // A restarting old pod cannot advertise the newer build as its own.
    assert.deepEqual(await recordRelease(db, first, 'controls'), a)
  } finally {
    await replica.end()
  }
})

test('migration 6 rewrites cumulative history once, including builds outside the visible window', async t => {
  const { db } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  // Restore the pre-upgrade table and ledger in this disposable schema.
  await db.query('ALTER TABLE game_releases DROP COLUMN notes_id; DELETE FROM netrunner_migrations WHERE version>=6')
  const old = { title: 'Decks', changes: ['Saved decks'] }
  const cumulative = { title: 'Matches', changes: ['Resume', 'Saved decks', 'Replay', 'Resume'] }
  const seed = async (number: number, notes: typeof old) => {
    await db.query('INSERT INTO game_releases(number, commit_sha, notes) VALUES ($1,$2,$3)',
      [number, number.toString(16).padStart(40, '0'), notes])
  }
  await seed(1, old)
  for (let number = 3; number < 11; number++) await seed(number, cumulative)
  await seed(12, { title: 'Cards', changes: ['Saved decks', 'New cards', 'Replay', 'Resume'] })
  const stamps = async () => (await db.query('SELECT number, commit_sha, first_live FROM game_releases ORDER BY number')).rows
  const before = await stamps()
  await initializeDatabase(db, role)
  assert.deepEqual(await stamps(), before)
  const history = (await db.query('SELECT notes FROM game_releases ORDER BY number')).rows.map(r => r.notes)
  assert.deepEqual(history, [
    old, { title: 'Matches', changes: ['Resume', 'Replay'] },
    ...Array(7).fill({ title: '', changes: [] }), { title: 'Cards', changes: ['New cards'] },
  ])
  const release = { number: 13, commit: 'f'.repeat(40), notes: { title: 'Preview', changes: ['New cards'] } }
  const builds = await recordRelease(db, release, 'preview')
  assert.deepEqual(builds.map(b => b.number), [13, 12, 10, 9, 8, 7, 6, 5])
  assert.deepEqual(builds[0].notes, release.notes)
  await initializeDatabase(db, role)
  assert.deepEqual(await recordRelease(db, release, 'preview'), builds)
})
