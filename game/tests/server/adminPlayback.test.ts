import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { playbackVersion } from '../../protocol.ts'
import { adminReplay, adminSnapshot } from '../../server/adminPlayback.ts'
import { backfillPlayback } from '../../server/backfillPlayback.ts'
import { submitBugReport } from '../../server/bugReports.ts'
import { compactRecordings } from '../../server/compactRecordings.ts'
import { matchStore } from '../../server/matchStore.ts'
import { sweepReplays } from '../../server/replayRetention.ts'
import { accountSchema, adminSchema, bugReportSchema, gameSchema } from '../../server/schema.ts'
import { spectatorSnapshot } from '../../server/spectator.ts'
import { legacyWriter } from './legacyRecording.ts'
import { testDB } from './testServer.ts'

const seats = {
  corp: { owner: 'owner-c', name: 'North', ready: true, deck: decks['starter-corp'] },
  runner: { owner: 'owner-r', name: 'South', ready: true, deck: decks['starter-runner'] },
}
const issue = { description: 'Unexpected board', width: 390, height: 844 }

test('a portable bug report skips the same private timing changes before and after backfill', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema + accountSchema + bugReportSchema + adminSchema)
  const drain = await legacyWriter(t, db, url)
  const store = matchStore(db)
  const m = await store.create(seats, 'Private', { room: 'room' })
  await store.move(m, 'corp', 'hold')
  await store.move(m, 'runner', 'concede')
  const file = () => store.write(() => submitBugReport(db, seats.corp.owner, {
    ...issue, page: 'replay', position: {
      match: m.id, branch: m.branch, step: m.head, move: 1, perspective: 'corp', formatVersion: playbackVersion,
    },
  }))
  const historical = await file()
  await drain()
  assert.equal((await backfillPlayback(db, { apply: true })).updated, 3)
  for (const report of [historical, await file()]) {
    assert.equal((await adminReplay(db, { match: m.id, report })).reportedMove, 2)
    const replay = await adminReplay(db, { match: m.id, report }, true)
    assert.equal(replay.reportedMove, 1)
    assert.equal(replay.steps[1].move.kind, 'concede')
  }
})

test('a reported private replay keeps its exact branch and cursor through rewind and compaction until expiry', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema + accountSchema + bugReportSchema + adminSchema)
  const store = matchStore(db)
  const m = await store.create(seats, 'Closed', { room: 'private-room', spectators: false })
  const match = m.id
  const head = await store.head(m)
  assert.throws(() => spectatorSnapshot(m, head), /unavailable/)
  const snapshot = adminSnapshot(m, head)
  assert.equal(snapshot.admin, true)
  assert.equal(snapshot.perspective, 'omni')
  assert.deepEqual(snapshot.view.actions, [])
  assert.equal(snapshot.undo, false)
  for (const side of ['corp', 'runner'] as const) {
    assert.ok(snapshot.view[side].hand.every(card => card.id))
    assert.ok(snapshot.view[side].deckOrder?.length)
  }
  assert.doesNotMatch(JSON.stringify(snapshot), /private-room|owner-c|owner-r/)
  await store.move(m, 'corp', 'concede')
  await store.requestRewind(m, 'corp', 0)
  await store.answerRewind(m, 'runner', m.rewind!.proposal, true)
  // The end of a replay can disappear while a report on an earlier
  // position is being typed. The retained opening is still reviewable.
  const opening = await store.write(() => submitBugReport(db, seats.corp.owner, {
    ...issue, page: 'replay', position: { match, branch: 0, step: 1, move: 0, perspective: 'corp' },
  }))
  const earlier = await adminReplay(db, { match, report: opening })
  assert.equal(earlier.reportedMove, 0)
  assert.equal(earlier.views.length, 1)
  await assert.rejects(store.write(() => submitBugReport(db, seats.corp.owner, {
    ...issue, page: 'replay', position: { match, branch: 0, step: 1, move: 1, perspective: 'corp', formatVersion: playbackVersion },
  })), /unavailable/)
  await store.move(m, 'corp', 'hold')
  assert.ok(m.head > 1)
  await store.move(m, 'runner', 'concede')
  const report = await store.write(() => submitBugReport(db, seats.corp.owner, {
    ...issue, page: 'replay', position: { match, branch: m.branch, step: m.head, move: 1, perspective: 'corp' },
  }))
  const tape = await adminReplay(db, { match, report })
  assert.equal(tape.reportedMove, 1)
  assert.equal(tape.perspective, 'omni')
  assert.equal(tape.views.length, 3)
  assert.equal(tape.views[2].winner, 'corp')

  // The same cursor in the old format pointed to the timing toggle.
  // In v3 it points to the Runner's concession, even across a branch gap.
  assert.equal((await adminReplay(db, { match, report }, true)).reportedMove, 0)
  const file = (move: number) => store.write(() => submitBugReport(db, seats.corp.owner, {
    ...issue, page: 'replay', position: {
      match, branch: m.branch, step: m.head, move, perspective: 'corp', formatVersion: playbackVersion,
    },
  }))
  await assert.rejects(file(2), /unavailable/)
  const current = await file(1)
  const resolved = await adminReplay(db, { match, report: current }, true)
  assert.equal(resolved.reportedMove, 1)
  assert.equal(resolved.steps[1].move.kind, 'concede')
  assert.equal((await adminReplay(db, { match, report: current })).reportedMove, 2)
  await assert.rejects(store.replay(m, 'corp', 'omni'), /share/)
  assert.equal(m.replayRevealed, undefined)

  await store.requestRewind(m, 'corp', 0)
  await store.answerRewind(m, 'runner', m.rewind!.proposal, true)
  await store.move(m, 'corp', 'concede')
  await compactRecordings(db, { apply: true })
  assert.deepEqual(await adminReplay(db, { match, report }), tape)
  assert.deepEqual(await adminReplay(db, { match, report: current }, true), resolved)
  assert.equal((await adminReplay(db, { match })).views.at(-1)!.winner, 'runner')
  assert.equal((await store.replay(m, 'corp', 'corp')).views.length, 2)
  await assert.rejects(adminReplay(db, { match, report: 'wrong' }), /no position/)
  await store.write(() => sweepReplays(db, '', m.replayExpiresAt!))
  await assert.rejects(adminReplay(db, { match, report }), /expired/)
  assert.equal((await db.query('SELECT 1 FROM steps')).rowCount, 0)
})

test('a live report opens at the reported decision as play continues, without retaining an unreported suffix', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema + accountSchema + bugReportSchema + adminSchema)
  const store = matchStore(db)
  const m = await store.create({ ...seats, runner: { ...seats.runner, owner: 'AI', name: 'Bot' } }, 'Solo', { level: 1 })
  const match = m.id
  await store.move(m, 'corp', 'hold')
  const position = { match, branch: m.branch, step: m.head, perspective: 'corp' }
  const file = (step: number) => store.write(() => submitBugReport(db, seats.corp.owner, {
    ...issue, page: 'table', position: { ...position, step },
  }))
  const report = await file(m.head)
  await store.move(m, 'corp', 'hold')
  const discarded = m.head
  const tape = await adminReplay(db, { match, report })
  assert.equal(tape.reportedMove, 1)
  assert.equal(tape.views.length, 3)
  await assert.rejects(store.replay(m, 'corp', 'omni'), /Complete/)
  await store.requestRewind(m, 'corp', 0)
  assert.equal((await adminReplay(db, { match, report })).views.length, 2)
  const late = await file(discarded)
  await assert.rejects(adminReplay(db, { match, report: late }), /removed/)
  const guest = await store.create({
    ...m.seats, corp: { ...seats.corp, account: false, owner: 'guest' },
  }, 'Guest game', { level: 1 })
  const head = await store.head(guest)
  assert.equal(adminSnapshot(guest, head).spectator?.runner, 'Bot')
  await assert.rejects(adminReplay(db, { match: guest.id, report }), /no position/)
  guest.guestExpiresAt = Date.now()
  await store.save(guest)
  assert.throws(() => adminSnapshot(guest, head), /expired/)
  await assert.rejects(adminReplay(db, { match: guest.id }), /expired/)
})
