import assert from 'node:assert/strict'
import test, { type TestContext } from 'node:test'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import { archiveStep, readArchiveBase, readStored, verifyPosition } from '../../server/boardStorage.ts'
import { matchStore } from '../../server/matchStore.ts'
import { migrateReceipts } from '../../server/migrateReceipts.ts'
import { restorePosition } from '../../server/recording.ts'
import { gameSchema } from '../../server/schema.ts'
import { withSavedPosition } from './savedPosition.ts'
import { testDB } from './testServer.ts'

async function fixture(t: TestContext) {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const seat = (owner: string) => ({ owner, name: owner, ready: true, deck: decks['starter-' + owner] })
  const m = await store.create({ corp: seat('corp'), runner: seat('runner') }, 'Migration', { seed: 'receipt-upgrade' })
  const rows = async () => (await db.query('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [m.id])).rows
  const original = withSavedPosition((await rows())[0], undefined, state => {
    delete state.facts.board.receipts
    state.facts.board.extension = { $v: [1, 'only the corp'] }
  })
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [m.id, original.bytes])
  // A newer reported branch has a delta against the older opening. Another
  // discarded step was cleared at rewind and must stay empty.
  const game = restorePosition(original.base, m)
  const before = game.project('corp')
  const key = before.actions.find(a => a.kind === 'keep')!.key
  game.apply('corp', key)
  const fork = archiveStep({ frame: game.frame(), menu: game.menu() }, playedMove(before, key), 1, original.base, game)
  await db.query(`INSERT INTO steps(id,rev,parent,side,frame,reported)
    VALUES ($1,1,0,'corp',$2,true), ($1,2,1,'runner',''::bytea,false)`, [m.id, fork.bytes])
  m.revision = 3
  m.branch = 1
  await store.save(m)
  return { db, url, m, rows, original, fork }
}

test('migrating a rewind preserves pinned forks and clears warm game and incremental log bases before the next write', async t => {
  const { db, m, rows, original, fork } = await fixture(t)
  const replica = matchStore(db)
  const old = await replica.get('matches', m.id)
  const head = await replica.head(old)
  assert.equal(head.frame.corp.receipts, undefined)
  const key = head.frame.corp.actions.find(a => a.kind === 'keep')!.key
  await replica.matchLog(old, 'corp', old.head)
  const before = await rows()
  const preview = await migrateReceipts(db)
  assert.equal(preview.changed, 1)
  assert.equal(preview.frames, 2)
  assert.deepEqual(await rows(), before)
  assert.deepEqual(await migrateReceipts(db, true), preview)
  const rewritten = await rows()
  assert.equal(rewritten[1].reported, true)
  assert.deepEqual(rewritten[2], before[2])
  const opening = await readArchiveBase(db, m.id, 0)
  verifyPosition(opening, readStored(rewritten[0].frame))
  assert.deepEqual(opening.state.engine, original.base.state.engine)
  assert.deepEqual(opening.state.facts.board.extension, original.base.state.facts.board.extension)
  const retained = await readArchiveBase(db, m.id, 1)
  verifyPosition(retained, readStored(rewritten[1].frame))
  assert.deepEqual(retained.state, JSON.parse(JSON.stringify(fork.base.state)))
  assert.equal((await migrateReceipts(db, true)).unchanged, 1)
  assert.deepEqual(await rows(), rewritten)

  await replica.write(async () => {
    const active = await replica.get('matches', m.id)
    assert.deepEqual(active, { ...old, recordingEpoch: 1 })
    assert.equal((await replica.head(active)).frame.corp.receipts, true)
    await replica.move(active, 'corp', key)
  })
  const fresh = matchStore(db)
  const resumed = await fresh.get('matches', m.id)
  const next = await fresh.head(resumed)
  assert.equal(next.projected, true)
  assert.equal(next.frame.runner.decision, 'runner')
  assert.deepEqual(await replica.matchLog(resumed, 'corp', resumed.head),
    await fresh.matchLog(resumed, 'corp', resumed.head))
})

test('a damaged retained fork blocks the entire rewrite, including a valid opening', async t => {
  const { db, m, rows } = await fixture(t)
  await db.query('UPDATE steps SET frame=substring(frame from 1 for 12) WHERE id=$1 AND rev=1', [m.id])
  const before = await rows()
  const result = await migrateReceipts(db, true)
  assert.equal(result.blocked, 1)
  assert.deepEqual(result.blockedIds, [m.id])
  assert.deepEqual(await rows(), before)
  assert.equal((await matchStore(db).get('matches', m.id)).recordingEpoch, undefined)
})

test('a concurrent rewrite invalidates the pending candidate without changing branch or revision', async t => {
  const { db, url, m } = await fixture(t)
  const other = new pg.Client({ connectionString: url })
  await other.connect()
  t.after(() => other.end())
  const query = db.query.bind(db)
  // Allow a second worker to commit after the first reads its snapshot.
  t.mock.method(db, 'query', async (sql: string, args?: unknown[]) => {
    if (sql === 'BEGIN') assert.equal((await migrateReceipts(other, true)).changed, 1)
    return query(sql, args)
  })
  const loser = await migrateReceipts(db, true)
  assert.equal(loser.stale, 1)
  assert.equal(loser.changed, 0)
  const current = await matchStore(db).get('matches', m.id)
  assert.equal(current.recordingEpoch, 1)
  assert.equal(current.branch, m.branch)
  assert.equal(current.revision, m.revision)
})

test('an unreproducible child stays retryable after a verified parent is migrated', async t => {
  const { db, m, rows, original } = await fixture(t)
  const child = withSavedPosition((await rows())[1], original.base, state => {
    delete state.facts.board.receipts
    state.facts.board.turn = 27
  })
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=1', [m.id, child.bytes])
  const result = await migrateReceipts(db, true)
  assert.equal(result.upgraded, 1)
  assert.equal(result.unresolved, 1)
  assert.equal(result.skipped.boardMismatch, 1)
  const after = await rows()
  const retained = await readArchiveBase(db, m.id, 1)
  verifyPosition(retained, readStored(after[1].frame))
  assert.deepEqual(retained.state, child.base.state)
  const retry = await migrateReceipts(db, true)
  assert.equal(retry.unresolved, 1)
  assert.deepEqual(retry.skipped, result.skipped)
  assert.equal(retry.frames, 0)
  assert.deepEqual(await rows(), after)
})

test('the migration distinguishes a missing live recording from a retained result after expiry', async t => {
  const { db, m } = await fixture(t)
  await db.query('DELETE FROM steps WHERE id=$1', [m.id])
  const broken = await migrateReceipts(db, true)
  assert.deepEqual(broken.blockedIds, [m.id])
  assert.equal(broken.expired, 0)
  await matchStore(db).save({ ...m, winner: 'corp', head: -1, replayExpired: true })
  const expired = await migrateReceipts(db)
  assert.equal(expired.expired, 1)
  assert.equal(expired.blocked, 0)
})

test('a preference has no log action to recover and remains an expected skip on reruns', async t => {
  const { db, m, original } = await fixture(t)
  const game = restorePosition(original.base, m)
  game.apply('corp', 'funding')
  const frame = game.frame()
  for (const view of [frame.corp, frame.runner, frame.omni, frame.spectator]) if (view) delete view.receipts
  const preference = archiveStep({ frame }, { kind: 'preference', actor: 'corp' }, 1, original.base, game)
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=1', [m.id, preference.bytes])
  const first = await migrateReceipts(db, true)
  assert.equal(first.upgraded, 1)
  assert.equal(first.unresolved, 0)
  assert.equal(first.skipped.preference, 1)
  const retry = await migrateReceipts(db)
  assert.equal(retry.frames, 0)
  assert.equal(retry.unresolved, 0)
  assert.deepEqual(retry.skipped, first.skipped)
})
