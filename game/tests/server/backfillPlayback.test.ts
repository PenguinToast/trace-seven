import assert from 'node:assert/strict'
import test, { type TestContext } from 'node:test'
import { deflateSync, inflateSync } from 'node:zlib'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { cardName, labeled, msg } from '../../engine/messages.ts'
import { backfillPlayback } from '../../server/backfillPlayback.ts'
import { checkpointInterval, isStored, readStored } from '../../server/boardStorage.ts'
import { historicalMove } from '../../server/historicalMove.ts'
import { matchStore } from '../../server/matchStore.ts'
import { promoteReplays } from '../../server/promoteReplays.ts'
import { decode, type Step } from '../../server/recording.ts'
import { registerRecordingReader } from '../../server/recordingRollout.ts'
import { gameSchema } from '../../server/schema.ts'
import { encode, storeV2Head } from './legacyRecording.ts'
import { testDB } from './testServer.ts'

async function archive(t: TestContext) {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'player', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Playback history', { level: 1, seed: 'playback-archive' })
  const steps = async () => (await db.query<Step>('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [game.id])).rows
  // Capture the pending offer while it is still live. A v2 writer kept that
  // entire snapshot forever, even after the next decision had been made.
  const historical = async () => {
    const step = (await steps()).find(row => row.rev === game.head)!
    const { frame, menu, digest, build } = decode(step)
    return encode(frame, menu!, digest, build)
  }
  return { db, url, store, game, steps, historical }
}

test('a rolling upgrade keeps writing v2 until every older replica has drained', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const lease = "SELECT pg_advisory_lock_shared(hashtext('netrunner'), hashtext(current_schema()))"
  const old = new pg.Client({ connectionString: url })
  const peer = new pg.Client({ connectionString: url })
  await old.connect()
  await peer.connect()
  t.after(async () => { await Promise.all([old.end(), peer.end()]) })
  await old.query(lease)
  for (const client of [db, peer]) {
    await registerRecordingReader(client)
    await client.query(lease)
  }
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'player', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Rollout', { level: 1, seed: 'overlap' })
  const frames = async () => (await db.query<Step>('SELECT frame FROM steps WHERE id=$1 ORDER BY rev', [game.id])).rows
  await store.move(game, 'corp', 'hold')
  for (const { frame } of await frames()) assert.equal(JSON.parse(inflateSync(frame).toString()).formatVersion, 2)
  await assert.rejects(backfillPlayback(peer, { apply: true }), /Drain older/)
  await old.query('SELECT pg_advisory_unlock_all()')
  await store.move(game, 'corp', 'hold')
  assert.deepEqual((await frames()).map(row => isStored(row.frame)), [false, false, true])
  assert.equal((await backfillPlayback(peer, { apply: true })).updated, 2)
  await store.move(game, 'corp', 'concede')
  for (const row of await frames()) assert.ok('boards' in readStored(row.frame))
  assert.equal((await backfillPlayback(peer)).needsBackfill, 0)
})

test('historical multi-picks use semantic order and only the recorded actor’s proven menu', async t => {
  const { steps } = await archive(t)
  const previous = decode((await steps())[0])
  previous.menu = ['hidden-first', 'hidden-second']
  const view = previous.frame.corp
  view.decision = 'corp'
  view.phase = 'choice'
  view.pickGroup = { commit: 'Trash', commitMessage: msg('Trash') }
  view.actions = [
    { key: '12.1', kind: 'select', ...labeled(cardName('Sure Gamble')) },
    { key: '12.0', kind: 'select', ...labeled(cardName('Hedge Fund')) },
  ]
  const move = {
    key: '12.1', parentDigest: previous.digest, labelMessage: msg('Original choice'),
    input: { choice: 'hidden-second', picks: ['hidden-second', 'hidden-first'], route: [] },
  }
  const row = { side: 'corp' as const, rev: 1, key: JSON.stringify(move), label: null }
  const fact = historicalMove(previous, row)
  assert.equal(fact.kind, 'select')
  assert.equal(fact.purpose, 'trash')
  assert.deepEqual(fact.targets.map(c => 'id' in c && c.id), ['sure_gamble', 'hedge_fund'])
  assert.doesNotMatch(JSON.stringify(fact), /hidden-|Original choice|12\./)
  const one = historicalMove(previous, { ...row, key: JSON.stringify({
    ...move, input: { choice: 'hidden-second', route: [] },
  }) })
  assert.equal(one.kind, 'select')
  assert.deepEqual(one.targets, [{ id: 'sure_gamble' }])
  const fallback = { kind: 'legacy', actor: 'corp', message: move.labelMessage }
  assert.deepEqual(historicalMove(undefined, row), fallback)
  assert.deepEqual(historicalMove({ ...previous, digest: 'different-parent' }, row), fallback)
  assert.deepEqual(historicalMove({ ...previous, menu: previous.menu.toReversed() }, row), fallback)
  const stale = structuredClone(previous)
  stale.frame.corp.actions[1].key = '13.0'
  assert.deepEqual(historicalMove(stale, row), fallback)
  view.pickProgress = { picked: ['before'], limit: 2 }
  assert.deepEqual(historicalMove(previous, row), fallback)
  const retired = { ...row, key: 'obsolete-private-input' }
  assert.deepEqual(historicalMove(previous, retired), { kind: 'private', actor: 'corp' })
  assert.deepEqual(historicalMove(previous, { ...retired, label: 'Concede' }),
    { kind: 'legacy', actor: 'corp', message: msg('Concede') })
})

test('backfill preserves recovery, pinned forks and pruned rows, and skips locked or changed records', async t => {
  const { db, url, game, store, steps, historical } = await archive(t)
  const opening = await historical()
  await store.move(game, 'corp', 'hold')
  const fork = await historical()
  await db.query('UPDATE steps SET reported=true WHERE id=$1 AND rev=1', [game.id])
  await store.move(game, 'corp', 'hold')
  await store.requestRewind(game, 'corp', 0)
  const keep = (await store.head(game)).frame.corp.actions.find(a => a.kind === 'keep')!
  await store.move(game, 'corp', keep.key)
  const original = await steps()
  assert.deepEqual(original.map(s => !!s.frame.length), [true, true, false, true])
  const head = deflateSync(JSON.stringify({ ...JSON.parse(inflateSync(await historical()).toString()),
    futureRecovery: { revision: game.head } }))
  await db.query('UPDATE steps SET frame=CASE rev WHEN 0 THEN $2::bytea WHEN 1 THEN $3::bytea ELSE $4::bytea END WHERE id=$1 AND rev<>2',
    [game.id, opening, fork, head])
  const before = await steps()
  const playback = (seat: 'corp' | 'runner') => store.playback({ ...game, winner: 'corp' }, seat, seat)
  const actor = await playback('corp'), opponent = await playback('runner')
  assert.equal(actor.steps.at(-1)!.move.kind, 'keep')
  assert.deepEqual(opponent.steps.at(-1)!.move, { kind: 'private', actor: 'corp' })
  const preview = await backfillPlayback(db)
  assert.equal(preview.scanned, 3)
  assert.equal(preview.needsBackfill, 3)
  assert.equal(preview.updated, 0)
  assert.equal(preview.legacy + preview.masked + preview.invalid, 0)
  assert.deepEqual(await steps(), before)

  const writer = new pg.Client({ connectionString: url })
  await writer.connect()
  try {
    await writer.query('BEGIN')
    await writer.query('SELECT id FROM matches WHERE id=$1 FOR UPDATE', [game.id])
    assert.equal((await backfillPlayback(db, { apply: true })).busy, 3)
    await writer.query('COMMIT')
    assert.deepEqual(await steps(), before)

    // Each can change independently between the snapshot and the lock.
    // A single stale input must prevent every dependent write.
    const query = db.query.bind(db)
    const parent = deflateSync(' ' + inflateSync(before[0].frame).toString())
    for (const update of [
      () => writer.query('UPDATE matches SET data=data WHERE id=$1', [game.id]),
      () => writer.query("UPDATE decisions SET label='Older label' WHERE id=$1 AND rev=$2", [game.id, game.head]),
      () => writer.query('UPDATE steps SET reported=true WHERE id=$1 AND rev=0', [game.id]),
      () => writer.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [game.id, parent]),
    ]) {
      const intercept = t.mock.method(db, 'query', async (sql: string, values?: unknown[]) => {
        if (sql === 'BEGIN') await update()
        return query(sql, values)
      })
      assert.equal((await backfillPlayback(db, { apply: true })).busy, 3, update.toString())
      intercept.mock.restore()
      assert.deepEqual((await steps()).slice(1), before.slice(1))
    }
  } finally {
    await writer.end()
  }

  const ready = await steps()
  const result = await backfillPlayback(db, { apply: true })
  assert.equal(result.updated, 3)
  const after = await steps()
  assert.equal(JSON.stringify(await playback('corp')), JSON.stringify(actor))
  assert.equal(JSON.stringify(await playback('runner')), JSON.stringify(opponent))
  for (const [i, step] of after.entries()) {
    assert.deepEqual({ ...step, frame: ready[i].frame }, ready[i])
    if (!step.frame.length) continue
    const saved = readStored(step.frame)
    assert.deepEqual(saved.playback, readStored(original[i].frame).playback)
    if (step.rev === game.head) {
      assert.ok('frame' in saved)
      assert.deepEqual(decode(step).menu, decode(ready[i]).menu)
      assert.deepEqual('futureRecovery' in saved && saved.futureRecovery, { revision: game.head })
    } else {
      assert.ok('boards' in saved && !('menu' in saved))
      assert.equal(saved.depth, step.rev)
    }
  }
  assert.equal((await backfillPlayback(db, { apply: true })).needsBackfill, 0)
  assert.deepEqual(await steps(), after)
  const fresh = matchStore(db)
  const active = await fresh.get('matches', game.id)
  const runner = (await fresh.head(active)).frame.runner.actions.find(a => a.kind === 'keep')!
  await fresh.move(active, 'runner', runner.key)
  assert.ok(active.head > game.head)
  assert.ok('boards' in readStored((await steps()).find(s => s.rev === game.head)!.frame))
  await fresh.requestRewind(active, 'corp', 0)
  const resumed = matchStore(db)
  const restored = await resumed.get('matches', game.id)
  const openingOffer = (await resumed.displayHead(restored)).frame.corp.actions.find(a => a.kind === 'keep')!
  await resumed.move(restored, 'corp', openingOffer.key)
  assert.equal((await resumed.head(restored)).frame.runner.decision, 'runner')
})

test('a live game can advance across deployment before its old decisions are backfilled', async t => {
  const { db, game, store, steps } = await archive(t)
  await storeV2Head(db, game.id, game.head)
  const keep = (await store.head(game)).frame.corp.actions.find(a => a.kind === 'keep')!
  await store.move(game, 'corp', keep.key)
  await storeV2Head(db, game.id, game.head)
  await store.move(game, 'runner', 'hold')
  await store.move(game, 'runner', 'hold')
  const before = await steps()
  assert.deepEqual(before.map(s => isStored(s.frame)), [false, false, true, true])
  const checkpoint = readStored(before[2].frame)
  assert.ok('boards' in checkpoint && checkpoint.depth === 0)
  assert.equal((await promoteReplays(db, { apply: true })).updated, 0)
  const result = await backfillPlayback(db, { apply: true })
  assert.equal(result.updated, 2)
  const after = await steps()
  assert.equal(readStored(after[1].frame).playback.kind, 'keep')
  assert.deepEqual(after.slice(2), before.slice(2))
  const again = await backfillPlayback(db)
  assert.equal(again.invalid + again.needsBackfill, 0)
  const fresh = matchStore(db)
  const resumed = await fresh.get('matches', game.id)
  const runner = (await fresh.head(resumed)).frame.runner.actions.find(a => a.kind === 'keep')!
  await fresh.move(resumed, 'runner', runner.key)
})

test('backfill verifies every branch and commits a whole match or none, even across write batches', async t => {
  const { db, game, steps, historical } = await archive(t)
  const raw = await historical()
  // A long archived line plus a pinned decision branching at the opening.
  const old = JSON.stringify({ ...game, revision: 66, head: 66, winner: 'corp' })
  await db.query('UPDATE matches SET data=$2 WHERE id=$1', [game.id, old])
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1', [game.id, raw])
  await db.query(`INSERT INTO steps(id,rev,parent,side,key,frame,reported)
    SELECT $1,n,CASE n WHEN 66 THEN 0 ELSE n-1 END,'corp','retired-input',$2,n<>66 FROM generate_series(1,66) n`, [game.id, raw])
  await db.query("INSERT INTO decisions(id,rev,label) VALUES ($1,65,'Captured actor-only label')", [game.id])
  const set = (frame: Buffer) => db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=66', [game.id, frame])
  await set(deflateSync('{"frame": {}}'))
  assert.equal((await backfillPlayback(db, { apply: true })).unpromoted, 1)
  await db.query("UPDATE steps SET frame=''::bytea WHERE id=$1 AND rev=64", [game.id])
  const pruned = await steps()
  assert.equal((await backfillPlayback(db, { apply: true })).invalid, 1)
  assert.deepEqual(await steps(), pruned)
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=64', [game.id, raw])
  await set(Buffer.from('corrupt'))
  const broken = await steps()
  const invalid = await backfillPlayback(db, { apply: true })
  assert.equal(invalid.scanned, 67)
  assert.equal(invalid.invalid, 1)
  assert.equal(invalid.updated, 0)
  assert.deepEqual(await steps(), broken)
  await set(raw)
  const before = await steps()
  const query = db.query.bind(db)
  let writes = 0
  const intercept = t.mock.method(db, 'query', async (sql: string, values?: unknown[]) => {
    if (sql.includes('UPDATE steps') && ++writes === 2) throw Error('interrupted')
    return query(sql, values)
  })
  await assert.rejects(backfillPlayback(db, { apply: true }), /interrupted/)
  intercept.mock.restore()
  assert.deepEqual(await steps(), before)
  const result = await backfillPlayback(db, { apply: true })
  assert.equal(result.updated, 67)
  assert.equal(result.legacy, 1)
  assert.equal(result.masked, 65)
  assert.ok(result.plannedByteChange < 0)
  assert.doesNotMatch(JSON.stringify(result), /retired-input|Captured actor-only label/)
  const after = await steps()
  assert.equal(result.plannedByteChange, after.reduce((n, row) => n + row.frame.length - raw.length, 0))
  for (const row of after) {
    assert.ok(isStored(row.frame))
    const saved = readStored(row.frame)
    assert.ok('boards' in saved)
    assert.equal(saved.depth, row.rev === 66 ? 1 : row.rev % checkpointInterval)
    assert.ok(!('menu' in saved))
  }
  assert.deepEqual(readStored(after[65].frame).playback, {
    kind: 'legacy', actor: 'corp', message: msg('@legacy', 'Captured actor-only label'),
  })
  const again = await backfillPlayback(db)
  assert.equal(again.needsBackfill + again.invalid, 0)
  assert.equal(again.legacy, 1)
  assert.equal(again.masked, 65)
  const promotion = await promoteReplays(db, { apply: true })
  assert.equal(promotion.updated + promotion.invalid, 0)
  assert.deepEqual(await steps(), after)
})
