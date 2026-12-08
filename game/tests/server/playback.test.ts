import assert from 'node:assert/strict'
import test, { type TestContext } from 'node:test'
import { deflateSync, gzipSync } from 'node:zlib'
import pg from 'pg'
import { choose } from '../../ai.ts'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { packBoard, playbackTape, restorePlayback } from '../../engine/playback.ts'
import { compactTape } from '../../engine/recordedMessages.ts'
import { collectLog } from '../../logEvents.ts'
import { adminReplay } from '../../server/adminPlayback.ts'
import {
  archiveStep, expandArchive, readRecordings, readStored, storageVersion, verifyPosition, type ArchiveBase,
} from '../../server/boardStorage.ts'
import { backfillPlayback } from '../../server/backfillPlayback.ts'
import { submitBugReport } from '../../server/bugReports.ts'
import { matchStore } from '../../server/matchStore.ts'
import { seatView } from '../../server/model.ts'
import { restorePosition, type Step } from '../../server/recording.ts'
import { accountSchema, adminSchema, bugReportSchema, gameSchema } from '../../server/schema.ts'
import type { Frame } from '../../types.ts'
import { encode } from './legacyRecording.ts'
import { trackStepWrites } from './stepWrites.ts'
import { testDB } from './testServer.ts'

const persisted = (value: unknown) => JSON.parse(JSON.stringify(value))
const liveFields = /"(?:actions|nextAction|nextActions|responses|prepare|prepared|prompt|promptMessage|window|stops|log|menu|identityAbility|selected|pickHint|pickGroup|effectChoices)"\s*:/

// A nested payment or trigger can retain the action count and rule facts.
// Its controls and localized text must be derived when the decision opens.
function checkRuleState(value: unknown) {
  if (!value || typeof value !== 'object') return
  for (const [key, item] of Object.entries(value)) {
    if (/^(menu|nextActions|responses|prompt|label|question|pickHint|pickGroup|effectChoices|logMessages|options|choices|caption|stage|handler|continuation|consequences|waiting|\$rule|\$text|\$choice)$|Message$/.test(key))
      assert.fail('Persisted a live control or duplicate log in the rule state: ' + key)
    if (key === 'actions')
      assert.ok(!Array.isArray(item) && !item?.$array, 'Persisted a menu in the rule state')
    checkRuleState(item)
  }
}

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

// Count returned rows. A single recursive query can fetch an entire match.
function trackReads(t: TestContext, ...clients: pg.Client[]) {
  const reads: { rev: number; frame: boolean }[] = []
  for (const client of clients) {
    const query = client.query.bind(client)
    t.mock.method(client, 'query', async (sql: string, values?: unknown[]) => {
      const result = await query(sql, values)
      if (result.command === 'SELECT' && /\bsteps\b/i.test(sql))
        for (const row of result.rows) reads.push({ rev: row.rev, frame: row.frame !== undefined })
      return result
    })
  }
  return (framesOnly = false) => reads.splice(0).filter(row => !framesOnly || row.frame).map(row => row.rev)
}

test('one opening plus one delta per move preserves every perspective across restarts and a reported fork', { timeout: 30000 }, async t => {
  let { db, store, game } = await fixture(t)
  await db.query('CREATE TEMP TABLE legacy_steps (LIKE steps)')
  const memory = { corp: {}, runner: {} }
  const positions: Frame[] = []
  // Play an uninterrupted match and retain a v2 transcript for the size baseline.
  const oracle = new Match(game.seed, game.seats.corp.deck!, game.seats.runner.deck!)
  const recordLegacy = oracle.record.bind(oracle)
  let input: string | null = null
  let base: ArchiveBase | undefined
  t.mock.method(Match.prototype, 'resume', () => assert.fail('v3 ran a historical input'))
  t.mock.method(Match.prototype, 'record', () => assert.fail('v3 generated a recovery input'))
  const apply = Match.prototype.apply
  t.mock.method(Match.prototype, 'apply', function(this: Match, ...args: Parameters<typeof apply>) {
    if (this !== oracle) assert.throws(() => this.recoveryDigest(), /Missing v2 answer history/)
    return apply.apply(this, args)
  })
  for (let i = 0; ; i++) {
    const frame = oracle.frame(false)
    positions.push(frame)
    const { rows: [row] } = await db.query<Step & { data: string }>(
      'SELECT s.*,m.data FROM steps s JOIN matches m USING(id) WHERE s.id=$1 AND s.rev=$2', [game.id, game.head])
    // Check each pending position immediately, before another move or
    // finalization could replace a temporary full frame.
    const saved = readStored(row.frame)
    assert.equal(saved.formatVersion, storageVersion)
    assert.equal(row.key, null)
    assert.ok(!('digest' in saved))
    assert.ok(!('boards' in saved) && !('frame' in saved) && !('depth' in saved))
    assert.doesNotMatch(row.data, /"(?:frame|boards|menu|actions|prompt|promptMessage|program|pieces)"\s*:/)
    assert.equal(saved.base, i === 0 ? undefined : row.parent)
    assert.equal(Array.isArray(saved.delta) && saved.delta.length === 1, i === 0)
    if (!Array.isArray(saved.delta)) {
      assert.ok(!Array.isArray(saved.delta.facts), 'replaced the historical board after opening')
      assert.ok(!Array.isArray(saved.delta.engine), 'replaced private rule state after opening')
    }
    base = expandArchive(saved, i, base)
    verifyPosition(base, saved)
    assert.doesNotMatch(JSON.stringify(base.state.facts), liveFields)
    assert.equal(!!base.state.engine, !frame.corp.winner)
    if (!frame.corp.winner) {
      const root = base.state.engine!.root
      for (const key of ['program', 'current', 'menu', 'route', 'answers', 'reissued']) assert.ok(!(key in root))
      assert.ok(base.state.engine!.resolution.choice.choose)
      assert.ok(!('pending' in base.state.engine!))
      assert.doesNotMatch(JSON.stringify(base.state.engine!.resolution),
        /"(stage|handler|cleanup|question|caption|choices|publicPurpose|options|key)"\s*:/)
      checkRuleState(base.state.engine)
      assert.deepEqual(persisted(restorePosition(base, game).frame(false)), persisted(frame), 'resume at step ' + i)
    }
    const digest = oracle.recoveryDigest()
    const legacy = encode(frame, oracle.menu(), digest)
    await db.query(`INSERT INTO legacy_steps(id,rev,parent,side,key,frame)
      SELECT id,rev,parent,side,$3,$4 FROM steps WHERE id=$1 AND rev=$2`, [game.id, game.head, input, legacy])
    if (game.winner) break
    if (i === 31 || i === 65) {
      store = matchStore(db)
      game = await store.get('matches', game.id)
      assert.deepEqual(persisted((await store.displayHead(game)).frame), persisted(frame))
    }
    const actor = frame.corp.decision
    const key = i === 80 ? 'concede' : choose(frame[actor], 'hard', memory[actor])
    input = JSON.stringify({ key, input: recordLegacy(actor, key), parentDigest: digest })
    await store.write(() => store.move(game, actor, key))
  }

  const { rows } = await db.query<Step>('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [game.id])
  assert.equal(rows.length, positions.length)

  // Row events include transient writes invisible to a final size check.
  // Measure logical bytes sent to steps separately from retained TOAST sizes.
  const { rows: writes } = await db.query<{ op: string; rev: number; bytes: number }>(
    'SELECT op,rev,bytes FROM step_writes WHERE id=$1 ORDER BY rev', [game.id])
  assert.deepEqual(writes, rows.map(({ rev, frame, key }) => ({
    op: 'INSERT', rev, bytes: frame.byteLength + Buffer.byteLength(key ?? ''),
  })), 'ordinary play must insert one final payload per revision, without rewriting any step')
  const written = writes.reduce((sum, row) => sum + row.bytes, 0)
  const { rows: [bytes] } = await db.query(`SELECT count(*)::int AS positions,
      bool_and(s.key IS NULL) AS keyless,
      sum(octet_length(l.frame) + coalesce(octet_length(l.key), 0))::int AS legacy_written,
      sum(pg_column_size(s.frame) + coalesce(pg_column_size(s.key), 0))::int AS archived,
      sum(pg_column_size(l.frame) + coalesce(pg_column_size(l.key), 0))::int AS legacy
    FROM steps s JOIN legacy_steps l USING(id,rev) WHERE s.id=$1`, [game.id])
  t.diagnostic(JSON.stringify({ ...bytes, written }))
  assert.equal(bytes.positions, positions.length)
  assert.ok(bytes.keyless)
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
  const target = 35
  const original = structuredClone(game)
  const winner = game.winner!
  await store.write(() => store.requestRewind(game, 'corp', target))
  store = matchStore(db)
  game = await store.get('matches', match)
  assert.deepEqual(persisted((await store.displayHead(game)).frame), persisted(positions[target]))
  await store.write(() => store.move(game, winner, 'concede'))
  const { rows: [child] } = await db.query<Step>('SELECT * FROM steps WHERE id=$1 AND rev=$2', [match, game.head])
  assert.equal(child.parent, target)
  assert.equal(readStored(child.frame).base, target)
  const fork = restorePlayback(await store.playback(game, 'corp', 'omni'))
  assert.equal(fork.views.length, target + 2)
  assert.equal(fork.views.at(-1)!.winner, winner === 'corp' ? 'runner' : 'corp')
  assert.deepEqual(await adminReplay(db, { match, report }, true), pinned)

  // Archived branches can be watched even without live rule handlers.
  t.mock.method(Match.prototype, 'project', () => assert.fail('playback ran a rule projection'))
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
  assert.equal(row.key, null)
  assert.equal(saved.base, 0)
  assert.deepEqual(await adminReplay(db, { match, report }, true), before)
})

test('a move and its immutable metadata must describe the verified position', () => {
  const game = new Match('checksum', decks['starter-corp'], decks['starter-runner'])
  const record = () => ({ frame: game.frame(false), menu: game.menu(), build: 'original' })
  const { base } = archiveStep(record(), { kind: 'opening' }, 0, undefined, game)
  game.apply('corp', game.project('corp').actions.find(a => a.kind === 'keep')!.key)
  const { bytes } = archiveStep(record(), { kind: 'keep', actor: 'corp' }, 1, base, game)
  const stored = readStored(bytes)
  for (const change of [
    { playback: { kind: 'mulligan' as const, actor: 'corp' as const } },
    { build: 'different' }, { offer: 'a'.repeat(22) }, { reversible: !stored.reversible },
    { caption: { key: 'Mulligan' } },
  ]) {
    const data = Buffer.concat([bytes.subarray(0, 3), deflateSync(JSON.stringify({ ...stored, ...change }))])
    const changed = readStored(data)
    const child = expandArchive(changed, 1, base)
    assert.throws(() => verifyPosition(child, changed), /incomplete/)
    assert.throws(() => child.boards, /incomplete/)
  }
  assert.throws(() => expandArchive(stored, 2, base).boards, /incomplete/)
})

test('a corrupt private position cannot be resumed or silently replaced from the deal', async t => {
  const { db, store, game } = await fixture(t)
  await store.write(() => store.move(game, 'corp', 'hold'))
  const { rows: [row] } = await db.query<Step>('SELECT * FROM steps WHERE id=$1 AND rev=0', [game.id])
  const saved = readStored(row.frame)
  const [opening] = saved.delta as [{ engine: { root: { randomIndex: number } } }]
  opening.engine.root.randomIndex++
  const bytes = Buffer.concat([row.frame.subarray(0, 3), deflateSync(JSON.stringify(saved))])
  await db.query('UPDATE steps SET frame=$1 WHERE id=$2 AND rev=0', [bytes, game.id])
  const cold = matchStore(db)
  const match = await cold.get('matches', game.id)
  await assert.rejects(readRecordings(db, match.id, [match.head]), /incomplete/)
  await assert.rejects(cold.write(() => cold.move(match, 'corp', 'hold')), /reproduce|incomplete/)
  assert.equal((await cold.get('matches', game.id)).head, game.head)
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

  const reads = trackReads(t, db, peer)
  const replicas = [store, other]
  const turns = 64
  for (let i = 0; i < turns; i++) {
    await move(replicas[i % 2])
    assert.equal((await sync(replicas[1 - i % 2])).rev, i + 1)
    assert.deepEqual(reads(), [i, i + 1], 'only the writer and receiving replica need the head')
  }

  // Skip two notifications partway through a long chain of deltas.
  const [writer, receiver] = replicas
  for (let i = 0; i < 8; i++) {
    await move(writer)
    await sync(receiver)
  }
  await move(writer)
  await move(writer)
  reads()
  await move(receiver)
  assert.deepEqual(reads().sort((a, b) => a - b), [turns + 9, turns + 10], 'read each missed step once')
  assert.equal((await sync(writer)).rev, turns + 11)
  assert.deepEqual(reads(), [turns + 11])

  // A cold writer can rebuild the whole chain once. Its next request must
  // reuse that exact recorded board, even with a fresh match object.
  const cold = matchStore(db)
  await move(cold)
  assert.deepEqual(reads().sort((a, b) => a - b), Array.from({ length: turns + 12 }, (_, rev) => rev),
    'a cold writer must fetch each position delta once')
  await move(cold)
  assert.deepEqual(reads(), [turns + 12])
})

test('long logs and both replay formats carry the board across batches without rereading earlier frames', async t => {
  const { db, store, game } = await fixture(t)
  // Go beyond both the 64-position replay and 128-position log batches.
  for (let i = 0; i < 135; i++) await store.move(game, 'corp', 'hold')
  const through = game.head
  for (const side of ['corp', 'runner'] as const) {
    const keep = (await store.head(game)).frame[side].actions.find(a => a.kind === 'keep')!
    await store.move(game, side, keep.key)
  }
  await store.move(game, 'corp', 'concede')
  const reads = trackReads(t, db)
  const frameReads = () => reads(true).sort((a, b) => a - b)
  const revisions = Array.from({ length: game.head + 1 }, (_, i) => i)
  const legacy = await matchStore(db).replay(game, 'corp', 'corp')
  assert.deepEqual(frameReads(), revisions)
  assert.equal(legacy.views.length, revisions.length)
  const current = restorePlayback(await matchStore(db).playback(game, 'corp', 'corp'))
  assert.deepEqual(frameReads(), revisions)
  const expected = collectLog(legacy.views)
  assert.deepEqual(collectLog(current.views), expected)
  const reader = matchStore(db)
  assert.deepEqual(await reader.matchLog(game, 'corp', through), collectLog(legacy.views.slice(0, through + 1)))
  assert.deepEqual(frameReads(), revisions.slice(0, through + 1))
  assert.deepEqual(await reader.matchLog(game, 'corp', game.head), expected)
  assert.deepEqual(frameReads(), revisions.slice(through + 1))

  const end = (await readRecordings(db, game.id, [game.head])).get(game.head)!
  assert.deepEqual(packBoard(end.frame.corp), packBoard(legacy.views.at(-1)!))
  const result = await backfillPlayback(db, { apply: true })
  assert.equal(result.invalid + result.needsBackfill + result.updated, 0)
})
