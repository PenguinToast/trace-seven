import assert from 'node:assert/strict'
import { createHmac } from 'node:crypto'
import test, { type TestContext } from 'node:test'
import { deflateSync, gzipSync } from 'node:zlib'
import pg from 'pg'
import { choose } from '../../ai.ts'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { captureFacts } from '../../engine/observables.ts'
import { applyBoard, type Board } from '../../engine/playbackDelta.ts'
import { packBoard, playbackTape, restorePlayback } from '../../engine/playback.ts'
import { compactView, compactTape } from '../../engine/recordedMessages.ts'
import { collectLog } from '../../logEvents.ts'
import { playbackVersion } from '../../protocol.ts'
import { adminReplay } from '../../server/adminPlayback.ts'
import { handleArchiveCommand } from '../../server/archiveCommands.ts'
import {
  archiveStep, encodePosition, expandArchive, readRecordings, readStored, storageVersion, verifyPosition, type ArchiveBase,
} from '../../server/boardStorage.ts'
import { submitBugReport } from '../../server/bugReports.ts'
import { matchStore } from '../../server/matchStore.ts'
import { recoverTotals } from '../../server/scorecards.ts'
import { seatView, snapshot } from '../../server/model.ts'
import { restorePosition, type Step } from '../../server/recording.ts'
import { accountSchema, adminSchema, bugReportSchema, gameSchema } from '../../server/schema.ts'
import { captureWorkerTrace } from '../../server/tracing.ts'
import type { Frame } from '../../types.ts'
import { assertFreshOffer, originalPositionHash, withSavedPosition } from './savedPosition.ts'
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
      if (result.command === 'SELECT' && /\b(?:FROM|JOIN)\s+steps\b/i.test(sql))
        for (const row of result.rows) reads.push({ rev: row.rev, frame: row.frame !== undefined })
      return result
    })
  }
  return (framesOnly = false) => reads.splice(0).filter(row => !framesOnly || row.frame).map(row => row.rev)
}

test('one opening plus one delta per move preserves every perspective across restarts and a reported fork', { timeout: 30000 }, async t => {
  let { db, store, game } = await fixture(t)
  await db.query('CREATE TEMP TABLE full_boards (rev integer PRIMARY KEY, frame bytea)')
  const memory = { corp: {}, runner: {} }
  const positions: Frame[] = []
  // Compare against uninterrupted play and independently compressed full boards.
  const oracle = new Match(game.seed, game.seats.corp.deck!, game.seats.runner.deck!)
  // Both live engines use the test database's credential. It is deliberately
  // absent from every saved position, including the public puzzle seed.
  const { rows: [credential] } = await db.query('SELECT secret FROM choice_signing WHERE id')
  const signingKey = createHmac('sha256', credential.secret).update(game.id).digest('base64url')
  oracle.upgradeMenu(game.id, game.branch, signingKey)
  let base: ArchiveBase | undefined
  for (let i = 0; ; i++) {
    const frame = oracle.frame(false)
    positions.push(frame)
    const { rows: [row] } = await db.query<Step & { data: string; key: string | null }>(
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
      // A public card action has its own opaque key. Menu keys must stay out.
      const progress = JSON.stringify(base.state.engine!.resolution, function (field, value) {
        if (field === 'key' && ['play', 'ability', 'subroutine'].includes(this.kind) &&
            typeof value === 'string' && /^[A-Za-z0-9_-]{14}$/.test(value)) return undefined
        return value
      })
      assert.doesNotMatch(progress,
        /"(stage|handler|cleanup|question|caption|choices|publicPurpose|options|key)"\s*:/)
      checkRuleState(base.state.engine)
      const restored = restorePosition(base, game)
      restored.upgradeMenu(game.id, game.branch, signingKey)
      assert.deepEqual(persisted(restored.frame(false)), persisted(frame), 'resume at step ' + i)
    }
    await db.query('INSERT INTO full_boards VALUES($1,$2)', [
      i, deflateSync(JSON.stringify({
        reversible: frame.reversible, corp: compactView(frame.corp), runner: compactView(frame.runner),
        omni: frame.omni && compactView(frame.omni), spectator: frame.spectator && compactView(frame.spectator),
      }), { level: 6 }),
    ])
    if (game.winner) break
    if (i === 31 || i === 65) {
      store = matchStore(db)
      game = await store.get('matches', game.id)
      assert.deepEqual(persisted((await store.head(game)).frame), persisted(frame))
    }
    const actor = frame.corp.decision
    const key = i === 80 ? 'concede' : choose(frame[actor], 'hard', memory[actor])
    oracle.apply(actor, key)
    await store.write(() => store.move(game, actor, key))
  }

  const { rows } = await db.query<Step>('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [game.id])
  assert.equal(rows.length, positions.length)

  // Row events include transient writes invisible to a final size check.
  // Measure logical bytes sent to steps separately from retained TOAST sizes.
  const { rows: writes } = await db.query<{ op: string; rev: number; bytes: number }>(
    'SELECT op,rev,bytes FROM step_writes WHERE id=$1 ORDER BY rev', [game.id])
  assert.deepEqual(writes, rows.map(({ rev, frame }) => ({
    op: 'INSERT', rev, bytes: frame.byteLength,
  })), 'ordinary play must insert one final payload per revision, without rewriting any step')
  const written = writes.reduce((sum, row) => sum + row.bytes, 0)
  const { rows: [bytes] } = await db.query(`SELECT count(*)::int AS positions,
      bool_and(s.key IS NULL) AS keyless,
      sum(octet_length(b.frame))::int AS full_written,
      sum(pg_column_size(s.frame) + coalesce(pg_column_size(s.key), 0))::int AS archived,
      sum(pg_column_size(b.frame))::int AS full_stored
    FROM steps s JOIN full_boards b USING(rev) WHERE s.id=$1`, [game.id])
  t.diagnostic(JSON.stringify({ ...bytes, written }))
  assert.equal(bytes.positions, positions.length)
  assert.ok(bytes.keyless)
  assert.ok(written < bytes.full_written / 2, 'replay writes repeat too much data')
  assert.ok(bytes.archived < bytes.full_stored / 2, 'stored history repeats too much data')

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
    // The expanded client gets independently restored boards. Repacking
    // those with the same masked moves must produce the same seat's deltas.
    const legacy = await store.replay(game, 'corp', seat)
    assert.deepEqual(persisted(playbackTape({ ...decoded, views: legacy.views })), JSON.parse(json), seat)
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
  assert.ok(winner !== 'draw')
  await store.write(() => store.requestRewind(game, 'corp', target))
  store = matchStore(db)
  game = await store.get('matches', match)
  const resumed = persisted((await store.head(game)).frame)
  for (const seat of seats) assertFreshOffer(resumed[seat]!, persisted(positions[target][seat]!))
  await store.write(() => store.move(game, winner, 'concede'))
  const { rows: [child] } = await db.query<Step>('SELECT * FROM steps WHERE id=$1 AND rev=$2', [match, game.head])
  assert.equal(child.parent, target)
  assert.equal(readStored(child.frame).base, target)
  const fork = restorePlayback(await store.playback(game, 'corp', 'omni'))
  const log = await store.logPage(game, 'corp', game.head)
  assert.deepEqual(log.steps.map(s => s.step), [...Array.from({ length: target + 1 }, (_, i) => i), game.head])
  await assert.rejects(store.logPage(game, 'corp', game.head, target + 1), /incomplete/)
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

test('new decisions keep their original time through reconnect, rewind and replay of an undated match', async t => {
  const { db, game } = await fixture(t)
  const { rows: [opening] } = await db.query<Step>('SELECT * FROM steps WHERE id=$1 AND rev=0', [game.id])
  const old = withSavedPosition(opening, undefined, state => { delete state.recordedAt })
  await db.query('UPDATE steps SET frame=$1 WHERE id=$2 AND rev=0', [old.bytes, game.id])
  const store = matchStore(db)
  assert.equal((await store.head(game)).recordedAt, undefined)
  const start = Math.floor(Date.now() / 1000) * 1000
  let now = start + 456
  t.mock.method(Date, 'now', () => now)
  const keep = (await store.head(game)).frame.corp.actions.find(a => a.kind === 'keep')!
  await store.move(game, 'corp', keep.key)
  const target = game.head
  assert.equal(snapshot(game, 'corp', await store.head(game)).recordedAt, start)
  assert.equal(game.lastActiveAt, now)
  now += 5000
  await store.move(game, 'runner', 'hold')
  assert.equal((await store.head(game)).recordedAt, undefined)
  assert.equal(game.lastActiveAt, now - 5000)
  await store.move(game, 'runner', 'concede')
  assert.equal((await matchStore(db).head(game)).recordedAt, start + 5000)
  const first = await store.playback(game, 'corp', 'corp')
  assert.deepEqual(restorePlayback(first).recordedAt, [null, start, start + 5000])
  now += 1000
  await store.write(() => store.requestRewind(game, 'corp', target))
  assert.equal((await matchStore(db).head(game)).recordedAt, start)
  assert.equal((await store.get('matches', game.id)).lastActiveAt, now)
  now += 3000
  await store.move(game, 'corp', 'concede')
  const page = await store.logPage(game, 'corp', game.head)
  assert.deepEqual(page.steps.map(s => s.recordedAt), [undefined, start, start + 9000])
  const file = persisted(await store.playback(game, 'corp', 'runner'))
  assert.deepEqual(file.steps[1].move, { kind: 'private', actor: 'corp' })
  const decoded = restorePlayback(file)
  assert.deepEqual(decoded.recordedAt, [null, start, start + 9000])
  assert.deepEqual(persisted(playbackTape(decoded)), file)
  file.steps[1].recordedAt = Number.MAX_SAFE_INTEGER
  assert.throws(() => restorePlayback(file), /Invalid position/)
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
  const { rows: [row] } = await db.query<Step & { key: string | null }>('SELECT * FROM steps WHERE id=$1 AND rev=$2', [match, step])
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

test('a newer archive verifies its original metadata while exposing only known facts and captions', async t => {
  const { db, game } = await fixture(t)
  const { rows: [row] } = await db.query<Step>('SELECT * FROM steps WHERE id=$1 AND rev=0', [game.id])
  const saved = readStored(row.frame)
  const opening = expandArchive(saved, 0)
  const boards = persisted(opening.boards)
  // Canonical hashes enumerate integer indices numerically before sorted
  // strings. Exercise that boundary and JSON escaping on unknown metadata.
  const extra = { futureDetail: { 10: 'private', 2: '雪\n', '01': null, '-1': false, 4294967294: 1, 4294967295: 2 } }
  Object.assign(boards.corp.corp.identity, extra)
  Object.assign(boards.corp.logMessages[0].message, extra)
  const state = { ...opening.state, facts: captureFacts(boards) }
  const header = { ...saved, playback: { ...saved.playback, ...extra }, caption: { key: 'Opening deal', ...extra } }
  const bytes = encodePosition(header, 0, state)
  const raw = readStored(bytes)
  assert.equal(raw.hash, originalPositionHash(header, 0, state))
  await db.query('UPDATE steps SET frame=$1 WHERE id=$2 AND rev=0', [bytes, game.id])
  const history = (await readRecordings(db, game.id, [0])).get(0)!
  assert.ok(!JSON.stringify(history).includes('futureDetail'))
  const reader = matchStore(db)
  assert.doesNotMatch(JSON.stringify(await reader.logPage(game, 'corp', 0)), /futureDetail/)
  assert.doesNotMatch(JSON.stringify(await reader.matchLog(game, 'corp', 0, true)), /futureDetail/)

  // A valid digest cannot authorize an extra raw line in a compact page.
  boards.corp.logMessages[0].raw = 'private'
  const malformed = encodePosition(header, 0, { ...state, facts: captureFacts(boards) })
  await db.query('UPDATE steps SET frame=$1 WHERE id=$2 AND rev=0', [malformed, game.id])
  await assert.rejects(matchStore(db).logPage(game, 'corp', 0), /Invalid recorded log/)

  const base = expandArchive(raw, 0)
  assert.deepEqual(base.boards, opening.boards)
  assert.deepEqual(base.state, state)
  verifyPosition(base, raw)
  assert.throws(() => verifyPosition(base, { ...raw, caption: history.caption }), /incomplete/)
  const resumed = restorePosition(base, game)
  resumed.apply('corp', resumed.project('corp').actions.find(a => a.kind === 'keep')!.key)
  const record = { frame: resumed.frame(false), menu: resumed.menu() }
  const keep = { kind: 'keep', actor: 'corp' } as const
  assert.throws(() => archiveStep(record, { kind: 'legacy', actor: 'corp', message: { key: 'Keep' } }, 1, base, resumed))
  assert.throws(() => archiveStep({ ...record, caption: header.caption }, keep, 1, base, resumed))
  const child = archiveStep(record, keep, 1, base, resumed)
  const next = readStored(child.bytes)
  const replayed = expandArchive(next, 1, base)
  verifyPosition(replayed, next)
  assert.ok(!JSON.stringify(replayed.state).includes('futureDetail'))
  assert.deepEqual(persisted(replayed.boards), persisted(child.base.boards))
})

test('replay rejects a one-step hand reveal even when every later checksum matches', async t => {
  const { db, store, game } = await fixture(t)
  for (const side of ['corp', 'runner'] as const) {
    const keep = (await store.head(game)).frame[side].actions.find(a => a.kind === 'keep')!
    await store.move(game, side, keep.key)
  }
  const rev = game.head
  const view = (await store.head(game)).frame.corp
  const drawn = view.corp.hand.at(-1)!
  const install = view.actions.find(a => a.card === drawn.uid && a.server === 'hq')!
  await store.move(game, 'corp', install.key)
  await store.move(game, 'corp', 'concede')
  const hands = async () => restorePlayback(await matchStore(db).playback(game, 'corp', 'runner')).views.map(v => v.corp.hand)
  const clean = await hands()
  assert.ok(clean[rev].every(card => !card.id))

  // The mandatory draw appends one masked card. Installing it on the next
  // step drops that slot, so a head-only check cannot detect this reveal.
  const { rows } = await db.query<Step>('SELECT rev,frame FROM steps WHERE id=$1 ORDER BY rev', [game.id])
  const row = rows[rev]
  const changed = readStored(row.frame)
  const delta = changed.delta as { facts: { board: { corp: { hand: [number, number, { id: { $v: [number, string] } }] } } } }
  const mask = delta.facts.board.corp.hand[2].id.$v
  assert.deepEqual(mask, [5, drawn.id])
  mask[0] |= 2
  const write = (hash: string) => db.query('UPDATE steps SET frame=$1 WHERE id=$2 AND rev=$3', [
    Buffer.concat([row.frame.subarray(0, 3), deflateSync(JSON.stringify({ ...changed, hash }))]), game.id, rev,
  ])
  let base: ArchiveBase | undefined
  let changedHash = ''
  for (const step of rows) {
    const saved = step.rev === rev ? changed : readStored(step.frame)
    base = expandArchive(saved, step.rev, base)
    if (step.rev === rev) {
      assert.throws(() => verifyPosition(base!, saved), /incomplete/)
      changedHash = originalPositionHash(saved, step.rev, base.state)
    } else verifyPosition(base, saved)
  }
  await write(changed.hash)
  await assert.rejects(hands(), /incomplete/)
  await assert.rejects(matchStore(db).replay(game, 'corp', 'runner'), /incomplete/)
  delete game.scorecards
  await store.save(game)
  await assert.rejects(store.read(() => recoverTotals(db, game.id)), /incomplete/)

  // With a matching digest the same delta produces a valid board and
  // exposes the card only on the affected decision.
  await write(changedHash)
  const exposed = await hands()
  assert.deepEqual(exposed[rev].filter(card => card.id).map(card => card.id), [drawn.id])
  assert.deepEqual(exposed.slice(rev + 1), clean.slice(rev + 1))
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
  await assert.rejects(cold.history(match, 'corp'), /incomplete/)
  await assert.rejects(cold.logPage(match, 'runner', match.head), /incomplete/)
  await assert.rejects(cold.write(() => cold.move(match, 'corp', 'hold')), /reproduce|incomplete/)
  assert.equal((await cold.get('matches', game.id)).head, game.head)
})

async function undoTable(t: TestContext) {
  const { db, store, game: { id } } = await fixture(t)
  const play = (side: 'corp' | 'runner', kind: string) => store.write(async () => {
    const m = await store.get('matches', id)
    const key = (await store.head(m)).frame[side].actions.find(a => a.kind === kind)!.key
    await store.move(m, side, key)
    return m.head
  })
  const undo = (abort = false) => store.write(async () => {
    const m = await store.get('matches', id)
    await store.move(m, 'corp', 'undo')
    if (abort) throw Error('Cancel undo')
    return m
  })
  await play('corp', 'keep')
  const parent = await play('runner', 'keep')
  const current = async () => store.head(await store.get('matches', id))
  return { db, store, id, parent, current, credit: () => play('corp', 'credit'), undo }
}

test('adjacent undo reads one parent on each fork, reissues keys and survives a failed write', async t => {
  const { db, parent, current, credit, undo } = await undoTable(t)
  const reads = trackReads(t, db)
  let before = await current()
  for (const branch of [1, 2]) {
    const child = await credit()
    const restored = await undo()
    // The discarded move is read once to preserve its decision caption.
    assert.deepEqual(reads(true), [parent, child])
    assert.equal(restored.branch, branch)
    const after = await current()
    assert.equal(after.rev, parent)
    assertFreshOffer(after.frame.corp, before.frame.corp)
    assert.deepEqual(after, await matchStore(db).head(restored))
    reads()
    before = after
  }
  await credit()
  const committed = await current()
  await assert.rejects(undo(true), /Cancel undo/)
  assert.deepEqual(await current(), committed)
})

test('a warm undo checks the stored parent delta even when its original checksum is still present', async t => {
  const { db, store, id, parent, credit, undo } = await undoTable(t)
  const child = await credit()
  const { rows: [{ frame }] } = await db.query('SELECT frame FROM steps WHERE id=$1 AND rev=$2', [id, parent])
  const damaged = Buffer.concat([frame.subarray(0, 3), deflateSync(JSON.stringify({ ...readStored(frame), delta: [] }))])
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [id, parent, damaged])
  await assert.rejects(undo(), /Could not reproduce this save/)
  assert.equal((await store.get('matches', id)).head, child)
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [id, parent, frame])
  assert.equal((await undo()).head, parent)
})

test('warm replicas advance from the head row alone and only fill gaps back to their cached board', async t => {
  const { db, url, store, game } = await fixture(t)
  const peer = new pg.Client({ connectionString: url })
  await peer.connect()
  t.after(() => peer.end())
  const other = matchStore(peer)
  const sync = (s: typeof store) => s.read(async () => s.head(await s.get('matches', game.id)))
  const move = (s: typeof store) => s.write(async () => s.move(await s.get('matches', game.id), 'corp', 'hold'))
  await sync(other)

  const reads = trackReads(t, db, peer)
  const replicas = [store, other]
  const turns = 64
  for (let i = 0; i < turns; i++) {
    await move(replicas[i % 2])
    assert.deepEqual(reads(), [], 'the writer already has the parent')
    const received = await sync(replicas[1 - i % 2])
    assert.equal(received.rev, i + 1)
    assert.equal(received.parent, i)
    assert.equal(received.side, 'corp')
    assert.deepEqual(reads(), [i + 1], 'only the receiving replica needs the new head')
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
  assert.deepEqual(reads(), [], 'the second move must reuse the now-warm head')
})

test('a seat replay reports scorecard work only when the negotiated format includes it', async t => {
  const { db, store, game } = await fixture(t)
  await store.move(game, 'corp', 'concede')
  for (const [options, scorecard] of [[{ stats: true }, 0], [{ formatVersion: playbackVersion }, 0],
    [{ formatVersion: playbackVersion, stats: true }, 1]] as const) {
    const { result, trace } = await captureWorkerTrace(true, () => handleArchiveCommand(db, store, 'replay',
      { match: game.id, perspective: 'corp', compression: 'gzip', ...options }, { owner: 'P', user: null }))
    assert.equal(trace!.fields.scorecard, scorecard)
    assert.equal('opponentClicks' in result.gzipReplay!, !!scorecard)
  }
})

test('long logs and both replay formats carry the board across batches without rereading earlier frames', async t => {
  const { db, store, game } = await fixture(t)
  // A cold seek crosses 256 unprojected ancestors before the 64-position page.
  for (let i = 0; i < 331; i++) await store.move(game, 'corp', 'hold')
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
  const playback = await captureWorkerTrace(true, () => matchStore(db).playback(game, 'corp', 'corp'))
  const current = restorePlayback(playback.result)
  const batches = playback.trace!.spans.filter(s => s.name === 'game.expand')
  assert.equal(batches.reduce((sum, s) => sum + Number(s.fields.verified_steps), 0), current.views.length,
    'timing-only decisions consume deltas without projecting a replay board')
  assert.deepEqual(frameReads(), revisions)
  const expected = collectLog(legacy.views)
  assert.deepEqual(collectLog(current.views), expected)
  const reader = matchStore(db)
  // The transcript can overtake an open ribbon by more than a whole page.
  const lagging = through - 80
  await reader.logPage(game, 'corp', lagging)
  assert.deepEqual(frameReads(), revisions.slice(0, lagging + 1))
  assert.deepEqual(await reader.matchLog(game, 'corp', through), collectLog(legacy.views.slice(0, through + 1)))
  assert.deepEqual(frameReads(), revisions.slice(0, through + 1))
  assert.deepEqual(await reader.matchLog(game, 'corp', game.head), expected)
  assert.deepEqual(frameReads(), revisions.slice(through + 1))

  // In a resumed game an arbitrary number of silent steps can separate
  // the first visible entry from its opening. The context must not replay it.
  const fresh = matchStore(db)
  const { result: initial, trace } = await captureWorkerTrace(true, () => fresh.logPage(game, 'corp', through))
  assert.deepEqual(trace!.spans.filter(s => s.name === 'game.expand').map(s => s.fields.verified_steps), [0, 65],
    'only the recent page and its parent need verification, not the earlier deltas')
  assert.deepEqual(frameReads(), revisions.slice(0, through + 1))
  assert.deepEqual(await reader.logPage(game, 'corp', through), initial)
  assert.deepEqual(frameReads(), [], 'the transcript already checked the ribbon and its context')
  assert.deepEqual(await reader.logPage(game, 'corp', through), initial)
  assert.deepEqual(frameReads(), [], 'repeating the same ribbon needs no archive reads')
  const tail = await fresh.logPage(game, 'corp', game.head)
  assert.deepEqual(frameReads(), revisions.slice(through + 1), 'only expand new decisions as the ribbon advances')
  assert.deepEqual(await reader.logPage(game, 'corp', game.head), tail)
  assert.deepEqual(frameReads(), [], 'the transcript already checked the new decisions on the overlapping page')
  assert.ok(tail.previous)
  assert.equal(tail.steps.length, 64)
  const prefix = await reader.logPage(game, 'corp', tail.previous.step, -1)
  assert.deepEqual(frameReads(), revisions.slice(0, tail.previous.step + 1))
  assert.deepEqual(await reader.logPage(game, 'corp', game.head), tail)
  assert.deepEqual(frameReads(), [], 'opening the full log preserves the live ribbon')
  assert.deepEqual(await reader.logPage(game, 'corp', through), initial, 'older cutoffs exclude newer decisions')
  assert.equal(prefix.previous, undefined)
  assert.deepEqual([...prefix.steps, ...tail.steps].map(s => s.step), revisions)
  let board: Board | undefined
  for (const page of [prefix, tail]) {
    assert.deepEqual(page.previous && persisted(page.previous.board), board)
    for (const { step, board: patch } of page.steps) {
      board = applyBoard(board, persisted(patch))
      const expected = packBoard(legacy.views[step])
      delete expected.decklist
      delete expected.choices
      assert.deepEqual(board, persisted(expected))
    }
  }

  const end = (await readRecordings(db, game.id, [game.head])).get(game.head)!
  assert.deepEqual(packBoard(end.frame.corp), packBoard(legacy.views.at(-1)!))
})
