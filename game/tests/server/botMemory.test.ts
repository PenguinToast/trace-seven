import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { library } from '../../lists.ts'
import { legacyAdaptiveLevel } from '../../protocol.ts'
import { limits } from '../../server/limits.ts'
import { practiceOpponentList, skirmishBot, soloRematch } from '../../server/solo.ts'
import { matchStore } from '../../server/matchStore.ts'
import { gameSchema } from '../../server/schema.ts'
import type { Side } from '../../types.ts'
import { testDB } from './testServer.ts'

test('Only the fixed Hard practice opponent gets the other registered list', () => {
  const match = {
    level: 2,
    seats: {
      corp: { owner: 'player', ready: true, name: 'C', deck: library['spar-hb'] },
      runner: { owner: 'AI', ready: true, name: 'R', deck: library['spar-shaper'] },
    },
  }
  assert.equal(practiceOpponentList(match, 'runner'), match.seats.corp.deck.cards)
  assert.equal(practiceOpponentList(match, 'corp'), undefined)
  assert.equal(skirmishBot({ ...match, level: legacyAdaptiveLevel }, 'runner'), true)
  for (const other of [{ chapter: 1 }, { lesson: 'firstRun' as const }, { puzzle: 'p' }, { room: 'r' }])
    assert.equal(skirmishBot({ ...match, ...other }, 'runner'), false)
  for (const other of [{ level: 0 }, { level: 1 }, { level: legacyAdaptiveLevel }, { chapter: 1 }, { puzzle: 'p' }, { room: 'r' }])
    assert.equal(practiceOpponentList({ ...match, ...other }, 'runner'), undefined)
})

test('legacy games resume on Medium and a rewind unwraps the old bot checkpoint', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const first = matchStore(db)
  const m = await first.create({
    corp: { owner: 'user', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Adaptive', ready: true, deck: decks['starter-runner'] },
  }, 'Skirmish · Adaptive', { level: 1 })
  m.memory = { seen: { palisade: 1 } }
  await first.move(m, 'corp', 'hold')
  const adaptive = { tier: 2, observer: { seen: { palisade: 2 } } }
  const legacy = { ...m, level: legacyAdaptiveLevel, adaptive }
  await first.save(legacy)
  await db.query('UPDATE decisions SET memory=$2 WHERE id=$1 AND rev=1',
    [m.id, JSON.stringify({ bot: m.memory, adaptive })])

  const store = matchStore(db)
  const live = await store.get('matches', m.id)
  assert.equal(live.level, 1)
  assert.equal(live.seats.runner.name, 'Operator')
  assert.equal(practiceOpponentList(live, 'runner'), undefined)
  assert.equal((await store.archive.openGames('user', true))[0].level, 1)
  await store.move(live, 'corp', 'concede')
  // Completed legacy games retain their original identity until reopened.
  await store.save({ ...legacy, ...live, level: legacy.level, title: legacy.title, seats: legacy.seats })
  const finished = await store.get('matches', m.id)
  const rematch = await soloRematch(store, limits(db), finished, 'corp', finished.seats.corp, {})
  assert.equal(rematch.match.level, 1)
  assert.equal(rematch.match.seats.runner.name, 'Operator')
  assert.equal(finished.level, legacyAdaptiveLevel)
  assert.equal(finished.winner, 'runner')
  assert.equal(finished.seats.runner.name, 'Adaptive')
  await store.requestRewind(finished, 'corp', 1)
  assert.equal(finished.level, 1)
  assert.equal(finished.winner, undefined)
  assert.deepEqual(finished.memory, m.memory)
  assert.ok(!('adaptive' in finished))
  await store.move(finished, 'corp', 'funding')
  assert.deepEqual((await store.get('matches', m.id)).memory, m.memory)
})

test('unchanged AI checkpoints use one direct reference on the current branch, including after a restart', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const seat = (side: Side) => ({
    owner: side === 'runner' ? 'AI' : 'user', name: side, ready: true, deck: decks['starter-' + side],
  })
  const game = await store.create({ corp: seat('corp'), runner: seat('runner') }, 'Memory', { level: 1 })
  game.memory = { seen: { palisade: 1 } }
  for (let n = 0; n < 3; n++) await store.move(game, 'corp', 'hold')
  game.memory.seen!.palisade = 2
  await store.move(game, 'corp', 'hold')
  const saved = async () => (await db.query(
    'SELECT rev, memory::json AS data, memory_rev FROM decisions WHERE id=$1 ORDER BY rev', [game.id],
  )).rows
  assert.deepEqual(await saved(), [
    { rev: 1, data: { seen: { palisade: 1 } }, memory_rev: null },
    { rev: 2, data: null, memory_rev: 1 },
    { rev: 3, data: null, memory_rev: 1 },
    { rev: 4, data: { seen: { palisade: 2 } }, memory_rev: null },
  ])
  const restarted = matchStore(db)
  const fork = await restarted.get('matches', game.id)
  await restarted.requestRewind(fork, 'corp', 3)
  assert.deepEqual(fork.memory, { seen: { palisade: 1 } })
  await restarted.move(fork, 'corp', 'funding')
  assert.deepEqual((await saved()).slice(-2), [
    { rev: 4, data: null, memory_rev: null },
    { rev: 6, data: null, memory_rev: 1 },
  ])
  await restarted.requestRewind(fork, 'corp', 0)
  assert.deepEqual(fork.memory, {})
  await restarted.move(fork, 'corp', 'hold')
  assert.deepEqual((await saved()).at(-1), { rev: 8, data: {}, memory_rev: null })
})
