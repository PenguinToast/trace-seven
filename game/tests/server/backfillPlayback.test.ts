import assert from 'node:assert/strict'
import test, { type TestContext } from 'node:test'
import { deflateSync, inflateSync } from 'node:zlib'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { cardName, labeled, msg } from '../../engine/messages.ts'
import { backfillPlayback } from '../../server/backfillPlayback.ts'
import { historicalMove } from '../../server/historicalMove.ts'
import { matchStore } from '../../server/matchStore.ts'
import { decode, type Step } from '../../server/recording.ts'
import { gameSchema } from '../../server/schema.ts'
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
  return { db, url, store, game, steps }
}

function historical(frame: Uint8Array) {
  const value = JSON.parse(inflateSync(frame).toString())
  delete value.playback
  return deflateSync('{"future":1.00,' + JSON.stringify(value).slice(1))
}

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
  const { db, url, game, store, steps } = await archive(t)
  await store.move(game, 'corp', 'hold')
  await db.query('UPDATE steps SET reported=true WHERE id=$1 AND rev=1', [game.id])
  await store.move(game, 'corp', 'hold')
  await store.requestRewind(game, 'corp', 0)
  const keep = (await store.head(game)).frame.corp.actions.find(a => a.kind === 'keep')!
  await store.move(game, 'corp', keep.key)
  const original = await steps()
  assert.deepEqual(original.map(s => !!s.frame.length), [true, true, false, true])
  for (const s of original) if (s.frame.length)
    await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [game.id, s.rev, historical(s.frame)])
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

    // Change the parent after planning but before the conditional write.
    // Neither child may be materialized from the stale bytes.
    const query = db.query.bind(db)
    const intercept = t.mock.method(db, 'query', async (sql: string, values?: unknown[]) => {
      if (sql.includes('UPDATE steps')) {
        const parent = deflateSync(' ' + inflateSync(before[0].frame).toString())
        await writer.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [game.id, parent])
      }
      return query(sql, values)
    })
    assert.equal((await backfillPlayback(db, { apply: true })).busy, 3)
    intercept.mock.restore()
    assert.deepEqual((await steps()).slice(1), before.slice(1))
  } finally {
    await writer.end()
  }

  const ready = await steps()
  const result = await backfillPlayback(db, { apply: true })
  assert.equal(result.updated, 3)
  const after = await steps()
  assert.deepEqual(await playback('corp'), actor)
  assert.deepEqual(await playback('runner'), opponent)
  for (const [i, step] of after.entries()) {
    assert.deepEqual({ ...step, frame: ready[i].frame }, ready[i])
    if (!step.frame.length) continue
    const playback = decode(step).playback
    assert.deepEqual(playback, decode(original[i]).playback)
    const raw = inflateSync(ready[i].frame).toString()
    assert.equal(inflateSync(step.frame).toString(), raw.slice(0, -1) + ',"playback":' + JSON.stringify(playback) + '}')
  }
  assert.equal((await backfillPlayback(db, { apply: true })).needsBackfill, 0)
  assert.deepEqual(await steps(), after)
  const fresh = matchStore(db)
  const active = await fresh.get('matches', game.id)
  const runner = (await fresh.head(active)).frame.runner.actions.find(a => a.kind === 'keep')!
  await fresh.move(active, 'runner', runner.key)
  assert.ok(active.head > game.head)
})

test('backfill audits fallback and invalid rows on later pages without exposing labels or inventing facts', async t => {
  const { db, game, steps } = await archive(t)
  const opening = (await steps())[0]
  const raw = historical(opening.frame)
  await db.query(`INSERT INTO steps(id,rev,parent,side,key,frame)
    SELECT $1,n,0,'corp','retired-input',$2 FROM generate_series(1,66) n`, [game.id, raw])
  await db.query("INSERT INTO decisions(id,rev,label) VALUES ($1,65,'Captured actor-only label')", [game.id])
  const wrong = JSON.parse(inflateSync(raw).toString())
  wrong.playback = { kind: 'private', actor: 'runner' }
  await db.query(`UPDATE steps SET frame=CASE rev
    WHEN 1 THEN $2::bytea WHEN 2 THEN $3::bytea WHEN 3 THEN $4::bytea END
    WHERE id=$1 AND rev IN (1,2,3)`, [game.id, deflateSync(JSON.stringify(wrong)),
    deflateSync('{"frame": {}}'), Buffer.from('corrupt')])
  const before = await steps()
  const result = await backfillPlayback(db, { apply: true })
  assert.equal(result.scanned, 67)
  assert.equal(result.invalid, 2)
  assert.equal(result.unpromoted, 1)
  assert.equal(result.updated, 63)
  assert.equal(result.legacy, 1)
  assert.equal(result.masked, 62)
  assert.doesNotMatch(JSON.stringify(result), /retired-input|Captured actor-only label/)
  const after = await steps()
  assert.deepEqual(after.slice(0, 4), before.slice(0, 4))
  assert.deepEqual(decode(after[65]).playback, {
    kind: 'legacy', actor: 'corp', message: msg('@legacy', 'Captured actor-only label'),
  })
  const again = await backfillPlayback(db)
  assert.equal(again.needsBackfill, 0)
  assert.equal(again.legacy, 1)
  assert.equal(again.masked, 62)
})
