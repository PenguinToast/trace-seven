import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { policyRoll } from '../../policyRoll.ts'
import { playBotTurn, type BotTurn } from '../../server/botTurn.ts'
import { matchStore } from '../../server/matchStore.ts'
import { snapshot, type Head } from '../../server/model.ts'
import { accountSchema, gameSchema } from '../../server/schema.ts'
import { authorizedReaders } from '../../server/session.ts'
import { testDB } from './testServer.ts'

const seats = () => ({
  corp: { owner: 'AI', name: 'Corp', ready: true, deck: decks['starter-corp'] },
  runner: { owner: 'player', name: 'Runner', ready: true, deck: decks['starter-runner'] },
})

test('Timing controls, cold recovery and rewinding the same play preserve the private bot roll', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  let store = matchStore(db)
  let m = await store.create(seats(), 'Practice', { level: 1, seed: 'bot-rewind' })
  const keep = async (side: 'corp' | 'runner') => {
    const v = (await store.head(m)).frame[side]
    await store.move(m, side, v.actions.find(a => a.kind === 'keep')!.key)
  }
  const sample = async () => {
    const head: Head = await store.head(m)
    assert(head.decisionNumber !== undefined)
    const roll = policyRoll(m.seed, head.frame.corp, head.decisionNumber)
    assert(roll !== undefined)
    assert.doesNotMatch(JSON.stringify(snapshot(m, 'runner', head)), /"decisionNumber"/)
    return roll
  }
  await keep('corp')
  const target = m.head
  await keep('runner')
  const original = m.head
  const roll = await sample()
  // Solo timing changes replace the live menu and advance the recording.
  // An extra priority pass should leave the bot facing the same choice.
  await store.move(m, 'runner', 'funding')
  assert.equal(await sample(), roll)
  await store.move(m, 'runner', 'funding')
  await store.move(m, 'runner', 'hold')
  const response = (await store.head(m)).frame.runner
  assert.equal(response.phase, 'response')
  await store.move(m, 'runner', response.actions.find(a => a.kind === 'continue')!.key)
  assert.equal(await sample(), roll)
  assert(m.head > original)
  const credit = async () => {
    const v = (await store.head(m)).frame.corp
    await store.move(m, 'corp', v.actions.find(a => a.kind === 'credit')!.key)
    return sample()
  }
  const next = await credit()
  assert.notEqual(next, roll)
  store = matchStore(db)
  m = await store.get('matches', m.id)
  assert.equal(await sample(), next)
  await store.requestRewind(m, 'runner', target)
  await keep('runner')
  assert(m.head > original)
  assert.equal(await sample(), roll)
  assert.equal(await credit(), next)
  await store.move(m, 'runner', 'concede')
  assert.doesNotMatch(JSON.stringify(await store.playback(m, 'runner', 'runner')), /"decisionNumber"/)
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

test('off-turn preferences preserve an older build until a decision advances its recording', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const players = seats()
  players.corp.owner = 'opponent'
  const m = await store.create(players, 'Table', { room: 'table' })
  const { id, version } = m
  const opening = await store.head(m)
  await store.move(m, 'corp', opening.frame.corp.actions.find(a => a.kind === 'keep')!.key)
  const key = (await store.head(m)).frame.runner.actions.find(a => a.kind === 'keep')!.key
  await store.save({ ...m, version: 'earlier' })
  await store.write(async () => store.move(await store.get('matches', id), 'corp', 'hold'))
  const waiting = await store.get('matches', id)
  assert.equal(waiting.version, 'earlier')
  assert.equal(waiting.head, 1)
  assert.equal(waiting.pendingTiming?.settings.holding, true)

  store.release(id)
  await store.write(async () => store.move(await store.get('matches', id), 'runner', key))
  const advanced = await store.get('matches', id)
  assert.equal(advanced.version, version)
  assert.equal(advanced.head, 2)
  assert.equal(advanced.pendingTiming, undefined)
  const recovered = await matchStore(db).head(advanced)
  assert.deepEqual(recovered, await store.head(advanced))
})

test('a warm move and fresh publication reuse the committed link and roll back the entire position on failure', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const { id } = await store.create(seats(), 'Practice', { level: 1 })
  const queries = t.mock.method(db, 'query')
  const committed = await store.write(async () => {
    const m = await store.get('matches', id)
    const key = (await store.head(m)).frame.corp.actions.find(a => a.kind === 'keep')!.key
    await store.move(m, 'corp', key)
    assert.equal(store.publication(m), undefined)
    return m
  })
  const published = await store.read(async () => store.head(await store.get('matches', id)))
  assert.deepEqual(store.publication(committed)?.head, published)
  assert.equal(published.parent, 0)
  assert.equal(published.side, 'corp')
  assert.equal(published.rev, 1)
  const sql = queries.mock.calls.map(c => String(c.arguments[0]))
  assert.equal(sql.filter(q => /FROM steps/i.test(q)).length, 0)
  assert.equal(sql.filter(q => /INSERT INTO (steps|decisions|matches)/i.test(q)).length, 1)
  queries.mock.restore()

  let failed: typeof committed | undefined
  await assert.rejects(store.write(async () => {
    const m = await store.get('matches', id)
    const key = (await store.head(m)).frame.runner.actions.find(a => a.kind === 'keep')!.key
    await store.move(m, 'runner', key)
    failed = m
    throw Error('receipt failed')
  }), /receipt failed/)
  assert.ok(failed)
  assert.equal(store.publication(failed), undefined)
  const restored = await store.head(await store.get('matches', id))
  assert.deepEqual(restored, published)
  for (const table of ['steps', 'decisions']) {
    const { rowCount } = await db.query('SELECT 1 FROM ' + table + ' WHERE id=$1 AND rev=2', [id])
    assert.equal(rowCount, 0)
  }
})

test('a committed finish publishes the same private and public boards as reopening its recording', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema + accountSchema)
  const store = matchStore(db)
  const players = seats()
  players.corp.owner = 'opponent'
  const { id } = await store.create(players, 'Table', { room: 'table', spectators: true, fullKey: 'coach' })
  const finished = await store.write(async () => {
    const m = await store.get('matches', id)
    await store.move(m, 'runner', 'concede')
    assert.equal(store.publication(m), undefined)
    return m
  })
  const saved = store.publication(finished)
  assert.ok(saved)
  const cold = matchStore(db)
  const match = await cold.get('matches', id)
  assert.deepEqual(saved.match, match)
  assert.deepEqual(saved.head, await cold.head(match))
  const { corp, runner, spectator, omni } = saved.head.frame
  assert.equal(corp.winner, 'corp')
  assert.equal(runner.stops, undefined)
  assert.ok(omni?.corp.hand[0].id && omni.runner.hand[0].id)
  assert.ok(spectator && !spectator.corp.hand[0].id && !spectator.runner.hand[0].id)

  // Sharing can change after the final move without advancing the revision.
  assert.deepEqual(await authorizedReaders(db, [], saved.row), [])
  delete match.fullKey
  await cold.save(match)
  assert.equal(await authorizedReaders(db, [], saved.row), undefined)
})

test('a stale move cannot recreate a deleted game or append orphaned history', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const m = await store.create(seats(), 'Practice', { level: 1 })
  const key = (await store.head(m)).frame.corp.actions.find(a => a.kind === 'keep')!.key
  for (const table of ['steps', 'decisions', 'matches'])
    await db.query('DELETE FROM ' + table + ' WHERE id=$1', [m.id])
  await assert.rejects(store.write(() => store.move(m, 'corp', key)), /missing or replaced game/)
  assert.equal(store.publication(m), undefined)
  for (const table of ['matches', 'steps', 'decisions'])
    assert.equal((await db.query('SELECT 1 FROM ' + table + ' WHERE id=$1', [m.id])).rowCount, 0)
})
