import { recordRelease } from '../../server/releases.ts'
import assert from 'node:assert/strict'
import { test } from 'node:test'
import pg from 'pg'
import { createHash } from 'node:crypto'
import { initializeDatabase, verifyRuntimeSchema } from '../../server/initialize.ts'
import { adminDirectory } from '../../server/adminDirectory.ts'
import { isAdmin } from '../../server/adminRole.ts'
import { getPuzzleStats } from '../../server/puzzleStats.ts'
import { accountSchema, bugReportSchema, emailSchema, originalGameSchema } from '../../server/schema.ts'
import { openStorage } from '../../server/storage.ts'
import { testDB } from './testServer.ts'
import { puzzles } from '../../puzzles/index.ts'

const lock = "hashtext('netrunner'), hashtext(current_schema())"

test('a restored migration ledger cannot admit a replica without live choices or maintained match summaries', async t => {
  const { db } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  // A partial restore can leave the ledger and all object grants intact.
  await db.query('BEGIN; DELETE FROM choice_signing')
  try {
    await assert.rejects(verifyRuntimeSchema(db), /choice signing/)
  } finally {
    await db.query('ROLLBACK')
  }
  await db.query('ALTER TABLE matches DISABLE TRIGGER record_match_summary')
  await assert.rejects(verifyRuntimeSchema(db), /match summar/i)
  await db.query("INSERT INTO matches(id,c,r,data) VALUES ('game','AI','guest','{}')")
  await db.query('ALTER TABLE matches ENABLE TRIGGER record_match_summary')
  await assert.rejects(verifyRuntimeSchema(db), /match summar/i)
  await db.query("UPDATE matches SET data=data WHERE id='game'")
  await verifyRuntimeSchema(db)
})

test('a slow match backfill leaves other games writable and resumes from committed batches', async t => {
  const { db, url, beforeDrop } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  // Restore version 24 in this disposable schema. Pause inside the second
  // batch until the migration's own timeout cancels it.
  await db.query(`
    DELETE FROM netrunner_migrations WHERE version >= 25;
    DROP FUNCTION record_match_summary() CASCADE;
    DROP TYPE match_summary CASCADE;
    INSERT INTO matches (id,c,r,data)
      SELECT lpad(n::text,3,'0'),'AI','guest','{"at":1}' FROM generate_series(1,200) n;
    CREATE FUNCTION slow_match() RETURNS trigger LANGUAGE plpgsql AS $$
    BEGIN
      RAISE NOTICE 'backfilling';
      PERFORM pg_sleep(3);
      RETURN NEW;
    END $$;
    CREATE TRIGGER slow_match BEFORE UPDATE ON matches
      FOR EACH ROW WHEN (OLD.id='100') EXECUTE FUNCTION slow_match();
  `)
  const init = new pg.Client({ connectionString: url })
  await init.connect()
  beforeDrop.push(() => init.end())
  // A schema change queued behind a writer would block incoming moves.
  // Require the NOWAIT error rather than waiting for a lock timeout.
  await db.query("BEGIN; UPDATE matches SET data=data WHERE id='001'")
  try {
    await assert.rejects(initializeDatabase(init, role), { code: '55P03', message: /could not obtain lock/ })
  } finally {
    await db.query('ROLLBACK')
  }

  const started = new Promise<boolean>(resolve => init.on('notice', n => {
    if (n.message === 'backfilling') resolve(true)
  }))
  const interrupted = assert.rejects(initializeDatabase(init, role), { code: '57014' })
  assert.equal(await Promise.race([started, interrupted]), true)

  // An older replica can save a different game even before its batch runs.
  await db.query(`DO $$ BEGIN
    LOCK TABLE matches IN ROW EXCLUSIVE MODE NOWAIT;
    UPDATE matches SET data='{"at":1,"lastActiveAt":9}' WHERE id='200';
  END $$`)
  await interrupted
  await assert.rejects(verifyRuntimeSchema(db), /Initialize/)
  const snapshot = async () => (await db.query(`SELECT id, xmin, (summary).activity::int AS activity
    FROM matches WHERE summary IS DISTINCT FROM NULL ORDER BY id`)).rows
  const partial = await snapshot()
  assert.equal(partial.length, 65)
  assert.equal(partial.at(-1).activity, 9)

  await db.query('DROP TRIGGER slow_match ON matches')
  // Even a writer holding the row lock on an already filled match must
  // not prevent the remaining batches or the ledger commit.
  await db.query("BEGIN; SELECT id FROM matches WHERE id='001' FOR UPDATE")
  try {
    await initializeDatabase(init, role)
    await verifyRuntimeSchema(init)
  } finally {
    await db.query('ROLLBACK')
  }
  const complete = await snapshot()
  assert.equal(complete.length, 200)
  assert.deepEqual([...complete.slice(0, 64), complete.at(-1)], partial)
  assert.ok(complete.slice(0, -1).every(row => row.activity === 1))
  await initializeDatabase(init, role)
  assert.deepEqual(await snapshot(), complete)
})

test('the admin directory follows pre-upgrade games through finish and expiry under an older writer', async t => {
  const { db } = await testDB(t)
  await db.query(originalGameSchema)
  const game = {
    id: 'legacy', title: 'Training', at: 1,
    seats: { corp: { owner: 'AI', name: 'Apprentice' }, runner: { owner: 'guest', name: 'Visitor' } },
  }
  await db.query("INSERT INTO matches VALUES ('legacy','AI','guest',$1)", [game])
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  const browse = (section: 'live' | 'replays') =>
    adminDirectory(db, { section, query: '@visitor', kind: 'solo', page: 0 })
  assert.deepEqual((await browse('live')).games.map(g => g.id), [game.id])

  // A finished game ignores the old deadline for open games, but a guest's
  // expiry still removes it. Older replicas update only the match document.
  const finished = { ...game, winner: 'corp', openExpiresAt: 2 }
  await db.query("UPDATE matches SET data=$1 WHERE id='legacy'", [finished])
  assert.equal((await browse('live')).total, 0)
  assert.equal((await browse('replays')).total, 1)
  await db.query("UPDATE matches SET data=$1 WHERE id='legacy'", [{ ...finished, guestExpiresAt: 2 }])
  assert.equal((await browse('replays')).total, 0)
})

test('Puzzle stats include earlier attempts once, even when a standalone game adopts the ledger', async t => {
  const { db, url } = await testDB(t)
  await db.query(originalGameSchema)
  await db.query(`INSERT INTO matches VALUES
    ('first', 'AI', 'guest', '{"puzzle":"one","revision":4,"solved":true,"guestExpiresAt":1}'),
    ('again', 'AI', 'guest', '{"puzzle":"one","revision":6,"puzzleRewinds":2}'),
    ('new', 'AI', 'other', '{"puzzle":"one","revision":0}'),
    ('two', 'guest', 'AI', '{"puzzle":"two","revision":4,"puzzleRestarts":1}')`)
  await (await openStorage(url)).end()
  const counts = () => getPuzzleStats(db, ['one', 'two'])
  const expected = {
    one: { players: 1, solvers: 1, rewinds: 2, restarts: 0 },
    two: { players: 1, solvers: 0, rewinds: 0, restarts: 1 },
  }
  assert.deepEqual(await counts(), expected)
  // The same guest has a different key in each edition.
  assert.equal((await db.query('SELECT DISTINCT player FROM puzzle_stats')).rowCount, 2)
  await db.query("DELETE FROM matches WHERE id='first'")
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  assert.deepEqual(await counts(), expected)

  // An older writer only updates match metadata. Its contribution must
  // commit or roll back with that write, including a retry of the same save.
  const save = () => db.query(`UPDATE matches
    SET data='{"puzzle":"one","revision":7,"puzzleRewinds":3}' WHERE id='again'`)
  await db.query('BEGIN')
  await save()
  await db.query('ROLLBACK')
  assert.deepEqual(await counts(), expected)
  await save()
  await save()
  expected.one.rewinds++
  assert.deepEqual(await counts(), expected)
})

test('Migration 12 publishes the puzzle library once while a previous replica serves', async t => {
  const { db, url } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  await db.query('DROP TABLE puzzle_catalog; DELETE FROM netrunner_migrations WHERE version >= 12')
  const owner = new pg.Client({ connectionString: url })
  await owner.connect()
  try {
    await db.query(`SELECT pg_advisory_lock_shared(${lock})`)
    await initializeDatabase(owner, role)
    await verifyRuntimeSchema(db)
    const catalog = async () => (await db.query('SELECT definition FROM puzzle_catalog ORDER BY ordinal'))
      .rows.map(r => r.definition)
    assert.deepEqual(await catalog(), puzzles)

    // A later pod may run the same initializer after the owner edits a puzzle.
    const edited = { ...puzzles[0], title: 'Revised title' }
    await db.query('UPDATE puzzle_catalog SET definition=$1 WHERE id=$2', [JSON.stringify(edited), edited.id])
    await initializeDatabase(owner, role)
    assert.deepEqual(await catalog(), [edited, ...puzzles.slice(1)])
  } finally {
    await db.query(`SELECT pg_advisory_unlock_shared(${lock})`)
    await owner.end()
  }
})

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
    await verifyRuntimeSchema(db)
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
  await db.query(`INSERT INTO netrunner_migrations
    SELECT version + 1, minimum_runtime, 'next-release' FROM netrunner_migrations ORDER BY version DESC LIMIT 1`)
  await initializeDatabase(db, role)
  await verifyRuntimeSchema(db)
  await db.query("UPDATE netrunner_migrations SET minimum_runtime=version WHERE checksum='next-release'")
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

test('skipped builds publish together once, including simultaneous binds, restarts and rollback', async t => {
  const { db, url } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  assert.equal((await db.query('SELECT * FROM game_releases')).rowCount, 0)
  const replica = new pg.Client({ connectionString: url })
  await replica.connect()
  try {
    const build = (number: number) => ({ number, commit: number.toString(16).padStart(40, '0') })
    const controls = { id: 'controls', title: 'Controls', changes: ['New controls'] }
    const preview = { id: 'preview', title: 'Ice', changes: ['Prototype'] }
    const draft = { id: 'draft', supersedes: preview.id, title: 'Ice', changes: ['Earlier controls'] }
    const costs = { id: 'costs', title: 'Costs', changes: ['Earlier costs'] }
    const ice = { id: 'ice', supersedes: [draft.id, costs.id], title: 'Ice', changes: ['Break ice', 'Boost strength'] }
    const bids = { id: 'bids', title: 'Bids', changes: ['Smarter bids'] }
    const entries = [controls, preview, draft, costs, ice, bids]
    const first = await recordRelease(db, build(192), [controls])
    assert.deepEqual(first[0].notes, { title: 'Controls', changes: ['New controls'] })
    const [a, b] = await Promise.all([recordRelease(db, build(196), entries), recordRelease(replica, build(196), entries)])
    assert.deepEqual(a, b)
    assert.deepEqual(a.map(r => r.number), [196, 192])
    assert.deepEqual(a[0].notes, { title: 'Highlights', changes: [...ice.changes, ...bids.changes] })
    assert.ok(Number.isSafeInteger(a[0].firstLive))
    assert.deepEqual(a[1], first[0])
    const newer = { ...controls, id: 'more-controls', supersedes: controls.id }
    assert.deepEqual(await recordRelease(db, build(196), [...entries, newer]), a)
    await assert.rejects(recordRelease(db, { ...build(196), commit: 'c'.repeat(40) }, entries), /different commit/)
    assert.deepEqual(await recordRelease(db, build(192), [controls]), first)
    const maintenance = await recordRelease(db, build(197), [controls, preview, draft, costs])
    assert.deepEqual(maintenance[0].notes, { title: '', changes: [] })
    // Reusing wording with a new ID is deliberate. A restart cannot consume it.
    const [next, ...earlier] = await recordRelease(db, build(198), [...entries, newer])
    assert.deepEqual(next.notes, first[0].notes)
    assert.deepEqual(earlier.at(-1), first[0])
    const mappings = await db.query('SELECT change_id, number::int FROM game_release_changes ORDER BY change_id')
    assert.deepEqual(mappings.rows, [
      { change_id: 'bids', number: 196 }, { change_id: 'controls', number: 192 },
      { change_id: 'costs', number: 196 }, { change_id: 'draft', number: 196 },
      { change_id: 'ice', number: 196 }, { change_id: 'more-controls', number: 198 },
      { change_id: 'preview', number: 196 },
    ])
    // Multiple versions can bind during a rolling deployment.
    const same = [...entries, newer, { ...ice, id: 'other' }]
    const releases = await Promise.all([recordRelease(db, build(199), same), recordRelease(replica, build(200), same)])
    assert.deepEqual(releases.flatMap(history => history[0].notes.changes), ice.changes)
    for (let i = 201; i <= 210; i++) await recordRelease(db, build(i), same)
    const history = await recordRelease(db, build(210), same)
    assert.equal(history.length, 8)
    assert.deepEqual(history.at(-1)?.notes.changes, ice.changes)
  } finally {
    await replica.end()
  }
})

test('failed publication rolls back its build stamp and all change IDs', async t => {
  const { db } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  const entry = { id: 'draft', title: 'Draft', changes: ['A new deck'] }
  const build = { number: 1, commit: 'a'.repeat(40) }
  await assert.rejects(recordRelease(db, build, [entry, entry]), { code: '23505' })
  assert.equal((await db.query('SELECT * FROM game_releases')).rowCount, 0)
  assert.equal((await db.query('SELECT * FROM game_release_changes')).rowCount, 0)
  const [retry] = await recordRelease(db, build, [entry])
  assert.deepEqual(retry.notes.changes, entry.changes)
})

test('migration 11 honors legacy editions published before and during an upgrade', async t => {
  const { db } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  await db.query('DROP TABLE game_release_changes; DELETE FROM netrunner_migrations WHERE version>=11')
  const legacy = async (number: number, id: string | null) => {
    const notes = id ? { title: id, changes: [id] } : { title: '', changes: [] }
    await db.query('INSERT INTO game_releases(number, commit_sha, notes, notes_id) VALUES ($1,$2,$3,$4)',
      [number, 'a'.repeat(40), notes, id])
  }
  await legacy(191, 'old')
  await legacy(192, null)
  const before = await db.query('SELECT * FROM game_releases ORDER BY number')
  await initializeDatabase(db, role)
  assert.deepEqual((await db.query('SELECT * FROM game_releases ORDER BY number')).rows, before.rows)
  assert.deepEqual((await db.query('SELECT * FROM game_release_changes')).rows, [{ change_id: 'old', number: '191' }])
  await legacy(193, 'during')
  const entries = ['old', 'during', 'fresh'].map(id => ({ id, title: id, changes: [id] }))
  const [live] = await recordRelease(db, { number: 196, commit: 'b'.repeat(40) }, entries)
  assert.deepEqual(live.notes, { title: 'fresh', changes: ['fresh'] })
})

test('migration 6 rewrites cumulative history once, including builds outside the visible window', async t => {
  const { db } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  await initializeDatabase(db, role)
  // Restore the pre-upgrade table and ledger in this disposable schema.
  await db.query('DROP TABLE game_release_changes; ALTER TABLE game_releases DROP COLUMN notes_id; DELETE FROM netrunner_migrations WHERE version>=6')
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
  const builds = await recordRelease(db, release, [{ id: 'preview', ...release.notes }])
  assert.deepEqual(builds.map(b => b.number), [13, 12, 10, 9, 8, 7, 6, 5])
  assert.deepEqual(builds[0].notes, release.notes)
  await initializeDatabase(db, role)
  assert.deepEqual(await recordRelease(db, release, [{ id: 'preview', ...release.notes }]), builds)
})

test('the TypeScript reference refuses Rust storage before recreating retired tables', async t => {
  const { db, url } = await testDB(t)
  const role = (await db.query('SELECT current_user AS role')).rows[0].role
  // Native standalone games have no managed migration history.
  await db.query("CREATE TABLE native_matches(id text PRIMARY KEY); INSERT INTO native_matches VALUES ('saved')")
  const blocked = /reference cannot use Rust game storage/
  await assert.rejects(async () => (await openStorage(url)).end(), blocked)
  await assert.rejects(initializeDatabase(db, role), blocked)
  await assert.rejects(verifyRuntimeSchema(db), blocked)
  assert.deepEqual((await db.query('SELECT id FROM native_matches')).rows, [{ id: 'saved' }])
  assert.deepEqual((await db.query(`SELECT tablename FROM pg_tables
    WHERE schemaname=current_schema() AND tablename <> 'native_matches'`)).rows, [])
})
