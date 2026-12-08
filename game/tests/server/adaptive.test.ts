import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import { nextSkill } from '../../ai/adaptive.ts'
import { decks } from '../../catalog.ts'
import { library } from '../../lists.ts'
import { adaptiveLevel } from '../../protocol.ts'
import { practiceOpponentList, skirmishBot } from '../../server/solo.ts'
import { matchStore } from '../../server/matchStore.ts'
import { seatView, snapshot } from '../../server/model.ts'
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
  assert.equal(skirmishBot({ ...match, level: adaptiveLevel }, 'runner'), true)
  for (const other of [{ chapter: 1 }, { lesson: 'firstRun' as const }, { puzzle: 'p' }, { room: 'r' }])
    assert.equal(skirmishBot({ ...match, ...other }, 'runner'), false)
  for (const other of [{ level: 0 }, { level: 1 }, { level: adaptiveLevel }, { chapter: 1 }, { puzzle: 'p' }, { room: 'r' }])
    assert.equal(practiceOpponentList({ ...match, ...other }, 'runner'), undefined)
})

test('Adaptive saves separate seat memories and learns only from an eligible finish on the same side', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  function start(human: Side, level = Number(adaptiveLevel)) {
    const seat = (s: Side) => ({ owner: s === human ? 'user' : 'AI', ready: true, name: s, deck: decks['starter-' + s] })
    return store.create({ corp: seat('corp'), runner: seat('runner') }, 'Practice', { level, seed: 'adaptive-seat' })
  }
  const m = await start('runner')
  const playerMemory = {}
  let checkpoint
  while (!m.winner && m.head < 1000) {
    const { frame } = await store.head(m)
    const side = frame.corp.decision
    const v = { ...seatView(frame, side), decklist: m.seats[side].deck!.cards }
    const key = side === 'corp'
      ? choose(v, m.adaptive!.tier, m.memory)
      : choose(v, 'hard', playerMemory)
    await store.move(m, side, key)
    if (!checkpoint && m.adaptive!.observer.runs && Object.keys(m.adaptive!.observer.runs).length)
      checkpoint = await store.get('matches', m.id)
  }
  assert.ok(checkpoint && m.adaptive && m.winner && m.adaptiveFinished)
  assert.ok(m.memory.corpStyle)
  assert.equal(m.adaptive.observer.corpStyle, undefined)
  const wire = snapshot(m, 'runner', await store.head(m))
  assert.equal(wire.botTier, m.adaptive.tier)
  assert.ok(!('memory' in wire.brief) && !('adaptive' in wire.brief))
  assert.equal((await start('runner', 1)).adaptive, undefined)
  assert.equal((await start('corp')).initialSkill, undefined)
  const rematch = await start('runner')
  assert.deepEqual(rematch.initialSkill, nextSkill(m.adaptive, m.winner === 'runner', 'runner'))
  await store.move(rematch, 'runner', 'concede')
  assert.ok(!rematch.adaptiveFinished)

  const restarted = matchStore(db)
  const saved = await restarted.get('matches', m.id)
  await restarted.requestRewind(saved, 'runner', checkpoint.head)
  assert.deepEqual(saved.memory, checkpoint.memory)
  assert.deepEqual(saved.adaptive, checkpoint.adaptive)
  assert.equal((await start('runner')).initialSkill, undefined)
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
