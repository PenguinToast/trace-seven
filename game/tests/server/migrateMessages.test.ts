import assert from 'node:assert/strict'
import test, { type TestContext } from 'node:test'
import { cards, decks } from '../../catalog.ts'
import { cardName, english, msg } from '../../engine/messages.ts'
import { captureFacts, projectFacts } from '../../engine/observables.ts'
import { planHeist } from '../../heist/model.ts'
import { encodePosition, readArchiveBase, readStored, verifyPosition } from '../../server/boardStorage.ts'
import { prunedCaption } from '../../server/decisionCaptions.ts'
import { matchStore } from '../../server/matchStore.ts'
import { migrateMessages } from '../../server/migrateMessages.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

const title = msg('@card', 'Afterimage')
const literal = msg('{0}', 'Afterimage')
async function fixture(t: TestContext) {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const seat = (owner: string) => ({ owner, name: owner, ready: true, deck: decks['starter-' + owner] })
  const m = await store.create({ corp: seat('corp'), runner: seat('runner') }, 'Migration', { seed: 'messages' })
  const rows = async () => (await db.query('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [m.id])).rows
  const opening = readStored((await rows())[0].frame)
  const original = await readArchiveBase(db, m.id, 0)
  const boards = projectFacts(original.state.facts)
  const runner = boards.runner!
  runner.extra = 'runner only'
  runner.logMessages = [title, literal, msg('{0} credits', '21')].map(message => ({ kind: 'other', message }))
  runner.logCount = 3
  const state = { ...original.state, facts: captureFacts(boards) }
  const bytes = encodePosition(opening, 0, state)
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [m.id, bytes])
  // A pinned fork already uses new captions but depends on the old parent.
  const child = projectFacts(state.facts)
  child.runner!.logMessages = [cardName(cards.afterimage), literal, msg('{0} credits', 21)]
    .map(message => ({ kind: 'other', message }))
  const fork = { ...state, facts: captureFacts(child) }
  const pinned = encodePosition({ ...opening, base: 0, playback: { kind: 'preference', actor: 'corp' } },
    1, fork, { ...original, state })
  await db.query(`INSERT INTO steps(id,rev,parent,side,frame,reported)
    VALUES ($1,1,0,'corp',$2,true), ($1,2,1,'runner',''::bytea,false)`, [m.id, pinned])
  const label = 'Shuffle · Sure Gamble, Sure Gamble'
  await db.query('INSERT INTO decisions(id,rev,label) VALUES ($1,2,$2)', [m.id, label])
  const readLabel = async () => (await db.query('SELECT label FROM decisions WHERE id=$1 AND rev=2', [m.id])).rows[0].label
  return { db, store, m, rows, readLabel, label, fork }
}

test('migration preserves each audience and literal, rebases a pinned fork and leaves pruned frames empty', async t => {
  const { db, store, m, rows, readLabel, label, fork } = await fixture(t)
  const before = await rows()
  const preview = await migrateMessages(db)
  assert.deepEqual(preview, { changed: 1, unchanged: 0, retained: 2, frames: 2, rebased: 1, labels: 1, outcomes: 0, stale: 0, blocked: [] })
  assert.deepEqual(await rows(), before)
  assert.equal(await readLabel(), label)
  assert.deepEqual(await migrateMessages(db, true), preview)
  const written = await rows()
  assert.equal(written[1].reported, true)
  assert.deepEqual(written[2], before[2])
  assert.equal(english(prunedCaption(await readLabel())!), label)
  assert.equal((await store.get('matches', m.id)).recordingEpoch, 1)
  for (const rev of [0, 1]) {
    const base = await readArchiveBase(db, m.id, rev)
    verifyPosition(base, readStored(written[rev].frame))
    assert.deepEqual(base.state, fork)
    assert.equal(base.boards.runner.extra, undefined)
  }
  assert.equal((await migrateMessages(db, true)).unchanged, 1)
  assert.deepEqual(await rows(), written)
})

test('an ambiguous Heist design blocks the whole match, including its pruned decisions', async t => {
  const { db, store, m, rows, readLabel, label } = await fixture(t)
  const first = planHeist('swift', 1, 1)
  await store.save({ ...m, heist: { ...first, job: 'hq', stage: 4, sites: [
    { ...first.sites![0], system: 'afterimage', result: 'lost' }, first.sites![1],
  ] } })
  const before = await rows()
  assert.deepEqual((await migrateMessages(db, true)).blocked, [{ id: m.id, reason: 'ambiguous card' }])
  assert.deepEqual(await rows(), before)
  assert.equal(await readLabel(), label)
})

test('even a concurrent label-only change invalidates the plan before any writes', async t => {
  const { db, m, rows, readLabel } = await fixture(t)
  const before = await rows()
  const query = db.query.bind(db)
  t.mock.method(db, 'query', async (sql: string, args?: unknown[]) => {
    if (sql === 'BEGIN') await query("UPDATE decisions SET label='Decline' WHERE id=$1 AND rev=2", [m.id])
    return query(sql, args)
  })
  const result = await migrateMessages(db, true)
  assert.equal(result.stale, 1)
  assert.equal(result.changed, 0)
  assert.deepEqual(await rows(), before)
  assert.equal(await readLabel(), 'Decline')
})

test('only an agreed terminal outcome can fill a missing result in the match summary', async t => {
  const { db, store, m, rows, fork } = await fixture(t)
  const opening = await readArchiveBase(db, m.id, 0)
  const original = readStored((await rows())[1].frame)
  const boards = projectFacts(fork.facts)
  for (const board of Object.values(boards)) {
    board.winner = 'runner'
    board.reason = 'Agenda points'
    board.logMessages = [{ kind: 'score', message: msg('@legacy', 'Runner steals Superconducting Hub · 1 points') }]
  }
  async function save(reason: string) {
    boards.corp!.reason = reason
    const bytes = encodePosition({ ...original, playback: { kind: 'pass', actor: 'corp' } },
      1, { facts: captureFacts(boards) }, opening)
    await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=1', [m.id, bytes])
  }
  await store.save({ ...m, head: 1, winner: 'runner' })
  await save('Concession')
  assert.deepEqual((await migrateMessages(db, true)).blocked, [{ id: m.id, reason: 'conflicting outcome' }])
  await save('Agenda points')
  assert.equal((await migrateMessages(db, true)).outcomes, 1)
  assert.equal((await store.get('matches', m.id)).winCondition, 'points')
  assert.ok(!JSON.stringify((await readArchiveBase(db, m.id, 1)).boards.runner.logMessages).includes('@legacy'))
})
