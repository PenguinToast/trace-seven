import assert from 'node:assert/strict'
import test, { type TestContext } from 'node:test'
import { gzipSync } from 'node:zlib'
import pg from 'pg'
import { choose } from '../../ai.ts'
import { decks } from '../../catalog.ts'
import { packBoard, playbackTape, restorePlayback } from '../../engine/playback.ts'
import { compactTape } from '../../engine/recordedMessages.ts'
import { collectLog } from '../../logEvents.ts'
import { adminReplay } from '../../server/adminPlayback.ts'
import { archiveStep, checkpointInterval, readRecordings, readStored, storageVersion, type ArchiveBase } from '../../server/boardStorage.ts'
import { backfillPlayback } from '../../server/backfillPlayback.ts'
import { submitBugReport } from '../../server/bugReports.ts'
import { matchStore } from '../../server/matchStore.ts'
import { seatView } from '../../server/model.ts'
import { deal, type Step } from '../../server/recording.ts'
import { accountSchema, adminSchema, bugReportSchema, gameSchema } from '../../server/schema.ts'
import type { Frame } from '../../types.ts'
import { encode } from './legacyRecording.ts'
import { trackStepWrites } from './stepWrites.ts'
import { testDB } from './testServer.ts'

const persisted = (value: unknown) => JSON.parse(JSON.stringify(value))
const liveFields = /"(?:actions|nextAction|nextActions|responses|prepare|prepared|prompt|promptMessage|window|stops|log|menu|identityAbility|selected|pickHint|pickGroup|effectChoices)"\s*:/

async function fixture(t: TestContext) {
  const { db, url } = await testDB(t)
  await db.query(gameSchema + accountSchema + bugReportSchema + adminSchema)
  await trackStepWrites(db)
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'P', name: 'North', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'South', ready: true, deck: decks['starter-runner'] },
  }, 'Playback', { level: 1, seed: 'playback-size' })
  return { db, url, store, game }
}

test('each position is written once and preserves every perspective across checkpoints, restarts and a reported fork', async t => {
  let { db, store, game } = await fixture(t)
  await db.query('CREATE TEMP TABLE legacy_steps (LIKE steps)')
  const memory = { corp: {}, runner: {} }
  const positions: Frame[] = []
  // Play a second engine in lockstep. Its full v2 snapshots include the
  // menu and never pass through the v3 writer or decoder.
  const oracle = deal(game)
  let checkpoints = 0
  for (let i = 0; ; i++) {
    const frame = oracle.frame(false)
    positions.push(frame)
    const { rows: [row] } = await db.query<Step & { data: string }>(
      'SELECT s.*,m.data FROM steps s JOIN matches m USING(id) WHERE s.id=$1 AND s.rev=$2', [game.id, game.head])
    // Check each pending position immediately, before another move or
    // finalization could replace a temporary full frame.
    const saved = readStored(row.frame)
    assert.equal(saved.formatVersion, storageVersion)
    assert.ok('boards' in saved && !('frame' in saved))
    assert.doesNotMatch(JSON.stringify(saved), liveFields)
    for (const value of [row.data, row.key ?? ''])
      assert.doesNotMatch(value, /"(?:frame|boards|menu|actions|prompt|promptMessage)"\s*:/)
    for (const board of Object.values(saved.boards)) assert.ok(!('reason' in board))
    assert.equal(saved.base, i % checkpointInterval ? row.parent : undefined)
    if (saved.base === undefined) checkpoints++
    else {
      assert.ok(!('side' in saved.boards.corp) && !('side' in saved.boards.runner), 'a change must omit unchanged board fields')
    }
    const digest = oracle.recoveryDigest()
    assert.equal(saved.digest, digest)
    const legacy = encode(frame, oracle.menu(), digest)
    await db.query(`INSERT INTO legacy_steps(id,rev,parent,side,key,frame)
      SELECT id,rev,parent,side,key,$3 FROM steps WHERE id=$1 AND rev=$2`, [game.id, game.head, legacy])
    if (game.winner) break
    if (i === checkpointInterval - 1 || i === checkpointInterval + 1) {
      store = matchStore(db)
      game = await store.get('matches', game.id)
      assert.deepEqual(persisted((await store.displayHead(game)).frame), persisted(frame))
    }
    const actor = frame.corp.decision
    const key = i === 80 ? 'concede' : choose(frame[actor], 'hard', memory[actor])
    oracle.record(actor, key)
    await store.write(() => store.move(game, actor, key))
  }

  const { rows } = await db.query<Step>('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [game.id])
  assert.equal(rows.length, positions.length)
  assert.ok(checkpoints >= 2 && checkpoints < rows.length / 4)

  // Row events include transient writes invisible to a final size check.
  // Measure logical bytes sent to steps separately from retained TOAST sizes.
  const { rows: writes } = await db.query<{ op: string; rev: number; bytes: number }>(
    'SELECT op,rev,bytes FROM step_writes WHERE id=$1 ORDER BY rev', [game.id])
  assert.deepEqual(writes, rows.map(({ rev, frame, key }) => ({
    op: 'INSERT', rev, bytes: frame.byteLength + Buffer.byteLength(key ?? ''),
  })), 'ordinary play must insert one final payload per revision, without rewriting any step')
  const written = writes.reduce((sum, row) => sum + row.bytes, 0)
  const { rows: [bytes] } = await db.query(`SELECT count(*)::int AS positions,
      bool_and(s.key IS NOT DISTINCT FROM l.key) AS unchanged,
      sum(octet_length(l.frame) + coalesce(octet_length(l.key), 0))::int AS legacy_written,
      sum(pg_column_size(s.frame) + coalesce(pg_column_size(s.key), 0))::int AS archived,
      sum(pg_column_size(l.frame) + coalesce(pg_column_size(l.key), 0))::int AS legacy
    FROM steps s JOIN legacy_steps l USING(id,rev) WHERE s.id=$1`, [game.id])
  t.diagnostic(JSON.stringify({ ...bytes, written, checkpoints }))
  assert.equal(bytes.positions, positions.length)
  assert.ok(bytes.unchanged)
  assert.ok(written < bytes.legacy_written / 2, 'replay writes repeat too much data')
  assert.ok(bytes.archived < bytes.legacy / 2, 'stored history repeats too much data')

  store = matchStore(db)
  game = await store.get('matches', game.id)
  const seats = ['corp', 'runner', 'omni'] as const
  const expected = new Map<string, string>()
  for (const seat of seats) {
    const views = positions.map(frame => seat === 'omni' ? { ...frame.omni!, side: 'corp' as const } : seatView(frame, seat))
    const json = JSON.stringify(await store.playback(game, 'corp', seat))
    const decoded = restorePlayback(JSON.parse(json))
    const old = JSON.stringify(compactTape({ ...decoded, views }))
    expected.set(seat, json)
    assert.ok(Buffer.byteLength(json) < Buffer.byteLength(old) / 2, seat + ' repeats too much board data')
    assert.ok(gzipSync(json).length < gzipSync(old).length, seat + ' gzip grew')
    const { steps } = JSON.parse(json)
    for (const { move, board } of steps) {
      assert.notEqual(move.kind, 'legacy')
      if (seat !== 'omni' && move.actor && move.actor !== seat) assert.deepEqual(move, { kind: 'private', actor: move.actor })
      assert.ok(!('reason' in board))
      assert.doesNotMatch(JSON.stringify(board), liveFields)
    }
    assert.equal(decoded.views.length, views.length)
    assert.equal(decoded.views.at(-1)!.reason, views.at(-1)!.reason)
    for (const [i, view] of views.entries())
      assert.deepEqual(persisted(packBoard(decoded.views[i])), persisted(packBoard(view)), seat + ' position ' + i)
    assert.deepEqual(collectLog(decoded.views), collectLog(views))
    assert.deepEqual(await store.matchLog(game, seat, game.head), collectLog(views))
    assert.deepEqual(persisted(playbackTape(decoded)), JSON.parse(json))
  }

  // Rebuild an earlier decision from a delta and resume on a different branch.
  const match = game.id
  const report = await store.write(() => submitBugReport(db, 'P', {
    description: 'Unexpected board', width: 390, height: 844, page: 'table',
    position: { match, branch: game.branch, step: game.head, perspective: 'corp' },
  }))
  const pinned = await adminReplay(db, { match, report }, true)
  assert.equal(pinned.reportedMove, positions.length - 1)
  const target = checkpointInterval + 3
  const original = structuredClone(game)
  const winner = game.winner!
  await store.write(() => store.requestRewind(game, 'corp', target))
  store = matchStore(db)
  game = await store.get('matches', match)
  assert.deepEqual(persisted((await store.displayHead(game)).frame), persisted(positions[target]))
  await store.write(() => store.move(game, winner, 'concede'))
  const fork = restorePlayback(await store.playback(game, 'corp', 'omni'))
  assert.equal(fork.views.length, target + 2)
  assert.equal(fork.views.at(-1)!.winner, winner === 'corp' ? 'runner' : 'corp')
  assert.deepEqual(await adminReplay(db, { match, report }, true), pinned)

  // Playback of the reported branch must outlive the private input format.
  await db.query('UPDATE steps SET key=NULL WHERE id=$1', [match])
  for (const seat of seats)
    assert.equal(JSON.stringify(await matchStore(db).playback(original, 'corp', seat)), expected.get(seat))

  await db.query('UPDATE steps SET frame=$1 WHERE id=$2 AND rev=1', [rows[2].frame, match])
  await assert.rejects(readRecordings(db, match, [1]), /incomplete/)
})

test('rewinding a reported live position preserves its original payload without rewriting it', async t => {
  const { db, store, game } = await fixture(t)
  const keep = (await store.head(game)).frame.corp.actions.find(a => a.kind === 'keep')!
  await store.write(() => store.move(game, 'corp', keep.key))
  const { id: match, branch, head: step } = game
  const report = await store.write(() => submitBugReport(db, 'P', {
    description: 'Unexpected board', width: 390, height: 844, page: 'table',
    position: { match, branch, step, perspective: 'corp' },
  }))
  const before = await adminReplay(db, { match, report }, true)
  await db.query('TRUNCATE step_writes')
  await store.write(() => store.requestRewind(game, 'corp', 0))
  assert.equal((await db.query('SELECT * FROM step_writes')).rowCount, 0)
  const { rows: [row] } = await db.query<Step>('SELECT * FROM steps WHERE id=$1 AND rev=$2', [match, step])
  const saved = readStored(row.frame)
  assert.ok('boards' in saved)
  assert.doesNotMatch(JSON.stringify(saved), liveFields)
  assert.deepEqual(await adminReplay(db, { match, report }, true), before)
})

test('warm replicas advance from the head row alone and only fill gaps back to their cached board', async t => {
  const { db, url, store, game } = await fixture(t)
  const peer = new pg.Client({ connectionString: url })
  await peer.connect()
  t.after(() => peer.end())
  const other = matchStore(peer)
  const sync = (s: typeof store) => s.read(async () => s.displayHead(await s.get('matches', game.id)))
  const move = (s: typeof store) => s.write(async () => s.move(await s.get('matches', game.id), 'corp', 'hold'))
  await sync(other)

  // Count rows actually returned to both processes, including any reads of
  // just the private inputs. A single recursive query can return many rows.
  const reads: number[] = []
  for (const client of [db, peer]) {
    const query = client.query.bind(client)
    t.mock.method(client, 'query', async (sql: string, values?: unknown[]) => {
      const result = await query(sql, values)
      if (result.command === 'SELECT' && /\bsteps\b/i.test(sql))
        for (const row of result.rows) reads.push(row.rev)
      return result
    })
  }
  const replicas = [store, other]
  const turns = 2 * checkpointInterval
  for (let i = 0; i < turns; i++) {
    await move(replicas[i % 2])
    assert.equal((await sync(replicas[1 - i % 2])).rev, i + 1)
    assert.deepEqual(reads.splice(0), [i, i + 1], 'only the writer and receiving replica need the head')
  }

  // Skip two notifications after advancing well past the last checkpoint.
  const [writer, receiver] = replicas
  for (let i = 0; i < 8; i++) {
    await move(writer)
    await sync(receiver)
  }
  await move(writer)
  await move(writer)
  reads.length = 0
  await move(receiver)
  assert.ok(reads.length && reads.every(rev => rev > turns + 8), 'the cached prefix must not be reread')
  assert.equal((await sync(writer)).rev, turns + 11)
})

test('checkpoint spacing can change without changing playback, cold seeks or backfill', async t => {
  const { db, store, game } = await fixture(t)
  for (let i = 0; i < checkpointInterval + 3; i++) await store.move(game, 'corp', 'hold')
  await store.move(game, 'corp', 'concede')
  const before = await store.playback(game, 'corp', 'omni')
  const rows = (await db.query<Step>('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [game.id])).rows
  const positions = await readRecordings(db, game.id, rows.map(row => row.rev))
  // Simulate another writer using only an opening board, even on a path
  // longer than today's seek interval. Keep the same views and moves.
  let previous: ArchiveBase | undefined
  const frames = rows.map(row => {
    const record = positions.get(row.rev)!
    const { bytes, base } = archiveStep(record, record.playback!, row.rev, previous, Infinity)
    previous = base
    assert.equal(readStored(bytes).base, row.rev ? row.parent : undefined)
    return bytes
  })
  await db.query(`UPDATE steps SET frame=b.frame FROM unnest($2::bytea[]) WITH ORDINALITY b(frame,n)
    WHERE id=$1 AND rev=b.n-1`, [game.id, frames])
  const end = (await readRecordings(db, game.id, [game.head])).get(game.head)!
  assert.deepEqual(end.frame, positions.get(game.head)!.frame)
  assert.deepEqual(await matchStore(db).playback(game, 'corp', 'omni'), before)
  const result = await backfillPlayback(db, { apply: true })
  assert.equal(result.invalid + result.needsBackfill + result.updated, 0)
})
