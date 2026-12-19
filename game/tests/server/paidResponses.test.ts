import { assertFreshOffer } from './savedPosition.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { randomUUID } from 'node:crypto'
import { decks } from '../../catalog.ts'
import { playbackBoard } from '../../engine/playback.ts'
import { movePrefix, type Tape } from '../../protocol.ts'
import { matchStore } from '../../server/matchStore.ts'
import { localServer, nextRevision, session, type Peer } from './testServer.ts'

async function table(corp: Peer, runner: Peer) {
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  return room
}

test('A direct Audrey response pays the chosen copy only if it wins the window, then waits for Strike Fund', async t => {
  const { peer, db } = await localServer(t)
  const corp = await peer('a'), runner = await peer('b')
  const store = matchStore(db)
  const room = await store.get('rooms', await table(corp, runner))
  const deck = decks['starter-runner']
  const match = await store.create({
    corp: { ...room.seats.corp!, ready: true },
    runner: { ...room.seats.runner!, ready: true, deck: { ...deck, cards: { ...deck.cards, audrey_v2: 1, strike_fund: 2 } } },
  }, room.title, {
    room: room.id, seed: 'audrey-response',
    setup: { rig: ['audrey_v2'], runner: { hand: ['strike_fund', 'strike_fund'] } },
  })
  room.match = match.id
  await store.saveRoom(room)
  const { watch, stamp, move } = session(match.id)
  await move(corp, 'keep')
  await move(runner, 'keep')
  const before = await watch(runner)
  const [kept, paid] = before.view.runner.hand.filter(f => f.id === 'strike_fund')
  const payment = (state: typeof before) => ({
    ...stamp(state), key: movePrefix.gripBreak + state.view.responses!.find(a => a.gripPump)!.key,
    gripBreak: { subs: [], cards: [paid.uid] },
  })
  const expired = payment(before)
  await move(corp, 'credit')
  await assert.rejects(runner.send('move', expired), /board changed/)
  const current = payment(await watch(runner))
  await assert.rejects(runner.send('move', { ...current, key: expired.key }))
  await assert.rejects(runner.send('move', { ...current, gripBreak: { subs: [], cards: [before.view.rig[0].uid] } }))
  const receipt = randomUUID()
  assert.equal(await runner.send('move', current, receipt), current.revision + 2)
  assert.equal(await runner.send('move', current, receipt), current.revision + 2)
  const prompt = (await watch(runner)).view
  assert(prompt.runner.hand.some(f => f.uid === kept.uid))
  assert(prompt.runner.discard.some(f => f.uid === paid.uid))
  assert.equal(prompt.runner.credits, before.view.runner.credits)
  assert(!JSON.stringify((await watch(corp)).view).includes(kept.uid))
  await move(runner, prompt.actions.find(a => a.answer === true)!.key)
  assert.equal((await watch(runner)).view.runner.credits, before.view.runner.credits + 2)
})

test('a bluff and a credit cannot both claim the same open window', async t => {
  const { peer } = await localServer(t)
  const corp = await peer('a'), runner = await peer('b')
  const room = await table(corp, runner)
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true })
  const { watch, stamp, move, history } = session((await corp.send('inspect', { room })).match)
  assert.equal((await watch(runner)).view.responses, undefined)
  await assert.rejects(move(runner, 'respond'))
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(corp, 'credit')
  const open = await watch(corp)
  assert.equal(open.undo, true)
  assert.equal(open.view.responses, undefined)
  assert.deepEqual((await watch(runner)).view.responses, [])
  await assert.rejects(move(corp, 'respond'))
  const credit = open.view.actions.find(a => a.kind === 'credit')!
  const [click, response] = await Promise.allSettled([
    corp.send('move', { ...stamp(open), key: credit.key }),
    runner.send('move', { ...stamp(open), key: 'respond' }),
  ])
  assert.notEqual(click.status, response.status)
  const lost = click.status === 'rejected' ? click : response
  assert.ok(lost.status === 'rejected' && /board changed/.test(lost.reason.message))
  const after = await watch(corp)
  assert.equal(after.brief.revision, open.brief.revision + 1)
  const spent = Number(click.status === 'fulfilled')
  assert.equal(after.view.corp.clicks, open.view.corp.clicks - spent)
  assert.equal(after.view.corp.credits, open.view.corp.credits + spent)
  if (spent) await move(runner, 'respond')
  const bluff = await watch(runner)
  assert.equal(bluff.view.phase, 'response')
  assert.deepEqual(bluff.view.actions.map(a => a.kind), ['continue'])
  assert.equal(bluff.undo, false)
  assert.equal((await watch(corp)).undo, false)
  await assert.rejects(move(corp, 'undo'), /locked/)
  await assert.rejects(move(runner, 'undo'), /locked/)
  await move(runner, 'continue')
  const closed = await watch(runner)
  assert.equal(closed.view.decision, 'corp')
  assert.equal(closed.view.responses, undefined)
  await assert.rejects(move(runner, 'respond'))
  assert.ok(!(await history(corp)).some(p => p.free))
})

for (const side of ['corp', 'runner'] as const) test(side + ' takes priority or plays a direct response before the next click',
{ timeout: 20000 }, async t => {
  const { peer, db, restart } = await localServer(t)
  const corp = await peer('a'), runner = await peer('b')
  const seats = { corp, runner }
  const turn = side === 'corp' ? 'runner' : 'corp'
  const active = seats[turn], responder = seats[side]
  const store = matchStore(db)
  const room = await store.get('rooms', await table(corp, runner))
  // Both players could act in the paid window. The two copies also make
  // it possible to catch a rez that falls back to the first matching card.
  const deck = decks['starter-runner']
  const match = await store.create({
    corp: { ...room.seats.corp!, ready: true },
    runner: { ...room.seats.runner!, ready: true, deck: { ...deck, cards: { ...deck.cards, no_free_lunch: 1 } } },
  }, room.title, {
    room: room.id, seed: 'paired-responses', setup: {
      servers: ['remote1', 'remote2'].map(id => ({ id, root: ['nico_campaign'] })),
      rig: ['no_free_lunch'],
    },
  })
  room.match = match.id
  await store.saveRoom(room)
  const { watch, stamp, move, history } = session(match.id)
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(corp, 'continue')
  if (turn === 'runner') {
    for (const kind of ['credit', 'credit', 'credit', 'end-turn', 'select']) await move(corp, kind)
  }

  // If the click arrives first, a fresh revision cannot revive the old key.
  const previous = await watch(responder)
  const expired = previous.view.responses![0].key
  await move(active, 'credit')
  const open = await watch(active)
  assert.equal(open.undo, true)
  assert.equal(open.view.phase, 'action')
  assert.equal(open.view.window, 'response')
  assert.equal(open.view.responses, undefined)
  const paid = open.view.actions.find(a => turn === 'runner'
    ? a.kind === 'ability' && a.id === 'no_free_lunch'
    : a.kind === 'rez' && a.id === 'nico_campaign')
  assert.ok(paid)
  await assert.rejects(responder.send('move', { ...stamp(previous), key: expired }), /board changed/)
  await assert.rejects(responder.send('move', { ...stamp(open), key: expired }))

  // A plain Respond claims the window, even when the active player has
  // an unused paid ability. Their old button cannot race in afterward.
  const offers = (await watch(responder)).view.responses!
  const notice = nextRevision(active.ws, match.id, open.brief.revision + 1)
  await move(responder, 'respond')
  const waiting = await notice
  assert.equal(waiting.view.decision, side)
  assert.deepEqual(waiting.view.actions, [])
  assert.equal(waiting.view.responses, undefined)
  assert.equal(waiting.undo, false)
  await assert.rejects(active.send('move', { ...stamp(open), key: paid.key }), /board changed/)
  const prompt = await watch(responder)
  assert.equal(prompt.view.phase, 'response')
  assert.deepEqual(prompt.view.actions.filter(a => a.kind !== 'continue').map(a => a.card), offers.map(a => a.card))
  assert.equal(prompt.view.responses, undefined)
  assert.equal((await history(responder)).at(-1)!.label, 'Respond between clicks')
  assert.doesNotMatch(JSON.stringify([(await watch(runner)).view, await history(runner)]), /nico_campaign|Nico Campaign|respond\//)
  await move(responder, 'continue')
  const closed = await watch(active)
  assert.equal(closed.view.decision, turn)
  assert.equal(closed.view[turn].clicks, open.view[turn].clicks)
  await assert.rejects(move(responder, 'respond'))

  // Reopen the same decision by agreement and play directly this time.
  await active.send('rewind', { ...stamp(closed), to: open.step })
  const vote = await watch(responder)
  assert.equal(vote.view.responses, undefined)
  await responder.send('answer', { ...stamp(vote), proposal: vote.rewind!.proposal, agree: true })
  const before = await watch(active)
  assertFreshOffer(before.view, open.view)
  await move(responder, 'stop/encounter-ice/always')
  const offered = await watch(responder)
  assert.equal(offered.brief.revision, before.brief.revision)
  assert.equal(offered.view.stops?.['encounter-ice'], 'always')
  assert.deepEqual((await watch(active)).view, before.view)
  const currentOffers = offered.view.responses!
  assert.deepEqual(currentOffers.map(({ key, ...action }) => action), offers.map(({ key, ...action }) => action))
  if (side === 'corp') {
    assert.deepEqual(offers.map(a => a.id), ['nico_campaign', 'nico_campaign'])
    assert.notEqual(offers[0].key, offers[1].key)
  }
  const chosen = currentOffers.at(-1)!
  await assert.rejects(responder.send('move', { ...stamp(offered), key: offers.at(-1)!.key }))
  const request = { ...stamp(offered), key: chosen.key }
  await assert.rejects(active.send('move', request))
  await assert.rejects(responder.send('move', { ...request, key: request.key + 'x' }))
  await assert.rejects(responder.send('move', { ...request, branch: open.brief.branch }), /board changed/)
  const receipt = randomUUID()
  const next = nextRevision(active.ws, match.id, before.brief.revision + 1)
  const rev = await responder.send('move', request, receipt)
  assert.equal(rev, before.brief.revision + 1)
  assert.equal(await responder.send('move', request, receipt), rev)
  await assert.rejects(responder.send('move', request), /board changed/)
  await assert.rejects(active.send('move', { ...stamp(before), key: paid.key }), /board changed/)
  const resolved = await next
  assert.equal(resolved.view.phase, 'action')
  assert.equal(resolved.view.decision, turn)
  assert.equal(resolved.view[turn].clicks, open.view[turn].clicks)
  assert.ok(resolved.view.actions.some(a => a.kind === paid.kind && a.card === paid.card))
  assert.equal(resolved.view.corp.credits, before.view.corp.credits - (side === 'corp' ? 2 : 0))
  assert.equal(resolved.view.runner.credits, before.view.runner.credits + (side === 'runner' ? 3 : 0))
  const rezzed = resolved.view.servers.flatMap(s => s.root.filter(f => f.rezzed).map(f => f.uid))
  assert.deepEqual(rezzed, side === 'corp' ? [chosen.card] : [])
  if (side === 'runner') assert.ok(resolved.view.runner.discard.some(f => f.uid === chosen.card))
  assert.equal(resolved.undo, false)
  assert.equal((await watch(responder)).undo, false)
  assert.equal((await history(responder)).at(-1)!.label, 'Respond between clicks')
  assert.equal((await history(active)).at(-1)!.label, side === 'corp' ? 'Corp decision' : 'Runner decision')
  await assert.rejects(move(responder, 'respond'))

  await restart()
  const current = await peer(active.token), other = await peer(responder.token)
  assert.deepEqual((await watch(current)).view, resolved.view)
  assert.equal((await watch(other)).view.stops?.['encounter-ice'], 'always')
  await move(current, 'concede')
  const tape: Tape = await current.send('replay', { match: match.id, perspective: turn })
  assert.deepEqual(tape.views.at(-2), { ...playbackBoard(resolved.view), log: resolved.view.log, actions: [] })
  assert.deepEqual(tape.views.at(-3), { ...playbackBoard(open.view), log: open.view.log, actions: [] })
  assert.doesNotMatch(JSON.stringify(tape.decisions), /respond\//)
})
