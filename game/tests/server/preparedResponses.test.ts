import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import test, { type TestContext } from 'node:test'
import { library } from '../../lists.ts'
import { playbackVersion, type Tape } from '../../protocol.ts'
import { readArchiveBase } from '../../server/boardStorage.ts'
import { matchStore } from '../../server/matchStore.ts'
import type { Side, View } from '../../types.ts'
import { localServer, nextRevision, session } from './testServer.ts'

// The Runner can draw before the Corp's turn begins. On the run, Arissana
// gets real priority between continuing and the Corp's prepared Tithe.
async function waitingTable(t: TestContext, side: Side) {
  const { db, peer, restart } = await localServer(t)
  const corp = await peer('a'), runner = await peer('b')
  const id = await corp.send('room', { side: 'corp', format: 'open', private: true, spectators: true, fullInfo: true })
  await runner.send('join', { room: id, side: 'runner' })
  const store = matchStore(db)
  const room = await store.get('rooms', id)
  const rig = side === 'corp' ? 'carmen' : 'stoneship_chart_room'
  const deck = side === 'corp' ? library['adv-shaper'] : library.depthsounder
  const match = await store.create({
    corp: { ...room.seats.corp!, ready: true, deck: { ...library.built, format: 'open' } },
    runner: { ...room.seats.runner!, ready: true, deck: { ...deck, format: 'open' } },
  }, room.title, {
    room: id, spectators: true, watchKey: randomUUID(), fullKey: randomUUID(), seed: 'wire-approach',
    setup: {
      servers: [{ id: 'remote1', ice: ['tithe', 'tithe'], root: ['superconducting_hub'] }],
      rig: [rig], runner: { hand: ['unity'] },
    },
  })
  room.match = match.id
  await store.saveRoom(room)
  const table = session(match.id)
  const { move, watch } = table
  await move(corp, 'keep')
  await move(runner, 'keep')
  if (side === 'corp') {
    for (const kind of ['continue', 'credit', 'credit', 'credit', 'end-turn', 'select']) await move(corp, kind)
    const turn = await watch(runner)
    await move(runner, turn.view.actions.find(a => a.kind === 'run' && a.server === 'remote1')!.key)
    await move(runner, 'continue')
    await move(corp, 'continue')
  }
  return { ...table, corp, runner, peer, restart, db, match: match.id }
}

function noPlan(v: View) {
  assert.ok(!('prepare' in v) && !('prepared' in v))
}

test('preparing a rez is private across devices, restarts and opposing decisions, then fires exactly once',
{ timeout: 20000 }, async t => {
  const table = await waitingTable(t, 'corp')
  const { watch, move, peer, restart, stamp, history, match, db } = table
  let { corp, runner } = table
  const viewer = await peer('c'), tablet = await peer('a')
  const waiting = await watch(corp), moving = await watch(runner)
  assert.equal(waiting.view.prepare?.when, 'continue')
  const rez = waiting.view.prepare!.actions.find(a => a.kind === 'rez' && a.id === 'tithe')!
  const plan = { ...stamp(waiting), key: rez.key }
  await assert.rejects(viewer.send('move', plan), /unavailable/)
  await assert.rejects(runner.send('move', plan))
  await assert.rejects(corp.send('move', { ...plan, branch: plan.branch + 1 }), /board changed/)
  await assert.rejects(corp.send('move', { ...plan, key: plan.key + 'x' }))
  await assert.rejects(corp.send('move', { ...plan, trashInstalled: [] }))
  const before = await history(corp)
  let interruptions = 0
  runner.ws.on('message', data => {
    if (JSON.parse(String(data)).snapshot?.brief.id === match) interruptions++
  })
  const refresh = nextRevision(tablet.ws, match, plan.revision)
  assert.equal(await corp.send('move', plan), plan.revision)
  const queued = await refresh
  assert.deepEqual(queued.view, { ...waiting.view, prepared: rez.key })
  assert.equal(queued.undo, waiting.undo)
  assert.deepEqual(await history(corp), before)
  assert.deepEqual((await watch(runner)).view, moving.view)
  assert.equal(interruptions, 0)
  for (const perspective of ['public', 'corp', 'runner', 'omni']) {
    const board = await viewer.send('spectate', { match, perspective, fullKey: waiting.fullKey })
    noPlan(board.view)
  }

  await restart()
  corp = await peer('a')
  runner = await peer('b')
  assert.deepEqual((await watch(corp)).view, queued.view)
  // A control input persists the plan without answering the Runner's
  // movement decision. A subsequent pass still leaves Arissana priority.
  await move(runner, 'funding')
  const changed = await watch(corp)
  assert.ok(changed.view.prepared)
  assert.equal(changed.view.prepared, changed.view.prepare?.actions.find(a => a.card === rez.card)?.key)
  const { rows } = await db.query('SELECT key FROM steps WHERE id=$1 AND rev=$2', [match, changed.step])
  assert.equal(rows[0].key, null)
  const { state } = await readArchiveBase(db, match, changed.step!)
  const pending = state.engine?.root.prepared
  assert.equal(pending?.side, 'corp')
  assert.ok(typeof pending.choice === 'object')
  assert.equal(pending.choice.kind, 'rez')
  assert.equal(pending.choice.card, rez.card)
  assert.equal(pending.choice.credits, rez.creditCost)
  assert.doesNotMatch(JSON.stringify(state), /prepare\//)
  noPlan((await watch(runner)).view)
  await assert.rejects(corp.send('move', plan), /board changed/)
  await move(runner, 'continue')
  const approach = await watch(runner)
  assert.equal(approach.view.window, 'approach-ice')
  assert.ok(approach.view.actions.some(a => a.id === 'arissana_rocha_nahu_street_artist'))
  assert.equal(approach.view.corp.credits, waiting.view.corp.credits)
  assert.ok((await watch(corp)).view.prepared)

  await restart()
  corp = await peer('a')
  runner = await peer('b')
  await move(runner, 'continue')
  const paid = await watch(runner)
  assert.equal(paid.brief.revision, approach.brief.revision + 1)
  assert.equal(paid.view.corp.credits, waiting.view.corp.credits - 1)
  assert.deepEqual(paid.view.servers.flatMap(s => s.ice.filter(f => f.rezzed).map(f => f.uid)), [rez.card])
  assert.equal((await watch(corp)).view.prepared, undefined)
  assert.equal(paid.undo, false)
  await assert.rejects(move(runner, 'undo'), /locked/)

  // This position previously had a plan. Restoring the board must not
  // authorize another rez on a different branch.
  await runner.send('rewind', { ...stamp(paid), to: approach.step })
  const vote = await watch(corp)
  noPlan(vote.view)
  await corp.send('answer', { ...stamp(vote), proposal: vote.rewind!.proposal, agree: true })
  const restored = await watch(corp)
  assert.ok(restored.view.prepare)
  assert.equal(restored.view.prepared, undefined)
  await move(runner, 'continue')
  const manual = await watch(corp)
  assert.equal(manual.view.corp.credits, waiting.view.corp.credits)
  assert.ok(manual.view.actions.some(a => a.kind === 'rez' && a.card === rez.card))
  await move(corp, 'concede')
  for (const perspective of ['corp', 'runner', 'omni']) {
    const tape: Tape = await corp.send('replay', { match, perspective })
    for (const view of tape.views) {
      noPlan(view)
      assert.deepEqual(view.actions, [])
      assert.ok(!('responses' in view))
    }
    assert.doesNotMatch(JSON.stringify(tape.decisions), /prepare\//)
    assert.equal(tape.views.at(-2)!.corp.credits, manual.view.corp.credits)
  }
})

test('a prepared Stoneship waits for the Corp pass and survives recovery without reopening Undo',
{ timeout: 20000 }, async t => {
  const table = await waitingTable(t, 'runner')
  const { watch, move, stamp, history, peer, restart } = table
  let { corp, runner } = table
  const start = await watch(runner)
  assert.equal(start.view.prepare?.window, 'start-window')
  const draw = start.view.prepare!.actions.find(a => a.id === 'stoneship_chart_room')!
  const plan = { ...stamp(start), key: draw.key }
  const count = (await history(runner)).length
  await runner.send('move', plan)
  assert.deepEqual((await watch(runner)).view, { ...start.view, prepared: draw.key })
  await move(corp, 'continue')
  const result = await watch(runner)
  assert.equal(result.brief.revision, plan.revision + 1)
  assert.equal(result.view.runner.hand.length, start.view.runner.hand.length + 2)
  assert.ok(result.view.runner.discard.some(f => f.uid === draw.card))
  assert.equal(result.view.prepared, undefined)
  assert.equal((await history(runner)).length, count + 1)
  assert.equal((await watch(corp)).undo, false)
  await restart()
  corp = await peer('a')
  runner = await peer('b')
  assert.deepEqual((await watch(runner)).view, result.view)
  // Drawing changed the board. The facedown root still offers the Corp a bluff.
  assert.equal((await watch(corp)).view.window, 'start-window')
  await move(corp, 'continue')
  await move(corp, 'credit')
  assert.equal((await watch(runner)).view.runner.hand.length, result.view.runner.hand.length)
})

test('cancellation, manual stops and rewind cannot resurrect a private response', async t => {
  const { corp, runner, watch, move, stamp } = await waitingTable(t, 'runner')
  const start = await watch(runner)
  const draw = start.view.prepare!.actions.find(a => a.id === 'stoneship_chart_room')!
  const plan = { ...stamp(start), key: draw.key }
  const receipt = randomUUID()
  await runner.send('move', plan, receipt)
  await move(runner, 'prepare/cancel')
  await runner.send('move', plan, receipt) // a delayed retry of the original click
  assert.deepEqual((await watch(runner)).view, start.view)
  for (const [on, off] of [['hold', 'hold'], ['windows', 'windows'], ['stop/start-window/always', 'stop/start-window/smart']]) {
    await runner.send('move', plan)
    await move(runner, on)
    noPlan((await watch(runner)).view)
    await assert.rejects(runner.send('move', plan))
    await move(runner, off)
    const open = await watch(runner)
    assert.ok(open.view.prepare)
    assert.equal(open.view.prepared, undefined)
  }
  await runner.send('move', plan)
  await move(runner, 'stop/payment/always')
  assert.equal((await watch(runner)).view.prepared, draw.key)
  await runner.send('rewind', { ...stamp(start), to: 0 })
  const vote = await watch(corp)
  noPlan((await watch(runner)).view)
  assert.equal(vote.rewind?.by, 'runner')
  await assert.rejects(runner.send('move', { ...stamp(vote), key: draw.key }), /rewind/)
  await corp.send('answer', { ...stamp(vote), proposal: vote.rewind!.proposal, agree: true })
  await move(corp, 'keep')
  await move(runner, 'keep')
  const restored = await watch(runner)
  assert.ok(restored.view.prepare)
  assert.equal(restored.view.prepared, undefined)
  await assert.rejects(runner.send('move', { ...plan, revision: restored.brief.revision }), /board changed/)
  await move(corp, 'continue')
  assert.equal((await watch(runner)).view.runner.hand.length, start.view.runner.hand.length)
})

test('a prepared rez racing a jack out cannot carry over or spend credits', async t => {
  const { corp, runner, watch, stamp } = await waitingTable(t, 'corp')
  const movement = await watch(runner), offer = await watch(corp)
  const rez = offer.view.prepare!.actions.find(a => a.kind === 'rez')!
  const jack = movement.view.actions.find(a => a.kind === 'jack-out')!
  const [plan, revision] = await Promise.all([
    corp.send('move', { ...stamp(offer), key: rez.key }).catch((e: Error) => e.message),
    runner.send('move', { ...stamp(movement), key: jack.key }),
  ])
  if (plan !== offer.brief.revision) assert.match(plan, /board changed/)
  const after = await watch(corp)
  assert.equal(revision, movement.brief.revision + 1)
  assert.equal(after.view.run, undefined)
  assert.equal(after.view.prepared, undefined)
  assert.equal(after.view.corp.credits, movement.view.corp.credits)
  assert.ok(after.view.servers.every(s => s.ice.every(f => !f.rezzed)))
})

test('only the live Runner learns a pending movement choice, even across a restart and shared replay', async t => {
  const { corp, runner, peer, watch, move, history, restart, match } = await waitingTable(t, 'corp')
  const viewer = await peer('viewer')
  await move(corp, 'stop/movement/always')
  await move(runner, 'jack-out')
  const pending = await watch(runner)
  assert.deepEqual(pending.view.movementChoice, { state: 'queued', choice: 'jack-out' })
  assert.equal((await watch(corp)).view.movementChoice, undefined)
  assert.equal((await history(runner)).at(-1)?.label, 'Pass priority')
  for (const perspective of ['public', 'corp', 'runner', 'omni']) {
    const board = await viewer.send('spectate', { match, perspective, fullKey: pending.fullKey })
    assert.equal(board.view.movementChoice, undefined)
  }
  await restart()
  const resumed = await peer('b')
  assert.deepEqual((await watch(resumed)).view.movementChoice, pending.view.movementChoice)
  // End the match before the queued choice ever resolves.
  await move(await peer('a'), 'concede')
  for (const perspective of ['runner', 'omni']) {
    const replay: Tape = await resumed.send('replay', { match, perspective })
    assert.equal(replay.decisions.at(-2), 'runner · Pass priority')
    assert(replay.views.every(v => !v.movementChoice))
    const tape = await resumed.send('replay', { match, perspective, formatVersion: playbackVersion })
    assert.deepEqual(tape.steps.at(-2).move, { kind: 'pass', actor: 'runner' })
  }
})

test('an interrupted server payment stays private through recovery and shared replay', async t => {
  const { db, peer, restart } = await localServer(t)
  let corp = await peer('a'), runner = await peer('b')
  const id = await corp.send('room', { side: 'corp', format: 'open', private: true, spectators: true, fullInfo: true })
  await runner.send('join', { room: id, side: 'runner' })
  const store = matchStore(db)
  const room = await store.get('rooms', id)
  const match = await store.create({
    corp: { ...room.seats.corp!, ready: true, deck: { ...library.built, format: 'open',
      cards: { ...library.built.cards, manegarm_skunkworks: 1, spin_doctor: 1 } } },
    runner: { ...room.seats.runner!, ready: true, deck: { ...library['starter-runner'], format: 'open' } },
  }, room.title, {
    room: id, spectators: true, watchKey: randomUUID(), fullKey: randomUUID(), seed: 'private-toll',
    setup: { servers: [{ id: 'rd', root: ['manegarm_skunkworks'] }, { id: 'remote1', root: ['spin_doctor'] }] },
  })
  await store.saveRoom({ ...room, match: match.id })
  const { watch, move, history } = session(match.id)
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(corp, (await watch(corp)).view.actions.find(a => a.id === 'manegarm_skunkworks')!.key)
  for (const kind of ['continue', 'credit', 'credit', 'credit', 'end-turn', 'select']) await move(corp, kind)
  await move(corp, 'stop/approach-server/always')
  await move(runner, (await watch(runner)).view.actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  await move(runner, 'continue')
  const before = (await watch(runner)).view
  await move(runner, before.actions.find(a => a.creditCost === 5)!.key)
  const pending = await watch(runner)
  assert.equal(pending.view.earlyChoice?.state, 'queued')
  assert.equal((await history(runner)).at(-1)?.label, 'Pass priority')
  assert.equal((await watch(corp)).view.earlyChoice, undefined)
  const spectator = await peer('viewer')
  for (const perspective of ['public', 'corp', 'runner', 'omni']) {
    const snapshot = await spectator.send('spectate', { match: match.id, perspective, fullKey: pending.fullKey })
    assert.equal(snapshot.view.earlyChoice, undefined)
  }
  await restart()
  corp = await peer('a')
  runner = await peer('b')
  assert.deepEqual((await watch(runner)).view.earlyChoice, pending.view.earlyChoice)
  await move(corp, 'rez')
  await move(corp, 'continue')
  const interrupted = (await watch(runner)).view
  assert.equal(interrupted.earlyChoice?.state, 'interrupted')
  assert.equal(interrupted.runner.credits, before.runner.credits)
  await move(runner, interrupted.actions.find(a => a.clickCost === 2)!.key)
  assert.equal((await watch(runner)).view.runner.clicks, before.runner.clicks - 2)
  await move(corp, 'concede')
  for (const perspective of ['runner', 'omni']) {
    const tape: Tape = await runner.send('replay', { match: match.id, perspective })
    assert(tape.views.every(v => !v.earlyChoice))
    assert(!tape.decisions.some(label => label.includes('Pay 5 credits')))
  }
})
