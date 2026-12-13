import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { playBotTurn, type BotTurn } from '../../server/botTurn.ts'
import { matchStore } from '../../server/matchStore.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

const seats = () => ({
  corp: { owner: 'AI', name: 'Corp', ready: true, deck: decks['starter-corp'] },
  runner: { owner: 'player', name: 'Runner', ready: true, deck: decks['starter-runner'] },
})

test('planning never holds a transaction and stale timers cannot advance the board or AI memory', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const { id } = await store.create(seats(), 'Practice', { level: 1 })
  const match = await store.get('matches', id)
  const turn: BotTurn = { match, head: await store.head(match), side: 'corp' }
  let notices = 0
  const planningTransactions: (string | null)[] = []
  const context = {
    store, online: () => true,
    metrics: { thought() { planningTransactions.push(db.getTransactionStatus()) } },
    changed: async () => { assert.equal(db.getTransactionStatus(), 'T'); notices++ },
  }
  // A same-revision change must invalidate an old plan too.
  await store.save({ ...match, recordingEpoch: 1 })
  const stale = await playBotTurn(context, turn)
  assert.ok(stale?.retry)
  assert.equal(stale.retry.match.revision, 0)
  assert.deepEqual(stale.retry.match.memory, {})
  assert.equal(notices, 0)

  const current = { ...stale.retry, side: turn.side }
  const result = await playBotTurn(context, current)
  assert.equal(result?.moved?.revision, 1)
  assert.deepEqual(current.match.memory, {})
  const saved = await store.get('matches', id)
  assert.deepEqual(saved.memory, JSON.parse(JSON.stringify(result.moved.memory)))
  assert.ok(saved.memory.corpStyle)
  await playBotTurn(context, current)
  assert.equal(notices, 1)
  assert.deepEqual(planningTransactions, ['I', 'I', 'I'])
  assert.deepEqual(await store.get('matches', id), saved)
})

test('a warm move and fresh publication reuse the committed link and roll back the entire position on failure', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const { id } = await store.create(seats(), 'Practice', { level: 1 })
  const queries = t.mock.method(db, 'query')
  const move = () => store.write(async () => {
    const m = await store.get('matches', id)
    const key = (await store.head(m)).frame.corp.actions.find(a => a.kind === 'keep')!.key
    await store.move(m, 'corp', key)
  })
  await move()
  const published = await store.read(async () => store.head(await store.get('matches', id)))
  assert.equal(published.parent, 0)
  assert.equal(published.side, 'corp')
  assert.equal(published.rev, 1)
  const sql = queries.mock.calls.map(c => String(c.arguments[0]))
  assert.equal(sql.filter(q => /FROM steps/i.test(q)).length, 0)
  assert.equal(sql.filter(q => /INSERT INTO (steps|decisions|matches)/i.test(q)).length, 1)
  queries.mock.restore()

  await assert.rejects(store.write(async () => {
    const m = await store.get('matches', id)
    const key = (await store.head(m)).frame.runner.actions.find(a => a.kind === 'keep')!.key
    await store.move(m, 'runner', key)
    throw Error('receipt failed')
  }), /receipt failed/)
  const restored = await store.head(await store.get('matches', id))
  assert.deepEqual(restored, published)
  for (const table of ['steps', 'decisions']) {
    const { rowCount } = await db.query('SELECT 1 FROM ' + table + ' WHERE id=$1 AND rev=2', [id])
    assert.equal(rowCount, 0)
  }
})
