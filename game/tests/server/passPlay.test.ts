import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import test, { type TestContext } from 'node:test'
import { decks } from '../../catalog.ts'
import type { Tape } from '../../protocol.ts'
import { matchStore } from '../../server/matchStore.ts'
import type { Side } from '../../types.ts'
import { localServer, session } from './testServer.ts'

async function table(t: TestContext, turn: Side, tool = 'no_free_lunch') {
  const { peer, db, restart } = await localServer(t)
  const corp = await peer('a'), runner = await peer('b')
  const store = matchStore(db)
  const id = await corp.send('room', { format: 'starter', side: 'corp', private: true, spectators: true, fullInfo: true })
  await runner.send('join', { room: id, side: 'runner' })
  const room = await store.get('rooms', id)
  const deck = decks['starter-runner']
  const match = await store.create({
    corp: { ...room.seats.corp!, ready: true },
    runner: { ...room.seats.runner!, ready: true, deck: { ...deck, cards: { ...deck.cards, [tool]: 1 } } },
  }, room.title, {
    room: id, spectators: true, watchKey: randomUUID(), fullKey: randomUUID(), seed: 'plan-action',
    setup: { corp: { credits: 10 }, servers: [{ id: 'remote1', root: ['nico_campaign'] }], rig: [tool] },
  })
  room.match = match.id
  await store.saveRoom(room)
  const game = session(match.id)
  const { move } = game
  const active = turn === 'corp' ? corp : runner
  const waiting = turn === 'corp' ? runner : corp
  await move(corp, 'keep')
  await move(runner, 'keep')
  if (tool === 'no_free_lunch') {
    await move(corp, 'continue')
    if (turn === 'runner') {
      for (const kind of ['credit', 'credit', 'credit', 'end-turn', 'select']) await move(corp, kind)
    }
    await move(waiting, 'stop/response/always')
    await move(active, 'stop/response/always')
  }
  return { ...game, match: match.id, peer, db, restart, active, waiting }
}

for (const side of ['corp', 'runner'] as const) test(side + ' can plan one private click across a restart and only a pass plays it',
{ timeout: 25000 }, async t => {
  const { watch, stamp, move, history, peer, restart, db, match, active, waiting } = await table(t, side)
  const offer = await watch(active)
  const credit = offer.view.nextActions!.find(a => a.kind === 'credit')!
  assert.ok(credit)
  assert.ok(!offer.view.nextActions!.some(a => a.kind === 'rez' || a.id === 'no_free_lunch'))
  const plan = { ...stamp(offer), key: credit.key }
  await assert.rejects(waiting.send('move', plan))
  await assert.rejects(active.send('move', { ...plan, key: plan.key + 'x' }))
  await assert.rejects(active.send('move', { ...plan, key: 'discard/' + credit.key, discards: ['fake'] }))
  assert.equal((await watch(active)).brief.revision, plan.revision)
  const receipt = randomUUID()
  assert.equal(await active.send('move', plan, receipt), plan.revision + 1)
  assert.equal(await active.send('move', plan, receipt), plan.revision + 1)
  const queued = await watch(active)
  assert.deepEqual(queued.view.nextAction, credit)
  assert.equal(queued.view.prepare, undefined)
  assert.equal(queued.view[side].clicks, offer.view[side].clicks)
  await move(active, 'funding')
  await move(active, 'stop/approach-server/always')
  assert.deepEqual((await watch(active)).view.nextAction, credit)
  const other = await watch(waiting)
  await assert.rejects(move(waiting, 'next/cancel'))
  assert.doesNotMatch(JSON.stringify([other, await history(active), await history(waiting)]), /nextAction|next\//)
  const viewer = await peer('c')
  for (const perspective of ['public', 'corp', 'runner', 'omni']) {
    const board = await viewer.send('spectate', { match, perspective, fullKey: offer.fullKey })
    assert.doesNotMatch(JSON.stringify(board.view), /nextAction|next\//)
  }
  // A rolling update may give this exact action a different button key.
  const store = matchStore(db)
  const { rows: [row] } = await db.query("SELECT data::json#>'{nextAction,action}' AS action FROM matches WHERE id=$1", [match])
  assert.equal(row.action.label, undefined)
  assert.deepEqual(row.action.labelMessage, credit.labelMessage)
  const saved = await store.get('matches', match)
  saved.nextAction!.action.key = 'previous-client-key'
  await store.save(saved)
  await restart()
  const a = await peer(active.token), b = await peer(waiting.token)
  assert.deepEqual((await watch(a)).view.nextAction, saved.nextAction!.action)
  await move(b, 'continue')
  const played = await watch(a)
  assert.equal(played.brief.revision, plan.revision + 3)
  assert.equal(played.view[side].clicks, offer.view[side].clicks - 1)
  assert.equal(played.view[side].credits, offer.view[side].credits + 1)
  assert.equal(played.view.nextAction, undefined)
  await assert.rejects(move(a, credit.key))
  const keys = (await db.query('SELECT key FROM steps WHERE id=$1', [match])).rows
  assert.doesNotMatch(JSON.stringify(keys), /next\//)

  // A rewind to the exact waiting position cannot replay the private intent.
  await b.send('rewind', { ...stamp(played), to: queued.step })
  const vote = await watch(a)
  await a.send('answer', { ...stamp(vote), proposal: vote.rewind!.proposal, agree: true })
  assert.equal((await watch(a)).view.nextAction, undefined)
  await move(b, 'continue')
  assert.equal((await watch(a)).view[side].clicks, offer.view[side].clicks)
  await move(a, 'concede')
  const tape: Tape = await a.send('replay', { match, perspective: 'omni' })
  assert.doesNotMatch(JSON.stringify(tape), /nextAction|next\//)
})

test('a stale end-turn discard leaves the hand intact and still accepts the opposing pass', async t => {
  const { watch, stamp, move, active, waiting, db, match } = await table(t, 'corp')
  for (let i = 0; i < 3; i++) {
    await move(active, 'continue')
    await move(waiting, 'continue')
    await move(active, 'credit')
  }
  const offer = await watch(active)
  const end = offer.view.nextActions!.find(a => a.kind === 'end-turn')!
  assert.equal(end.discardCount, 1)
  const hand = offer.view.corp.hand
  await active.send('move', { ...stamp(offer), key: 'discard/' + end.key, discards: [hand[0].uid] })
  const store = matchStore(db)
  const saved = await store.get('matches', match)
  saved.nextAction!.plan.discards = ['stale']
  await store.save(saved)
  await move(waiting, 'continue')
  const after = await watch(active)
  assert.equal(after.view.nextAction, undefined)
  assert.equal(after.view.phase, 'action')
  assert.deepEqual(after.view.corp.hand, hand)
  assert.ok(after.view.actions.some(a => a.kind === 'end-turn'))
})

test('the owner can cancel while the opponent decides, and an opposing play drops a fresh plan immediately', async t => {
  const { watch, move, active, waiting } = await table(t, 'runner')
  for (const cancel of [true, false]) {
    const start = await watch(active)
    await move(active, start.view.nextActions!.find(a => a.kind === 'run' && a.server === 'hq')!.key)
    const before = await watch(waiting)
    if (cancel) {
      await move(active, 'next/cancel')
      assert.deepEqual(await watch(waiting), before)
      await move(waiting, 'continue')
    } else await move(waiting, 'rez')
    const end = await watch(active)
    assert.equal(end.view.nextAction, undefined)
    assert.equal(end.view.run, undefined)
    assert.equal(end.view.runner.clicks, start.view.runner.clicks)
    if (cancel) await move(active, 'credit')
  }
})

test('a prepared response cancels the click even when it resolves without another prompt', async t => {
  const { watch, move, active, waiting } = await table(t, 'corp', 'stoneship_chart_room')
  await move(active, 'continue')
  const before = await watch(active)
  const ability = (await watch(waiting)).view.prepare!.actions.find(a => a.id === 'stoneship_chart_room')!
  await move(waiting, ability.key)
  await move(active, before.view.nextActions!.find(a => a.kind === 'credit')!.key)
  const after = await watch(active)
  assert.equal(after.view.runner.hand.length, before.view.runner.hand.length + 2)
  assert.equal(after.view.corp.clicks, before.view.corp.clicks)
  assert.equal(after.view.corp.credits, before.view.corp.credits)
  assert.equal(after.view.nextAction, undefined)
})

test('kept turn passes stay private and each owner can cancel independently', async t => {
  const { watch, stamp, move, peer, match, active, waiting } = await table(t, 'corp', 'self_modifying_code')
  for (const p of [active, waiting]) {
    const start = await watch(p)
    const pass = start.view.actions.find(a => a.keepTurnPass)!
    const plan = { ...stamp(start), key: 'keep-turn/' + pass.key, keepTurnPass: true }
    await assert.rejects(p.send('move', { ...plan, key: pass.key }))
    await assert.rejects(p.send('move', { ...plan, keepTurnPass: undefined }))
    await p.send('move', plan)
    assert.deepEqual((await watch(p)).view.turnPasses, ['corp'])
  }
  const live = await watch(active)
  const viewer = await peer('c')
  const board = await viewer.send('spectate', { match, perspective: 'runner', fullKey: live.fullKey })
  assert.doesNotMatch(JSON.stringify(board.view), /turnPasses|keepTurnPass/)
  await move(waiting, 'forget-turn/corp')
  await assert.rejects(move(waiting, 'forget-turn/corp'))
  assert.deepEqual((await watch(active)).view, live.view)
  assert.ok(!(await watch(waiting)).view.turnPasses?.length)
  assert.deepEqual((await watch(active)).view.turnPasses, ['corp'])
  await move(active, 'forget-turn/corp')
  assert.equal((await watch(active)).brief.revision, live.brief.revision)
  await move(waiting, 'funding')
  await move(active, 'credit')
  assert.equal((await watch(waiting)).view.turnPasses, undefined)
  assert.equal((await watch(active)).view.turnPasses, undefined)
  assert.equal((await watch(waiting)).view.manualFunding, true)
  await move(active, 'concede')
  const tape: Tape = await active.send('replay', { match, perspective: 'corp' })
  assert.doesNotMatch(JSON.stringify(tape), /keepTurnPass|turnPasses|forget-turn/)
})
