import assert from 'node:assert/strict'
import test, { type TestContext } from 'node:test'
import { decks } from '../../catalog.ts'
import type { Snapshot } from '../../protocol.ts'
import { planOpponentStep, playBotTurn, stepBotTurn } from '../../server/botTurn.ts'
import { matchStore } from '../../server/matchStore.ts'
import { snapshot } from '../../server/model.ts'
import { opponentSteps, recordOpponentMove } from '../../server/opponentSteps.ts'
import type { BoardEvent, Side } from '../../types.ts'
import { gameSchema } from '../../server/schema.ts'
import { localServer, session, testDB } from './testServer.ts'

// Wait for either a public opponent checkpoint or the learner's own decision.
async function settled(watch: () => Promise<Snapshot>) {
  for (let i = 0; i < 100; i++) {
    const s = await watch()
    assert(!s.botError)
    if (s.view.decision === s.brief.side || s.opponentSteps === 'paused' || s.brief.winner) return s
    await new Promise(r => setTimeout(r, 30))
  }
  throw Error('Opponent did not finish the step')
}

test('A lesson pauses after each visible play; a stale or duplicate Next cannot release another play', async t => {
  const { peer, restart } = await localServer(t)
  let player = await peer('learner')
  const match = await player.send('solo', {
    side: 'runner', runId: 'lessons', lesson: 'runnerIntro', level: 0, opponentSteps: true,
  })
  const { watch, move, stamp } = session(match)
  const current = () => settled(() => watch(player))
  const opening = await current()
  assert.equal(opening.opponentSteps, 'step')
  assert.equal(opening.instruction?.number, 1)
  await move(player, 'keep')
  const install = await current()
  assert.equal(install.opponentSteps, 'paused')
  assert.equal(install.view.corp.clicks, 2)
  assert(install.step)
  assert.equal(install.opponentMoveFrom, install.step - 1)
  assert(!install.instruction && install.lessonWatch)
  assert.equal(install.view.servers.find(s => s.id === 'hq')!.ice[0].id, undefined)
  const other = await peer('outsider')
  await assert.rejects(other.send('opponentNext', stamp(install)))
  await restart()
  player = await peer('learner')
  assert.equal((await current()).opponentMoveFrom, install.opponentMoveFrom)

  const next = (s: Snapshot) => player.send('opponentNext', stamp(s))
  const attempts = await Promise.allSettled([next(install), next(install)])
  assert.equal(attempts.filter(a => a.status === 'fulfilled').length, 1)
  const draw = await current()
  assert.equal(draw.opponentSteps, 'paused')
  assert.equal(draw.lessonWatch, undefined)
  assert.equal(draw.view.corp.clicks, 1)
  assert.equal(draw.view.corp.hand.length, install.view.corp.hand.length + 1)
  await next(draw)
  const credit = await current()
  assert.equal(credit.opponentSteps, 'paused')
  assert.equal(credit.lessonWatch, undefined)
  assert.equal(credit.view.corp.credits, draw.view.corp.credits + 1)
  await next(credit)
  const handoff = await current()
  assert.equal(handoff.opponentSteps, 'step')
  assert.equal(handoff.instruction?.number, 2)
  assert.equal(handoff.view.corp.hand.length, 5)

  await player.send('rewind', { ...stamp(handoff), to: opening.step })
  await move(player, 'keep')
  const replayed = await current()
  assert.equal(replayed.opponentSteps, 'paused')
  await assert.rejects(next(install), /board changed/)
  await player.send('opponentSteps', { match, enabled: false })
  assert.equal((await current()).opponentSteps, 'auto')
})

test('Stepping is optional for Skirmish and its rematch, unavailable for campaign games', async t => {
  const { peer } = await localServer(t)
  const player = await peer('player')
  const setup = { side: 'corp', level: 1, deck: decks['starter-corp'], enemy: decks['starter-runner'] }
  const match = await player.send('solo', setup)
  const s = session(match)
  assert.equal((await s.watch(player)).opponentSteps, 'auto')
  await player.send('opponentSteps', { match, enabled: true })
  assert.equal((await s.watch(player)).opponentSteps, 'step')
  await s.move(player, 'concede')
  const replay = await player.send('rematch', { match, opponentSteps: true })
  assert.equal((await session(replay).watch(player)).opponentSteps, 'step')
  const story = await player.send('solo', { chapter: 4, side: 'corp', level: 0, opponentSteps: true })
  assert.equal((await session(story).watch(player)).opponentSteps, undefined)
  await assert.rejects(player.send('opponentSteps', { match: story, enabled: true }))
})

async function practice(t: TestContext) {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const m = await store.create({
    corp: { owner: 'AI', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'player', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Practice', { level: 1, seed: 'bot-rewind' })
  for (const side of ['corp', 'runner'] as const) {
    const v = (await store.head(m)).frame[side]
    await store.move(m, side, v.actions.find(a => a.kind === 'keep')!.key)
  }
  return { db, store, m }
}

test('Private looks never pause play and nested choices retain the whole public move until resolution or handoff', async t => {
  const { store, m } = await practice(t)
  m.opponentSteps = true
  let frame = (await store.head(m)).frame
  const record = (phase: string, decision: Side, event?: BoardEvent) => {
    const view = (seat: Side) => {
      const v = frame[seat]
      const visible = event && (event.kind !== 'look' || event.side === seat)
      return { ...v, phase, decision,
        ...(visible && { eventCount: (v.eventCount ?? 0) + 1, events: [...(v.events ?? []), event] }) }
    }
    const next = { ...frame, corp: view('corp'), runner: view('runner') }
    m.revision++
    recordOpponentMove(m, 'corp', frame, next, false)
    m.head = m.revision
    frame = next
    return opponentSteps(m, 'runner')
  }
  const look: BoardEvent = { kind: 'look', side: 'corp', deck: 'corp', ids: ['hedge_fund'], at: 1 }
  const paid: BoardEvent = { kind: 'effect', type: 'payment', at: 2 }
  assert.equal(record('action', 'corp', look), 'step')
  const from = m.head
  assert.equal(record('choice', 'corp', paid), 'step')
  assert.equal(record('choice', 'corp', look), 'step')
  assert.equal(record('action', 'corp'), 'paused')
  assert.deepEqual(m.opponentMove, { from, at: m.revision })
  assert.equal(record('choice', 'corp', paid), 'step')
  assert.equal(record('choice', 'runner'), 'step')
  assert.equal(m.opponentMove, undefined)
})

test('Switching modes invalidates a scheduled offer without spending an extra action or locking during planning', async t => {
  const { db, store, m } = await practice(t)
  const v = (await store.head(m)).frame.corp
  await store.move(m, 'corp', v.actions.find(a => a.kind === 'credit')!.key)
  const timer = { match: await store.get('matches', m.id), side: 'corp' as const, head: await store.head(m) }
  m.opponentSteps = true
  await store.save(m)
  const transactions: (string | null)[] = []
  const context = {
    store, online: () => true, changed: async () => assert.fail('Stale timer advanced'),
    metrics: { thought() { transactions.push(db.getTransactionStatus()) } },
  }
  const retry = (await playBotTurn(context, timer))?.retry
  assert(retry)
  assert.equal(snapshot(retry.match, 'runner', retry.head).opponentSteps, 'paused')
  assert.equal(snapshot(retry.match, 'corp', retry.head).opponentSteps, undefined)
  const revision = m.revision
  const plan = await planOpponentStep(context, 'player', m.id, revision, async () => true)
  assert.deepEqual(transactions, ['I', 'I'])
  delete m.opponentSteps
  await store.save(m)
  const apply = () => store.write(async () =>
    stepBotTurn(store, await store.get('matches', m.id), 'runner', revision, plan))
  await assert.rejects(apply(), /board changed/)
  assert.equal((await store.get('matches', m.id)).revision, revision)
})
