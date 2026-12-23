import assert from 'node:assert/strict'
import test, { type TestContext } from 'node:test'
import { decks } from '../../catalog.ts'
import { heistEdition } from '../../heist/model.ts'
import type { Snapshot } from '../../protocol.ts'
import { claimProfileTip, serializeProfile } from '../../server/accounts/profile.ts'
import { planOpponentStep, playBotTurn, stepBotTurn } from '../../server/botTurn.ts'
import { matchStore } from '../../server/matchStore.ts'
import { snapshot } from '../../server/model.ts'
import { opponentSteps, recordOpponentMove } from '../../server/opponentSteps.ts'
import type { BoardEvent, Side } from '../../types.ts'
import { gameSchema } from '../../server/schema.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, nextPush, session, testDB } from './testServer.ts'

test('Pace changes publish the same revision to both replicas and replay safely after reconnect', { timeout: 30_000 }, async t => {
  const { left, right, db, a } = await accountNodes(t, { AI_DELAY: '60000' })
  const player = await left.peer('learner'), other = await right.signed('learner', player.cookie)
  const match = await player.send('solo', {
    side: 'corp', level: 1, deck: decks['starter-corp'], enemy: decks['starter-runner'],
  })
  const watch = session(match).watch
  const before = await watch(other)
  const update = (p: typeof player) => nextPush(p.ws, ({ snapshot }) =>
    snapshot && snapshot.brief.id === match && snapshot.opponentSteps === 'step' ? snapshot : undefined)
  const local = update(player), remote = update(other)
  const op = 'opponentSteps', fields = { match, enabled: true }
  assert.equal(await player.send(op, fields, 'pace'), null)
  for (const snap of await Promise.all([local, remote])) {
    assert.deepEqual(snap.brief, before.brief)
    assert.deepEqual(snap.view, before.view)
  }
  const stranger = await right.peer('stranger')
  await assert.rejects(stranger.send(op, fields), /Table unavailable/)
  await assert.rejects(player.send(op, { ...fields, enabled: 'true' }), /Invalid request/)
  await other.send(op, { match, enabled: false })
  const reconnect = await right.signed('learner', player.cookie)
  assert.equal(await reconnect.send(op, fields, 'pace'), null)
  await assert.rejects(reconnect.send(op, { match, enabled: false }, 'pace'), /Request ID already used/)
  await assert.rejects(reconnect.send(op, { ...fields, connectionId: 'old' }), /confirm the previous request/)
  assert.equal((await watch(reconnect)).opponentSteps, 'auto')
  const { rows } = await db.query("SELECT result FROM receipts WHERE id='pace'")
  assert.deepEqual(rows.map(row => JSON.parse(row.result)), [{ id: 'pace', value: null }])

  // Guest receipts expire with the game. A retry on the second replica
  // must recheck that the original solo table still belongs to this guest.
  const cookie = (await a('account')).guestCookie
  const guest = await left.browserGuest(cookie), resumed = await right.browserGuest(cookie)
  const solo = await guest.send('solo', {
    side: 'corp', level: 1, deck: decks['starter-corp'], enemy: decks['starter-runner'],
  })
  const toggle = { match: solo, enabled: true }
  await guest.send(op, toggle, 'guest-pace')
  assert.equal(await resumed.send(op, toggle, 'guest-pace'), null)
  const receipt = await db.query("SELECT result FROM receipts WHERE id='guest-pace'")
  assert.equal(JSON.parse(receipt.rows[0].result).guestMatch, solo)
  await db.query("UPDATE matches SET data=jsonb_set(data::jsonb,'{guestExpiresAt}','1')::text WHERE id=$1", [solo])
  await assert.rejects(resumed.send(op, toggle, 'guest-pace'), /Table unavailable/)
})

test('An older tab cannot erase an explicit solo pace or claim its hint', () => {
  for (const enabled of [false, true]) {
    const saved = serializeProfile({ soloSteps: enabled })
    for (const soloSteps of [undefined, null, 'true'])
      assert.equal(JSON.parse(serializeProfile({ soloSteps }, saved)).soloSteps, enabled)
    assert.equal(claimProfileTip('opponent-moves', saved), saved)
  }
})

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
  assert.equal(opening.opponentPaceOpening, undefined)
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

test('Skirmish, campaign, rematches and heists take the requested pace without changing the deal', async t => {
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
  const campaign = session(story)
  const first = await settled(() => campaign.watch(player))
  assert.equal(first.opponentSteps, 'step')
  assert.equal(first.opponentPaceOpening, true)
  assert.equal(first.brief.chapter, 4)
  assert.equal(first.opponentDecklist, undefined)
  await player.send('opponentSteps', { match: story, enabled: false })
  assert.equal((await campaign.watch(player)).opponentSteps, 'auto')
  await campaign.move(player, 'concede')
  const retry = await player.send('rematch', { match: story, opponentSteps: true })
  assert.equal((await session(retry).watch(player)).opponentSteps, 'step')

  const heist = { edition: heistEdition, signature: 'docklands_pass', security: 1, job: 'warehouse', attempt: 1 }
  const raid = session(await player.send('solo', { heist, opponentSteps: true }))
  const start = await raid.watch(player)
  assert.equal(start.opponentSteps, 'step')
  assert.equal(start.opponentPaceOpening, true)
  assert.equal(start.view.runner.hand[0].id, heist.signature)
  assert.equal(start.view.phase, 'mulligan')
  assert.equal(start.opponentDecklist, undefined)
})

test('Stepped puzzle replies retain the authored line when a solver reopens the puzzle', async t => {
  const { peer } = await localServer(t)
  const player = await peer('solver')
  const puzzle = 'branch-office'
  const match = await player.send('solo', { puzzle, opponentSteps: true })
  const s = session(match)
  assert.equal((await s.watch(player)).opponentPaceOpening, true)
  await s.move(player, 'credit')
  assert.equal((await s.watch(player)).opponentPaceOpening, undefined)
  await s.move(player, 'end-turn')
  const current = () => settled(() => s.watch(player))
  const first = await current()
  assert.equal(first.opponentSteps, 'paused')
  assert.equal(first.opponentPaceOpening, undefined)
  assert.equal(first.view.corp.other[0]?.id, 'napd_cordon')
  assert.equal(first.view.corp.clicks, 2)
  assert(first.view.corp.hand.every(c => !c.id))
  assert.equal(await player.send('solo', { puzzle, opponentSteps: false }), match)
  assert.equal((await current()).opponentSteps, 'paused')
  await player.send('opponentNext', s.stamp(first))
  const second = await current()
  assert.equal(second.opponentSteps, 'paused')
  assert.equal(second.view.corp.clicks, 1)
  assert.equal(second.view.corp.credits, first.view.corp.credits - 1)
  await player.send('opponentSteps', { match, enabled: false })
  const turn = await current()
  assert.equal(turn.view.decision, 'runner')
  assert.equal(turn.view.corp.credits, first.view.corp.credits - 2)
  assert.equal(turn.view.corp.other[0].id, first.view.corp.other[0].id)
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
