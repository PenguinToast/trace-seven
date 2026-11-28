import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import { nextSkill } from '../../ai/adaptive.ts'
import { decks } from '../../catalog.ts'
import { adaptiveLevel, levels } from '../../protocol.ts'
import { matchStore } from '../../server/matchStore.ts'
import { seatView, snapshot } from '../../server/model.ts'
import { gameSchema } from '../../server/schema.ts'
import type { Side } from '../../types.ts'
import { testDB } from './testServer.ts'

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
      ? choose(v, levels[m.adaptive!.tier], m.memory)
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
  assert.deepEqual(rematch.initialSkill, nextSkill(m.adaptive, m.winner === 'runner'))
  await store.move(rematch, 'runner', 'concede')
  assert.ok(!rematch.adaptiveFinished)

  const restarted = matchStore(db)
  const saved = await restarted.get('matches', m.id)
  await restarted.requestRewind(saved, 'runner', checkpoint.head)
  assert.deepEqual(saved.memory, checkpoint.memory)
  assert.deepEqual(saved.adaptive, checkpoint.adaptive)
  assert.equal((await start('runner')).initialSkill, undefined)
})
